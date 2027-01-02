//! SPDX 2.3 `annotations[]` envelope for waybill-specific data
//! preserved losslessly via `MikebomAnnotationCommentV1` (milestone
//! 010, T033 / T034).
//!
//! SPDX 2.3 has no native home for waybill's cross-cutting
//! properties — `waybill:*` component properties, CycloneDX
//! `evidence.identity` / `evidence.occurrences`, and `compositions`.
//! Per spec.md Clarification Q2 + FR-016, these land in SPDX
//! `annotations[]` entries whose `comment` field carries a JSON-
//! encoded envelope. Consumers that ignore annotations see a clean
//! SPDX document; consumers that parse them recover full waybill
//! fidelity. The per-field placement contract is
//! `contracts/sbom-format-mapping.md` Sections C / D / E.
//!
//! The envelope's JSON schema is
//! `contracts/waybill-annotation.schema.json` — the
//! `annotation_envelope_schema_matches_json_file` unit test in this
//! module is a structural canary that catches drift between the
//! Rust type and the committed schema.

use waybill_common::attestation::integrity::TraceIntegrity;
use waybill_common::attestation::metadata::GenerationContext;
use waybill_common::resolution::ResolvedComponent;

use super::document::{SpdxAnnotation, SpdxAnnotationType};
use crate::generate::ScanArtifacts;
use waybill_scan::scan_fs::package_db::nix::closure::summary as closure_summary;
use waybill_scan::scan_fs::package_db::nix::declarations;

/// Versioned envelope identifier. Bumping this constant requires a
/// coordinated update to `contracts/waybill-annotation.schema.json`
/// (which pins `schema` to the exact same string via `const`).
pub const ENVELOPE_SCHEMA_V1: &str = "waybill-annotation/v1";

/// The JSON payload waybill places inside `SpdxAnnotation.comment`.
///
/// `field` is the originating waybill identifier as it appears in
/// CycloneDX — e.g. `"waybill:evidence-kind"`, `"evidence.identity"`,
/// `"compositions"`. The exact set of legal identifiers is
/// enumerated in the data-placement map.
///
/// `value` is free-form JSON: mirrors whatever shape the same field
/// carries in CycloneDX. Consumers should treat it as opaque unless
/// they know the field's schema.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MikebomAnnotationCommentV1 {
    pub schema: String,
    pub field: String,
    pub value: serde_json::Value,
}

impl MikebomAnnotationCommentV1 {
    /// Construct a v1 envelope with the fixed `schema` constant.
    pub fn new(field: impl Into<String>, value: serde_json::Value) -> Self {
        Self {
            schema: ENVELOPE_SCHEMA_V1.to_string(),
            field: field.into(),
            value,
        }
    }

    /// Serialize the envelope to a compact JSON string suitable for
    /// placing inside `SpdxAnnotation.comment`. "Compact" (not
    /// pretty-printed) because the comment is already nested inside
    /// a pretty-printed SPDX document; two layers of indentation
    /// make the output harder to read, not easier.
    pub fn to_comment_string(&self) -> String {
        serde_json::to_string(self)
            .expect("MikebomAnnotationCommentV1 serializes infallibly (no Map<K,V>)")
    }
}

/// Coerce a raw `extra_annotations` SCALAR value into the canonical
/// form the envelope's `value` field carries when CDX would have
/// stringified it. Applies to `Value::Bool` + `Value::Number` +
/// `Value::Null` only. Strings pass through unchanged. Arrays and
/// objects pass through with their structure preserved.
///
/// **Cross-format parity contract (scalar coercion only)**:
/// CycloneDX 1.6's `property.value` is spec-typed as a string
/// (`<simpleType name="propertyValue">` → `xs:string` in the schema),
/// so the CDX emitter at
/// `waybill-sbom/src/generate/cyclonedx/builder.rs:1092` calls
/// `serde_json::to_string(other)` on non-String JSON values, coercing
/// `Value::Bool(true)` → the 4-char string `"true"`, `Value::Number(N)`
/// → its JSON-numeric form, etc. This SPDX-side helper mirrors that
/// stringification ONLY for scalars so external parity audits that
/// don't run waybill's compare-time canonicalizer
/// (`parity/extractors/common.rs::canonicalize_atomic_values`) see the
/// same string representation across all three format outputs.
///
/// **Why arrays + objects pass through structured**: when CDX
/// stringifies an array like `waybill:identifiers`, it produces a
/// JSON-literal string `"[{\"scheme\":...}]"`. The SPDX 2.3 + SPDX 3
/// envelopes are not spec-constrained to strings the way CDX
/// property.value is; their `value` field is free-form JSON. Internal
/// consumers (`identifiers_determinism.rs::extract_spdx23_identifiers`,
/// the parity extractors at `parity/extractors/{spdx2,spdx3}.rs`) and
/// external consumers walking the structured array directly depend on
/// the array shape being preserved. Stringifying arrays here would
/// break that machine-readable contract for no audit benefit (the
/// audit's complaint surfaced specifically on boolean annotations:
/// `waybill:detected-cargo-auditable`, `waybill:not-linked`).
///
/// Caught originally by the sbom-conformance harness 2026-06 audit;
/// the array-preservation carve-out caught by
/// `identifiers_determinism::cross_format_consistency_same_identifier_set`
/// during this fix's first-pass test run.
pub fn coerce_envelope_value(value: serde_json::Value) -> serde_json::Value {
    match value {
        // Scalars CDX stringifies — mirror that.
        serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::Null => serde_json::Value::String(
            serde_json::to_string(&value).unwrap_or_default(),
        ),
        // Strings + structured (Array/Object): pass through unchanged.
        _ => value,
    }
}

/// Build an `SpdxAnnotation` whose `comment` is a waybill-namespaced
/// v1 envelope. `annotator` and `date` are passed through — callers
/// typically use `"Tool: waybill-<version>"` (matching
/// `CreationInfo.creators`) and the shared
/// `OutputConfig.created` stamp respectively, so annotation
/// timestamps stay consistent with the document's creation info.
pub fn build_annotation(
    annotator: &str,
    date: &str,
    field: &str,
    value: serde_json::Value,
) -> SpdxAnnotation {
    let envelope = MikebomAnnotationCommentV1::new(field, coerce_envelope_value(value));
    SpdxAnnotation {
        annotator: annotator.to_string(),
        date: date.to_string(),
        kind: SpdxAnnotationType::Other,
        comment: envelope.to_comment_string(),
    }
}

