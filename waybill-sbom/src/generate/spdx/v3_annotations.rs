//! SPDX 3.0.1 `Annotation` element builder (milestone 011 US2).
//!
//! Per `data-model.md` Element Catalog §`Annotation`: any waybill
//! signal whose typed semantics don't match a native SPDX 3
//! property exactly (Q2 strict-match rule, FR-011) lands here.
//! One `Annotation` per `(subject, field, value)` tuple.
//!
//! The `statement` property carries the JSON-encoded
//! `MikebomAnnotationCommentV1` envelope reused verbatim from
//! milestone 010 (`super::annotations::MikebomAnnotationCommentV1`).
//! Reusing the envelope across format versions means downstream
//! consumers parse one shape whether they're reading SPDX 2.3
//! `annotations[].comment` or SPDX 3 `Annotation.statement`.
//!
//! Field set mirrors `super::annotations::annotate_component` and
//! `annotate_document` verbatim — if SPDX 2.3 emits a
//! `waybill:<foo>` annotation for a given component, SPDX 3 emits
//! the same field with the same value (the annotation-fidelity
//! contract, FR-018 / SC-005). The only difference is wrapper
//! shape: SPDX 2.3 uses `SpdxAnnotation { annotator, date, type,
//! comment }`; SPDX 3 uses `{type: "Annotation", spdxId, subject,
//! annotationType: "other", statement}`.

use data_encoding::BASE32_NOPAD;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use waybill_common::attestation::metadata::GenerationContext;
use waybill_common::resolution::ResolvedComponent;

use super::annotations::{coerce_envelope_value, MikebomAnnotationCommentV1};
use waybill_scan::scan_fs::package_db::nix::closure::summary as closure_summary;
use waybill_scan::scan_fs::package_db::nix::declarations;
use crate::generate::ScanArtifacts;

/// Build the `Annotation` elements for component-level waybill
/// signals (Section C rows C1–C20 + D1/D2 of the format-mapping
/// doc that stay annotation-bound under the Q2 strict-match rule).
#[allow(clippy::too_many_arguments)]
pub fn build_component_annotations(
    components: &[ResolvedComponent],
    package_iri_by_purl: &std::collections::BTreeMap<String, String>,
    doc_iri: &str,
    creation_info_id: &str,
    _include_dev: bool,
    include_source_files: bool,
    scan_roots: &[std::path::PathBuf],
    compiler_pipeline: Option<
        &waybill_common::attestation::compiler_pipeline::CompilerPipelineData,
    >,
    cross_ecosystem_edges_report: Option<
        &crate::generate::cross_ecosystem_edges::CrossEcosystemEdgesReport,
    >,
) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for c in components {
        let Some(pkg_iri) = package_iri_by_purl.get(c.purl.as_str()) else {
            continue;
        };
        push_component_fields(
            &mut out,
            pkg_iri,
            doc_iri,
            creation_info_id,
            c,
            _include_dev,
            include_source_files,
            scan_roots,
            compiler_pipeline,
            cross_ecosystem_edges_report,
        );
    }
    sort_by_spdx_id(&mut out);
    out
}

/// Build the `Annotation` elements for document-level waybill
/// signals (rows C21–C23 + E1) — generation-context, os-release-
/// missing-fields, trace-integrity-*, compositions.
pub fn build_document_annotations(
    scan: &ScanArtifacts<'_>,
    doc_iri: &str,
    creation_info_id: &str,
    graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult,
) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    push_document_fields(&mut out, doc_iri, creation_info_id, scan, graph_completeness);
    push_m158_graph_completeness_annotations(
        &mut out,
        doc_iri,
        creation_info_id,
        graph_completeness,
    );
    sort_by_spdx_id(&mut out);
    out
}

/// Milestone 158 US2 — emit the two document-scope
/// `waybill:graph-completeness` + `waybill:graph-completeness-reason`
/// annotations in SPDX 3.
fn push_m158_graph_completeness_annotations(
    out: &mut Vec<Value>,
    doc_iri: &str,
    creation_info_id: &str,
    gc: &crate::generate::graph_completeness::GraphCompletenessResult,
) {
    // Always emit the primary value annotation per FR-003.
    out.push(build_annotation(
        doc_iri,
        doc_iri,
        creation_info_id,
        "waybill:graph-completeness",
        serde_json::Value::String(gc.value.as_str().to_string()),
    ));
    // Conditional reason per FR-004 / FR-005.
    if gc.value != crate::generate::graph_completeness::GraphCompletenessValue::Complete
        && !gc.reason_codes.is_empty()
    {
        out.push(build_annotation(
            doc_iri,
            doc_iri,
            creation_info_id,
            "waybill:graph-completeness-reason",
            serde_json::Value::String(
                crate::generate::graph_completeness::join_reason_codes(&gc.reason_codes),
            ),
        ));
    }
}

/// Milestone 119 phase-2 — build SPDX 3 Annotation elements for the
/// supplement-declared services projected onto `software_Package` via
/// `v3_packages::supplement_service_to_v3_package`. Each service gets
/// two Annotations: `waybill:component-role = "saas-service"` (C40
/// fallback per research Decision 4) and `waybill:source-tier =
/// "declared"` (C65 marker); spec 2002 (#1984): and, as in SPDX 2.3,
/// `waybill:service-endpoints` when present.
pub fn build_supplement_service_annotations(
    doc_iri: &str,
    creation_info_id: &str,
) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Some(services) = crate::supplement::current_services() else {
        return out;
    };
    for svc in &services {
        let pkg_iri = super::v3_packages::supplement_service_iri(svc, doc_iri);
        out.push(build_annotation(
            &pkg_iri,
            doc_iri,
            creation_info_id,
            "waybill:component-role",
            json!("saas-service"),
        ));
        out.push(build_annotation(
            &pkg_iri,
            doc_iri,
            creation_info_id,
            "waybill:source-tier",
            json!("declared"),
        ));
        // Spec 2002 (#1984): as the SPDX 2.3 writer does. The SPDX 3
        // Package carries one endpoint as `software_homePage` but has no slot
        // for several. Its description is native, so no `waybill:description`
        // (Principle V).
        if let Some(endpoints) = svc.endpoints.as_ref().filter(|e| !e.is_empty()) {
            out.push(build_annotation(&pkg_iri, doc_iri, creation_info_id, "waybill:service-endpoints", json!(endpoints)));
        }
    }
    sort_by_spdx_id(&mut out);
    out
}

/// Build a single SPDX 3 `Annotation` element wrapping the shared
/// `MikebomAnnotationCommentV1` envelope.
pub fn build_annotation(
    subject_iri: &str,
    doc_iri: &str,
    creation_info_id: &str,
    field: &str,
    value: serde_json::Value,
) -> Value {
    build_annotation_with_disambiguator(subject_iri, doc_iri, creation_info_id, field, value, None)
}