/// Build every per-component annotation waybill's SPDX 2.3 output
/// emits for `c`. Follows `contracts/sbom-format-mapping.md`
/// Sections C (rows C1–C20) and D (D1 identity, D2 occurrences).
///
/// Entry-emission rules mirror the CycloneDX emission in
/// `generate/cyclonedx/builder.rs` + `evidence.rs` — if a field is
/// emitted in CDX for a given `ResolvedComponent`, its SPDX
/// annotation twin is emitted here too (that's the FR-015 / FR-016
/// fidelity guarantee). Absent fields stay absent.
#[allow(clippy::too_many_arguments)]
pub fn annotate_component(
    annotator: &str,
    date: &str,
    c: &ResolvedComponent,
    _include_dev: bool,
    include_source_files: bool,
    scan_roots: &[std::path::PathBuf],
    compiler_pipeline: Option<
        &waybill_common::attestation::compiler_pipeline::CompilerPipelineData,
    >,
    cross_ecosystem_edges_report: Option<
        &crate::generate::cross_ecosystem_edges::CrossEcosystemEdgesReport,
    >,
) -> Vec<SpdxAnnotation> {
    use serde_json::json;
    let mut out: Vec<SpdxAnnotation> = Vec::new();
    let push = |out: &mut Vec<SpdxAnnotation>, field: &str, value: serde_json::Value| {
        out.push(build_annotation(annotator, date, field, value));
    };

    // C1 source-type
    if let Some(ref v) = c.source_type {
        push(&mut out, "waybill:source-type", json!(v));
    }
    // C2 source-connection-ids (from evidence)
    if !c.evidence.source_connection_ids.is_empty() {
        // Match CDX shape: comma-joined; consumers that want the
        // list back can split on commas. Losslessly trivial.
        push(
            &mut out,
            "waybill:source-connection-ids",
            json!(c.evidence.source_connection_ids.join(",")),
        );
    }
    // C3 deps-dev-match (from evidence)
    if let Some(ref m) = c.evidence.deps_dev_match {
        push(
            &mut out,
            "waybill:deps-dev-match",
            json!(format!("{}:{}@{}", m.system, m.name, m.version)),
        );
    }
    // C4 evidence-kind
    if let Some(ref v) = c.evidence_kind {
        push(&mut out, "waybill:evidence-kind", json!(v));
    }
    // C5 sbom-tier
    if let Some(ref v) = c.sbom_tier {
        push(&mut out, "waybill:sbom-tier", json!(v));
    }
    // C42 `waybill:lifecycle-scope` — parity-bridging annotation per
    // Constitution Principle V's "format-asymmetry" carve-out, added
    // for issue #228.
    //
    // Background: milestone 052/part-2 removed the legacy
    // `waybill:dev-dependency` annotation because SPDX 2.3 already
    // carries the same signal natively via the typed scoped
    // relationship variants (`DEV_DEPENDENCY_OF` / `BUILD_DEPENDENCY_OF`
    // / `TEST_DEPENDENCY_OF`). That removal was correct given those
    // edges were the sole consumer signal. Issue #228 surfaced a
    // separate problem: scope information that lives ONLY on the
    // relationship type is invisible to any consumer walking the
    // dependency graph by `DEPENDS_ON` alone — which, per the Trivy +
    // Syft survey, covers most of the deployed SBOM-consumer
    // ecosystem. CDX bridges this with a Package-level
    // `waybill:lifecycle-scope` property (the C42 slot, also set on
    // CDX components per `cdx/builder.rs`). Without an equivalent on
    // the SPDX 2.3 Package, a consumer reading the SPDX 2.3 document
    // (without scope-aware edge walking) cannot tell that
    // `testify` / `junit` / `criterion` are dev-tier rather than
    // deployed-runtime — a material distinction for vulnerability
    // triage, license risk, and deployment auditing.
    //
    // The annotation is additive — the typed relationship variants
    // remain the primary spec-native signal, and the
    // `--spdx2-relationship-compat` flag controls whether they're
    // emitted (`full`, default) or collapsed to flat `DEPENDS_ON`
    // for downstream consumers that only implement the basic
    // vocabulary (`basic`). The Package annotation is the same in
    // both modes; consumers can rely on it regardless of compat
    // mode.
    //
    // Per Principle V documentation requirement, this is documented
    // in `docs/reference/sbom-format-mapping.md` under C42.
    if let Some(ref scope) = c.lifecycle_scope {
        use waybill_common::resolution::LifecycleScope;
        let scope_str = match scope {
            LifecycleScope::Development => Some("development"),
            LifecycleScope::Build => Some("build"),
            LifecycleScope::Test => Some("test"),
            LifecycleScope::Optional => Some("optional"), // milestone 179
            LifecycleScope::Runtime => None, // runtime is the default; no annotation
        };
        if let Some(s) = scope_str {
            push(&mut out, "waybill:lifecycle-scope", json!(s));
        }
    }
    // Milestone 112: `waybill:build-inclusion` — parity-bridging
    // annotation per Constitution Principle V's format-asymmetry
    // carve-out. SPDX 2.3 has no per-package excluded-scope or
    // build-inclusion construct (CDX expresses not-needed natively
    // via `scope: "excluded"`); the annotation is the only carrier
    // here. Values: `unknown` | `not-needed`. The companion
    // `waybill:build-inclusion-derivation` flows through the
    // extra_annotations bag. Documented in
    // `docs/reference/sbom-format-mapping.md`.
    if let Some(inclusion) = c.build_inclusion {
        push(&mut out, "waybill:build-inclusion", json!(inclusion.as_str()));
    }
    // C203 — milestone 1277: see the CycloneDX site and
    // `resolve::closure_role_scope::classification_source`, which all three
    // formats share so they cannot drift in shape.
    if let Some(src) = waybill_scan::resolve::closure_role_scope::classification_source(c) {
        push(
            &mut out,
            waybill_scan::resolve::closure_role_scope::CLASSIFICATION_SOURCE,
            json!(src),
        );
    }
    // C7 co-owned-by
    if let Some(ref v) = c.co_owned_by {
        push(&mut out, "waybill:co-owned-by", json!(v));
    }
    // C8 shade-relocation
    if c.shade_relocation == Some(true) {
        push(&mut out, "waybill:shade-relocation", json!("true"));
    }
    // C9 npm-role
    if let Some(ref v) = c.npm_role {
        push(&mut out, "waybill:npm-role", json!(v));
    }
    // C10 binary-class
    if let Some(v) = c.binary_class {
        push(&mut out, "waybill:binary-class", json!(v.as_str()));
    }
    // C11 binary-stripped
    if let Some(v) = c.binary_stripped {
        push(
            &mut out,
            "waybill:binary-stripped",
            json!(if v { "true" } else { "false" }),
        );
    }
    // C12 linkage-kind
    if let Some(v) = c.linkage_kind {
        push(&mut out, "waybill:linkage-kind", json!(v.as_str()));
    }
    // C13 buildinfo-status
    if let Some(v) = c.buildinfo_status {
        push(&mut out, "waybill:buildinfo-status", json!(v.as_str()));
    }
    // C14 detected-go
    if c.detected_go == Some(true) {
        push(&mut out, "waybill:detected-go", json!("true"));
    }
    // C15 binary-packed
    if let Some(v) = c.binary_packed {
        push(&mut out, "waybill:binary-packed", json!(v.as_str()));
    }
    // C16 confidence
    if let Some(v) = c.confidence {
        push(&mut out, "waybill:confidence", json!(v.as_str()));
    }
    // C17 raw-version
    if let Some(ref v) = c.raw_version {
        push(&mut out, "waybill:raw-version", json!(v));
    }
    // C18 source-files — same gate as CDX (only when
    // include_source_files AND non-empty). SPDX value is the array
    // (CDX uses a comma-joined string; here we keep JSON fidelity).
    if include_source_files && !c.evidence.source_file_paths.is_empty() {
        push(
            &mut out,
            "waybill:source-files",
            json!(waybill_scan::scan_fs::sbom_path::emitted_source_files(
                &c.evidence.source_file_paths,
                scan_roots,
            )),
        );
    }
    // C19 cpe-candidates — only when MORE than one candidate was
    // synthesized. The first (primary) candidate goes into the
    // native `externalRefs[SECURITY/cpe23Type]` per A12 (handled in
    // packages.rs); the full candidate set lives here.
    if c.cpes.len() > 1 {
        push(&mut out, "waybill:cpe-candidates", json!(c.cpes));
    }
    // C20 requirement-ranges (milestone 199 — always-array shape;
    // supersedes the m191 singular `waybill:requirement-range` scalar).
    if !c.requirement_ranges.is_empty() {
        push(&mut out, "waybill:requirement-ranges", json!(c.requirement_ranges));
    }

    // D1 evidence.identity — technique + confidence. Emit
    // unconditionally because every ResolvedComponent has a
    // technique; `confidence` defaults to 0.0 if absent, which is
    // information too (and CDX emits this too).
    // Spec 1646 (#1665, clarification 1): the flat keys hold the primary
    // method; a `methods` array is added only when a merge absorbed another,
    // so a single-method payload is unchanged.
    let mut identity = json!({
        "technique": c.evidence.technique.kebab_name(),
        "confidence": c.evidence.confidence,
    });
    if !c.evidence.also.is_empty() {
        let methods: Vec<serde_json::Value> = std::iter::once((&c.evidence.technique, c.evidence.confidence))
            .chain(c.evidence.also.iter().map(|m| (&m.technique, m.confidence)))
            .map(|(t, conf)| json!({ "technique": t.kebab_name(), "confidence": conf }))
            .collect();
        identity["methods"] = serde_json::Value::Array(methods);
    }
    push(&mut out, "evidence.identity", identity);

    // D2 evidence.occurrences — only when non-empty (deep-hashed
    // db-sourced components).
    if !c.occurrences.is_empty() {
        let items: Vec<serde_json::Value> = c
            .occurrences
            .iter()
            .map(|o| {
                let mut obj = serde_json::Map::new();
                obj.insert(
                    "location".into(),
                    json!(waybill_scan::scan_fs::sbom_path::normalize_sbom_path_str(&o.location)),
                );
                obj.insert("sha256".into(), json!(o.sha256));
                if let Some(ref md5) = o.md5_legacy {
                    obj.insert("md5".into(), json!(md5));
                }
                serde_json::Value::Object(obj)
            })
            .collect();
        push(&mut out, "evidence.occurrences", json!(items));
    }

    // Milestone 023: generic per-component annotation bag. Each
    // entry surfaces as a SPDX 2.3 `annotations[]` envelope via the
    // shared `MikebomAnnotationCommentV1` machinery. BTreeMap iteration
    // order is sorted by key — deterministic across runs.
    //
    // Milestone 127: filter out internal-only keys (the
    // `waybill:is-workspace-root` signal that drives root-selector
    // logic but is NOT meant to surface in emitted SBOMs).
    // Issue #940 — same conditional dedup as the CycloneDX builder. SPDX 2.3
    // carried the identical 21 duplicated `waybill:source-type` annotations on
    // the reference repository, from the same cause: seven readers populate
    // both the typed field and the bag, and both were rendered.
    //
    // SPDX 3 does not show this, but only because m166 added a dedup by
    // `spdxId` — forced by a SHACL cardinality constraint that makes duplicate
    // `Annotation.statement` a validation failure. CDX and SPDX 2.3 have no
    // such constraint, so nothing surfaced the same root cause here.
    let emitted_fields: std::collections::HashSet<String> = out
        .iter()
        .filter_map(|a| {
            serde_json::from_str::<serde_json::Value>(&a.comment)
                .ok()
                .and_then(|v| v.get("field").and_then(|f| f.as_str()).map(str::to_string))
        })
        .collect();
    for (key, value) in &c.extra_annotations {
        if crate::generate::root_selector::is_internal_emission_key(key)
            || crate::generate::root_selector::is_field_owned_annotation_key(key)
        {
            // Milestone 145 US3 (FR-009): skip keys already emitted
            // from a field-derived source (e.g., `waybill:source-files`
            // comes from `c.evidence.source_file_paths` at line ~302
            // above) — re-emitting from the bag double-stamps.
            continue;
        }
        if key == waybill_catalog::os_source_package::ANN_SOURCE_PACKAGE {
            // #1248: SPDX 2.3 carries this in a native second
            // `externalRefs[PACKAGE-MANAGER/purl]` row (see
            // `packages.rs`), so re-emitting the annotation here would
            // state the same identifier twice in one document.
            // CycloneDX has no second-identifier slot and does keep the
            // property — the same capability asymmetry m1035 hit from
            // the other direction with `pedigree.patches[]`. It cannot
            // use `is_field_owned_annotation_key`, which the CDX
            // pass-through also consults and which would drop it there
            // too.
            continue;
        }
        if emitted_fields.contains(key.as_str()) {
            // Already emitted from a typed field (#940). Conditional rather
            // than a hardcoded skip-list, so a key the bag is the ONLY source
            // for is never dropped.
            continue;
        }
        push(&mut out, key, value.clone());
    }

    // Milestone 210 — per-component compiler-pipeline attribution.
    // C130 (`waybill:source-read-set`) + C131 (`waybill:read-set-source`)
    // + C134 (`waybill:trace-attach-late`) per contracts/annotations.md
    // A-1/A-2/A-5. Only emitted when the scan ran with `waybill trace`
    // (eBPF) AND at least one compiler invocation was captured.
    // Matching = component's file paths intersect at least one
    // invocation's write-set. `Traced` ⇒ C130 + C131. `Unknown` ⇒
    // C131 only. C134 fires when the doc-scope completeness is
    // `Partial(AttachLate)` — the trace attached mid-build so every
    // captured component potentially has a partial read-set. No
    // pipeline ⇒ none — preserves byte-identity for scan-mode.
    if let Some(pipeline) = compiler_pipeline {
        let mapping = crate::generate::compiler_pipeline_annotation::map_component_to_source_read_set(
            c,
            pipeline,
        );
        if let Some(payload) = mapping.payload {
            push(&mut out, "waybill:source-read-set", payload);
        }
        push(
            &mut out,
            "waybill:read-set-source",
            json!(mapping.source.as_wire_str()),
        );
        if matches!(
            pipeline.completeness,
            waybill_common::attestation::compiler_pipeline::CompletenessState::Partial {
                reason: waybill_common::attestation::compiler_pipeline::PartialReason::AttachLate,
            }
        ) {
            push(&mut out, "waybill:trace-attach-late", json!("true"));
        }
    }

    // Milestone 218 (waybill#633) — C137
    // `waybill:cross-ecosystem-inference` + C138
    // `waybill:cross-ecosystem-inference-ambiguous` per-Package
    // annotations. Emitted on the source Package for every crossed
    // edge whose source PURL matches this component. Payload carries
    // `target_purl` inline for disambiguation (SPDX 2.3 has no
    // relationship-level annotation slot). Silent when the report is
    // None (byte-identity for flag-off scans).
    if let Some(report) = cross_ecosystem_edges_report {
        let c_purl = c.purl.as_str();
        for ((src, _tgt), payload) in &report.crossed_edges {
            if src == c_purl {
                if let Ok(value) = serde_json::to_string(payload) {
                    push(&mut out, "waybill:cross-ecosystem-inference", json!(value));
                }
            }
        }
        for ((src, _tgt), ambig) in &report.ambiguous_edges {
            if src == c_purl {
                if let Ok(value) = serde_json::to_string(ambig) {
                    push(
                        &mut out,
                        "waybill:cross-ecosystem-inference-ambiguous",
                        json!(value),
                    );
                }
            }
        }
    }

    out
}

/// Build every document-level annotation waybill's SPDX 2.3 output
/// emits. Follows Sections C21–C23 (document-level waybill metadata)
/// and E1 (compositions). Always emits at least the
/// `generation-context` annotation plus four `trace-integrity-*`
/// scalars — those are constitution-mandated transparency signals
/// (Principles V and X) and CDX emits them unconditionally.
pub fn annotate_document(
    annotator: &str,
    date: &str,
    artifacts: &ScanArtifacts<'_>,
    graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult,
) -> Vec<SpdxAnnotation> {
    use serde_json::json;
    let mut out: Vec<SpdxAnnotation> = Vec::new();
    let push = |out: &mut Vec<SpdxAnnotation>, field: &str, value: serde_json::Value| {
        out.push(build_annotation(annotator, date, field, value));
    };

    // C21 generation-context
    let gc = match artifacts.generation_context {
        GenerationContext::FilesystemScan => "filesystem-scan",
        GenerationContext::ContainerImageScan => "container-image-scan",
        GenerationContext::BuildTimeTrace => "build-time-trace",
    };
    push(&mut out, "waybill:generation-context", json!(gc));

    // C141 cisa-2026-lifecycle — Milestone 221 US3 (feature
    // 221-cisa-2026-elements-audit / FR-010 + FR-012). Document-scope
    // Annotation carrying the CISA 2026 § SBOM Generation Context
    // vocabulary alias (`before-build` / `build` / `after-build`)
    // mapped from waybill's `GenerationContext` variant. Emitted
    // unconditionally alongside C21 so consumers who key on CISA
    // vocab can look the value up directly without a mapping table.
    push(
        &mut out,
        "waybill:cisa-2026-lifecycle",
        json!(artifacts.generation_context.as_cisa_2026_lifecycle()),
    );

    // C142 sbom-version — Milestone 221 US4 (feature
    // 221-cisa-2026-elements-audit / FR-013). Emitted at document
    // scope only when the operator passed `--sbom-version <N>` —
    // omission preserves FR-009 byte-identity for pre-m221 SPDX 2.3
    // goldens on the default path.
    if let Some(v) = artifacts.sbom_version {
        push(&mut out, "waybill:sbom-version", json!(v.as_u32()));
    }

    // C158 enrichment-degraded — Milestone 839 (FR-017a). Emitted
    // only when the phase degraded; a clean scan emits nothing, so
    // byte-identity is preserved on the default path.
    if let Some(d) = artifacts.enrichment_degraded {
        push(&mut out, "waybill:enrichment-degraded", json!(d));
    }

    // C192 (m1067, #1058) — counted over the packages this document emits.
    // C193 (m1068, #1039) — VEX claims whose component is not in this
    // document. The sidecar still names them by PURL.
    let omitted = crate::generate::openvex::claims::omitted_claims(
        &crate::generate::openvex::vex_statements(artifacts),
        artifacts.components,
    );
    if omitted > 0 {
        push(&mut out, "waybill:vex-claims-omitted", json!(omitted.to_string()));
    }
    // C220 (m1436, #1436) — backport claims no statement could be scoped to.
    let unscoped = crate::generate::openvex::claims::unscoped_claims(artifacts.components);
    if unscoped > 0 {
        push(&mut out, "waybill:vex-claims-unscoped", json!(unscoped.to_string()));
    }

    if artifacts.deps_dev_online {
        if let Some(v) = crate::deps_dev_outcome::document_value(artifacts.components) {
            push(&mut out, "waybill:deps-dev-outcomes", json!(v));
        }
    }

    // Milestone 133 US4 (Constitution Strict Boundary §5):
    // `--file-inventory=full` opt-in marker. CDX + SPDX 3 twins.
    if let Some("full") = artifacts.file_inventory_mode {
        push(&mut out, "waybill:file-inventory-mode", json!("full"));
    }

    // Milestone 671 T010 (C156): doc-scope
    // `waybill:file-inventory-source-shapes-active` annotation.
    // Emitted iff `file_inventory_mode == Some("source-tree")`. Value
    // is a JSON-stringified object per data-model.md §"C156". CDX +
    // SPDX 3 twins. Byte-identity preserved for every non-source-tree
    // scan (FR-007).
    if let Some("source-tree") = artifacts.file_inventory_mode {
        let value_obj = json!({
            "mode": "source-tree",
            "restriction": match artifacts.file_inventory_source_shapes.as_deref() {
                Some(shapes) if !shapes.is_empty() => serde_json::Value::Array(
                    shapes
                        .iter()
                        .map(|s| serde_json::Value::String(s.clone()))
                        .collect(),
                ),
                _ => serde_json::Value::Null,
            },
        });
        push(
            &mut out,
            "waybill:file-inventory-source-shapes-active",
            json!(serde_json::to_string(&value_obj).expect(
                "C156 value object is JSON-serializable"
            )),
        );
    }

    // C173 (#947) — nixpkgs-backed Haskell resolution degraded.
    if let Some(reason) = artifacts.nixpkgs_haskell_degraded {
        push(&mut out,
            "waybill:nixpkgs-haskell-degraded",
            json!(reason),
        );
    }

    // C174 (#973) — the nixpkgs-backed Haskell resolution pass as a whole.
    // C173 above names a failure; this names what the pass DID, so a
    // document that resolved 97 components no longer looks, at document
    // scope, exactly like one that never ran.

    // C180 (#971 part A) — the `nix eval` tier degraded. Present only when
    // the operator opted in and the tier could not contribute.
    if let Some(reason) = artifacts.nix_eval_degraded {
        push(&mut out,
            "waybill:nix-eval-degraded",
            json!(reason),
        );
    }

    // C190 (m1066, #1115) — a requested `--nix-closure` recorded no closure.
    // C210 (m1372, #1366) — the build-graph admission record.
    if let Some(record) = artifacts.closure_graph_admission {
        push(&mut out, "waybill:closure-graph-admission", json!(record));
    }
    // C217 (m1283, #1283) — the Nix evaluation policy, same canonical string
    // as the other two formats.
    // C219 (m966, #966) — the GHC boot-library record, same canonical string
    // as the other two formats.
    if let Some(record) = artifacts.ghc_boot_libraries {
        push(
            &mut out,
            waybill_scan::scan_fs::package_db::nix::haskell_packages::closure_compilers::ANN_GHC_BOOT_LIBRARIES,
            json!(record),
        );
    }
    // C249 (spec 1670, #1707) — same canonical string as the other two formats.
    if let Some(record) = artifacts.compiler_advisory_identity {
        push(
            &mut out,
            waybill_scan::scan_fs::package_db::nix::haskell_packages::closure_compilers::ANN_COMPILER_ADVISORY_IDENTITY,
            json!(record),
        );
    }
    if let Some(record) = artifacts.nix_evaluation_policy {
        push(
            &mut out,
            waybill_scan::scan_fs::package_db::nix::closure::summary::ANN_NIX_EVALUATION_POLICY,
            json!(record),
        );
    }
    // C213 (m1378, #1396) — which closure members had their outputs read.
    if let Some(record) = artifacts.nix_closure_contents {
        push(&mut out, waybill_scan::scan_fs::package_db::nix::closure::contents::ANN_NIX_CLOSURE_CONTENTS, json!(record));
    }
    // C209 (m1367, #1371) — the CPE synthesis coverage record.
    if let Some(record) = artifacts.cpe_coverage {
        push(&mut out,
            "waybill:cpe-coverage",
            json!(record),
        );
    }
    // C208 (m1366, #1365) — the closure ecosystem identity pass's record.
    if let Some(record) = artifacts.closure_ecosystem_identity {
        push(&mut out,
            "waybill:closure-ecosystem-identity-outcome",
            json!(record),
        );
    }
    if let Some(reason) = artifacts.nix_closure_degraded {
        push(&mut out,
            "waybill:nix-closure-degraded",
            json!(reason),
        );
    }
    // C222 (spec 1530 FR-011).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::git_submodule::COVERAGE_DOC) {
        push(&mut out, row.key, row.value);
    }
    // C223 (#1524): absent at zero.
    if artifacts.binary_test_inputs_skipped > 0 {
        push(&mut out, waybill_scan::scan_fs::binary::ANN_BINARY_SCAN_SKIPPED_TEST_INPUTS, json!(artifacts.binary_test_inputs_skipped.to_string()));
    }
    // C225 (spec 1531 FR-008).
    if let Some(record) = artifacts.installed_library_coverage {
        push(&mut out, waybill_scan::scan_fs::package_db::installed_lib::resolve::ANN_INSTALLED_LIBRARY_COVERAGE, json!(record));
    }
    // C226 (spec 1533).
    if let Some(record) = artifacts.test_scope_coverage {
        push(&mut out, waybill_scan::scan_fs::test_scope::ANN_TEST_SCOPE_COVERAGE, json!(record));
    }
    // C228 (spec 1534).
    if let Some(record) = artifacts.bundled_source_trees {
        push(&mut out, waybill_scan::scan_fs::binary::embedded_paths::ANN_BUNDLED_SOURCE_TREES, json!(record));
    }
    // C252 (spec 1683).
    if let Some(record) = artifacts.archives_not_opened {
        push(&mut out, waybill_scan::scan_fs::archive::NOT_OPENED_KEY, json!(record));
    }
    // C264 (spec 1713).
    if let Some(record) = artifacts.licence_coverage {
        push(&mut out, waybill_scan::scan_fs::package_db::licence_files::ANN_LICENCE_COVERAGE, json!(record));
    }
    // C255 (spec 1692).
    if let Some(record) = waybill_scan::scan_fs::catalog::failures::wire(artifacts.cataloger_failures) {
        push(&mut out, waybill_scan::scan_fs::catalog::failures::ANN_CATALOGER_FAILURES, json!(record));
    }
    // C256 (spec 1703).
    if let Some(record) = artifacts.catalogers_selected {
        push(&mut out, waybill_scan::scan_fs::catalog::selection::ANN_CATALOGERS_SELECTED, json!(record));
    }
    // C262 (spec 1712).
    if let Some(profile) = artifacts.profile {
        push(&mut out, crate::generate::bsi::PROFILE_KEY, json!(profile.as_str()));
    }
    // C229 (spec 1535).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::cmake_download::DECLARED_DOWNLOADS_DOC) {
        push(&mut out, row.key, row.value);
    }
    // C231 (spec 1538).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::fetches::FETCH_COVERAGE_DOC) {
        push(&mut out, row.key, row.value);
    }
    // C246 (spec 1653).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::build_tree::BUILD_TREE_COVERAGE_DOC) {
        push(&mut out, row.key, row.value);
    }
    // C237 (spec 1614).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::searches::FIND_COVERAGE_DOC) {
        push(&mut out, row.key, row.value);
    }
    // C230 (spec 1536).
    if let Some(record) = artifacts.python_owned_binaries {
        push(&mut out, waybill_scan::scan_fs::binary::owned::ANN_PYTHON_OWNED_BINARIES, json!(record));
    }

    // C195/C196 (#1154) — whether the `go mod why` build-inclusion pass ran.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::GO_MOD_WHY_DOC) {
        push(&mut out, row.key, row.value);
    }

    // C178 (#971 part A) — what the tier did. Present whenever it ran,
    // degradation included: "ran and got nothing" and "never ran" are
    // different facts, and only this tells them apart.
    if let Some(v) = artifacts.nix_eval_tier {
        push(&mut out,
            "waybill:nix-eval-tier",
            json!(v),
        );
    }

    // C179 (#971 part A) — the platform the evaluated results describe.
    if let Some(v) = artifacts.nix_eval_system {
        push(&mut out,
            "waybill:nix-eval-system",
            json!(v),
        );
    }

    if let Some(v) = artifacts.nixpkgs_haskell_resolution {
        push(&mut out,
            "waybill:nixpkgs-haskell-resolution",
            json!(v),
        );
    }

    // C175 (#962) — the transitive runtime closure's own record. Emitted
    // whenever the closure ran; absent when it did not, so a non-Haskell scan
    // stays byte-identical.
    if let Some(v) = artifacts.nixpkgs_haskell_closure {
        push(&mut out,
            "waybill:nixpkgs-haskell-closure",
            json!(v),
        );
    }

    // Milestone 1276 (#1340) — the scope-exemption record, emitted whenever
    // the propagation ran, including when it exempted nothing.
    if let Some(v) = artifacts.scope_exemptions {
        push(&mut out, "waybill:scope-exemptions", json!(v));
    }

    // Milestone 133 US3 (C93/C94/C95): file-tier walker diagnostic
    // skip counters. Constitution Principle X — operators get
    // transparent visibility into what the orphan/full walker
    // skipped. Per-counter emission gated on `> 0` so the document
    // stays clean when nothing was skipped.
    if let Some(stats) = artifacts.file_inventory_stats {
        if stats.oversize_skipped > 0 {
            push(
                &mut out,
                "waybill:file-inventory-skipped-oversize",
                json!(stats.oversize_skipped.to_string()),
            );
        }
        if stats.special_skipped > 0 {
            push(
                &mut out,
                "waybill:file-inventory-skipped-special-files",
                json!(stats.special_skipped.to_string()),
            );
        }
        if stats.unreadable_skipped > 0 {
            push(
                &mut out,
                "waybill:file-inventory-unreadable",
                json!(stats.unreadable_skipped.to_string()),
            );
        }
        // #934: directories the shared default-descent skip set
        // suppressed. Zero on `--image` scans by design.
        if stats.build_dir_skipped > 0 {
            push(
                &mut out,
                "waybill:file-inventory-skipped-build-dirs",
                json!(stats.build_dir_skipped.to_string()),
            );
        }
    }

    // C22 os-release-missing-fields — #992: JSON-array-in-string, the
    // shape every other list-valued annotation uses, so the value is
    // literally equal to the CDX twin. Was a bare JSON array here
    // against a comma-joined string in CDX. Skipped entirely when
    // empty (skip_serializing_if-style).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::os_release::MISSING_FIELDS_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 113 FR-014 / Constitution Principle X: user-supplied
    // directory exclusions active for this scan. See CDX twin in
    // `cyclonedx/metadata.rs`; the SPDX 2.3 envelope encodes the same
    // payload as a comma-joined string under the document-level
    // annotation comment.
    if let Some(entries) =
        waybill_scan::scan_fs::package_db::exclude_path::current_annotation()
    {
        if !entries.is_empty() {
            push(
                &mut out,
                "waybill:exclude-path",
                json!(entries.join(",")),
            );
        }
    }

    // Milestone 119 phase-2 — document-scope supplement-cdx provenance
    // mirrors the CDX twin in `cyclonedx/metadata.rs`. Same `<path>@
    // sha256:<hex>` shape as CDX so consumers can cross-format-grep.
    if let Some(prov) = crate::supplement::current_provenance() {
        push(
            &mut out,
            "waybill:supplement-cdx",
            json!(
                crate::supplement::annotation::build_supplement_cdx_provenance_string(
                    &prov.source_path,
                    &prov.source_sha256,
                )
            ),
        );
    }

    // Milestone 127 FR-006 — document-scope root-selection-heuristic
    // signal. Emitted only when the selector's ladder fired AND the
    // auto-pick actually fell through past at least one detected
    // main-module (losers non-empty). Suppressed on the count==1 fast
    // path (heuristic=None), under operator override (heuristic=None),
    // AND when zero main-modules existed (losers empty — no loss to
    // signal). Preserves byte-identity on the 33 alpha.48 goldens
    // per SC-003. Envelope shape per contracts/annotation-schema.md.
    {
        let selection = crate::generate::root_selector::select_root(
            artifacts.components,
            &artifacts.root_override,
            artifacts.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            artifacts.target_name,
            "0.0.0",
            artifacts.scan_target_kind,
            waybill_scan::scan_fs::repository::subject_of(artifacts.document_facts),
        );
        if let Some(value) = selection.record() {
            push(&mut out, "waybill:root-selection-heuristic", value);
        }
    }

    // Milestone 158 US2 — always-emit `waybill:graph-completeness`
    // at document scope per FR-003 (universal presence). Value is
    // the three-way `complete|partial|unknown` string. The
    // companion `waybill:graph-completeness-reason` is emitted
    // conditionally per FR-004/FR-005.
    push(
        &mut out,
        "waybill:graph-completeness",
        json!(graph_completeness.value.as_str()),
    );
    if graph_completeness.value
        != crate::generate::graph_completeness::GraphCompletenessValue::Complete
        && !graph_completeness.reason_codes.is_empty()
    {
        push(
            &mut out,
            "waybill:graph-completeness-reason",
            json!(crate::generate::graph_completeness::join_reason_codes(
                &graph_completeness.reason_codes,
            )),
        );
    }

    // Milestone 160 (T034/T035): doc-scope Go-transitive coverage
    // annotations (C110/C111). C110 emitted iff the scan had ≥1 Go
    // component (`go_transitive_coverage` is `Some`). C111 conditionally
    // emitted iff coverage != Complete. Per FR-004/FR-005 + Q1
    // reason-code-driven decision rule.
    // Milestone 173: C119 doc-scope `waybill:go-cache-warming-failed`.
    // Emitted BEFORE C118 for alphabetic sort. Gated on Go presence
    // AND at least one failing workspace. JSON-encoded array value.
    for row in artifacts.document_facts.rows_keyed(&waybill_scan::scan_fs::package_db::golang::warm_cache::CACHE_WARMING_DOC, waybill_scan::scan_fs::package_db::golang::warm_cache::ANN_GO_CACHE_WARMING_FAILED) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 176: C121 doc-scope `waybill:workspaces-detected`.
    // Value is a JSON-encoded array of the sorted-deduplicated union
    // of every per-component `waybill:workspace-member` value (FR-003
    // + FR-012). Emission gated on the union being non-empty (FR-003:
    // absent when zero workspaces detected). Computed via the shared
    // helper so all three formats guarantee the FR-012 cross-
    // annotation invariant by construction.
    {
        let workspaces =
            crate::generate::workspace_detected::compute(artifacts.components);
        if !workspaces.is_empty() {
            let value = serde_json::to_string(&workspaces).unwrap_or_default();
            push(
                &mut out,
                "waybill:workspaces-detected",
                json!(value),
            );
        }
    }

    // Milestone 173: C118 doc-scope `waybill:go-cache-warming-mode`.
    // Emitted BEFORE C110 for alphabetic sort. Value one of `"off"` /
    // `"per-workspace"` / `"offline-inhibited"`.
    for row in artifacts.document_facts.rows_keyed(&waybill_scan::scan_fs::package_db::golang::warm_cache::CACHE_WARMING_DOC, waybill_scan::scan_fs::package_db::golang::warm_cache::ANN_GO_CACHE_WARMING_MODE) {
        push(&mut out, row.key, row.value);
    }

    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::golang::graph_resolver::TRANSITIVE_COVERAGE_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 172: doc-scope C117 `waybill:go-transitive-fallback-
    // count` annotation. Emitted iff `go_transitive_fallback_count` is
    // `Some(_)` (Go was scanned). Value `"0"` explicit on healthy scans
    // per Q1 clarification. Companion to C110.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::golang::legacy::FALLBACK_COUNT_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 867 (#886) — C159 doc-scope count of declared dependency
    // names that resolved to no component in this scan. ALWAYS emitted,
    // including zero (FR-005a): an absent count cannot be told apart from a
    // document that had no declarations to resolve, and that is exactly the
    // distinction an auditor needs. Companion to the per-component C115.
    push(
        &mut out,
        "waybill:unresolved-declared-dep-count",
        json!(artifacts.unresolved_declared_dep_count.to_string()),
    );

    // Milestone 868 (#887) — C161 doc-scope Pants resolve-ownership counts.
    // Absent on every scan that discovered no Pex lockfile (contract A-7);
    // present with BOTH counts otherwise, zero included, so "nothing needed
    // guessing" stays distinguishable from "the field is missing" (FR-003c).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::pants::RESOLVE_SUMMARY_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Issue #914 (m912) — C163 doc-scope resolve identity: WHICH RESOLVE
    // THIS DOCUMENT IS, as namespace-qualified names. Absent on an unsplit
    // document and on `--split=workspace` / `--split=directory`, where the
    // question has no answer (FR-008); absent rather than empty, so "not a
    // per-resolve document" stays distinguishable from "a resolve with no
    // name" (FR-009). Plural only in the #919 collision case (C-6).
    if let Some(identity) = artifacts.resolve_identity.as_ref() {
        push(&mut out, "waybill:document-resolve", json!(identity));
    }

    // Milestone 895 (#891) — C162 doc-scope count of `.cabal` dependency
    // entries that were not valid package names and were skipped. Absent iff
    // no `.cabal` file was read; present including zero otherwise.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 161 (T044): doc-scope Go-workspace-mode annotation
    // (C112). Emitted iff `go.work` file was present at the scanned
    // root (`Detected` or `Malformed` variant); `Absent` is treated
    // as unpopulated to preserve SC-003 byte-identity on non-workspace
    // scans.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::golang::gowork::WORKSPACE_MODE_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 217 (closes #631): C136 doc-scope Go-toolchain-detected
    // annotation. Emitted iff the Go walker observed one or more
    // toolchain-reserved `module std` / `module cmd` go.mod files and
    // skipped them from main-module candidacy. Value is a JSON-encoded
    // sorted-deduplicated array of $GOROOT paths. Absent when no
    // toolchain was observed (preserves byte-identity for non-Go and
    // Go-project-only scans; matches m176 C121 workspaces-detected
    // precedent).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::golang::legacy::TOOLCHAINS_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 218 (waybill#633): C139 doc-scope
    // `waybill:cross-ecosystem-inference-unresolved` annotation.
    // Silent when `unresolved` is empty per FR-011 (matches m176
    // workspaces-detected + m217 go-toolchain-detected silence-on-
    // absence precedent).
    if let Some(report) = artifacts.cross_ecosystem_edges_report {
        if !report.unresolved.is_empty() {
            let value =
                serde_json::to_string(&report.unresolved).unwrap_or_default();
            push(
                &mut out,
                "waybill:cross-ecosystem-inference-unresolved",
                json!(value),
            );
        }
    }

    // Milestone 220: C140 doc-scope `waybill:project-discovery-mode`
    // annotation. Silence-on-default: emitted iff scan ran under a
    // non-default mode (`RootOnly` OR `Strict`); absent under `All`
    // (SC-005 byte-identity gate). Same shape as m217 C136 above.
    if let Some(mode) = artifacts.project_discovery_mode {
        push(&mut out, "waybill:project-discovery-mode", json!(mode.to_string()));
    }

    // Spec 1652 (FR-004): C244, the same canonical string as CycloneDX.
    if let Some(drop) = artifacts.project_discovery_dropped {
        push(&mut out, "waybill:project-discovery-dropped", json!(drop.to_document_value()));
    }

    // Milestone 204 (#554): C123 doc-scope helm image-extraction
    // completeness annotation. Emitted iff helm reader ran. Wire
    // value derived from HelmExtractionMode::as_wire_str().
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::helm::EXTRACTION_MODE_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1994 (#1978): C347, the opkg reader's scan ambiguity.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::opkg::SCAN_AMBIGUITY_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1958 (#1836): C326, the imported cataloger documents.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::catalog::import::IMPORTED_DOCUMENTS_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1975: C337, what a recorded writer changed under the scan root.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::root_writes::SCAN_ROOT_WRITES_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1976: C338, the operator's cargo build configurations.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::cargo::configured::CONFIGURATIONS_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1977: C339, the repository checkout the subject was named from.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::repository::REPOSITORY_SUBJECT_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1978: C341 and C342, what the scan could not name, and the
    // templates it set aside.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::identity_records::UNNAMED_DECLARATIONS_DOC) {
        push(&mut out, row.key, row.value);
    }
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::identity_records::TEMPLATE_MANIFESTS_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 2004 (#2077): C348, the inputs no reader reads.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::passed_over::INPUTS_WITHOUT_READER_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1960: C327/C328, then each import's own facts (clarification 4).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::catalog::import::IMPORTED_RELATIONSHIPS_DOC) {
        push(&mut out, row.key, row.value);
    }
    for row in waybill_scan::scan_fs::catalog::import::plugin_fact_rows(artifacts.document_facts) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1961: C331, the crypto inventory's coverage (with --cbom).
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::go_crypto::COVERAGE_DOC) {
        push(&mut out, row.key, row.value);
    }
    // Spec 1962: C332, the identity data the scan used.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::binary::identity::record::CORPUS_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 1050 (#1039, #1040): the declaration pass's record (C188),
    // the acceptance record (C187) and the grade of its CVE claims (C189).
    // Same canonical strings every format carries, so the parity rows
    // compare equal without the extractor compensating.
    if let Some(sum) = artifacts.nixpkgs_security_summary {{
        push(&mut out, declarations::ANN_NIXPKGS_SECURITY, json!(sum.wire()));
        if let Some(record) = sum.acceptance() {{
            push(&mut out, declarations::ANN_ACCEPTED_INSECURE, json!(record));
        }}
        if let Some(g) = sum.grade() {{
            push(&mut out, declarations::ANN_DECLARATION_GRADE, json!(g));
        }}
    }}

    // Milestone 1035 (#1034, #1040): C184 doc-scope record of the
    // `--nix-closure` query, and C183 the grade of the CVE associations it
    // produced. The C184 value is the same canonical string every format
    // carries, so the parity row compares equal without compensation.
    // Both absent when the flag is off or the tier degraded.
    if let Some(summary) = artifacts.nix_closure_summary {{
        push(
            &mut out,
            closure_summary::ANN_NIX_CLOSURE,
            json!(summary.nix_closure_wire()),
        );
        if let Some(grade) = summary.patch_evidence_grade_value() {{
            push(&mut out, closure_summary::ANN_PATCH_EVIDENCE_GRADE, grade);
        }}
        // Milestone 1278 (#1348): C204. SPDX 2.3 has no native completeness
        // field -- zero occurrences of `completeness` in its schema -- so here
        // the annotation's PRESENCE is the fact, and its payload is the same
        // canonical string the other two formats carry. Nothing is added to
        // compensate for the missing native field, because an unequal payload
        // would cost the cross-format equal-content check.
        if let Some(read) = summary.nix_closure_read_wire() {{
            push(&mut out, closure_summary::ANN_NIX_CLOSURE_READ, json!(read));
        }}
        // Milestone 1423 (#1423): C216, same canonical string as the other
        // two formats.
        if let Some(method) = summary.closure_scope_method_wire() {{
            push(&mut out, closure_summary::ANN_CLOSURE_SCOPE_METHOD, json!(method));
        }}
    }}

    // Milestone 235 US4: C146 doc-scope Gradle-resolution-tier
    // annotation. Emitted iff any Gradle project was touched.
    // Value: `"mixed"` when subprojects resolved via different tiers,
    // else the aggregate tier's wire string.
    for row in artifacts.document_facts.rows(&waybill_scan::scan_fs::package_db::gradle::SCAN_SUMMARY_DOC) {
        push(&mut out, row.key, row.value);
    }

    // Milestone 665 T022: doc-scope `waybill:binary-scan-suppressed`
    // annotation. Emitted iff the operator set `--no-binary-scan=<mode>`
    // (CLI or env). Wire value: the mode's canonical string via
    // `BinaryScanMode::as_annotation_value()` — matches CDX + SPDX 3.
    // Byte-identity preserved for the default (unset) path per FR-003.
    // Contract: `contracts/cli-flag.md` C2.
    if let Some(mode) = artifacts.no_binary_scan_mode {
        push(
            &mut out,
            "waybill:binary-scan-suppressed",
            json!(mode.as_annotation_value()),
        );
    }

    // Milestone 206 (#440): C124 doc-scope image-source annotation.
    // Emitted iff artifacts.image_source == Some(Podman) — conditional
    // emission preserves FR-005 byte-identity for docker/remote/path
    // scans.
    if matches!(
        artifacts.image_source,
        Some(crate::image_source::ImageSource::Podman)
    ) {
        push(&mut out, "waybill:image-source", json!("podman"));
    }

    // Milestone 210: document-scope compiler-pipeline transparency
    // (C132 + C133) per contracts/annotations.md A-3 / A-4. C132
    // is unconditional (always some `{state: ...}` value) — its
    // Principle-X transparency purpose is defeated by skip-on-complete
    // semantics. C133 fires only when the filtered count is non-zero.
    // Both silent when `compiler_pipeline == None` (byte-identity
    // preserved for scan-mode).
    if let Some(pipeline) = artifacts.compiler_pipeline {
        if let Ok(value) = serde_json::to_value(&pipeline.completeness) {
            push(&mut out, "waybill:compiler-pipeline-completeness", value);
        }
        if pipeline.secrets_read_filtered > 0 {
            push(
                &mut out,
                "waybill:secrets-read-filtered",
                json!(pipeline.secrets_read_filtered.to_string()),
            );
        }
    }

    // Milestone 134 (closes #125, catalog row C100): document-scope
    // `waybill:purl-collisions-detected` summary annotation. Omitted
    // entirely when no collisions were detected so clean scans stay
    // byte-identical to alpha.51 emissions (FR-009 / SC-002). Per
    // `contracts/document-scope-annotation.md`, value is the
    // serialized `CollisionsSummary` envelope wrapped in the standard
    // `MikebomAnnotationCommentV1` envelope.
    if let Some(summary) = artifacts.collisions_summary {
        if let Ok(value) = serde_json::to_value(summary) {
            push(&mut out, "waybill:purl-collisions-detected", value);
        }
    }

    // C23 trace-integrity-* — four scalars, emitted unconditionally
    // so consumers can distinguish "no trace ran" (0/0/[]/[]) from
    // "we didn't record it". Matches CDX's metadata-level shape.
    push_trace_integrity(&mut out, annotator, date, artifacts.integrity);

    // E1 compositions — #1001. Fires on exactly the condition CDX uses
    // to emit an `aggregate: "complete"` record, which is what row E1
    // keys on. It used to fire only when `inventory_evidence` was
    // non-empty, so bazel and cmake carried compositions in CDX and
    // nothing here, violating E1's own `PresenceOnly` contract.
    //
    // `target_aggregate` is carried too: it is derived from the trace,
    // not from ecosystem membership, so an SPDX consumer previously had
    // no way to recover it.
    //
    // Spec 1677: condition and list both come from the coverage decision
    // CycloneDX emits from; `inventory_evidence` lists the ecosystems whose
    // `assemblies` is `complete`.
    let coverage = artifacts.coverage(graph_completeness);
    if coverage.has_complete_record() {
        push(
            &mut out,
            "compositions",
            json!({
                "complete_ecosystems": coverage.complete_ecosystems(),
                "target_aggregate":
                    crate::generate::cyclonedx::compositions::target_aggregate(
                        artifacts.integrity,
                    ),
            }),
        );
    }

    // C47 (milestone 073) — user-defined identifiers ride a
    // single document-level `waybill:identifiers` annotation
    // wrapped in the `MikebomAnnotationCommentV1` envelope. Built-in
    // identifiers ride the dual-carrier standards-native path
    // (main-module `Package.externalRefs[PERSISTENT-ID]` + redundant
    // `creationInfo.creators` text line). The annotation array is
    // sorted lex by `(scheme, value)` for determinism (FR-009 /
    // contract C-4). Emit ONLY when the user-defined entry set is
    // non-empty per VR-007 — preserves cross-format byte-identity for
    // non-user-defined-namespace scans.
    let user_defined_payload: Vec<serde_json::Value> = {
        let mut entries: Vec<&crate::binding::identifiers::Identifier> = artifacts
            .identifiers
            .iter()
            .filter(|id| {
                matches!(
                    id.kind,
                    crate::binding::identifiers::IdentifierKind::UserDefined
                )
            })
            .collect();
        entries.sort_by(|a, b| {
            (a.scheme.as_str(), a.value.as_str())
                .cmp(&(b.scheme.as_str(), b.value.as_str()))
        });
        entries
            .into_iter()
            .map(|id| {
                json!({
                    "scheme": id.scheme.as_str(),
                    "value": id.value.as_str(),
                })
            })
            .collect()
    };
    if !user_defined_payload.is_empty() {
        push(
            &mut out,
            "waybill:identifiers",
            json!(user_defined_payload),
        );
    }

    out
}