/// Milestone 218 (waybill#633): variant of [`build_annotation`] that
/// accepts an optional `disambiguator` string added to the anno_iri
/// hash. Needed for per-edge annotations like C137/C138 where a
/// single source Package emits N annotations with the same field
/// name but distinct `target_purl` values — without a disambiguator,
/// the m166 spdxId-dedupe pass collapses all N into 1.
///
/// ID derivation MUST NOT include `statement` — that string carries
/// workspace-relative source-file paths for `waybill:source-files`,
/// and including host-specific bytes here breaks cross-host
/// byte-identity (milestone 017 T013b: same scan on macOS dev vs
/// Linux CI produced different `anno-*` hashes, displacing every
/// annotation in the spdxId-sorted `@graph[]` array). The
/// disambiguator (typically a target_purl from the annotation's
/// payload) is bytes-stable across hosts by construction.
fn build_annotation_with_disambiguator(
    subject_iri: &str,
    doc_iri: &str,
    creation_info_id: &str,
    field: &str,
    value: serde_json::Value,
    disambiguator: Option<&str>,
) -> Value {
    let envelope = MikebomAnnotationCommentV1::new(field, coerce_envelope_value(value));
    let statement = envelope.to_comment_string();
    let subject = super::v3_relationships::local_part(subject_iri, doc_iri);
    let hash_input = match disambiguator {
        Some(d) => format!("{subject}|{field}|{d}"),
        None => format!("{subject}|{field}"),
    };
    let anno_iri = format!(
        "{doc_iri}/anno-{}",
        hash_prefix(hash_input.as_bytes(), 16)
    );
    json!({
        "type": "Annotation",
        "spdxId": anno_iri,
        "creationInfo": creation_info_id,
        "subject": subject_iri,
        "annotationType": "other",
        "statement": statement,
    })
}

/// Mirror of `annotations::annotate_component` — same 20 rows,
/// same emission gates, same envelope shape. Keep in lockstep.
#[allow(clippy::too_many_arguments)]
fn push_component_fields(
    out: &mut Vec<Value>,
    subject_iri: &str,
    doc_iri: &str,
    creation_info_id: &str,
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
) {
    let push = |out: &mut Vec<Value>, field: &str, value: serde_json::Value| {
        out.push(build_annotation(
            subject_iri,
            doc_iri,
            creation_info_id,
            field,
            value,
        ));
    };

    // C1 source-type
    if let Some(ref v) = c.source_type {
        push(out, "waybill:source-type", json!(v));
    }
    // C2 source-connection-ids
    if !c.evidence.source_connection_ids.is_empty() {
        push(
            out,
            "waybill:source-connection-ids",
            json!(c.evidence.source_connection_ids.join(",")),
        );
    }
    // C3 deps-dev-match
    if let Some(ref m) = c.evidence.deps_dev_match {
        push(
            out,
            "waybill:deps-dev-match",
            json!(format!("{}:{}@{}", m.system, m.name, m.version)),
        );
    }
    // C4 evidence-kind
    if let Some(ref v) = c.evidence_kind {
        push(out, "waybill:evidence-kind", json!(v));
    }
    // C5 sbom-tier
    if let Some(ref v) = c.sbom_tier {
        push(out, "waybill:sbom-tier", json!(v));
    }
    // C42 `waybill:lifecycle-scope`. SPDX 3.0.1 carries scope natively
    // as `scope` on the `LifecycleScopedRelationship` pointing at a
    // component, but that is an edge property: a scoped component that
    // nothing depends on has no edge, and its scope would be lost (#1148).
    // `optional` has no `LifecycleScopeType` value at all. So the element
    // carries the annotation too, as CycloneDX and SPDX 2.3 do.
    if let Some(scope) = c.lifecycle_scope.filter(|s| s.is_non_runtime()) {
        push(out, "waybill:lifecycle-scope", json!(scope.as_str()));
    }
    // Milestone 112: `waybill:build-inclusion` — parity-bridging
    // element annotation. SPDX 3.0.1's `LifecycleScopeType` has no
    // excluded or unknown value (CDX expresses not-needed natively
    // via `scope: "excluded"`); the annotation is the only carrier
    // here. Values: `unknown` | `not-needed`. The companion
    // `waybill:build-inclusion-derivation` flows through the
    // extra_annotations bag. Documented in
    // `docs/reference/sbom-format-mapping.md`.
    if let Some(inclusion) = c.build_inclusion {
        push(out, "waybill:build-inclusion", json!(inclusion.as_str()));
    }
    // C203 — milestone 1277: see the CycloneDX site. One shared helper for
    // all three formats.
    if let Some(src) = waybill_scan::resolve::closure_role_scope::classification_source(c) {
        push(
            out,
            waybill_scan::resolve::closure_role_scope::CLASSIFICATION_SOURCE,
            json!(src),
        );
    }
    // C7 co-owned-by
    if let Some(ref v) = c.co_owned_by {
        push(out, "waybill:co-owned-by", json!(v));
    }
    // C8 shade-relocation
    if c.shade_relocation == Some(true) {
        push(out, "waybill:shade-relocation", json!("true"));
    }
    // C9 npm-role
    if let Some(ref v) = c.npm_role {
        push(out, "waybill:npm-role", json!(v));
    }
    // C10 binary-class
    if let Some(v) = c.binary_class {
        push(out, "waybill:binary-class", json!(v.as_str()));
    }
    // C11 binary-stripped
    if let Some(v) = c.binary_stripped {
        push(
            out,
            "waybill:binary-stripped",
            json!(if v { "true" } else { "false" }),
        );
    }
    // C12 linkage-kind
    if let Some(v) = c.linkage_kind {
        push(out, "waybill:linkage-kind", json!(v.as_str()));
    }
    // C13 buildinfo-status
    if let Some(v) = c.buildinfo_status {
        push(out, "waybill:buildinfo-status", json!(v.as_str()));
    }
    // C14 detected-go
    if c.detected_go == Some(true) {
        push(out, "waybill:detected-go", json!("true"));
    }
    // C15 binary-packed
    if let Some(v) = c.binary_packed {
        push(out, "waybill:binary-packed", json!(v.as_str()));
    }
    // C16 confidence
    if let Some(v) = c.confidence {
        push(out, "waybill:confidence", json!(v.as_str()));
    }
    // C17 raw-version
    if let Some(ref v) = c.raw_version {
        push(out, "waybill:raw-version", json!(v));
    }
    // C42 waybill:lifecycle-scope — DELIBERATELY OMITTED in SPDX 3.
    // SPDX 3 carries scope natively via `LifecycleScopedRelationship.
    // scope` (set in `v3_relationships.rs` for Dev/Build/TestDependsOn
    // edges). Per Constitution Principle V, the native field is the
    // primary signal and waybill MUST NOT add a redundant annotation.
    // Issue #228 + spdx3_annotation_fidelity test enforces this contract.
    // Milestone 145 US2 originally tried to emit here; reverted after the
    // fidelity test caught the Principle-V violation. The 261 audit
    // findings flagged on this annotation are false positives from the
    // harness misreading the SPDX 3 scope mechanism.
    // C18 source-files
    if include_source_files && !c.evidence.source_file_paths.is_empty() {
        push(
            out,
            "waybill:source-files",
            json!(waybill_scan::scan_fs::sbom_path::emitted_source_files(
                &c.evidence.source_file_paths,
                scan_roots,
            )),
        );
    }
    // C19 cpe-candidates — emits full candidate list when more
    // than one candidate exists. Matches SPDX 2.3 shape. The
    // native ExternalIdentifier[cpe23] entries (T012) cover the
    // fully-resolved candidates separately; this annotation
    // carries the whole candidate set for lossless recovery.
    if c.cpes.len() > 1 {
        push(out, "waybill:cpe-candidates", json!(c.cpes));
    }
    // C20 requirement-ranges (milestone 199 — always-array shape).
    if !c.requirement_ranges.is_empty() {
        push(out, "waybill:requirement-ranges", json!(c.requirement_ranges));
    }

    // D1 evidence.identity — unconditional.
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
    push(out, "evidence.identity", identity);

    // D2 evidence.occurrences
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
        push(out, "evidence.occurrences", json!(items));
    }

    // Milestone 023: generic per-component annotation bag. Each
    // entry surfaces as a SPDX 3 graph-element Annotation. BTreeMap
    // iteration order is sorted by key — deterministic across runs.
    //
    // Milestone 127: filter out internal-only keys (the
    // `waybill:is-workspace-root` signal that drives root-selector
    // logic but is NOT meant to surface in emitted SBOMs).
    for (key, value) in &c.extra_annotations {
        if crate::generate::root_selector::is_internal_emission_key(key)
            || crate::generate::root_selector::is_field_owned_annotation_key(key)
        {
            // Milestone 145 US3 (FR-009): skip keys already emitted
            // from a field-derived source (e.g., `waybill:source-files`
            // comes from `c.evidence.source_file_paths` at line ~267
            // above) — re-emitting from the bag double-stamps.
            continue;
        }
        if key == waybill_catalog::os_source_package::ANN_SOURCE_PACKAGE {
            // #1248: carried natively as a second
            // `externalIdentifier[packageUrl]` entry (see
            // `v3_external_ids.rs`), mirroring the SPDX 2.3 emission.
            // CycloneDX has no second-identifier slot and keeps the
            // property instead.
            continue;
        }
        push(out, key, value.clone());
    }

    // Milestone 210 — per-component compiler-pipeline attribution.
    // C130 + C131 + C134 per contracts/annotations.md A-1/A-2/A-5.
    // Mirror of the SPDX 2.3 emission at
    // `annotations.rs::annotate_component` — same match rule, same
    // envelope, same wire strings, same C134 gate.
    if let Some(pipeline) = compiler_pipeline {
        let mapping = crate::generate::compiler_pipeline_annotation::map_component_to_source_read_set(
            c,
            pipeline,
        );
        if let Some(payload) = mapping.payload {
            push(out, "waybill:source-read-set", payload);
        }
        push(
            out,
            "waybill:read-set-source",
            json!(mapping.source.as_wire_str()),
        );
        if matches!(
            pipeline.completeness,
            waybill_common::attestation::compiler_pipeline::CompletenessState::Partial {
                reason: waybill_common::attestation::compiler_pipeline::PartialReason::AttachLate,
            }
        ) {
            push(out, "waybill:trace-attach-late", json!("true"));
        }
    }

    // Milestone 218 (waybill#633) — C137/C138 per-Package
    // annotations. Ideal SPDX 3 landing is the Relationship IRI,
    // but per-Package landing satisfies the parity contract (which
    // matches by field name, not subject IRI) and avoids threading
    // Relationship-IRI mapping through this function. Silent when
    // the report is None or the source PURL has no crossed edges.
    //
    // Use the disambiguated builder — a single source Package
    // typically has N > 1 crossed edges (one per DEPENDENCIES gem),
    // all with the same field name but distinct target_purl values.
    // Without the disambiguator, the m166 spdxId-dedupe pass
    // collapses all N into 1 (bug: SPDX 3 loses 26 of 27
    // annotations on the fastlane fixture).
    if let Some(report) = cross_ecosystem_edges_report {
        let c_purl = c.purl.as_str();
        for ((src, tgt), payload) in &report.crossed_edges {
            if src == c_purl {
                if let Ok(value) = serde_json::to_string(payload) {
                    out.push(build_annotation_with_disambiguator(
                        subject_iri,
                        doc_iri,
                        creation_info_id,
                        "waybill:cross-ecosystem-inference",
                        json!(value),
                        Some(tgt),
                    ));
                }
            }
        }
        for ((src, tgt), ambig) in &report.ambiguous_edges {
            if src == c_purl {
                if let Ok(value) = serde_json::to_string(ambig) {
                    out.push(build_annotation_with_disambiguator(
                        subject_iri,
                        doc_iri,
                        creation_info_id,
                        "waybill:cross-ecosystem-inference-ambiguous",
                        json!(value),
                        Some(tgt),
                    ));
                }
            }
        }
    }
}

/// Mirror of `annotations::annotate_document` — C21–C23 + E1.
fn push_document_fields(
    out: &mut Vec<Value>,
    doc_iri: &str,
    creation_info_id: &str,
    scan: &ScanArtifacts<'_>,
    graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult,
) {
    let push = |out: &mut Vec<Value>, field: &str, value: serde_json::Value| {
        out.push(build_annotation(
            doc_iri,
            doc_iri,
            creation_info_id,
            field,
            value,
        ));
    };

    // C21 generation-context
    let gc = match scan.generation_context {
        GenerationContext::FilesystemScan => "filesystem-scan",
        GenerationContext::ContainerImageScan => "container-image-scan",
        GenerationContext::BuildTimeTrace => "build-time-trace",
    };
    push(out, "waybill:generation-context", json!(gc));

    // C141 cisa-2026-lifecycle — Milestone 221 US3 (feature
    // 221-cisa-2026-elements-audit / FR-011 + FR-012). Twin of the
    // SPDX 2.3 `annotate_document` emission — see the comment there
    // for the rationale + mapping table.
    push(
        out,
        "waybill:cisa-2026-lifecycle",
        json!(scan.generation_context.as_cisa_2026_lifecycle()),
    );

    // C142 sbom-version — Milestone 221 US4 (FR-013). Only emitted
    // when `--sbom-version` was set. Omission preserves FR-009
    // byte-identity for pre-m221 SPDX 3 goldens on the default path.
    if let Some(v) = scan.sbom_version {
        push(out, "waybill:sbom-version", json!(v.as_u32()));
    }

    // C158 enrichment-degraded — Milestone 839 (FR-017a). Emitted
    // only when the phase degraded.
    if let Some(d) = scan.enrichment_degraded {
        push(out, "waybill:enrichment-degraded", json!(d));
    }

    // C192 (m1067, #1058) — counted over the packages this document emits.
    // C193 (m1068, #1039) — VEX claims whose component is not in this
    // document. The sidecar still names them by PURL.
    let omitted = crate::generate::openvex::claims::omitted_claims(
        &crate::generate::openvex::vex_statements(scan),
        scan.components,
    );
    if omitted > 0 {
        push(out, "waybill:vex-claims-omitted", json!(omitted.to_string()));
    }
    // C220 (m1436, #1436) — backport claims no statement could be scoped to.
    let unscoped = crate::generate::openvex::claims::unscoped_claims(scan.components);
    if unscoped > 0 {
        push(out, "waybill:vex-claims-unscoped", json!(unscoped.to_string()));
    }

    if scan.deps_dev_online {
        if let Some(v) = crate::deps_dev_outcome::document_value(scan.components) {
            push(out, "waybill:deps-dev-outcomes", json!(v));
        }
    }

    // Milestone 133 US4 (Constitution Strict Boundary §5):
    // `--file-inventory=full` opt-in marker.
    if let Some("full") = scan.file_inventory_mode {
        push(out, "waybill:file-inventory-mode", json!("full"));
    }

    // Milestone 671 T010 (C156): doc-scope
    // `waybill:file-inventory-source-shapes-active` annotation.
    // Emitted iff `file_inventory_mode == Some("source-tree")`. Value
    // is a JSON-stringified object per data-model.md §"C156". CDX +
    // SPDX 2.3 twins. Byte-identity preserved for every non-source-
    // tree scan (FR-007).
    if let Some("source-tree") = scan.file_inventory_mode {
        let value_obj = json!({
            "mode": "source-tree",
            "restriction": match scan.file_inventory_source_shapes.as_deref() {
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
            out,
            "waybill:file-inventory-source-shapes-active",
            json!(serde_json::to_string(&value_obj).expect(
                "C156 value object is JSON-serializable"
            )),
        );
    }

    // C173 (#947) — nixpkgs-backed Haskell resolution degraded.
    if let Some(reason) = scan.nixpkgs_haskell_degraded {
        push(out,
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
    if let Some(reason) = scan.nix_eval_degraded {
        push(out,
            "waybill:nix-eval-degraded",
            json!(reason),
        );
    }

    // C190 (m1066, #1115) — a requested `--nix-closure` recorded no closure.
    // C210 (m1372, #1366) — the build-graph admission record.
    if let Some(record) = scan.closure_graph_admission {
        push(out, "waybill:closure-graph-admission", json!(record));
    }
    // C217 (m1283, #1283) — the Nix evaluation policy, same canonical string
    // as the other two formats.
    // C219 (m966, #966) — the GHC boot-library record, same canonical string
    // as the other two formats.
    if let Some(record) = scan.ghc_boot_libraries {
        push(
            out,
            waybill_scan::scan_fs::package_db::nix::haskell_packages::closure_compilers::ANN_GHC_BOOT_LIBRARIES,
            json!(record),
        );
    }
    // C249 (spec 1670, #1707) — same canonical string as the other two formats.
    if let Some(record) = scan.compiler_advisory_identity {
        push(
            out,
            waybill_scan::scan_fs::package_db::nix::haskell_packages::closure_compilers::ANN_COMPILER_ADVISORY_IDENTITY,
            json!(record),
        );
    }
    if let Some(record) = scan.nix_evaluation_policy {
        push(
            out,
            waybill_scan::scan_fs::package_db::nix::closure::summary::ANN_NIX_EVALUATION_POLICY,
            json!(record),
        );
    }
    // C213 (m1378, #1396) — which closure members had their outputs read.
    if let Some(record) = scan.nix_closure_contents {
        push(out, waybill_scan::scan_fs::package_db::nix::closure::contents::ANN_NIX_CLOSURE_CONTENTS, json!(record));
    }
    // C209 (m1367, #1371) — the CPE synthesis coverage record.
    if let Some(record) = scan.cpe_coverage {
        push(out,
            "waybill:cpe-coverage",
            json!(record),
        );
    }
    // C208 (m1366, #1365) — the closure ecosystem identity pass's record.
    if let Some(record) = scan.closure_ecosystem_identity {
        push(out,
            "waybill:closure-ecosystem-identity-outcome",
            json!(record),
        );
    }
    if let Some(reason) = scan.nix_closure_degraded {
        push(out,
            "waybill:nix-closure-degraded",
            json!(reason),
        );
    }
    // C222 (spec 1530 FR-011).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::git_submodule::COVERAGE_DOC) {
        push(out, row.key, row.value);
    }
    // C223 (#1524): absent at zero.
    if scan.binary_test_inputs_skipped > 0 {
        push(out, waybill_scan::scan_fs::binary::ANN_BINARY_SCAN_SKIPPED_TEST_INPUTS, json!(scan.binary_test_inputs_skipped.to_string()));
    }
    // C225 (spec 1531 FR-008).
    if let Some(record) = scan.installed_library_coverage {
        push(out, waybill_scan::scan_fs::package_db::installed_lib::resolve::ANN_INSTALLED_LIBRARY_COVERAGE, json!(record));
    }
    // C226 (spec 1533).
    if let Some(record) = scan.test_scope_coverage {
        push(out, waybill_scan::scan_fs::test_scope::ANN_TEST_SCOPE_COVERAGE, json!(record));
    }
    // C228 (spec 1534).
    if let Some(record) = scan.bundled_source_trees {
        push(out, waybill_scan::scan_fs::binary::embedded_paths::ANN_BUNDLED_SOURCE_TREES, json!(record));
    }
    // C252 (spec 1683).
    if let Some(record) = scan.archives_not_opened {
        push(out, waybill_scan::scan_fs::archive::NOT_OPENED_KEY, json!(record));
    }
    // C264 (spec 1713).
    if let Some(record) = scan.licence_coverage {
        push(out, waybill_scan::scan_fs::package_db::licence_files::ANN_LICENCE_COVERAGE, json!(record));
    }
    // C255 (spec 1692).
    if let Some(record) = waybill_scan::scan_fs::catalog::failures::wire(scan.cataloger_failures) {
        push(out, waybill_scan::scan_fs::catalog::failures::ANN_CATALOGER_FAILURES, json!(record));
    }
    // C256 (spec 1703).
    if let Some(record) = scan.catalogers_selected {
        push(out, waybill_scan::scan_fs::catalog::selection::ANN_CATALOGERS_SELECTED, json!(record));
    }
    // C262 (spec 1712).
    if let Some(profile) = scan.profile {
        push(out, crate::generate::bsi::PROFILE_KEY, json!(profile.as_str()));
    }
    // C229 (spec 1535).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::cmake_download::DECLARED_DOWNLOADS_DOC) {
        push(out, row.key, row.value);
    }
    // C231 (spec 1538).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::fetches::FETCH_COVERAGE_DOC) {
        push(out, row.key, row.value);
    }
    // C246 (spec 1653).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::build_tree::BUILD_TREE_COVERAGE_DOC) {
        push(out, row.key, row.value);
    }
    // C237 (spec 1614).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::searches::FIND_COVERAGE_DOC) {
        push(out, row.key, row.value);
    }
    // C230 (spec 1536).
    if let Some(record) = scan.python_owned_binaries {
        push(out, waybill_scan::scan_fs::binary::owned::ANN_PYTHON_OWNED_BINARIES, json!(record));
    }

    // C195/C196 (#1154) — whether the `go mod why` build-inclusion pass ran.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::GO_MOD_WHY_DOC) {
        push(out, row.key, row.value);
    }

    // C178 (#971 part A) — what the tier did. Present whenever it ran,
    // degradation included: "ran and got nothing" and "never ran" are
    // different facts, and only this tells them apart.
    if let Some(v) = scan.nix_eval_tier {
        push(out,
            "waybill:nix-eval-tier",
            json!(v),
        );
    }

    // C179 (#971 part A) — the platform the evaluated results describe.
    if let Some(v) = scan.nix_eval_system {
        push(out,
            "waybill:nix-eval-system",
            json!(v),
        );
    }

    if let Some(v) = scan.nixpkgs_haskell_resolution {
        push(out,
            "waybill:nixpkgs-haskell-resolution",
            json!(v),
        );
    }

    // C175 (#962) — the transitive runtime closure's own record. Emitted
    // whenever the closure ran; absent when it did not, so a non-Haskell scan
    // stays byte-identical.
    if let Some(v) = scan.nixpkgs_haskell_closure {
        push(out,
            "waybill:nixpkgs-haskell-closure",
            json!(v),
        );
    }

    // Milestone 1276 (#1340) — the scope-exemption record, emitted whenever
    // the propagation ran, including when it exempted nothing.
    if let Some(v) = scan.scope_exemptions {
        push(out, "waybill:scope-exemptions", json!(v));
    }

    // Milestone 133 US3 (C93/C94/C95): file-tier walker diagnostic
    // skip counters. Constitution Principle X. See CDX +
    // SPDX 2.3 twins.
    if let Some(stats) = scan.file_inventory_stats {
        if stats.oversize_skipped > 0 {
            push(
                out,
                "waybill:file-inventory-skipped-oversize",
                json!(stats.oversize_skipped.to_string()),
            );
        }
        if stats.special_skipped > 0 {
            push(
                out,
                "waybill:file-inventory-skipped-special-files",
                json!(stats.special_skipped.to_string()),
            );
        }
        if stats.unreadable_skipped > 0 {
            push(
                out,
                "waybill:file-inventory-unreadable",
                json!(stats.unreadable_skipped.to_string()),
            );
        }
        // #934 (C168): directories the shared default-descent skip
        // set suppressed. Zero on `--image` scans by design.
        if stats.build_dir_skipped > 0 {
            push(
                out,
                "waybill:file-inventory-skipped-build-dirs",
                json!(stats.build_dir_skipped.to_string()),
            );
        }
    }

    // C22 os-release-missing-fields — #992: JSON-array-in-string,
    // literally equal to the CDX and SPDX 2.3 twins.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::os_release::MISSING_FIELDS_DOC) {
        push(out, row.key, row.value);
    }

    // Milestone 113 FR-014 / Constitution Principle X: user-supplied
    // directory exclusions active for this scan. Mirrors CDX
    // `metadata.properties` + SPDX 2.3 envelope annotation.
    if let Some(entries) =
        waybill_scan::scan_fs::package_db::exclude_path::current_annotation()
    {
        if !entries.is_empty() {
            push(
                out,
                "waybill:exclude-path",
                json!(entries.join(",")),
            );
        }
    }

    // Milestone 119 phase-2 — document-scope supplement-cdx provenance
    // mirrors the CDX twin in `cyclonedx/metadata.rs` and the SPDX 2.3
    // twin in `spdx/annotations.rs`.
    if let Some(prov) = crate::supplement::current_provenance() {
        push(
            out,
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
            scan.components,
            &scan.root_override,
            scan.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            scan.target_name,
            "0.0.0",
            scan.scan_target_kind,
            waybill_scan::scan_fs::repository::subject_of(scan.document_facts),
        );
        if let Some(value) = selection.record() {
            push(out, "waybill:root-selection-heuristic", value);
        }
    }

    // Milestone 173: C119 doc-scope `waybill:go-cache-warming-failed`.
    // Emitted BEFORE C118 for alphabetic sort. Gated on Go presence
    // AND at least one failing workspace. JSON-encoded array value.
    for row in scan.document_facts.rows_keyed(&waybill_scan::scan_fs::package_db::golang::warm_cache::CACHE_WARMING_DOC, waybill_scan::scan_fs::package_db::golang::warm_cache::ANN_GO_CACHE_WARMING_FAILED) {
        push(out, row.key, row.value);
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
            crate::generate::workspace_detected::compute(scan.components);
        if !workspaces.is_empty() {
            let value = serde_json::to_string(&workspaces).unwrap_or_default();
            push(out, "waybill:workspaces-detected", json!(value));
        }
    }

    // Milestone 173: C118 doc-scope `waybill:go-cache-warming-mode`.
    // Emitted BEFORE C110 for alphabetic sort. Value one of `"off"` /
    // `"per-workspace"` / `"offline-inhibited"`.
    for row in scan.document_facts.rows_keyed(&waybill_scan::scan_fs::package_db::golang::warm_cache::CACHE_WARMING_DOC, waybill_scan::scan_fs::package_db::golang::warm_cache::ANN_GO_CACHE_WARMING_MODE) {
        push(out, row.key, row.value);
    }

    // Milestone 160 (T034/T035): doc-scope Go-transitive coverage
    // annotations (C110/C111). C110 emitted iff the scan had ≥1 Go
    // component; C111 conditionally emitted iff coverage != Complete.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::golang::graph_resolver::TRANSITIVE_COVERAGE_DOC) {
        push(out, row.key, row.value);
    }

    // Milestone 172: doc-scope C117 `waybill:go-transitive-fallback-
    // count` annotation. Emitted iff `go_transitive_fallback_count` is
    // `Some(_)` (Go was scanned). Value `"0"` explicit on healthy scans
    // per Q1 clarification. Companion to C110.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::golang::legacy::FALLBACK_COUNT_DOC) {
        push(out, row.key, row.value);
    }

    // Milestone 867 (#886) — C159 doc-scope count of declared dependency
    // names that resolved to no component in this scan. ALWAYS emitted,
    // including zero (FR-005a): an absent count cannot be told apart from a
    // document that had no declarations to resolve, and that is exactly the
    // distinction an auditor needs. Companion to the per-component C115.
    push(
        out,
        "waybill:unresolved-declared-dep-count",
        json!(scan.unresolved_declared_dep_count.to_string()),
    );

    // Milestone 868 (#887) — C161 doc-scope Pants resolve-ownership counts.
    // Absent on every scan that discovered no Pex lockfile (contract A-7);
    // present with BOTH counts otherwise, zero included, so "nothing needed
    // guessing" stays distinguishable from "the field is missing" (FR-003c).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::pants::RESOLVE_SUMMARY_DOC) {
        push(out, row.key, row.value);
    }

    // Issue #914 (m912) — C163 doc-scope resolve identity: WHICH RESOLVE
    // THIS DOCUMENT IS, as namespace-qualified names. Absent on an unsplit
    // document and on `--split=workspace` / `--split=directory`, where the
    // question has no answer (FR-008); absent rather than empty, so "not a
    // per-resolve document" stays distinguishable from "a resolve with no
    // name" (FR-009). Plural only in the #919 collision case (C-6).
    if let Some(identity) = scan.resolve_identity.as_ref() {
        push(out, "waybill:document-resolve", json!(identity));
    }

    // Milestone 895 (#891) — C162 doc-scope count of `.cabal` dependency
    // entries that were not valid package names and were skipped. Absent iff
    // no `.cabal` file was read; present including zero otherwise.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC) {
        push(out, row.key, row.value);
    }

    // Milestone 161 (T045): doc-scope Go-workspace-mode annotation
    // (C112). Emitted iff `go.work` file was present at the scanned
    // root (`Detected` or `Malformed` variant); `Absent` is treated
    // as unpopulated to preserve SC-003 byte-identity on non-workspace
    // scans.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::golang::gowork::WORKSPACE_MODE_DOC) {
        push(out, row.key, row.value);
    }

    // Milestone 217 (closes #631): C136 doc-scope Go-toolchain-detected
    // annotation (SPDX 3). Emission semantics identical to CDX + SPDX 2.3
    // per parity contract. Silent when no toolchain observed.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::golang::legacy::TOOLCHAINS_DOC) {
        push(out, row.key, row.value);
    }

    // Milestone 218 (waybill#633): C139 doc-scope
    // `waybill:cross-ecosystem-inference-unresolved` annotation
    // (SPDX 3). Silent when unresolved is empty per FR-011
    // (matches CDX + SPDX 2.3 emission gates).
    if let Some(report) = scan.cross_ecosystem_edges_report {
        if !report.unresolved.is_empty() {
            let value =
                serde_json::to_string(&report.unresolved).unwrap_or_default();
            push(
                out,
                "waybill:cross-ecosystem-inference-unresolved",
                json!(value),
            );
        }
    }

    // Milestone 220: C140 doc-scope `waybill:project-discovery-mode`
    // annotation (SPDX 3). Silence-on-default per SC-005 byte-identity.
    // Same emission gate as the CDX + SPDX 2.3 emitters.
    if let Some(mode) = scan.project_discovery_mode {
        push(out, "waybill:project-discovery-mode", json!(mode.to_string()));
    }

    // Spec 1652 (FR-004): C244, the same canonical string as CycloneDX.
    if let Some(drop) = scan.project_discovery_dropped {
        push(out, "waybill:project-discovery-dropped", json!(drop.to_document_value()));
    }

    // Milestone 204 (#554): C123 doc-scope helm image-extraction
    // completeness annotation (SPDX 3). Same emission semantics as
    // the CDX + SPDX 2.3 emitters. Byte-identity preserved for
    // non-Helm scans per FR-004 (annotation absent when `None`).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::helm::EXTRACTION_MODE_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 1994 (#1978): C347, the opkg reader's scan ambiguity.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::opkg::SCAN_AMBIGUITY_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 1958 (#1836): C326, the imported cataloger documents.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::catalog::import::IMPORTED_DOCUMENTS_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 1975: C337, what a recorded writer changed under the scan root.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::root_writes::SCAN_ROOT_WRITES_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 1976: C338, the operator's cargo build configurations.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::cargo::configured::CONFIGURATIONS_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 1977: C339, the repository checkout the subject was named from.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::repository::REPOSITORY_SUBJECT_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 1978: C341 and C342, what the scan could not name, and the
    // templates it set aside.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::identity_records::UNNAMED_DECLARATIONS_DOC) {
        push(out, row.key, row.value);
    }
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::identity_records::TEMPLATE_MANIFESTS_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 2004 (#2077): C348, the inputs no reader reads.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::passed_over::INPUTS_WITHOUT_READER_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 1960: C327/C328, then each import's own facts (clarification 4).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::catalog::import::IMPORTED_RELATIONSHIPS_DOC) {
        push(out, row.key, row.value);
    }
    for row in waybill_scan::scan_fs::catalog::import::plugin_fact_rows(scan.document_facts) {
        push(out, row.key, row.value);
    }
    // Spec 1961: C331, the crypto inventory's coverage (with --cbom).
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::go_crypto::COVERAGE_DOC) {
        push(out, row.key, row.value);
    }
    // Spec 1962: C332, the identity data the scan used.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::binary::identity::record::CORPUS_DOC) {
        push(out, row.key, row.value);
    }

    // Milestone 1050 (#1039, #1040): the declaration pass's record (C188),
    // the acceptance record (C187) and the grade of its CVE claims (C189).
    // Same canonical strings every format carries, so the parity rows
    // compare equal without the extractor compensating.
    if let Some(sum) = scan.nixpkgs_security_summary {{
        push(out, declarations::ANN_NIXPKGS_SECURITY, json!(sum.wire()));
        if let Some(record) = sum.acceptance() {{
            push(out, declarations::ANN_ACCEPTED_INSECURE, json!(record));
        }}
        if let Some(g) = sum.grade() {{
            push(out, declarations::ANN_DECLARATION_GRADE, json!(g));
        }}
    }}

    // Milestone 1035 (#1034, #1040): C184 doc-scope record of the
    // `--nix-closure` query, and C183 the grade of the CVE associations it
    // produced. The C184 value is the same canonical string every format
    // carries, so the parity row compares equal without compensation.
    // Both absent when the flag is off or the tier degraded.
    if let Some(summary) = scan.nix_closure_summary {
        push(out, closure_summary::ANN_NIX_CLOSURE, json!(summary.nix_closure_wire()));
        if let Some(grade) = summary.patch_evidence_grade_value() {
            push(out, closure_summary::ANN_PATCH_EVIDENCE_GRADE, grade);
        }
        // Milestone 1278 (#1348): C204, same canonical string as the other
        // two formats.
        if let Some(read) = summary.nix_closure_read_wire() {
            push(out, closure_summary::ANN_NIX_CLOSURE_READ, json!(read));
        }
        // Milestone 1423 (#1423): C216, same canonical string as the other
        // two formats.
        if let Some(method) = summary.closure_scope_method_wire() {
            push(out, closure_summary::ANN_CLOSURE_SCOPE_METHOD, json!(method));
        }
    }

    // Milestone 235 US4: C146 doc-scope Gradle-resolution-tier
    // annotation (SPDX 3). Same emission semantics as CDX + SPDX 2.3.
    for row in scan.document_facts.rows(&waybill_scan::scan_fs::package_db::gradle::SCAN_SUMMARY_DOC) {
        push(out, row.key, row.value);
    }

    // Milestone 665 T023: doc-scope `waybill:binary-scan-suppressed`
    // annotation (SPDX 3). Same emission semantics as CDX + SPDX 2.3
    // emitters. Wire value: the mode's canonical string via
    // `BinaryScanMode::as_annotation_value()`. Byte-identity preserved
    // for the default (unset) path per FR-003. Contract:
    // `contracts/cli-flag.md` C2.
    if let Some(mode) = scan.no_binary_scan_mode {
        push(
            out,
            "waybill:binary-scan-suppressed",
            json!(mode.as_annotation_value()),
        );
    }

    // Milestone 206 (#440): C124 doc-scope image-source annotation
    // (SPDX 3). Same emission semantics as CDX + SPDX 2.3 emitters.
    if matches!(
        scan.image_source,
        Some(crate::image_source::ImageSource::Podman)
    ) {
        push(out, "waybill:image-source", json!("podman"));
    }

    // Milestone 210: document-scope compiler-pipeline transparency
    // (C132 + C133) per contracts/annotations.md A-3 / A-4. Same
    // emission semantics as the CDX + SPDX 2.3 emitters. C132 always
    // fires when `compiler_pipeline.is_some()`; C133 only when
    // `secrets_read_filtered > 0`.
    if let Some(pipeline) = scan.compiler_pipeline {
        if let Ok(value) = serde_json::to_value(&pipeline.completeness) {
            push(out, "waybill:compiler-pipeline-completeness", value);
        }
        if pipeline.secrets_read_filtered > 0 {
            push(
                out,
                "waybill:secrets-read-filtered",
                json!(pipeline.secrets_read_filtered.to_string()),
            );
        }
    }

    // Milestone 134 (closes #125, catalog row C100): document-scope
    // `waybill:purl-collisions-detected` summary. Omitted when no
    // collisions were detected so clean scans stay byte-identical to
    // alpha.51 emissions (FR-009 / SC-002).
    if let Some(summary) = scan.collisions_summary {
        if let Ok(value) = serde_json::to_value(summary) {
            push(out, "waybill:purl-collisions-detected", value);
        }
    }

    // C23 trace-integrity-* — four unconditional scalars.
    push(
        out,
        "waybill:trace-integrity-ring-buffer-overflows",
        json!(scan.integrity.ring_buffer_overflows),
    );
    push(
        out,
        "waybill:trace-integrity-events-dropped",
        json!(scan.integrity.events_dropped),
    );
    // #993 (C23): JSON-array-in-string so the value is literally equal
    // to the CDX and SPDX 2.3 twins.
    push(
        out,
        "waybill:trace-integrity-uprobe-attach-failures",
        json!(serde_json::to_string(&scan.integrity.uprobe_attach_failures).unwrap_or_default()),
    );
    push(
        out,
        "waybill:trace-integrity-kprobe-attach-failures",
        json!(serde_json::to_string(&scan.integrity.kprobe_attach_failures).unwrap_or_default()),
    );

    // E1 compositions
    // E1 compositions — #1001. Same condition and payload as the SPDX
    // 2.3 twin; see `annotations.rs` for why `target_aggregate` cannot
    // be reconstructed from `inventory_evidence`.
    // Spec 1677: the same coverage decision as SPDX 2.3 and CycloneDX.
    let coverage = scan.coverage(graph_completeness);
    if coverage.has_complete_record() {
        push(
            out,
            "compositions",
            json!({
                "complete_ecosystems": coverage.complete_ecosystems(),
                "target_aggregate":
                    crate::generate::cyclonedx::compositions::target_aggregate(scan.integrity),
            }),
        );
    }
}