fn push_trace_integrity(
    out: &mut Vec<SpdxAnnotation>,
    annotator: &str,
    date: &str,
    integrity: &TraceIntegrity,
) {
    use serde_json::json;
    out.push(build_annotation(
        annotator,
        date,
        "waybill:trace-integrity-ring-buffer-overflows",
        json!(integrity.ring_buffer_overflows),
    ));
    out.push(build_annotation(
        annotator,
        date,
        "waybill:trace-integrity-events-dropped",
        json!(integrity.events_dropped),
    ));
    // #993 (C23): JSON-array-in-string so the value is literally equal
    // to the CDX twin, which now also carries the names.
    out.push(build_annotation(
        annotator,
        date,
        "waybill:trace-integrity-uprobe-attach-failures",
        json!(serde_json::to_string(&integrity.uprobe_attach_failures).unwrap_or_default()),
    ));
    out.push(build_annotation(
        annotator,
        date,
        "waybill:trace-integrity-kprobe-attach-failures",
        json!(serde_json::to_string(&integrity.kprobe_attach_failures).unwrap_or_default()),
    ));
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

        /// #993 (C23): SPDX 2.3 twin of the CDX test in
    /// `cyclonedx/metadata.rs`. Both emitters must produce the SAME
    /// JSON-array-in-string so `holistic_parity` can hold C23
    /// `SymmetricEqual`. Locks the NON-EMPTY case; the parity goldens
    /// are scan-mode and only ever carry empty lists.
    #[test]
    fn trace_integrity_attach_failures_carry_names_not_counts() {
        let integ = TraceIntegrity {
            uprobe_attach_failures: vec!["libssl.so:SSL_write".to_string()],
            kprobe_attach_failures: vec!["sys_connect".to_string(), "sys_accept".to_string()],
            ..TraceIntegrity::default()
        };
        let mut out = Vec::new();
        push_trace_integrity(&mut out, "Tool: waybill", "2026-01-01T00:00:00Z", &integ);
        let value_of = |field: &str| -> String {
            let anno = out
                .iter()
                .find(|a| a.comment.contains(field))
                .unwrap_or_else(|| panic!("missing annotation {field}"));
            let parsed: MikebomAnnotationCommentV1 =
                serde_json::from_str(&anno.comment).expect("envelope parses");
            parsed
                .value
                .as_str()
                .expect("envelope value is a string")
                .to_string()
        };
        assert_eq!(
            value_of("waybill:trace-integrity-uprobe-attach-failures"),
            r#"["libssl.so:SSL_write"]"#,
        );
        assert_eq!(
            value_of("waybill:trace-integrity-kprobe-attach-failures"),
            r#"["sys_connect","sys_accept"]"#,
        );
    }

    #[test]
    fn envelope_serializes_schema_field_value_in_that_order() {
        let env = MikebomAnnotationCommentV1::new(
            "waybill:sbom-tier",
            serde_json::Value::String("deployed".to_string()),
        );
        let json = env.to_comment_string();
        // Field order mirrors the committed JSON schema's `required`
        // array + property declaration order; swap detection is part
        // of the drift guard below, but we also check the basic
        // shape here.
        assert!(json.starts_with("{\"schema\":\"waybill-annotation/v1\""));
        assert!(json.contains("\"field\":\"waybill:sbom-tier\""));
        assert!(json.contains("\"value\":\"deployed\""));
    }

    #[test]
    fn build_annotation_wraps_envelope_as_spdx_comment() {
        let a = build_annotation(
            "Tool: waybill-0.1.0",
            "2026-04-24T10:00:00Z",
            "waybill:evidence-kind",
            serde_json::json!("instrumentation"),
        );
        assert_eq!(a.annotator, "Tool: waybill-0.1.0");
        assert_eq!(a.date, "2026-04-24T10:00:00Z");
        assert!(matches!(a.kind, SpdxAnnotationType::Other));
        // The comment parses back to a v1 envelope with matching field.
        let parsed: MikebomAnnotationCommentV1 =
            serde_json::from_str(&a.comment).unwrap();
        assert_eq!(parsed.schema, ENVELOPE_SCHEMA_V1);
        assert_eq!(parsed.field, "waybill:evidence-kind");
        assert_eq!(parsed.value, serde_json::json!("instrumentation"));
    }

    #[test]
    fn value_can_be_any_json_type() {
        // string
        assert_eq!(
            MikebomAnnotationCommentV1::new("f", serde_json::json!("x"))
                .value
                .as_str(),
            Some("x")
        );
        // number
        assert_eq!(
            MikebomAnnotationCommentV1::new("f", serde_json::json!(0.92))
                .value
                .as_f64(),
            Some(0.92)
        );
        // array
        let arr = MikebomAnnotationCommentV1::new(
            "f",
            serde_json::json!(["a", "b"]),
        );
        assert_eq!(arr.value.as_array().map(|v| v.len()), Some(2));
        // object
        let obj = MikebomAnnotationCommentV1::new(
            "f",
            serde_json::json!({"technique": "hash-comparison", "confidence": 1.0}),
        );
        assert!(obj.value.as_object().is_some());
    }

    // -- coerce_envelope_value: cross-format parity regression guards --
    //
    // These tests pin the contract that `build_annotation` always
    // produces an envelope whose `value` field is a `Value::String`,
    // mirroring CDX's `serde_json::to_string(other)` coercion at
    // `waybill-sbom/src/generate/cyclonedx/builder.rs:1092`. External
    // parity audits (sbom-conformance harness, 2026-06) caught the
    // pre-coercion mismatch on `waybill:detected-cargo-auditable`
    // (`Value::Bool(true)` → CDX `"true"` string vs SPDX `true` bool).

    #[test]
    fn coerce_envelope_value_passes_strings_through() {
        let v = coerce_envelope_value(serde_json::json!("instrumentation"));
        assert_eq!(v, serde_json::Value::String("instrumentation".to_string()));
    }

    #[test]
    fn coerce_envelope_value_stringifies_bool_true() {
        let v = coerce_envelope_value(serde_json::json!(true));
        assert_eq!(v, serde_json::Value::String("true".to_string()));
    }

    #[test]
    fn coerce_envelope_value_stringifies_bool_false() {
        let v = coerce_envelope_value(serde_json::json!(false));
        assert_eq!(v, serde_json::Value::String("false".to_string()));
    }

    #[test]
    fn coerce_envelope_value_stringifies_number() {
        let v = coerce_envelope_value(serde_json::json!(42));
        assert_eq!(v, serde_json::Value::String("42".to_string()));
        let v = coerce_envelope_value(serde_json::json!(0.92));
        assert_eq!(v, serde_json::Value::String("0.92".to_string()));
    }

    #[test]
    fn coerce_envelope_value_stringifies_null() {
        let v = coerce_envelope_value(serde_json::Value::Null);
        assert_eq!(v, serde_json::Value::String("null".to_string()));
    }

    #[test]
    fn coerce_envelope_value_preserves_arrays_and_objects() {
        // Arrays + objects pass through structured. SPDX envelopes are
        // free-form JSON (unlike CDX property.value which is spec-typed
        // as a string), so consumers walking the structured array
        // shape — e.g., waybill:identifiers — must see the original
        // Value::Array. Stringifying these would break the
        // identifiers_determinism cross-format extractor and any
        // external consumer depending on machine-readable array
        // structure.
        let arr_in = serde_json::json!(["a", "b"]);
        let arr_out = coerce_envelope_value(arr_in.clone());
        assert_eq!(arr_out, arr_in, "arrays must pass through structured");
        let obj_in = serde_json::json!({"scheme": "git", "value": "abc"});
        let obj_out = coerce_envelope_value(obj_in.clone());
        assert_eq!(obj_out, obj_in, "objects must pass through structured");
    }

    #[test]
    fn build_annotation_with_bool_value_produces_string_envelope_value() {
        // Regression for the wire-format divergence the sbom-conformance
        // harness caught: pre-fix, `Value::Bool(true)` flowed through
        // build_annotation unchanged and the envelope serialized as
        // `"value":true` (JSON boolean), while CDX emitted the same
        // datum as the string `"true"`. Post-fix, both formats carry
        // the string `"true"`.
        let a = build_annotation(
            "Tool: waybill-test",
            "2026-06-26T12:00:00Z",
            "waybill:not-linked",
            serde_json::json!(true),
        );
        let parsed: MikebomAnnotationCommentV1 =
            serde_json::from_str(&a.comment).unwrap();
        assert_eq!(
            parsed.value,
            serde_json::Value::String("true".to_string()),
            "envelope value must be a String, not a Bool — cross-format parity contract",
        );
        // Belt-and-suspenders: the serialized comment string must contain
        // the literal `"value":"true"` substring (quotes around the
        // value), not `"value":true` (bare bool).
        assert!(
            a.comment.contains(r#""value":"true""#),
            "comment must serialize bool as string-true: {}",
            a.comment,
        );
        assert!(
            !a.comment.contains(r#""value":true"#),
            "comment must NOT serialize bool as bare true: {}",
            a.comment,
        );
    }

    /// Structural drift guard: the Rust envelope and the committed
    /// JSON schema at `contracts/waybill-annotation.schema.json`
    /// MUST stay in sync on the three things a consumer writes code
    /// against: the fixed `schema` constant, the set of required
    /// fields, and the `additionalProperties: false` constraint.
    #[test]
    fn envelope_matches_committed_json_schema() {
        let schema_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .join(
                "specs/010-spdx-output-support/contracts/\
                 waybill-annotation.schema.json",
            );
        let raw = std::fs::read_to_string(&schema_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", schema_path.display()));
        let schema: serde_json::Value = serde_json::from_str(&raw).unwrap();

        let schema_const = schema["properties"]["schema"]["const"]
            .as_str()
            .expect("schema.properties.schema.const is a string");
        assert_eq!(
            schema_const, ENVELOPE_SCHEMA_V1,
            "Rust envelope constant drifted from committed JSON schema"
        );

        let required: Vec<&str> = schema["required"]
            .as_array()
            .expect("required array")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        let mut expected = vec!["schema", "field", "value"];
        expected.sort();
        let mut got = required.clone();
        got.sort();
        assert_eq!(got, expected, "required-fields set drift");

        assert_eq!(
            schema["additionalProperties"].as_bool(),
            Some(false),
            "schema must forbid additional properties so consumers can \
             duck-type on the three known fields"
        );
    }

    // -----------------------------------------------------------
    // Issue #228 — `waybill:lifecycle-scope` annotation emission
    // -----------------------------------------------------------

    fn mk_minimal_component(
        purl: &str,
        scope: Option<waybill_common::resolution::LifecycleScope>,
    ) -> ResolvedComponent {
        use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
        use waybill_common::types::purl::Purl;
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            purl: Purl::new(purl).unwrap(),
            name: "demo".to_string(),
            version: "1".to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::UrlPattern,
                confidence: 0.9,
                source_connection_ids: vec![],
                source_file_paths: vec![],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: vec![],
            hashes: vec![],
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            lifecycle_scope: scope,
            requirement_ranges: Vec::new(),
            source_type: None,
            sbom_tier: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            npm_role: None,
            raw_version: None,
            parent_purl: None,
            co_owned_by: None,
            shade_relocation: None,
            external_references: Vec::new(),
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    fn parse_envelope(a: &SpdxAnnotation) -> MikebomAnnotationCommentV1 {
        serde_json::from_str(&a.comment).expect("annotation comment is valid v1 envelope")
    }

    #[test]
    fn lifecycle_scope_annotation_emitted_for_test_scope() {
        // Issue #228 — a Test-scoped Package must carry a
        // `waybill:lifecycle-scope: "test"` annotation regardless of
        // edge-style. This is the parity-bridging signal CDX
        // consumers expect on the target component, and the only
        // way a flat-DEPENDS_ON SPDX 2.3 consumer can distinguish
        // dev / build / test deps from deployed-runtime deps.
        let c = mk_minimal_component(
            "pkg:golang/example.com/testify@v1",
            Some(waybill_common::resolution::LifecycleScope::Test),
        );
        let annos = annotate_component("Tool: waybill-test", "2026-05-23T00:00:00Z", &c, false, false, &[], None, None);
        let scope_annos: Vec<_> = annos
            .iter()
            .filter(|a| parse_envelope(a).field == "waybill:lifecycle-scope")
            .collect();
        assert_eq!(scope_annos.len(), 1, "exactly one lifecycle-scope annotation");
        assert_eq!(parse_envelope(scope_annos[0]).value, serde_json::json!("test"));
    }

    #[test]
    fn lifecycle_scope_annotation_emitted_for_dev_and_build() {
        // Coverage for the other two non-runtime variants.
        for (scope, expected) in [
            (waybill_common::resolution::LifecycleScope::Development, "development"),
            (waybill_common::resolution::LifecycleScope::Build, "build"),
        ] {
            let c = mk_minimal_component("pkg:cargo/x@1", Some(scope));
            let annos = annotate_component("Tool: waybill-test", "2026-05-23T00:00:00Z", &c, false, false, &[], None, None);
            let found = annos
                .iter()
                .any(|a| {
                    let env = parse_envelope(a);
                    env.field == "waybill:lifecycle-scope" && env.value == serde_json::json!(expected)
                });
            assert!(found, "expected lifecycle-scope={expected} annotation for scope={scope:?}");
        }
    }

    #[test]
    fn lifecycle_scope_annotation_omitted_for_runtime_and_none() {
        // Runtime is the default; emitting an annotation would be
        // noise. Same for components that never had scope assigned
        // (e.g., OS package readers).
        for scope in [
            Some(waybill_common::resolution::LifecycleScope::Runtime),
            None,
        ] {
            let c = mk_minimal_component("pkg:deb/debian/libc6@2.36", scope);
            let annos = annotate_component("Tool: waybill-test", "2026-05-23T00:00:00Z", &c, false, false, &[], None, None);
            let leaked = annos
                .iter()
                .any(|a| parse_envelope(a).field == "waybill:lifecycle-scope");
            assert!(!leaked, "no lifecycle-scope annotation for scope={scope:?}; got {annos:#?}");
        }
    }

    /// Spec 1646 (#1665, clarification 1): D1 keeps its flat shape for one
    /// method and adds `methods` only when a merge absorbed another.
    #[test]
    fn s1646_d1_methods_only_when_two() {
        use waybill_common::resolution::{IdentityMethod, ResolutionTechnique};
        let d1 = |c: &ResolvedComponent| {
            let annos = annotate_component("Tool: waybill-test", "2026-05-23T00:00:00Z", c, false, false, &[], None, None);
            let a: Vec<_> = annos.iter().filter(|a| parse_envelope(a).field == "evidence.identity").collect();
            assert_eq!(a.len(), 1);
            parse_envelope(a[0]).value
        };
        let mut c = mk_minimal_component("pkg:generic/gmp@6.3.0", None);
        c.evidence.technique = ResolutionTechnique::PackageDatabase;
        c.evidence.confidence = 0.85;
        assert_eq!(d1(&c), serde_json::json!({"technique": "package-database", "confidence": 0.85}));
        c.evidence.also = vec![IdentityMethod { technique: ResolutionTechnique::BinaryAnalysis, confidence: 0.85 }];
        assert_eq!(
            d1(&c),
            serde_json::json!({
                "technique": "package-database",
                "confidence": 0.85,
                "methods": [
                    {"technique": "package-database", "confidence": 0.85},
                    {"technique": "binary-analysis", "confidence": 0.85}
                ]
            })
        );
    }
}