fn sort_by_spdx_id(values: &mut [Value]) {
    values.sort_by(|a, b| {
        let key = |v: &Value| v["spdxId"].as_str().unwrap_or("").to_string();
        key(a).cmp(&key(b))
    });
}

/// Milestone 166 (T003, implements m166 FR-001–FR-006) — dedup a vector
/// of SPDX 3 Annotation JSON values by `spdxId`. Preserves LAST-writer-
/// wins semantics (per research §R2) so builder order at
/// `v3_document.rs:754-820` determines which entry survives when
/// duplicates exist. Also returns the drop count for FR-007 tracing
/// observability.
///
/// Empirically-motivated fix for the duplicate-Annotation-spdxId bug
/// surfaced by milestone 165's audit on
/// `github.com/kubernetes/kubernetes` (2 duplicates of 4477 annotations,
/// 0.04%) and `github.com/argoproj/argo-cd` (1 duplicate).
/// `spdx3-validate` FAILS on any document with duplicate spdxIds
/// because the SPDX 3.0.1 SHACL constraint `Annotation.statement` is
/// max-1-per-subject.
///
/// The `BTreeMap` iteration order is lex-sorted by spdxId string —
/// eliminating the need for the prior explicit `sort_by` step at the
/// call site (research §R3).
pub fn dedup_annotations_by_spdx_id(
    annotations: Vec<Value>,
) -> (Vec<Value>, usize) {
    let mut map: std::collections::BTreeMap<String, Value> =
        std::collections::BTreeMap::new();
    let mut dropped: usize = 0;
    for anno in annotations {
        let key = anno["spdxId"].as_str().unwrap_or("").to_string();
        if map.insert(key, anno).is_some() {
            dropped += 1;
        }
    }
    (map.into_values().collect(), dropped)
}

fn hash_prefix(input: &[u8], chars: usize) -> String {
    let digest = Sha256::digest(input);
    let encoded = BASE32_NOPAD.encode(&digest);
    encoded[..chars].to_string()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// SPDX 3 mirror of the SPDX 2.3 regression test in
    /// `annotations.rs::build_annotation_with_bool_value_produces_string_envelope_value`.
    /// Both emitters MUST coerce non-String envelope values to strings
    /// so the wire output matches CDX's `serde_json::to_string(other)`
    /// coercion. Caught by the 2026-06 sbom-conformance audit on
    /// `waybill:detected-cargo-auditable` + `waybill:not-linked`.
    #[test]
    fn v3_build_annotation_with_bool_value_produces_string_envelope_value() {
        let anno = build_annotation(
            "https://example.org/doc#SPDXRef-comp-1",
            "https://example.org/doc",
            "_:creationinfo",
            "waybill:not-linked",
            serde_json::json!(true),
        );
        let statement = anno
            .get("statement")
            .and_then(|s| s.as_str())
            .expect("annotation must carry a statement field");
        let parsed: MikebomAnnotationCommentV1 = serde_json::from_str(statement).unwrap();
        assert_eq!(
            parsed.value,
            serde_json::Value::String("true".to_string()),
            "SPDX 3 envelope value must be a String, not a Bool",
        );
        assert!(
            statement.contains(r#""value":"true""#),
            "statement must serialize bool as string-true: {statement}",
        );
        assert!(
            !statement.contains(r#""value":true"#),
            "statement must NOT serialize bool as bare true: {statement}",
        );
    }

    // -----------------------------------------------------------------
    // Milestone 145 US2 (T007/T008/T009): SPDX 3 lifecycle-scope
    // emission parity with CDX + SPDX 2.3.
    // -----------------------------------------------------------------

    /// Helper: construct a minimal valid `ResolvedComponent` for tests.
    /// Only `purl` is required; everything else defaults. The caller
    /// overrides specific fields (e.g., `lifecycle_scope`) before use.
    fn synthetic_resolved_component(
        lifecycle_scope: Option<waybill_common::resolution::LifecycleScope>,
    ) -> ResolvedComponent {
        use waybill_common::resolution::{
            ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
        };
        let purl = waybill_common::types::purl::Purl::new("pkg:npm/test@1.0.0").unwrap();
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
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
            lifecycle_scope,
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
            external_references: vec![],
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    /// Returns the parsed `MikebomAnnotationCommentV1` envelopes from a
    /// vector of SPDX 3 annotation graph elements whose `field` matches
    /// the supplied predicate.
    fn envelopes_for_field(
        annos: &[Value],
        field_name: &str,
    ) -> Vec<MikebomAnnotationCommentV1> {
        annos
            .iter()
            .filter_map(|a| a.get("statement").and_then(|s| s.as_str()))
            .filter_map(|s| serde_json::from_str::<MikebomAnnotationCommentV1>(s).ok())
            .filter(|env| env.field == field_name)
            .collect()
    }

    /// #1148: SPDX 3 carries scope natively only on the edge pointing at
    /// a component, so a scoped component nothing depends on would lose
    /// it, and `optional` has no `LifecycleScopeType` value. The element
    /// carries `waybill:lifecycle-scope` for every non-runtime scope, as in
    /// CycloneDX and SPDX 2.3; runtime and unclassified carry nothing.
    #[test]
    fn spdx3_lifecycle_scope_annotation_matches_the_other_formats() {
        use waybill_common::resolution::LifecycleScope;
        for (scope, expected) in [
            (Some(LifecycleScope::Development), Some("development")),
            (Some(LifecycleScope::Build), Some("build")),
            (Some(LifecycleScope::Test), Some("test")),
            (Some(LifecycleScope::Optional), Some("optional")),
            (Some(LifecycleScope::Runtime), None),
            (None, None),
        ] {
            let c = synthetic_resolved_component(scope);
            let mut out = Vec::new();
            push_component_fields(
                &mut out,
                "https://example.org/doc#SPDXRef-comp-1",
                "https://example.org/doc",
                "_:creationinfo",
                &c,
                true,
                true,
                &[],
                None,
                None,
            );
            let values: Vec<serde_json::Value> = envelopes_for_field(&out, "waybill:lifecycle-scope")
                .into_iter()
                .map(|e| e.value)
                .collect();
            let want: Vec<serde_json::Value> = expected.into_iter().map(|v| serde_json::json!(v)).collect();
            assert_eq!(values, want, "scope={scope:?}");
        }
    }

    /// T016 (US3 + FR-009 + SC-009): when a component has BOTH a
    /// field-derived `waybill:source-files` (from
    /// `c.evidence.source_file_paths`) AND a legacy stamping in
    /// `extra_annotations["waybill:source-files"]` (the pre-145 Maven
    /// nested-JAR pattern), the SPDX 3 emitter MUST emit EXACTLY ONE
    /// `waybill:source-files` annotation — the field-derived one.
    /// Guards against regression of the per-emitter double-emission
    /// bug that caused 51 audit findings on polyglot-builder-image.
    #[test]
    fn spdx3_source_files_dedup_no_double_emission_md145() {
        let mut c = synthetic_resolved_component(None);
        c.evidence.source_file_paths =
            vec!["root/.m2/repository/test/foo/1.0/foo-1.0.jar".to_string()];
        // Pre-145 the Maven reader stamped THIS key (now renamed to
        // waybill:source-files-nested-url per Option 2b); we replicate
        // the pre-145 shape to PROVE the emitter-side guard (Option 1)
        // would suppress the double-emission even if a future reader
        // recreated the trap.
        c.extra_annotations.insert(
            "waybill:source-files".to_string(),
            serde_json::json!("root/.m2/.../foo-1.0.jar!META-INF/MANIFEST.MF"),
        );
        let mut out = Vec::new();
        push_component_fields(
            &mut out,
            "https://example.org/doc#SPDXRef-comp-1",
            "https://example.org/doc",
            "_:creationinfo",
            &c,
            /* include_dev = */ true,
            /* include_source_files = */ true,
            &[],
            None,
            None,
        );
        let envs = envelopes_for_field(&out, "waybill:source-files");
        assert_eq!(
            envs.len(),
            1,
            "FR-009 violation: SPDX 3 emitted {} waybill:source-files entries; \
             expected EXACTLY ONE (the field-derived one wins). envs={envs:?}",
            envs.len()
        );
        // The surviving entry MUST be the field-derived rootfs-relative
        // JAR path, NOT the legacy `<outer>!<inner>!...` URL string.
        assert_eq!(
            envs[0].value,
            serde_json::json!(["root/.m2/repository/test/foo/1.0/foo-1.0.jar"])
        );
    }

    // -----------------------------------------------------------------
    // Milestone 166 (T006–T011, implements m166 FR-001–FR-006)
    // dedup_annotations_by_spdx_id unit tests. See spec.md SC-008 for
    // sub-item mapping.
    // -----------------------------------------------------------------

    fn make_anno(spdx_id: &str, statement: &str) -> Value {
        serde_json::json!({
            "type": "Annotation",
            "spdxId": spdx_id,
            "subject": "urn:test:subject",
            "annotationType": "other",
            "statement": statement,
        })
    }

    /// T006 (SC-008 a): two entries with same spdxId + same content
    /// → 1 element in output, dropped == 1.
    #[test]
    fn t006_dedup_two_identical_spdx_ids_dropped_to_one() {
        let input = vec![
            make_anno("urn:test:doc/anno-A", "hello"),
            make_anno("urn:test:doc/anno-A", "hello"),
        ];
        let (out, dropped) = dedup_annotations_by_spdx_id(input);
        assert_eq!(out.len(), 1);
        assert_eq!(dropped, 1);
        assert_eq!(out[0]["statement"].as_str(), Some("hello"));
    }

    /// T007 (SC-008 c): distinct spdxIds → all preserved,
    /// dropped == 0, output sorted lex (BTreeMap natural order).
    #[test]
    fn t007_dedup_different_spdx_ids_all_preserved() {
        let input = vec![
            make_anno("urn:test:doc/anno-C", "c"),
            make_anno("urn:test:doc/anno-A", "a"),
            make_anno("urn:test:doc/anno-B", "b"),
        ];
        let (out, dropped) = dedup_annotations_by_spdx_id(input);
        assert_eq!(out.len(), 3);
        assert_eq!(dropped, 0);
        // BTreeMap lex-sorted iteration.
        assert_eq!(out[0]["spdxId"].as_str(), Some("urn:test:doc/anno-A"));
        assert_eq!(out[1]["spdxId"].as_str(), Some("urn:test:doc/anno-B"));
        assert_eq!(out[2]["spdxId"].as_str(), Some("urn:test:doc/anno-C"));
    }

    /// T008 (SC-008 b): same spdxId + DIFFERENT content → LAST-writer-wins.
    #[test]
    fn t008_dedup_last_writer_wins_on_different_content() {
        let input = vec![
            make_anno("urn:test:doc/anno-A", "first"),
            make_anno("urn:test:doc/anno-A", "second"),
            make_anno("urn:test:doc/anno-A", "third"),
        ];
        let (out, dropped) = dedup_annotations_by_spdx_id(input);
        assert_eq!(out.len(), 1);
        assert_eq!(dropped, 2);
        // LAST inserted (third) wins per FR-004.
        assert_eq!(out[0]["statement"].as_str(), Some("third"));
    }

    /// T009 (SC-008 d): empty input → empty output, no drops.
    #[test]
    fn t009_dedup_empty_input_no_op() {
        let (out, dropped) = dedup_annotations_by_spdx_id(vec![]);
        assert_eq!(out.len(), 0);
        assert_eq!(dropped, 0);
    }

    /// T010 (SC-008 e): mix of unique + duplicate → uniques preserved,
    /// duplicates deduped, drop count correct.
    #[test]
    fn t010_dedup_mixed_unique_and_duplicate() {
        let input = vec![
            make_anno("urn:test:doc/anno-A", "a"),
            make_anno("urn:test:doc/anno-B", "b"),
            make_anno("urn:test:doc/anno-A", "a-dup"),
            make_anno("urn:test:doc/anno-C", "c"),
            make_anno("urn:test:doc/anno-B", "b-dup"),
        ];
        let (out, dropped) = dedup_annotations_by_spdx_id(input);
        assert_eq!(out.len(), 3);
        assert_eq!(dropped, 2);
        // Retained ones are the LAST-writer per spdxId.
        let by_id: std::collections::HashMap<&str, &str> = out
            .iter()
            .map(|v| {
                (
                    v["spdxId"].as_str().unwrap_or(""),
                    v["statement"].as_str().unwrap_or(""),
                )
            })
            .collect();
        assert_eq!(by_id.get("urn:test:doc/anno-A"), Some(&"a-dup"));
        assert_eq!(by_id.get("urn:test:doc/anno-B"), Some(&"b-dup"));
        assert_eq!(by_id.get("urn:test:doc/anno-C"), Some(&"c"));
    }

    /// T011 (defensive): malformed input missing `spdxId` field. The
    /// .unwrap_or("") fallback maps all such entries to an empty-string
    /// key, so multiples collapse to one. Matches pre-166 sort-key
    /// coercion at v3_document.rs.
    #[test]
    fn t011_dedup_malformed_missing_spdx_id() {
        let input = vec![
            serde_json::json!({"type": "Annotation", "statement": "a"}),
            serde_json::json!({"type": "Annotation", "statement": "b"}),
        ];
        let (out, dropped) = dedup_annotations_by_spdx_id(input);
        assert_eq!(out.len(), 1);
        assert_eq!(dropped, 1);
    }
}
