
use chrono::Utc;
use waybill_common::attestation::integrity::TraceIntegrity;
use waybill_common::attestation::metadata::GenerationContext;
use waybill_common::resolution::ResolvedComponent;
use waybill_common::types::purl::encode_purl_segment;
use serde_json::json;

use crate::generate::RootComponentOverride;
use waybill_scan::scan_fs::package_db::nix::closure::summary as closure_summary;
use waybill_scan::scan_fs::package_db::nix::declarations;

/// Milestone 844 (#844): the inputs `build_metadata` always needs.
///
/// Separate from [`MetadataExtras`] on purpose: these have no
/// meaningful default, so the type system keeps them required,
/// while everything defaultable lives in the `Default`-carrying
/// companion. Two arguments total, which also retires the
/// `clippy::too_many_arguments` allow this function used to need.
pub struct MetadataSubject<'a> {
    pub target_name: &'a str,
    pub target_version: &'a str,
    pub context: GenerationContext,
    pub integrity: &'a TraceIntegrity,
    pub root_override: &'a RootComponentOverride,
    pub user_metadata: &'a crate::binding::user_metadata::UserMetadata,
    pub graph_completeness: &'a crate::generate::graph_completeness::GraphCompletenessResult,
}

/// Milestone 844 (#844): the optional tail of [`build_metadata`].
///
/// `build_metadata` took 38 positional parameters, 31 of them
/// defaultable, and its 27 call sites ended in long runs of bare
/// `None`. Adding one annotation meant editing every call, and a
/// wrong-position argument between two same-typed neighbours compiled
/// silently — the compiler checks arity, not order.
///
/// Every field here is `Option`, a slice or a counter, so `Default`
/// covers "not applicable to this scan" and a call site names only
/// what it actually sets.
#[derive(Default)]
pub struct MetadataExtras<'a> {
    pub components: &'a [ResolvedComponent],
    /// Spec 1722: the scan's document facts; `None` reads as an empty set.
    pub document_facts: Option<&'a waybill_scan::scan_fs::catalog::facts::DocumentFacts>,
    /// #1170: see `ScanArtifacts::scan_target_kind`. Drives the root
    /// selector's explicit-target rung.
    pub scan_target_kind: crate::generate::root_selector::ScanTargetKind,
    /// #1084: see `ScanArtifacts::scan_roots`.
    pub scan_roots: &'a [std::path::PathBuf],
    pub source_document_binding: Option<&'a crate::binding::SourceDocumentId>,
    pub identifiers: &'a [crate::binding::identifiers::Identifier],
    // Milestone 081 — when the operator passed `--sbom-type
    // <type>`, this Some(_) value drives the lifecycle aggregation
    // toward a single-element array containing the asserted CDX
    // phase regardless of per-component tier values. None preserves
    // the milestone-047 auto-aggregation.
    pub sbom_type_override: Option<crate::generate::lifecycle_phases::SbomType>,
    // Milestone 133 US3 — file-tier walker diagnostic counters. None
    // when `--file-inventory=off`; Some(_) for orphan/full modes.
    pub file_inventory_stats: Option<&'a waybill_scan::scan_fs::file_tier::walker::WalkerStats>,
    // Milestone 926 (#947, C173) — reason the nixpkgs-backed Haskell version
    // resolution degraded. None when it ran cleanly or never ran.
    pub nixpkgs_haskell_degraded: Option<&'a str>,
    // Milestone 133 US4 — operator-supplied `--file-inventory` mode
    // label. Only `Some("full")` triggers the document-level
    // override marker per Strict Boundary §5.
    pub file_inventory_mode: Option<&'a str>,
    // Milestone 671 (C156) — sorted-lex list of `SourceShape` names
    // from `--file-inventory-source-shapes`. Meaningful only when
    // `file_inventory_mode == Some("source-tree")`; used to populate
    // the `restriction` field of the C156 annotation. `None` on the
    // default path — byte-identity preserved (FR-007).
    pub file_inventory_source_shapes: Option<&'a [String]>,
    // Milestone 134 (closes #125) — document-scope aggregate of every
    // divergent-PURL collision detected in the scan. `None` ⇒ no
    // collisions ⇒ omit the annotation entirely (FR-009).
    pub collisions_summary: Option<&'a waybill_common::divergence::CollisionsSummary>,
    pub unresolved_declared_dep_count: usize,
    // Milestone 218 (waybill#633) — cross-ecosystem edges report.
    // Drives the C139 doc-scope
    // `waybill:cross-ecosystem-inference-unresolved` annotation
    // (C137/C138 emit per-edge from dependencies.rs, not from here).
    // `None` iff FR-000 flag OFF (all three annotations absent —
    // byte-identity for pre-m218 output).
    pub cross_ecosystem_edges_report: Option<&'a crate::generate::cross_ecosystem_edges::CrossEcosystemEdgesReport>,
    // Milestone 1035 (#1034, #1040) — doc-scope record of a `--nix-closure`
    // query. Drives C184 `waybill:nix-closure` and C183
    // `waybill:patch-evidence-grade`. `None` iff the flag was absent or the
    // tier degraded (both annotations absent; byte-identity preserved).
    pub nix_closure_summary:
        Option<&'a waybill_scan::scan_fs::package_db::nix::closure::summary::NixClosureSummary>,
    // Milestone 1050 — the declaration pass's record. `None` iff
    // `--nix-closure` was absent or the pass degraded.
    pub nixpkgs_security_summary:
        Option<&'a waybill_scan::scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary>,
    // Milestone 665 — operator's `--no-binary-scan=<MODE>` choice.
    // Drives the doc-scope `waybill:binary-scan-suppressed=<mode>`
    // annotation. `None` iff the flag was absent (annotation absent
    // per FR-003 byte-identity default path).
    pub no_binary_scan_mode: Option<waybill_catalog::catalog::flags::BinaryScanMode>,
    // Milestone 206 (#440) — doc-scope image-source signal for the
    // C124 `waybill:image-source` annotation. Conditional emission
    // (podman-only in MVP) preserves FR-005 byte-identity for
    // docker/remote/path scans.
    pub image_source: Option<&'a crate::image_source::ImageSource>,
    // Milestone 210 — compiler-pipeline data from the eBPF trace.
    // Drives C132 (`waybill:compiler-pipeline-completeness`, always
    // emitted when `Some(_)`) + C133 (`waybill:secrets-read-filtered`,
    // emitted only when `secrets_read_filtered > 0`). `None` ⇒ neither
    // annotation emitted (byte-identity preserved for scan-mode).
    pub compiler_pipeline: Option<&'a waybill_common::attestation::compiler_pipeline::CompilerPipelineData>,
    // Milestone 220 — doc-scope project-discovery mode. Drives the
    // C140 `waybill:project-discovery-mode` annotation. `None` iff
    // scan ran under default `All` mode (annotation absent — SC-005
    // byte-identity gate). `Some(mode)` for `RootOnly` / `Strict`.
    pub project_discovery_mode: Option<crate::generate::project_discovery::ProjectDiscoveryMode>,
    // Spec 1652 (FR-004) — what that mode dropped. Drives C244
    // `waybill:project-discovery-dropped`; `None` emits nothing.
    pub project_discovery_dropped: Option<&'a crate::generate::project_discovery::ProjectDiscoveryDrop>,
    // Milestone 221 US4 (feature 221-cisa-2026-elements-audit /
    // FR-013) — operator-supplied SBOM document version from
    // `--sbom-version <N>`. Drives the C142 `waybill:sbom-version`
    // metadata property. `None` (default) preserves FR-009
    // byte-identity — no property emitted, and the sibling
    // `metadata.version` slot stays at the hardcoded `1`.
    pub sbom_version: Option<waybill_common::types::SbomVersion>,
    // Milestone 839 (FR-017a) — C158. `None` on a clean scan, which
    // emits no property and preserves byte-identity.
    pub enrichment_degraded: Option<&'a str>,
    // Issue #914 (m912) — C163 doc-scope resolve identity: WHICH RESOLVE
    // THIS DOCUMENT IS, as namespace-qualified names. Absent on an unsplit
    // document and on `--split=workspace` / `--split=directory`, where the
    // question has no answer (FR-008); absent rather than empty, so "not a
    // per-resolve document" stays distinguishable from "a resolve with no
    // name" (FR-009). Plural only in the #919 collision case (C-6).
    pub resolve_identity: Option<&'a [String]>,
    // Issue #973 (C174) — the nixpkgs-backed Haskell resolution pass as a
    // whole: revision, resolved count, unresolved counts by reason,
    // disagreements. Pre-rendered JSON. `Some` exactly when the pass ran,
    // so non-Haskell scans stay byte-identical. Distinct from
    // `nixpkgs_haskell_degraded` (C173), which names only a failure.
    //
    // Appended at the end rather than beside its C173 sibling on purpose:
    // this list is positional and every neighbour here is `Option<&str>`,
    // so a mid-list insertion could silently re-bind an adjacent argument
    // with no type error. #844 tracks fixing the shape itself.
    pub nixpkgs_haskell_resolution: Option<&'a str>,
    /// C178 — what the opt-in `nix eval` tier did. Pre-rendered JSON.
    pub nix_eval_tier: Option<&'a str>,
    /// C180 — why the `nix eval` tier degraded, when it did.
    pub nix_eval_degraded: Option<&'a str>,
    /// C190 (m1066) — why a requested `--nix-closure` recorded no closure.
    pub nix_closure_degraded: Option<&'a str>,
    /// C223 (#1524) — binaries skipped under test-input directories.
    pub binary_test_inputs_skipped: usize,
    /// C225 (spec 1531) — the installed-library coverage record.
    pub installed_library_coverage: Option<&'a str>,
    /// C226 (spec 1533) — the test-scope coverage record.
    pub test_scope_coverage: Option<&'a str>,
    /// C228 (spec 1534) — bundled trees named by binaries' embedded paths.
    pub bundled_source_trees: Option<&'a str>,
    /// C252 (spec 1683) — archives not descended into, with their reasons.
    pub archives_not_opened: Option<&'a str>,
    /// C264 (spec 1713): licence files not attached, and Homebrew's counts.
    pub licence_coverage: Option<&'a str>,
    /// Spec 1692 (C255): the row's value, already rendered.
    pub cataloger_failures: Option<&'a str>,
    /// Spec 1703 (C256): the row's value, already rendered.
    pub catalogers_selected: Option<&'a str>,
    /// Spec 1712 (C262): the profile requested, when one was.
    pub profile: Option<&'a str>,
    /// C230 (spec 1536) — binaries a Python package owns.
    pub python_owned_binaries: Option<&'a str>,
    /// C208 (m1366, #1365) — the closure ecosystem identity pass's record.
    pub closure_ecosystem_identity: Option<&'a str>,
    /// C209 (m1367, #1371) — the CPE synthesis coverage record.
    pub cpe_coverage: Option<&'a str>,
    /// C210 (m1372, #1366) — the build-graph admission record.
    pub closure_graph_admission: Option<&'a str>,
    /// Milestone 1283 (C217) — the Nix evaluation policy.
    pub nix_evaluation_policy: Option<&'a str>,
    /// Milestone 966 (C219) — the GHC boot-library record.
    pub ghc_boot_libraries: Option<&'a str>,
    pub compiler_advisory_identity: Option<&'a str>,
    /// C213 (m1378, #1396) — the closure contents read record.
    pub nix_closure_contents: Option<&'a str>,
    /// C192 (m1067) — deps.dev outcome counts, pre-rendered JSON.
    pub deps_dev_outcomes: Option<&'a str>,
    /// C193 (m1068) — VEX claims this document cannot carry.
    pub vex_claims_omitted: Option<&'a str>,
    /// C179 — the platform the evaluated results describe.
    pub nix_eval_system: Option<&'a str>,
    // Milestone 985 (#962, C175) — the transitive runtime closure's record.
    // Appended at the end for the same reason C174 was: this list is
    // positional and its neighbours are all `Option<&str>`, so a mid-list
    // insertion could silently re-bind an adjacent argument with no type
    // error. #844 tracks the shape itself.
    pub nixpkgs_haskell_closure: Option<&'a str>,
    /// Milestone 1276 (#1340) — the scope-exemption record.
    pub scope_exemptions: Option<&'a str>,
    /// C220 (m1436) — backport claims no statement could be scoped to.
    pub vex_claims_unscoped: Option<&'a str>,
    /// Spec 1968 (#1928): the version written, whose own license list
    /// decides which identifiers `metadata.component`'s `license.id` takes.
    pub cyclonedx_version: super::CycloneDxVersion,
}
/// Build the CycloneDX `metadata` section.
///
/// Includes:
/// - Tool identity (waybill with current version)
/// - Generation timestamp
/// - Component reference (the build target)
/// - Properties indicating generation context
/// - `lifecycles[]`: aggregated union of tier values observed across
///   the components, per milestone 002's traceability ladder (R13).
pub fn build_metadata(
    subject: MetadataSubject<'_>,
    extras: MetadataExtras<'_>,
) -> serde_json::Value {
    // #844: named fields in, same-named locals out — the body
    // below is untouched, so this refactor cannot change output.
    let MetadataSubject {
        target_name,
        target_version,
        context,
        integrity,
        root_override,
        user_metadata,
        graph_completeness,
    } = subject;
    let MetadataExtras {
        components,
        document_facts,
        scan_roots,
        nixpkgs_security_summary,
        nix_closure_summary,
        source_document_binding,
        identifiers,
        sbom_type_override,
        file_inventory_stats,
        nixpkgs_haskell_degraded,
        file_inventory_mode,
        file_inventory_source_shapes,
        collisions_summary,
        unresolved_declared_dep_count,
        cross_ecosystem_edges_report,
        no_binary_scan_mode,
        image_source,
        scan_target_kind,
        compiler_pipeline,
        project_discovery_mode,
        project_discovery_dropped,
        sbom_version,
        enrichment_degraded,
        resolve_identity,
        nixpkgs_haskell_resolution,
        nix_eval_tier,
        nix_eval_degraded,
        nix_closure_degraded,
        binary_test_inputs_skipped,
        installed_library_coverage,
        test_scope_coverage,
        bundled_source_trees,
        archives_not_opened,
        licence_coverage,
        cataloger_failures,
        catalogers_selected,
        profile,
        python_owned_binaries,
        closure_ecosystem_identity,
        cpe_coverage,
        closure_graph_admission,
        nix_evaluation_policy,
        ghc_boot_libraries,
        compiler_advisory_identity,
        nix_closure_contents,
        deps_dev_outcomes,
        vex_claims_omitted,
        nix_eval_system,
        nixpkgs_haskell_closure,
        scope_exemptions,
        vex_claims_unscoped,
        cyclonedx_version,
    } = extras;
    // Spec 1722: absent reads as an empty set (`sbom generate`, tests).
    let document_facts = document_facts.unwrap_or(&waybill_scan::scan_fs::catalog::facts::NO_DOCUMENT_FACTS);
    let scan_target_coord = document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC);

    let version = waybill_version::stated();
    // Determinism: honor `WAYBILL_FIXED_TIMESTAMP` (same env-var
    // contract as `scan_cmd::scan_created_timestamp`) so two
    // back-to-back scans inside a test produce byte-identical
    // metadata.timestamp + annotations[].timestamp values. Without
    // this, two scans straddling a 1-second boundary produced
    // differing `bom.annotations[].timestamp` strings (the normalizer
    // masks `metadata.timestamp` but not per-annotation timestamps).
    // Pre-existing latent bug from milestone 080 — surfaced as a
    // Linux-CI flake on milestone 092's PR. An unparseable env value
    // is treated as unset (defensive belt-and-braces, matching
    // scan_created_timestamp).
    let timestamp = {
        let resolved = std::env::var("WAYBILL_FIXED_TIMESTAMP")
            .ok()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(Utc::now);
        resolved.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    };

    // Serialize the enum via serde to reuse the existing kebab-case rename
    // attributes. Dropping quotes so the property value is a bare string.
    let context_str = serde_json::to_value(&context)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "unknown".to_string());

    // Aggregate lifecycle phases from the observed component tiers.
    // Source-of-truth lives in `crate::generate::lifecycle_phases`
    // so the SPDX serializers' document-level scope comment uses the
    // same phase set.
    let lifecycles: Vec<serde_json::Value> =
        crate::generate::lifecycle_phases::aggregate_phases(
            components,
            sbom_type_override,
        )
        .into_iter()
        .map(|p| json!({"phase": p}))
        .collect();

    let mut properties = vec![json!({
        "name": "waybill:generation-context",
        "value": context_str,
    })];

    // Milestone 221 US3 (feature 221-cisa-2026-elements-audit / FR-012):
    // CISA 2026 § SBOM Generation Context vocabulary alias. Emitted
    // alongside the waybill-native `waybill:generation-context` value
    // so consumers who key on CISA's `before-build` / `build` /
    // `after-build` categories can look the value up directly without
    // needing a mapping table. See `as_cisa_2026_lifecycle` at
    // `waybill-common/src/attestation/metadata.rs`.
    properties.push(json!({
        "name": "waybill:cisa-2026-lifecycle",
        "value": context.as_cisa_2026_lifecycle(),
    }));

    // Milestone 221 US4 (FR-013) — SBOM document version alias.
    // The native carrier is `metadata.version` (integer) at the
    // document root; this annotation is the parity twin of the SPDX
    // 2.3 + SPDX 3 `waybill:sbom-version` doc-scope annotations so
    // the m071 C142 extractor sees the same key across all three
    // formats. Emitted only when the operator passed `--sbom-version`
    // — omission preserves FR-009 byte-identity for pre-m221 CDX
    // goldens on the default path.
    if let Some(v) = sbom_version {
        properties.push(json!({
            "name": "waybill:sbom-version",
            "value": v.as_u32().to_string(),
        }));
    }

    // C158 enrichment-degraded — Milestone 839 (FR-017a). Emitted
    // only when the enrichment phase degraded.
    if let Some(d) = enrichment_degraded {
        properties.push(json!({
            "name": "waybill:enrichment-degraded",
            "value": d,
        }));
    }

    // C192 (m1067, #1058) — why deps.dev enriched what it did not. Online
    // scans only, so offline output is byte-identical.
    if let Some(v) = deps_dev_outcomes {
        properties.push(json!({
            "name": "waybill:deps-dev-outcomes",
            "value": v,
        }));
    }

    // C193 (m1068, #1039) — VEX claims whose component is not in this
    // document. Present only when a claim was dropped.
    if let Some(n) = vex_claims_omitted {
        properties.push(json!({
            "name": "waybill:vex-claims-omitted",
            "value": n,
        }));
    }

    // C220 (m1436, #1436) — backport claims left without a statement because
    // not every build variant of the component resolves the CVE. Present
    // only when there is one.
    if let Some(n) = vex_claims_unscoped {
        properties.push(json!({
            "name": "waybill:vex-claims-unscoped",
            "value": n,
        }));
    }

    // Milestone 133 US4 (Constitution Strict Boundary §5): when
    // the operator opted into `--file-inventory=full` (the explicit
    // dedupe-bypass override), the document MUST carry a marker so
    // consumers can detect at parse time that the file-tier set may
    // duplicate package/binary tier coverage. `orphan` (default)
    // and `off` modes do NOT emit the marker (preserves byte-
    // identity on every default-mode SBOM).
    if let Some("full") = file_inventory_mode {
        properties.push(json!({
            "name": "waybill:file-inventory-mode",
            "value": "full",
        }));
    }

    // C173 (#947) — nixpkgs-backed Haskell resolution degraded. Emitted
    // only when it did, so a clean scan is byte-identical.
    if let Some(reason) = nixpkgs_haskell_degraded {
        properties.push(json!({
            "name": "waybill:nixpkgs-haskell-degraded",
            "value": reason,
        }));
    }

    // C180 (#971 part A) — the `nix eval` tier degraded. Emitted only when
    // the operator opted in AND the tier could not contribute, so neither a
    // default scan nor a successful evaluation carries it.
    if let Some(reason) = nix_eval_degraded {
        properties.push(json!({
            "name": "waybill:nix-eval-degraded",
            "value": reason,
        }));
    }

    // C190 (m1066, #1115) — a requested `--nix-closure` recorded no closure.
    // Constitution XII.3: degraded enrichment is disclosed in the document.
    // C209 (m1367, #1371) — what CPE synthesis did. Unconditional: the pass
    // runs for every component from every reader, so a scan that produced no
    // candidates still says whether it had anything to work with.
    if let Some(record) = cpe_coverage {
        properties.push(json!({
            "name": "waybill:cpe-coverage",
            "value": record,
        }));
    }
    // C210 (m1372, #1366) — what the build-graph admission signal did.
    if let Some(record) = closure_graph_admission {
        properties.push(json!({ "name": "waybill:closure-graph-admission", "value": record }));
    }
    // C217 (m1283, #1283) — the import-from-derivation policy the Nix
    // evaluations ran under, verified or not, and nix's sandbox setting.
    // C219 (m966, #966) — which GHCs the closure named and whether the
    // boot-library table has each.
    if let Some(record) = ghc_boot_libraries {
        properties.push(json!({
            "name": waybill_scan::scan_fs::package_db::nix::haskell_packages::closure_compilers::ANN_GHC_BOOT_LIBRARIES,
            "value": record,
        }));
    }
    // C249 (spec 1670, #1707) — the compilers' advisories are in an ecosystem
    // no identity in the document reaches.
    if let Some(record) = compiler_advisory_identity {
        properties.push(json!({
            "name": waybill_scan::scan_fs::package_db::nix::haskell_packages::closure_compilers::ANN_COMPILER_ADVISORY_IDENTITY,
            "value": record,
        }));
    }
    if let Some(record) = nix_evaluation_policy {
        properties.push(json!({
            "name": waybill_scan::scan_fs::package_db::nix::closure::summary::ANN_NIX_EVALUATION_POLICY,
            "value": record,
        }));
    }
    // C213 (m1378, #1396) — which closure members had their outputs read.
    if let Some(record) = nix_closure_contents {
        properties.push(json!({ "name": waybill_scan::scan_fs::package_db::nix::closure::contents::ANN_NIX_CLOSURE_CONTENTS, "value": record }));
    }
    // C208 (m1366, #1365) — what the ecosystem identity pass did. Emitted
    // wherever a closure was recorded, including when it confirmed nothing:
    // "75 candidates, all unchecked, reason disabled" and "no candidates" are
    // different documents, and a reader who cannot tell them apart cannot
    // tell a closure with no Python packages from a step that silently did
    // nothing.
    if let Some(record) = closure_ecosystem_identity {
        properties.push(json!({
            "name": "waybill:closure-ecosystem-identity-outcome",
            "value": record,
        }));
    }
    if let Some(reason) = nix_closure_degraded {
        properties.push(json!({
            "name": "waybill:nix-closure-degraded",
            "value": reason,
        }));
    }
    // C222 (spec 1530 FR-011): present only when a `.gitmodules` was seen.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::git_submodule::COVERAGE_DOC));
    // C223 (#1524): absent at zero, as C168 is.
    if binary_test_inputs_skipped > 0 {
        properties.push(json!({
            "name": waybill_scan::scan_fs::binary::ANN_BINARY_SCAN_SKIPPED_TEST_INPUTS,
            "value": binary_test_inputs_skipped.to_string(),
        }));
    }
    // C225 (spec 1531 FR-008): present only when a `.pc` or CMake version
    // file was matched.
    if let Some(record) = installed_library_coverage {
        properties.push(json!({
            "name": waybill_scan::scan_fs::package_db::installed_lib::resolve::ANN_INSTALLED_LIBRARY_COVERAGE,
            "value": record,
        }));
    }
    // C226 (spec 1533): present only when a test declaration was read or a
    // component was test-scoped.
    if let Some(record) = test_scope_coverage {
        properties.push(json!({ "name": waybill_scan::scan_fs::test_scope::ANN_TEST_SCOPE_COVERAGE, "value": record }));
    }
    // C228 (spec 1534): present only when a binary named a bundled tree.
    if let Some(record) = bundled_source_trees {
        properties.push(json!({ "name": waybill_scan::scan_fs::binary::embedded_paths::ANN_BUNDLED_SOURCE_TREES, "value": record }));
    }
    // C252 (spec 1683): present only when an archive was not descended into.
    if let Some(record) = archives_not_opened {
        properties.push(json!({ "name": waybill_scan::scan_fs::archive::NOT_OPENED_KEY, "value": record }));
    }
    // C264 (spec 1713): present only when a licence file was found or a
    // Homebrew formula source read.
    if let Some(record) = licence_coverage {
        properties.push(json!({ "name": waybill_scan::scan_fs::package_db::licence_files::ANN_LICENCE_COVERAGE, "value": record }));
    }
    // C255 (spec 1692): present only when a cataloger's results are missing.
    if let Some(record) = cataloger_failures {
        properties.push(json!({ "name": waybill_scan::scan_fs::catalog::failures::ANN_CATALOGER_FAILURES, "value": record }));
    }
    // C256 (spec 1703): present only when the set that ran is not the default.
    if let Some(record) = catalogers_selected {
        properties.push(json!({ "name": waybill_scan::scan_fs::catalog::selection::ANN_CATALOGERS_SELECTED, "value": record }));
    }
    // C262 (spec 1712): present only when `--profile` was given. It names
    // what was requested and claims no conformance.
    if let Some(name) = profile {
        properties.push(json!({ "name": crate::generate::bsi::PROFILE_KEY, "value": name }));
    }
    // C229 (spec 1535): present only when a `file(DOWNLOAD)` was read.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(
        &mut properties,
        document_facts.rows(&waybill_scan::scan_fs::package_db::cmake_download::DECLARED_DOWNLOADS_DOC),
    );
    // C231 (spec 1538): present only when a CMake fetch declaration was read.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::fetches::FETCH_COVERAGE_DOC));
    // C246 (spec 1653): present only when `--cmake-build-tree` was given.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::build_tree::BUILD_TREE_COVERAGE_DOC));
    // C237 (spec 1614): present only when a CMake package search was read.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::cmake::searches::FIND_COVERAGE_DOC));
    // C230 (spec 1536): present only when a binary a Python package owns
    // was analysed.
    if let Some(record) = python_owned_binaries {
        properties.push(json!({ "name": waybill_scan::scan_fs::binary::owned::ANN_PYTHON_OWNED_BINARIES, "value": record }));
    }

    // C195/C196 (#1154) — whether the `go mod why` build-inclusion pass ran,
    // so "classified, all needed" and "never classified" read differently.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::GO_MOD_WHY_DOC));

    // C178 (#971 part A) — what the tier did. Present whenever the tier ran,
    // including when it degraded, because "it ran and got nothing" and "it
    // never ran" are different facts and only this distinguishes them.
    if let Some(v) = nix_eval_tier {
        properties.push(json!({
            "name": "waybill:nix-eval-tier",
            "value": v,
        }));
    }

    // C179 — the platform the results describe.
    if let Some(v) = nix_eval_system {
        properties.push(json!({
            "name": "waybill:nix-eval-system",
            "value": v,
        }));
    }

    // C174 (#973) — the pass as a whole. C173 above names a failure; this
    // names what the pass DID, so a document that resolved components no
    // longer looks, at document scope, exactly like one that never ran.
    if let Some(v) = nixpkgs_haskell_resolution {
        properties.push(json!({
            "name": "waybill:nixpkgs-haskell-resolution",
            "value": v,
        }));
    }

    // Milestone 1276 (#1340) — how many components a scope rule exempted.
    //
    // Emitted whenever the propagation ran, INCLUDING when it exempted
    // nothing: "the rule exempted nothing" and "the rule did not run" are
    // different facts, and `PropagationSummary`'s own `skipped_unrooted`
    // counter exists because they once looked identical from outside.
    if let Some(v) = scope_exemptions {
        properties.push(json!({
            "name": "waybill:scope-exemptions",
            "value": v,
        }));
    }

    // C175 (#962) — the transitive runtime closure.
    if let Some(v) = nixpkgs_haskell_closure {
        properties.push(json!({
            "name": "waybill:nixpkgs-haskell-closure",
            "value": v,
        }));
    }

    // Milestone 133 US3 (Constitution Principle X): file-tier walker
    // diagnostic skip counters surface as document-level properties
    // so operators have transparent visibility into what the walker
    // skipped (oversized files, special files, unreadable files).
    // Emitted ONLY when the walker ran AND the counter is non-zero.
    if let Some(stats) = file_inventory_stats {
        if stats.oversize_skipped > 0 {
            properties.push(json!({
                "name": "waybill:file-inventory-skipped-oversize",
                "value": stats.oversize_skipped.to_string(),
            }));
        }
        if stats.special_skipped > 0 {
            properties.push(json!({
                "name": "waybill:file-inventory-skipped-special-files",
                "value": stats.special_skipped.to_string(),
            }));
        }
        if stats.unreadable_skipped > 0 {
            properties.push(json!({
                "name": "waybill:file-inventory-unreadable",
                "value": stats.unreadable_skipped.to_string(),
            }));
        }
        // #934: directories whose descent the shared default-descent
        // skip set suppressed. Zero on `--image` scans by design.
        if stats.build_dir_skipped > 0 {
            properties.push(json!({
                "name": "waybill:file-inventory-skipped-build-dirs",
                "value": stats.build_dir_skipped.to_string(),
            }));
        }
    }

    // Feature 005 SC-009 / FR-006 / FR-009: when /etc/os-release fields
    // were missing during scan, record the names here so SBOM consumers
    // can detect degraded PURL output without parsing the scanner log.
    // Omitted entirely when the list is empty (clean scan).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::os_release::MISSING_FIELDS_DOC));

    // Milestone 113 FR-014 / Constitution Principle X: when the scan
    // applied user-supplied directory exclusions, list the entries
    // verbatim in source order. Absent annotation ⇒ no exclusions in
    // effect (default, byte-identical to pre-feature emission).
    if let Some(entries) =
        waybill_scan::scan_fs::package_db::exclude_path::current_annotation()
    {
        if !entries.is_empty() {
            properties.push(json!({
                "name": "waybill:exclude-path",
                "value": entries.join(","),
            }));
        }
    }

    // Milestone 119 (#326) FR-012 / Decision 6: when the scan was
    // invoked with `--supplement-cdx <PATH>`, record the supplement
    // file's verbatim path + sha256 hash on the envelope so consumers
    // can verify which supplement file fed the merge. Absence
    // preserves byte-identity with pre-119 waybill output per FR-013.
    if let Some(prov) = crate::supplement::current_provenance() {
        properties.push(json!({
            "name": "waybill:supplement-cdx",
            "value": crate::supplement::annotation::build_supplement_cdx_provenance_string(
                &prov.source_path,
                &prov.source_sha256,
            ),
        }));
    }

    // Milestone 134 (closes #125, catalog row C100): document-scope
    // `waybill:purl-collisions-detected` summary annotation. Omitted
    // entirely when `collisions_summary.is_none()` so clean scans
    // stay byte-identical to alpha.51 emissions (FR-009 / SC-002).
    // Per `contracts/document-scope-annotation.md`, `value` is a
    // JSON-encoded string of the `CollisionsSummary` envelope.
    if let Some(summary) = collisions_summary {
        properties.push(json!({
            "name": "waybill:purl-collisions-detected",
            "value": serde_json::to_string(summary)
                .unwrap_or_default(),
        }));
    }

    // Trace-integrity counters (previously on compositions, moved
    // here for CDX 1.6 schema conformance — compositions items have
    // additionalProperties: false so `properties` isn't allowed there).
    // Each counter is surfaced as a distinct property so downstream
    // consumers can filter on name.
    properties.push(json!({
        "name": "waybill:trace-integrity-ring-buffer-overflows",
        "value": integrity.ring_buffer_overflows.to_string(),
    }));
    properties.push(json!({
        "name": "waybill:trace-integrity-events-dropped",
        "value": integrity.events_dropped.to_string(),
    }));
    // #993 (C23): emit the failed probe NAMES, not a count. The
    // entries look like `libssl.so:SSL_write`; a count cannot be
    // un-lost by a consumer. JSON-array-in-string per the shared
    // convention, so the value is literally equal to the SPDX twins.
    properties.push(json!({
        "name": "waybill:trace-integrity-uprobe-attach-failures",
        "value": serde_json::to_string(&integrity.uprobe_attach_failures).unwrap_or_default(),
    }));
    properties.push(json!({
        "name": "waybill:trace-integrity-kprobe-attach-failures",
        "value": serde_json::to_string(&integrity.kprobe_attach_failures).unwrap_or_default(),
    }));

    // Milestone 210 — document-scope compiler-pipeline transparency
    // (C132 + C133) per contracts/annotations.md A-3 / A-4. Only fires
    // when `waybill trace` captured pipeline data. C132 is
    // unconditional (always some `{state: "complete|degraded|partial"}`
    // value) — its transparency purpose is defeated by skip-on-complete
    // semantics. C133 is emitted only when the filtered count is
    // non-zero (silent = zero, per FR-016a).
    if let Some(pipeline) = compiler_pipeline {
        let completeness_value = serde_json::to_string(&pipeline.completeness)
            .unwrap_or_else(|_| "{\"state\":\"complete\"}".to_string());
        properties.push(json!({
            "name": "waybill:compiler-pipeline-completeness",
            "value": completeness_value,
        }));
        if pipeline.secrets_read_filtered > 0 {
            properties.push(json!({
                "name": "waybill:secrets-read-filtered",
                "value": pipeline.secrets_read_filtered.to_string(),
            }));
        }
    }

    // Synthesize a `pkg:generic/<target>@<version>` purl for the scan
    // subject. sbomqs's schema validator reports the metadata.component
    // as invalid when it lacks a purl; the spec itself doesn't require
    // one on application components, but the synthetic purl is cheap
    // and unambiguous (the scan-subject's identity is already the
    // `name@version` pair). Improves sbomqs's Structural score +2.0%.
    //
    // Priority ladder for the metadata.component subject (most-
    // precise wins):
    //   1. Milestones 053 (Go) + 064 (cargo): any main-module component
    //      is present (any ResolvedComponent carrying
    //      `waybill:component-role: "main-module"` in its extra
    //      annotations) — use its real `pkg:<ecosystem>/...@<ver>`
    //      PURL. Per FR-001a this is the standards-native CDX
    //      placement (Trivy's pattern). The predicate is C40-tag-
    //      driven, so any future ecosystem (issue #104: npm, pip,
    //      maven, gem) inherits this slot automatically once it
    //      emits a main-module entry. When multiple main-modules
    //      exist (cargo workspace, polyglot scans), the FIRST one
    //      sorted by walker order is selected here — but the
    //      polyglot super-root path in `document.rs` / `builder.rs`
    //      is what consumers should rely on for the multi-root case.
    //   2. M3 — Maven scan-target-coord identified by the JAR walker
    //      (either target-name match or fat-jar heuristic): use the
    //      `pkg:maven/<g>/<a>@<v>` coord — far more useful than the
    //      generic placeholder for Maven Central advisory mapping.
    //   3. Default — `pkg:generic/<target>@<version>` placeholder for
    //      non-main-module-bearing scan subjects.
    // Count all main-modules in the scan. CDX `metadata.component` is
    // singular, so it can only host ONE component. If exactly one
    // main-module exists (single-crate scans, single-go.mod scans),
    // promote it to `metadata.component`. If multiple main-modules
    // exist (cargo workspace with N members per milestone 064; rare
    // go.work multi-module), fall through to the synthetic-placeholder
    // path so all N main-modules can emit naturally as siblings in
    // `components[]` and be co-targeted by `documentDescribes` /
    // `dependsOn` from the placeholder. This is the simplest correct
    // CDX shape for the workspace-multi-member case; Trivy's "Root:
    // true" pattern doesn't generalize cleanly when there's no single
    // root crate to elect.
    // Milestone 127 — delegate BOM-subject selection to the central
    // ladder in `generate::root_selector::select_root`. The ladder
    // handles override > count==1 fast path > FR-002 repo-root >
    // FR-003 ecosystem-priority > FR-004 LCP > Maven coord > synthetic
    // placeholder, all in one call. Returns the elected subject + the
    // heuristic name (None on fast-path / override) + losers (for
    // FR-007 warning emission downstream).
    //
    // The match below maps `ResolvedRootSubject` back into the
    // `(main_module, subject_name, subject_version, synthetic_component_purl)`
    // tuple downstream consumers (CPE synthesizer at line ~327,
    // metadata.component builder at line ~404) read from.
    let selection = crate::generate::root_selector::select_root(
        components,
        root_override,
        scan_target_coord,
        target_name,
        target_version,
        scan_target_kind,
        waybill_scan::scan_fs::repository::subject_of(document_facts),
    );
    let override_active = root_override.is_active();
    let coord_subject = matches!(selection.subject, crate::generate::root_selector::ResolvedRootSubject::MavenCoord)
        && scan_target_coord.is_some();
    let (main_module, subject_name, subject_version, synthetic_component_purl): (
        Option<&ResolvedComponent>,
        String,
        String,
        String,
    ) = match &selection.subject {
        crate::generate::root_selector::ResolvedRootSubject::OperatorOverride => {
            // Issue #359 — when `--root-purl <full>` is set, the BOM
            // subject's name + version come from the parsed PURL.
            // `resolved_name()` / `resolved_version()` apply the
            // precedence (full-purl-parsed name wins over discrete
            // `--root-name`); both fall back to the auto-derived
            // target when neither is set.
            let name = root_override
                .resolved_name()
                .map(str::to_string)
                .unwrap_or_else(|| target_name.to_string());
            let version = root_override
                .resolved_version()
                .map(str::to_string)
                .unwrap_or_else(|| target_version.to_string());
            // Milestone 077/#358 — `build_subject_purl` returns `None`
            // when `--no-root-purl` is in effect; the empty-string
            // fallback is safe because the `purl` JSON field is
            // post-processed off the emitted `metadata.component`
            // below when `omit_purl` is set.
            let purl = root_override
                .build_subject_purl(&name, &version)
                .unwrap_or_default();
            (None, name, version, purl)
        }
        crate::generate::root_selector::ResolvedRootSubject::MainModule(idx) => {
            let c = components.get(*idx);
            match c {
                Some(comp) => (
                    Some(comp),
                    comp.name.clone(),
                    comp.version.clone(),
                    comp.purl.as_str().to_string(),
                ),
                None => {
                    // Defensive fallback — should never happen because
                    // the selector validated the index. Degrade to the
                    // synthetic placeholder shape.
                    let purl = format!(
                        "pkg:generic/{}@{}",
                        encode_purl_segment(target_name),
                        encode_purl_segment(target_version),
                    );
                    (
                        None,
                        target_name.to_string(),
                        target_version.to_string(),
                        purl,
                    )
                }
            }
        }
        crate::generate::root_selector::ResolvedRootSubject::MavenCoord => {
            // Selector returns MavenCoord only when scan_target_coord is
            // Some; defend against an unexpected None by falling back to
            // the synthetic placeholder.
            match scan_target_coord {
                Some(coord) => (None, coord.artifact.clone(), coord.version.clone(), coord.purl()),
                None => {
                    let purl = format!(
                        "pkg:generic/{}@{}",
                        encode_purl_segment(target_name),
                        encode_purl_segment(target_version),
                    );
                    (
                        None,
                        target_name.to_string(),
                        target_version.to_string(),
                        purl,
                    )
                }
            }
        }
        crate::generate::root_selector::ResolvedRootSubject::SyntheticPlaceholder {
            name,
            version,
        } => {
            let purl = format!(
                "pkg:generic/{}@{}",
                encode_purl_segment(name),
                encode_purl_segment(version),
            );
            (None, name.clone(), version.clone(), purl)
        }
        // Spec 1977 (#2053): the repository at its commit.
        crate::generate::root_selector::ResolvedRootSubject::Repository(r) => {
            (None, r.name.clone(), r.version.clone(), r.purl.as_str().to_string())
        }
    };

    // Milestone 127 FR-006 — emit the document-scope
    // `waybill:root-selection-heuristic` property when a tiebreaker
    // fired AND the auto-pick actually fell through past at least one
    // detected main-module (losers non-empty). This matches FR-007's
    // warning gate exactly and preserves byte-identity on the 8
    // zero-main-module fixtures (apk, bazel, cargo, cmake, deb, gem,
    // pip, rpm) per SC-003 — those fixtures hit `SyntheticPlaceholder`
    // with empty losers, where there's no "loss" to signal. The 3
    // single-main-module fixtures (golang, maven, npm) hit the
    // count==1 fast path with `heuristic == None`.
    //
    // #1190 — the value is the bare `(heuristic, confidence)` object,
    // not a `waybill-annotation/v1` envelope. That envelope lets an
    // SPDX comment say which field it carries, which is why
    // `build_annotation` (`generate/spdx/annotations.rs:128`) adds it
    // to every SPDX annotation; a CDX `properties[]` entry has `name`
    // already, so nothing else in CDX wraps a value — 0 occurrences of
    // the schema string in any committed CDX golden against 16176 per
    // SPDX side, and all 577 object-valued CDX properties bare. The
    // parity extractor `cdx_property_values` has no envelope-awareness
    // for that reason, so an enveloped CDX value cannot satisfy C69's
    // `SymmetricEqual`. m127's contract called the envelope "the
    // existing convention (milestones 011, 080, 119)"; it is SPDX's
    // convention, and those milestones' CDX values are bare strings.
    //
    // Two tests asserted the enveloped shape but read CDX alone, and
    // no parity fixture reached this row — it is suppressed on the
    // count==1 fast path and on zero-main-module scans, which covers
    // every `holistic_parity` case until #1190 added one image with a
    // main module.
    if let Some(value) = selection.record() {
        properties.push(json!({
            "name": "waybill:root-selection-heuristic",
            "value": serde_json::to_string(&value).unwrap_or_default(),
        }));
    }

    // Milestone 158 US2 — always-emit `waybill:graph-completeness`
    // at document scope per FR-003 (universal presence). Value is
    // the three-way `complete|partial|unknown` string. The
    // companion `waybill:graph-completeness-reason` is emitted
    // conditionally per FR-004/FR-005 (present iff value !=
    // complete AND reason codes exist).
    properties.push(json!({
        "name": "waybill:graph-completeness",
        "value": graph_completeness.value.as_str(),
    }));
    if graph_completeness.value
        != crate::generate::graph_completeness::GraphCompletenessValue::Complete
        && !graph_completeness.reason_codes.is_empty()
    {
        properties.push(json!({
            "name": "waybill:graph-completeness-reason",
            "value": crate::generate::graph_completeness::join_reason_codes(
                &graph_completeness.reason_codes,
            ),
        }));
    }

    // Milestone 173 — C119 doc-scope Go cache-warming failed
    // annotation. Emitted BEFORE C118 for alphabetic sort:
    // `waybill:go-cache-warming-failed` sorts before
    // `waybill:go-cache-warming-mode`. Emission gated on Go presence
    // (Some) AND at least one failing workspace. Value is a JSON-
    // encoded array per contracts/annotation-wire-shapes.md.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows_keyed(&waybill_scan::scan_fs::package_db::golang::warm_cache::CACHE_WARMING_DOC, waybill_scan::scan_fs::package_db::golang::warm_cache::ANN_GO_CACHE_WARMING_FAILED));

    // Milestone 176 — C121 doc-scope `waybill:workspaces-detected`
    // annotation. Value is a JSON-encoded array of the sorted-
    // deduplicated union of every per-component `waybill:workspace-
    // member` value (FR-003 + FR-012). Emission gated on the union
    // being non-empty (FR-003: absent when zero workspaces detected).
    // Computed by the shared helper so all three formats guarantee
    // the FR-012 cross-annotation invariant by construction.
    {
        let workspaces = crate::generate::workspace_detected::compute(components);
        if !workspaces.is_empty() {
            let value = serde_json::to_string(&workspaces).unwrap_or_default();
            properties.push(json!({
                "name": "waybill:workspaces-detected",
                "value": value,
            }));
        }
    }

    // Milestone 217 (waybill#631) — C136 doc-scope
    // `waybill:go-toolchain-detected` annotation. Value is a
    // JSON-encoded array of scan-root-relative toolchain-root paths
    // (`$GOROOT`) where waybill observed + skipped `module std` /
    // `module cmd` `go.mod` files. Sorted lex + deduplicated. Silent
    // when None (byte-identity for non-Go and Go-project-only scans).
    // Precedent: matches the m176 C121 workspaces-detected shape
    // (JSON-array-in-string with single-detection scans emitting a
    // 1-element array).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::golang::legacy::TOOLCHAINS_DOC));

    // Milestone 220 — C140 doc-scope `waybill:project-discovery-mode`
    // annotation. Silence-on-default: emitted iff the scan ran under
    // a non-default mode (`RootOnly` OR `Strict`); absent under `All`
    // (SC-005 byte-identity gate). Value = mode Display form (`"root-
    // only"` / `"strict"`). Same shape as m217 C136 above.
    if let Some(mode) = project_discovery_mode {
        properties.push(json!({
            "name": "waybill:project-discovery-mode",
            "value": mode.to_string(),
        }));
    }

    // Spec 1652 (FR-004) — C244 `waybill:project-discovery-dropped`: how many
    // main modules the scope dropped, why, and which. Present only when the
    // scan filtered and dropped something.
    if let Some(drop) = project_discovery_dropped {
        properties.push(json!({
            "name": "waybill:project-discovery-dropped",
            "value": drop.to_document_value(),
        }));
    }

    // Milestone 218 (waybill#633) — C139 doc-scope
    // `waybill:cross-ecosystem-inference-unresolved` annotation.
    // Value is a canonical-JSON array of {source_purl,
    // unresolved_name} records. Silent when empty per FR-011
    // (matches m176/m217 silence-on-absence precedent).
    if let Some(report) = cross_ecosystem_edges_report {
        if !report.unresolved.is_empty() {
            let value = serde_json::to_string(&report.unresolved)
                .unwrap_or_default();
            properties.push(json!({
                "name": "waybill:cross-ecosystem-inference-unresolved",
                "value": value,
            }));
        }
    }

    // Milestone 173 — C118 doc-scope Go cache-warming mode annotation.
    // Emitted BEFORE C110 for alphabetic sort. Value is one of `"off"`
    // / `"per-workspace"` / `"offline-inhibited"`. Emission gated on
    // Go presence (Some).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows_keyed(&waybill_scan::scan_fs::package_db::golang::warm_cache::CACHE_WARMING_DOC, waybill_scan::scan_fs::package_db::golang::warm_cache::ANN_GO_CACHE_WARMING_MODE));

    // Milestone 160 (T034/T035) — doc-scope Go-transitive coverage.
    // C110 emitted iff the scan had ≥1 Go component (`go_transitive_coverage`
    // is `Some`). C111 conditionally emitted iff coverage != Complete.
    // Per FR-004/FR-005 + Q1 reason-code-driven decision rule.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::golang::graph_resolver::TRANSITIVE_COVERAGE_DOC));

    // Milestone 172 — C117 doc-scope Go step-5 fallback count.
    // Emitted iff `go_transitive_fallback_count` is `Some(_)` (Go was
    // scanned). Value `"0"` explicit on healthy scans per Q1
    // clarification — consumers rely on presence-with-value to
    // differentiate "no Go here" from "Go scanned, no degradation".
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::golang::legacy::FALLBACK_COUNT_DOC));

    // Milestone 867 (#886) — C159 doc-scope count of declared dependency
    // names that resolved to no component in this scan. ALWAYS emitted,
    // including zero (FR-005a): an absent count cannot be told apart from a
    // document that had no declarations to resolve, and that is exactly the
    // distinction an auditor needs. Companion to the per-component C115.
    properties.push(json!({
        "name": "waybill:unresolved-declared-dep-count",
        "value": unresolved_declared_dep_count.to_string(),
    }));

    // Milestone 868 (#887) — C161 doc-scope resolve-ownership counts. Absent
    // on every scan that found no Pex lockfile; present with both counts
    // otherwise, zero included.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::pants::RESOLVE_SUMMARY_DOC));

    // Issue #914 (m912) — C163 doc-scope resolve identity: WHICH RESOLVE
    // THIS DOCUMENT IS, as namespace-qualified names. Absent on an unsplit
    // document and on `--split=workspace` / `--split=directory`, where the
    // question has no answer (FR-008); absent rather than empty, so "not a
    // per-resolve document" stays distinguishable from "a resolve with no
    // name" (FR-009). Plural only in the #919 collision case (C-6).
    //
    // CycloneDX spec'es `properties[].value` as a string, so the array is
    // carried as JSON-in-string here while SPDX 2.3 and SPDX 3 carry a real
    // array. The DECODED value is the contract, not the bytes — the same
    // split C143 and C161 already make.
    if let Some(identity) = resolve_identity {
        properties.push(json!({
            "name": "waybill:document-resolve",
            "value": serde_json::Value::from(identity.to_vec()).to_string(),
        }));
    }

    // Milestone 895 (#891) — C162.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC));

    // Milestone 161 (T042) — doc-scope Go-workspace-mode annotation.
    // C112 emitted iff `go.work` file was present at the scanned root
    // (i.e. `go_workspace_mode` is `Some` and the variant is
    // `Detected` or `Malformed`; `Absent` is treated as unpopulated
    // to preserve SC-003 byte-identity on non-workspace scans).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::golang::gowork::WORKSPACE_MODE_DOC));

    // Milestone 204 (#554): C123 doc-scope helm image-extraction
    // completeness annotation. Emitted iff `helm_extraction_mode` is
    // `Some(_)` (helm reader ran). Wire values `"partial"` for
    // Unrendered (default US2 line-based extraction) and `"full"` for
    // Rendered (m203 `--helm-render` success). Byte-identity preserved
    // for non-Helm scans per FR-004 (annotation absent when `None`).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::helm::EXTRACTION_MODE_DOC));
    // Spec 1994 (#1978): C347, the opkg reader's scan ambiguity.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::opkg::SCAN_AMBIGUITY_DOC));
    // Spec 1958 (#1836): C326, the imported cataloger documents.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::catalog::import::IMPORTED_DOCUMENTS_DOC));
    // Spec 1975: C337, what a recorded writer changed under the scan root.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::root_writes::SCAN_ROOT_WRITES_DOC));
    // Spec 1976: C338, the operator's cargo build configurations.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(
        &mut properties,
        document_facts.rows(&waybill_scan::scan_fs::package_db::cargo::configured::CONFIGURATIONS_DOC),
    );
    // Spec 1977: C339, the repository checkout the subject was named from.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::repository::REPOSITORY_SUBJECT_DOC));
    // Spec 1978: C341 and C342, what the scan could not name, and the
    // templates it set aside.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(
        &mut properties,
        document_facts.rows(&waybill_scan::scan_fs::package_db::identity_records::UNNAMED_DECLARATIONS_DOC),
    );
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(
        &mut properties,
        document_facts.rows(&waybill_scan::scan_fs::package_db::identity_records::TEMPLATE_MANIFESTS_DOC),
    );
    // Spec 2004 (#2077): C348, the inputs no reader reads.
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(
        &mut properties,
        document_facts.rows(&waybill_scan::scan_fs::passed_over::INPUTS_WITHOUT_READER_DOC),
    );
    // Spec 1960: C327/C328, then each import's own facts (clarification 4).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::catalog::import::IMPORTED_RELATIONSHIPS_DOC));
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, waybill_scan::scan_fs::catalog::import::plugin_fact_rows(document_facts));
    // Spec 1961: C331, the crypto inventory's coverage (with --cbom).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::go_crypto::COVERAGE_DOC));
    // Spec 1962: C332, the identity data the scan used (its commit is also
    // the `data` tool component below).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::binary::identity::record::CORPUS_DOC));

    // Milestone 1050 (#1039, #1040): what the declaration pass saw (C188),
    // whether the build accepted a package nixpkgs marks insecure (C187),
    // and the grade of the CVE claims it produced (C189).
    //
    // Computing these into the summary does not emit them: per-component
    // annotations ride the `extra_annotations` pass-through, document-scope
    // ones need this. Without it the catalogue rows would carry extractors
    // pointing at fields nothing writes.
    if let Some(s) = nixpkgs_security_summary {
        properties.push(json!({
            "name": declarations::ANN_NIXPKGS_SECURITY,
            "value": s.wire(),
        }));
        if let Some(record) = s.acceptance() {
            properties.push(json!({
                "name": declarations::ANN_ACCEPTED_INSECURE,
                "value": record,
            }));
        }
        if let Some(g) = s.grade() {
            properties.push(json!({
                "name": declarations::ANN_DECLARATION_GRADE,
                "value": g,
            }));
        }
    }

    // Milestone 1035 (#1034, #1040): C184 doc-scope record of the closure
    // query and C183 the grade of its CVE associations. The object is
    // encoded as a JSON string because a CDX property value is a string —
    // the m134/m147/m173 precedent. Both absent when the flag is off or the
    // tier degraded, so output stays byte-identical to a scan without it.
    if let Some(summary) = nix_closure_summary {
        properties.push(json!({
            "name": closure_summary::ANN_NIX_CLOSURE,
            "value": summary.nix_closure_wire(),
        }));
        if let Some(grade) = summary.patch_evidence_grade_value() {
            properties.push(json!({
                "name": closure_summary::ANN_PATCH_EVIDENCE_GRADE,
                "value": grade.as_str().unwrap_or_default(),
            }));
        }
        // Milestone 1278 (#1348): C204, present only when the reader saw a
        // declaration it did not consult. Absent means nothing went
        // unconsulted -- never "not checked".
        if let Some(read) = summary.nix_closure_read_wire() {
            properties.push(json!({
                "name": closure_summary::ANN_NIX_CLOSURE_READ,
                "value": read,
            }));
        }
        // Milestone 1423 (#1423): C216, how the scope marks were decided.
        if let Some(method) = summary.closure_scope_method_wire() {
            properties.push(json!({
                "name": closure_summary::ANN_CLOSURE_SCOPE_METHOD,
                "value": method,
            }));
        }
    }

    // Milestone 665 T021: doc-scope `waybill:binary-scan-suppressed`
    // annotation. Emitted iff the operator set `--no-binary-scan=<mode>`
    // (CLI or env). Wire value is `mode.as_annotation_value()` — the
    // canonical string matching `#[clap(name)]`. Byte-identity
    // preserved for the default (unset) path per FR-003. See
    // `contracts/cli-flag.md` C2.
    if let Some(mode) = no_binary_scan_mode {
        properties.push(json!({
            "name": "waybill:binary-scan-suppressed",
            "value": mode.as_annotation_value(),
        }));
    }

    // Milestone 671 T010 (C156): doc-scope
    // `waybill:file-inventory-source-shapes-active` annotation.
    // Emitted iff `file_inventory_mode == Some("source-tree")`. Value
    // is a JSON-stringified object `{"mode":"source-tree","restriction":
    // <sorted-lex-array-or-null>}` per data-model.md §"C156 Value
    // shape". Byte-identity preserved for every non-source-tree scan
    // (FR-007). Restriction list arrives pre-sorted from scan_cmd.rs.
    if let Some("source-tree") = file_inventory_mode {
        let value_obj = serde_json::json!({
            "mode": "source-tree",
            "restriction": match file_inventory_source_shapes {
                Some(shapes) if !shapes.is_empty() => {
                    serde_json::Value::Array(
                        shapes
                            .iter()
                            .map(|s| serde_json::Value::String(s.clone()))
                            .collect(),
                    )
                }
                _ => serde_json::Value::Null,
            },
        });
        properties.push(json!({
            "name": "waybill:file-inventory-source-shapes-active",
            "value": serde_json::to_string(&value_obj)
                .expect("C156 value object is JSON-serializable"),
        }));
    }

    // Milestone 235 US4: C146 doc-scope Gradle-resolution-tier
    // annotation, and C147's fallback reason. Present iff the Gradle summary
    // fact is (the m235 walker discovered ≥1 Gradle project); its rows are
    // declared with the fact (spec 1722, `gradle::SCAN_SUMMARY_DOC`).
    waybill_scan::scan_fs::catalog::facts::Row::push_cdx(&mut properties, document_facts.rows(&waybill_scan::scan_fs::package_db::gradle::SCAN_SUMMARY_DOC));

    // Milestone 206 (#440): C124 doc-scope image-source annotation.
    // Emitted iff `image_source` is `Some(Podman)` — conditional
    // emission preserves FR-005 byte-identity for docker/remote/path
    // scans (they see no drift vs pre-m206 output). Wire value:
    // closed enum `"podman"` in m206 MVP.
    if matches!(image_source, Some(crate::image_source::ImageSource::Podman)) {
        properties.push(json!({
            "name": "waybill:image-source",
            "value": "podman",
        }));
    }

    // Synthesize a minimal valid CPE 2.3 for the scan subject.
    //
    // Milestone 053: when the metadata.component is the Go main-module,
    // reuse its primary CPE from `c.cpes[0]` (synthesized in
    // `scan_fs/mod.rs::synthesize_cpes` from the PURL using the same
    // shape as every other component) so the BOM-subject CPE
    // round-trips identically to the SPDX 2.3 / SPDX 3 emission.
    // Pre-053 the metadata.component used a `cpe:2.3:a:waybill:…`
    // synthetic shape that diverged from the SPDX side; post-053 the
    // shapes are identical for the main-module case.
    //
    // #1402 — a subject carries a CPE only when it has one of its own: the
    // main-module's primary CPE. A synthetic placeholder and an operator
    // override carry none. They used to get `cpe:2.3:a:waybill:<name>:...`,
    // which names waybill as the vendor of software waybill did not make and
    // is a look-up key for no vulnerability database; a `--path .` self-scan
    // made it `cpe:2.3:a:waybill:waybill:0.0.0`. The PURL remains the
    // subject's identifier, which meets CISA's and ENISA's "at least one".
    //
    // The sbomqs concern that kept the placeholder was re-measured: sbomqs
    // v2.1.1's overall score and NTIA 2026 profile do not move without it;
    // the Interlynk profile moves by -0.005 (rust-ripgrep corpus golden).
    let synthetic_component_cpe: Option<String> = if let Some(first) = root_override.cpes.first() {
        // Spec 1491: `--root-cpe` on a subject that is not a scanned
        // component. (A main-module subject carries it on its component.)
        Some(first.as_str().to_string())
    } else if override_active {
        None
    } else {
        main_module.and_then(|c| c.cpes.first().map(|p| p.as_str().to_string()))
    };

    // Milestone 080 — user-supplied creators routed by Type per the
    // research §2 routing matrix. `Tool` → metadata.tools.components[];
    // `Person` → metadata.authors[]; first `Organization` →
    // metadata.manufacturer (single-valued); subsequent Organization
    // entries are emitted into bom.annotations[] by the builder layer
    // (see `build_user_annotations`).
    use crate::binding::user_metadata::CreatorKind;
    let mut user_authors: Vec<serde_json::Value> = Vec::new();
    let mut user_tool_components: Vec<serde_json::Value> = Vec::new();
    let mut user_manufacturer: Option<serde_json::Value> = None;
    for creator in &user_metadata.creators {
        match creator.kind {
            CreatorKind::Tool => {
                user_tool_components.push(json!({
                    "type": "application",
                    "name": creator.name,
                }));
            }
            CreatorKind::Organization => {
                if user_manufacturer.is_none() {
                    user_manufacturer = Some(organizational_entity(creator));
                }
                // Subsequent Organization creators are routed to
                // bom.annotations[] by `build_user_annotations`.
            }
            CreatorKind::Person => {
                // Spec 1989 (#1922, research R6): the email in its own field.
                let c = creator.contact();
                user_authors.push(match c.email {
                    Some(e) => json!({ "name": c.name, "email": e }),
                    None => json!({ "name": c.name }),
                });
            }
        }
    }

    let mut tools_components_arr = vec![json!({
        "type": "application",
        "name": "waybill",
        "version": version,
        "publisher": "waybill contributors"
    })];
    for c in user_tool_components {
        tools_components_arr.push(c);
    }
    // Spec 1962 (FR-012): the identity corpus, and each local source, as
    // `data` components: the data waybill used, natively (Principle V).
    if let Some(r) = document_facts.get(&waybill_scan::scan_fs::binary::identity::record::CORPUS_DOC) {
        tools_components_arr.extend(r.tool_components());
    }
    let mut authors_arr = vec![json!({ "name": "waybill" })];
    for a in user_authors {
        authors_arr.push(a);
    }
    let supplier_obj = match &user_manufacturer {
        Some(_) => json!({ "name": "waybill contributors" }),
        None => json!({ "name": "waybill contributors" }),
    };
    let mut metadata = json!({
        "timestamp": timestamp,
        // Top-level SBOM provenance: the list of individuals or
        // organizations responsible for creating THIS SBOM (not the
        // underlying project). Scored by sbomqs `sbom_authors` (2.9%
        // in Provenance). Waybill is always present; user-supplied
        // `--creator "Person: ..."` entries append (milestone 080).
        "authors": authors_arr,
        // SBOM supplier: the organization providing the SBOM. Scored
        // by sbomqs `sbom_supplier` (2.2%). Hardcoded to the waybill
        // project identity.
        "supplier": supplier_obj,
        // SBOM content license. SPDX-SBOM convention uses CC0-1.0 so
        // the SBOM itself can be distributed without restriction.
        // Scored by sbomqs `sbom_data_license` (1.8% in Licensing).
        "licenses": [
            { "license": { "id": "CC0-1.0" } }
        ],
        "tools": {
            "components": tools_components_arr
        },
        "component": {
            "type": "application",
            "name": if !override_active && user_metadata.scan_target_name.is_some() && main_module.is_none() && scan_target_coord.is_none() {
                // Milestone 080 — `--scan-target-name` overrides the
                // metadata.component.name when --root-name is not set
                // AND no manifest-derived main-module / Maven coord
                // claims the slot. Per research §5, --root-name takes
                // precedence on CDX when both are set.
                serde_json::Value::String(
                    user_metadata
                        .scan_target_name
                        .clone()
                        .unwrap_or_else(|| subject_name.clone()),
                )
            } else {
                serde_json::Value::String(subject_name.clone())
            },
            "version": subject_version,
            // Spec 1972 (#1980): a JAR subject's reference is its package
            // URL too, which the root's `dependencies` entry uses.
            "bom-ref": if (main_module.is_some() || coord_subject) && !override_active {
                // Milestone 053: when the metadata.component is the
                // Go main-module (and the operator has NOT overridden
                // the root identity per milestone 077), its bom-ref
                // MUST equal the PURL so existing `dependencies[].ref`
                // entries (which key off the main-module's PURL via
                // `scan_fs/mod.rs`'s edge-emission loop) resolve to
                // it. The default `name@version` shape works for
                // synthetic placeholders + override paths but breaks
                // edge resolution for real main-module components.
                synthetic_component_purl.clone()
            } else {
                // Milestone 077: when override is active, bom-ref uses
                // the operator-supplied identity verbatim — manifest-
                // derived main-modules are dropped from components[]
                // anyway (clean replacement), so there are no
                // dependencies[].ref entries keyed off their PURL.
                format!("{}@{}", subject_name, subject_version)
            },
            "purl": synthetic_component_purl,
            "cpe": synthetic_component_cpe,
        },
        "properties": properties,
    });

    // Milestone 1377 — no CPE is an absent field, never `null`; the CDX
    // 1.6 schema makes `cpe` optional.
    if synthetic_component_cpe.is_none() {
        if let Some(comp_obj) = metadata
            .get_mut("component")
            .and_then(|v| v.as_object_mut())
        {
            comp_obj.remove("cpe");
        }
    }

    // Spec 1491 (FR-001, FR-007) — a synthetic subject's `--root-cpe`
    // values: the source natively, and the full list when there is more than
    // one, as a scanned subject's `waybill:cpe-candidates` carries it. No
    // C212: a synthetic subject has no component scope and nothing it
    // overrode (spec FR-009).
    if let (Some(first), Some(comp)) = (
        root_override.cpes.first(),
        metadata.get_mut("component").and_then(|v| v.as_object_mut()),
    ) {
        let identity = crate::generate::cyclonedx::evidence::cpe_identity(
            first.as_str(),
            crate::generate::cpe_source::CpeSource::Operator(
                crate::generate::cpe_source::OperatorSurface::RootCpe,
            ),
        );
        comp.insert("evidence".to_string(), json!({ "identity": [identity] }));
        if root_override.cpes.len() > 1 {
            comp.insert(
                "properties".to_string(),
                json!([{
                    "name": "waybill:cpe-candidates",
                    "value": serde_json::to_string(&root_override.cpes).unwrap_or_default(),
                }]),
            );
        }
    }

    // Milestone N+1: `--no-root-purl` drops the `purl` field from
    // `metadata.component` entirely. The CDX 1.6 schema makes `purl`
    // optional, so absence (vs null) is the spec-correct shape.
    if root_override.omit_purl {
        if let Some(comp_obj) = metadata
            .get_mut("component")
            .and_then(|v| v.as_object_mut())
        {
            comp_obj.remove("purl");
        }
    }

    // Milestone 080 — first user-supplied `Organization:` creator
    // populates CDX 1.6 `metadata.manufacturer` (single-valued slot
    // per research §1).
    if let Some(m) = user_manufacturer {
        if let Some(obj) = metadata.as_object_mut() {
            obj.insert("manufacturer".to_string(), m);
        }
    }

    // Milestone 053 FR-004: when the metadata.component is the Go
    // main-module (per the ladder above), surface the supplementary
    // `waybill:component-role: main-module` C40 annotation as a
    // metadata.component-level property so consumers reading either
    // the native field (`type: "application"`) OR the supplementary
    // tag identify the main-module. Also surface
    // `waybill:sbom-tier: "source"` per FR-006.
    //
    // Milestone 077: when the override is active, the manifest main-
    // module is no longer the BOM subject — skip these supplementary
    // properties so the emitted root reflects only operator-supplied
    // identity (clean replacement per Q2 clarification).
    if let (Some(c), false) = (main_module, override_active) {
        // Spec 1968 (#1633): the subject's own role. A synthesized workspace
        // root (milestone 106, the Gradle and Kotlin readers) is
        // `workspace-root`, which this list wrote as `main-module`; its
        // `components[]` twin carried the true role until the subject stopped
        // being listed twice.
        let role = c
            .extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            .unwrap_or("main-module");
        let mut comp_props = vec![json!({
            "name": "waybill:component-role",
            "value": role,
        })];
        if let Some(tier) = c.sbom_tier.as_ref() {
            comp_props.push(json!({
                "name": "waybill:sbom-tier",
                "value": tier,
            }));
        }
        // Propagate `waybill:source-files` (C18) from the main-module's
        // evidence so the parity-extractor framework finds the go.mod
        // path on the CDX side, matching the SPDX `packages[]` emission.
        // Milestone 133 US2.1 (FR-012 Defect B): JSON-array serialization
        // (paths arrive pre-normalized from the source-population sites
        // in `scan_fs::mod.rs`).
        if let Some(value) = waybill_scan::scan_fs::sbom_path::source_files_as_json_array(
            &waybill_scan::scan_fs::sbom_path::emitted_source_files(&c.evidence.source_file_paths, scan_roots),
        ) {
            comp_props.push(json!({
                "name": "waybill:source-files",
                "value": value,
            }));
        }
        // Propagate `waybill:detected-go` (C14) — true for any Go
        // workspace's main-module per build_main_module_entry's
        // `detected_go: Some(true)`.
        if c.detected_go.unwrap_or(false) {
            comp_props.push(json!({
                "name": "waybill:detected-go",
                "value": "true",
            }));
        }
        // Milestone 176 — propagate `waybill:workspace-member` (C120)
        // so the main-module's workspace annotation lands on
        // metadata.component's properties[] (parity with SPDX 2.3 +
        // SPDX 3 which emit the main-module as a Package with the
        // annotation intact). Mirrors the milestone-116 / milestone-
        // 134 propagation pattern above. Without this, holistic
        // parity fails: SPDX side finds the main-module's workspace
        // path (e.g., `.`) while CDX drops it, producing a
        // C120 `SymmetricEqual` violation.
        if let Some(value) = c
            .extra_annotations
            .get("waybill:workspace-member")
            .and_then(|v| v.as_str())
        {
            comp_props.push(json!({
                "name": "waybill:workspace-member",
                "value": value,
            }));
        }
        // Milestone 116 — propagate `waybill:produces-binaries` (C64) so
        // single-package scans (which promote the manifest main-module to
        // `metadata.component`) carry the declaration where the cross-
        // tier binder will find it. Multi-member workspaces emit through
        // the components[] path and pick up the property automatically
        // via the general extra_annotations → properties wiring; only
        // the single-main-module → metadata.component promotion path
        // needs explicit propagation.
        if let Some(value) = c
            .extra_annotations
            .get("waybill:produces-binaries")
            .and_then(|v| v.as_array())
        {
            comp_props.push(json!({
                "name": "waybill:produces-binaries",
                "value": serde_json::Value::Array(value.clone()).to_string(),
            }));
        }
        // Spec 1639 (#1558) — C56 on whatever component becomes the root, as
        // SPDX 2.3 and SPDX 3 keep it on the root package. Absent on every
        // root that absorbed no other mechanism, so byte-identical there.
        if let Some(value) = c.extra_annotations.get(waybill_scan::scan_fs::also_detected::ANN_ALSO_DETECTED_VIA) {
            comp_props.push(json!({
                "name": waybill_scan::scan_fs::also_detected::ANN_ALSO_DETECTED_VIA,
                "value": serde_json::to_string(value).unwrap_or_default(),
            }));
        }
        // Spec 1618 (#1616) — a CMake project promoted to the root keeps
        // the annotations only CMake projects carry (C55, C197, C238–C241),
        // as SPDX 2.3 and SPDX 3 keep them on the root package. Byte-
        // identical for every other root: no other main module has them.
        if waybill_scan::scan_fs::package_db::cmake::projects::is_cmake_project(c) {
            for key in waybill_scan::scan_fs::package_db::cmake::projects::ROOT_PROPAGATED_KEYS {
                if let Some(value) = c.extra_annotations.get(*key) {
                    let value_str = match value {
                        serde_json::Value::String(s) => s.clone(),
                        other => serde_json::to_string(other).unwrap_or_default(),
                    };
                    comp_props.push(json!({ "name": key, "value": value_str }));
                }
            }
        }
        // Milestone 134 — propagate `waybill:duplicate-purl-divergent`
        // (C99) when the deduped main-module is promoted to
        // `metadata.component`. Single-crate workspaces hit this path;
        // multi-member workspaces emit via `components[]` and pick up
        // the property automatically through the general
        // extra_annotations → properties wiring in
        // `builder.rs`. Mirrors the milestone-116
        // `waybill:produces-binaries` propagation pattern above.
        if let Some(value) = c
            .extra_annotations
            .get("waybill:duplicate-purl-divergent")
        {
            let value_str = match value {
                serde_json::Value::String(s) => s.clone(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            comp_props.push(json!({
                "name": "waybill:duplicate-purl-divergent",
                "value": value_str,
            }));
        }
        // Milestone 140 — propagate `waybill:umbrella-root` when the
        // Elixir umbrella root main-module is promoted to
        // `metadata.component` (small umbrella scans with the root as
        // the dominant project). Multi-member umbrellas emit via
        // components[] and pick up the property automatically.
        // Mirrors the milestone-116 + milestone-134 propagation
        // patterns above.
        if let Some(value) = c.extra_annotations.get("waybill:umbrella-root") {
            let value_str = match value {
                serde_json::Value::String(s) => s.clone(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            comp_props.push(json!({
                "name": "waybill:umbrella-root",
                "value": value_str,
            }));
        }
        // Milestone 142 (Scala/SBT) — propagate `waybill:scala-version-source`
        // when the SBT main-module is promoted to `metadata.component`.
        // Required by the F6 remediation contract: operators must be
        // able to distinguish a `_2.13` suffix derived from explicit
        // `scalaVersion := "..."` from one defaulted via the Q1 cascade's
        // rung-3 fallback. Without this propagation, the annotation is
        // visible on the main-module ONLY in the components[] array path
        // (multi-subproject scans), not on the promoted subject path.
        // Mirrors the milestone-140 `waybill:umbrella-root` pattern above.
        if let Some(value) = c.extra_annotations.get("waybill:scala-version-source") {
            let value_str = match value {
                serde_json::Value::String(s) => s.clone(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            comp_props.push(json!({
                "name": "waybill:scala-version-source",
                "value": value_str,
            }));
        }
        // Milestone 216 — propagate `waybill:package-shape` when a
        // Gemfile-only Ruby application main-module is promoted to
        // `metadata.component`. Single-crate scans hit this path; the
        // multi-app split-mode scan emits via components[] and picks up
        // the property via the general extra_annotations wiring in
        // builder.rs. Mirrors the milestone-116/134/140/142 propagation
        // patterns above.
        if let Some(value) = c.extra_annotations.get("waybill:package-shape") {
            let value_str = match value {
                serde_json::Value::String(s) => s.clone(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            comp_props.push(json!({
                "name": "waybill:package-shape",
                "value": value_str,
            }));
        }
        // #995 (C19): the root component's CPE overflow list. The
        // `components[]` path emits this in builder.rs, but the root is
        // assembled here and never got it, so a CDX consumer saw only
        // `metadata.component.cpe` (the primary) while both SPDX
        // versions carried every candidate for the same package.
        // Alternate vendor spellings are the whole point of the field,
        // and the root is the component a matcher cares most about.
        // Same `> 1` condition and the same pipe-joined shape as
        // builder.rs, so the root is consistent with `components[]`.
        // Reconciling that shape with the SPDX array is deferred — see
        // #995, which records why.
        // #995 (C19): the root component's CPE overflow list.
        // JSON-array-in-string, matching `components[]` in builder.rs
        // and the convention #992 / #993 adopted.
        if c.cpes.len() > 1 {
            comp_props.push(json!({
                "name": "waybill:cpe-candidates",
                "value": serde_json::to_string(&c.cpes).unwrap_or_default(),
            }));
        }
        // #1430 — the second-vendor carrier grype reads, as in builder.rs.
        for cpe in crate::generate::cpe::secondary_cpes(c) {
            comp_props.push(json!({ "name": "syft:cpe23", "value": cpe }));
        }
        // Spec 1491 (T030, research R7) — an operator CPE's C212 belongs
        // beside it. SPDX emits a main-module subject's annotations with its
        // package; the promoted CycloneDX subject carries only what this
        // block copies, and a non-closure main module has no `components[]`
        // twin to carry it. Operator-sourced only: a closure subject's
        // nixpkgs C212 already reaches CycloneDX through its `components[]`
        // entry, and copying it here too would change every closure golden
        // for no consumer-visible gain (FR-016).
        if let (Some(value), Some(_)) = (
            c.extra_annotations.get(waybill_scan::scan_fs::package_db::nix::closure::identifiers::ANN_DECLARED_CPE),
            crate::generate::cpe_source::operator_surface(c),
        ) {
            comp_props.push(json!({
                "name": waybill_scan::scan_fs::package_db::nix::closure::identifiers::ANN_DECLARED_CPE,
                "value": value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string()),
            }));
        }
        metadata["component"]["properties"] = json!(comp_props);

        // Propagate the supplier so the parity Section A `cdx_supplier`
        // extractor matches the SPDX 2.3 `Package.supplier` derivation
        // (both come from the PURL namespace via `supplier_from_purl`).
        if let Some(supplier_name) = c.supplier.as_ref() {
            metadata["component"]["supplier"] = json!({
                "name": supplier_name,
            });
        }

        // Spec 1989 (#2065, research R4): the promoted subject's authors, as
        // `components[]` carries them (builder.rs, spec 1988).
        let authors = waybill_scan::scan_fs::package_db::authors::manifest_authors(&c.extra_annotations);
        if !authors.is_empty() {
            metadata["component"]["authors"] = json!(authors
                .iter()
                .map(|a| match &a.email {
                    Some(e) => json!({"name": a.name, "email": e}),
                    None => json!({"name": a.name}),
                })
                .collect::<Vec<_>>());
        }

        // The promoted subject keeps the references its `components[]` entry
        // would have carried; SPDX emits them on the main module's package
        // (parity A9). Identifier references below append to these.
        if !c.external_references.is_empty() {
            metadata["component"]["externalReferences"] = json!(c
                .external_references
                .iter()
                .map(|r| json!({ "type": r.ref_type, "url": r.url }))
                .collect::<Vec<_>>());
        }

        // Milestone 119 follow-up — propagate the main-module's typed
        // `licenses[]` (and `concluded_licenses[]`) onto the
        // metadata.component subject. When a supplement override is in
        // effect the supplement's declared licenses have already been
        // projected into the typed Vec by
        // `crate::supplement::conflict::resolve_component`; this
        // propagation makes them visible on the BOM subject regardless
        // of whether the main-module promoted to metadata.component
        // (single-member workspace) or stayed in components[]
        // (multi-member workspace).
        //
        // Absent supplement → the main-module's pre-existing typed
        // licenses (from Cargo.toml `license` field, etc.) propagate
        // exactly the same way; behavior is byte-identical when the
        // scanner had nothing AND no supplement was supplied (FR-013).
        let license_array = build_metadata_component_licenses(c, cyclonedx_version);
        if !license_array.is_empty() {
            metadata["component"]["licenses"] = json!(license_array);
        }

        // The subject's evidence, built as its `components[]` entry's is
        // (`builder.rs::build_components`): identity and occurrences, the
        // derived closure identity, then the CPE, identity-source and symbol
        // evidence.
        //
        // Milestone 133 US2.3 (FR-014) wrote it only when the main module had
        // occurrences, for parity D2. Spec 1968 (#1633) writes it always: a
        // root picked from several main modules is now `metadata.component`
        // only, and its `components[]` twin had carried the identity evidence
        // of a root with no occurrences (an npm or pip root recorded as `.`),
        // which a lone root never had either.
        //
        // Milestone 1377: the CPE's provenance only when the subject carries
        // its own CPE; a `--root-cpe` subject's CPE has no such source.
        let derived_identity = c
            .extra_annotations
            .get(waybill_scan::scan_fs::package_db::nix::closure::ecosystem_identity::ANN_ECOSYSTEM_IDENTITY)
            .and_then(|v| v.as_str())
            .map(|_| super::evidence::DerivedIdentity { concluded_value: c.purl.as_str() });
        let mut ev = super::evidence::build_evidence(&c.evidence, &c.occurrences, derived_identity);
        if metadata["component"]["cpe"].as_str() == c.cpes.first().map(|p| p.as_str()) {
            super::evidence::append_cpe_identity(&mut ev, c);
        }
        super::evidence::append_identity_source(&mut ev, c);
        super::evidence::append_symbol_evidence(&mut ev, c);
        super::evidence::append_pkg_config_name(&mut ev, c);
        if !ev.is_null() {
            metadata["component"]["evidence"] = ev;
        }
    }

    // Spec 1977 (#2050): the repository subject's declared licence, with its
    // licence file as the native `url` (C263) and, for a `LicenseRef`, its text.
    if let crate::generate::root_selector::ResolvedRootSubject::Repository(r) = &selection.subject {
        let mut licences = super::licenses::render_licenses(&r.licences, &[], cyclonedx_version);
        if let Some(path) = &r.licence_file {
            let mut sources = serde_json::Map::new();
            for expr in &r.licences {
                let mut source = serde_json::Map::new();
                source.insert("path".into(), json!(path));
                if let Some((id, text)) = &r.licence_text {
                    if id == expr.as_str() {
                        source.insert("text".into(), json!(text));
                    }
                }
                sources.insert(expr.as_str().to_string(), serde_json::Value::Object(source));
            }
            super::licenses::apply_licence_sources(&mut licences, &sources);
        }
        if !licences.is_empty() {
            metadata["component"]["licenses"] = json!(licences);
        }
    }

    if !lifecycles.is_empty() {
        metadata["lifecycles"] = json!(lifecycles);
    }

    // Milestone 073 — built-in identifiers ride
    // `metadata.component.externalReferences[]` per
    // `contracts/identifiers-annotation.md` C-1 CDX 1.6. Per-
    // scheme `type` mapping per research.md §2 (`vcs` for repo:/git:,
    // `distribution` for image:, `attestation` for attestation:).
    // Order: auto-detected first (per FR-009 / VR-008), then manual
    // in supply order. The Vec is already deduplicated and ordered
    // by `cli/scan_cmd.rs::resolve_identifiers`.
    let builtin_id_refs: Vec<serde_json::Value> = identifiers
        .iter()
        .filter_map(|id| match id.kind {
            crate::binding::identifiers::IdentifierKind::Builtin(b) => {
                let comment = id
                    .source_label
                    .clone()
                    .unwrap_or_else(|| "manual identifier flag".to_string());
                Some(json!({
                    "type": b.cdx_external_reference_type(),
                    "url": id.value.as_str(),
                    "comment": comment,
                }))
            }
            crate::binding::identifiers::IdentifierKind::UserDefined => None,
        })
        .collect();
    if !builtin_id_refs.is_empty() {
        let existing = metadata
            .get_mut("component")
            .and_then(|c| c.get_mut("externalReferences"))
            .and_then(|v| v.as_array_mut());
        match existing {
            Some(arr) => {
                for r in builtin_id_refs.iter() {
                    arr.push(r.clone());
                }
            }
            None => {
                if let Some(comp) = metadata.get_mut("component") {
                    comp["externalReferences"] = json!(builtin_id_refs);
                }
            }
        }
    }

    // Spec 2010 (#2073): a clean checkout's commit, on a subject that is not
    // the repository (whose package URL names the commit already), as the
    // `vcs` reference TheRock's submodules and git crates use.
    if let Some(location) = waybill_scan::scan_fs::repository::checkout_location_of(document_facts) {
        if let Some(comp) = metadata.get_mut("component").and_then(|c| c.as_object_mut()) {
            let entry = json!({"type": "vcs", "url": location, "comment": "the commit scanned"});
            match comp.get_mut("externalReferences").and_then(|v| v.as_array_mut()) {
                Some(arr) => arr.push(entry),
                None => {
                    comp.insert("externalReferences".to_string(), json!([entry]));
                }
            }
        }
    }

    // Milestone 073 — user-defined identifiers ride a single
    // `metadata.properties[]` entry under `waybill:identifiers`
    // per `contracts/identifiers-annotation.md` C-2 CDX 1.6.
    // The value is a JSON-encoded array sorted lex by `(scheme, value)`
    // for determinism (FR-009 / contract C-4). Emit ONLY when the
    // user-defined entry set is non-empty per VR-007 — preserves
    // cross-format byte-identity for non-user-defined-namespace scans.
    let user_defined_payload: Vec<serde_json::Value> = {
        let mut entries: Vec<&crate::binding::identifiers::Identifier> = identifiers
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
        let json_str = serde_json::to_string(&user_defined_payload)
            .unwrap_or_else(|_| "[]".to_string());
        if let Some(props) = metadata.get_mut("properties").and_then(|v| v.as_array_mut())
        {
            props.push(json!({
                "name": "waybill:identifiers",
                "value": json_str,
            }));
        }
    }

    // Milestone 072 / T010 — standards-native cross-document reference
    // to the source-tier SBOM per
    // `contracts/source-document-binding-annotation.md` C-2 CDX 1.6.
    // `type: "bom"` is the CDX 1.6 native cross-document semantic.
    if let Some(id) = source_document_binding {
        let mut ref_obj = json!({
            "type": "bom",
            "comment": "source-tier SBOM that produced this build/deployment",
            "hashes": [{ "alg": "SHA-256", "content": id.sha256.clone() }],
        });
        // The URL field is mandatory in CDX 1.6's
        // externalReferences[]. We use the IRI when available;
        // otherwise fall back to a content-addressed `urn:sha256:`
        // pseudo-IRI so consumers without the source SBOM file can
        // still reference it by content hash.
        let url = id
            .iri
            .clone()
            .unwrap_or_else(|| format!("urn:sha256:{}", id.sha256));
        ref_obj["url"] = json!(url);
        let existing = metadata
            .get_mut("component")
            .and_then(|c| c.get_mut("externalReferences"))
            .and_then(|v| v.as_array_mut());
        match existing {
            Some(arr) => arr.push(ref_obj),
            None => {
                if let Some(comp) = metadata.get_mut("component") {
                    comp["externalReferences"] = json!([ref_obj]);
                }
            }
        }
    }

    metadata
}

/// Render the BOM subject's licenses.
///
/// Delegates to the shared renderer (issue #954 follow-up). This used to be a
/// separate, lighter implementation, and it drifted: a compound expression came
/// out as `license.name` here and as split-per-operand entries in
/// `build_components`, so the same declared value had two shapes in one document.
fn build_metadata_component_licenses(
    c: &ResolvedComponent,
    version: super::CycloneDxVersion,
) -> Vec<serde_json::Value> {
    let mut licences = super::licenses::render_licenses(&c.licenses, &c.concluded_licenses, version);
    // Spec 1979 (#2056): a subject's licence read from its licence file
    // carries the file as `url`, as a `components[]` entry's does (spec 1713).
    // A Go module that is the document's subject is the first such subject.
    if let Some(sources) = c
        .extra_annotations
        .get(waybill_scan::scan_fs::package_db::licence_files::LICENCE_SOURCES_KEY)
        .and_then(|v| v.as_object())
    {
        super::licenses::apply_licence_sources(&mut licences, sources);
    }
    licences
}

/// Spec 1989 (#1922, research R6): an `Organization` creator as a CycloneDX
/// `organizationalEntity`: its name, a URL in `url[]`, an email as a
/// `contact`.
fn organizational_entity(creator: &crate::binding::user_metadata::Creator) -> serde_json::Value {
    let c = creator.contact();
    let mut entity = json!({ "name": c.name });
    if let Some(url) = c.url {
        entity["url"] = json!([url]);
    }
    if let Some(email) = c.email {
        entity["contact"] = json!([{ "email": email }]);
    }
    entity
}

/// Per research §1, CDX 1.6 `bom.annotations[]` is the
/// standards-native landing slot. The `subjects[]` entry points at
/// the root component's bom-ref to satisfy the CDX 1.6 schema's
/// `subjects: required, uniqueItems` contract.
///
/// Each entry has shape `{subjects, annotator: <oneOf>, timestamp,
/// text}` per research §1's audit; the `annotator` field's `oneOf`
/// choice is selected by the creator's Type:
/// - `Tool` → `annotator.component = { type: "application", name }`
/// - `Organization` → `annotator.organization = { name }`
/// - `Person` → `annotator.individual = { name }`
pub fn build_user_annotations(
    user_metadata: &crate::binding::user_metadata::UserMetadata,
    root_bom_ref: &str,
    timestamp: &str,
) -> Vec<serde_json::Value> {
    use crate::binding::user_metadata::CreatorKind;
    let mut out: Vec<serde_json::Value> = Vec::new();

    // 1) --metadata-comment: annotator.organization.name = "waybill contributors"
    if let Some(comment) = &user_metadata.metadata_comment {
        out.push(json!({
            "subjects": [root_bom_ref],
            "annotator": { "organization": { "name": "waybill contributors" } },
            "timestamp": timestamp,
            "text": comment,
        }));
    }

    // 2) Multi-Organization edge case: 2nd+ Organization creators
    //    route to bom.annotations[] per research §1 + §2.
    let mut org_seen = false;
    for creator in &user_metadata.creators {
        if matches!(creator.kind, CreatorKind::Organization) {
            if !org_seen {
                org_seen = true;
                continue;
            }
            out.push(json!({
                "subjects": [root_bom_ref],
                "annotator": { "organization": organizational_entity(creator) },
                "timestamp": timestamp,
                "text": "creator",
            }));
        }
    }

    // 3) --annotator + --annotation-comment pairs.
    for ann in &user_metadata.annotations {
        let annotator_obj = match ann.annotator.kind {
            CreatorKind::Tool => json!({
                "component": { "type": "application", "name": ann.annotator.name }
            }),
            CreatorKind::Organization => json!({
                "organization": { "name": ann.annotator.name }
            }),
            CreatorKind::Person => json!({
                "individual": { "name": ann.annotator.name }
            }),
        };
        out.push(json!({
            "subjects": [root_bom_ref],
            "annotator": annotator_obj,
            "timestamp": timestamp,
            "text": ann.comment,
        }));
    }

    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1723: a fact set holding one value, for a test's `MetadataExtras`.
    fn facts_with<T: Send + Sync + 'static>(
        decl: &'static waybill_scan::scan_fs::catalog::facts::DocumentFact<T>,
        value: T,
    ) -> waybill_scan::scan_fs::catalog::facts::DocumentFacts {
        let mut facts = waybill_scan::scan_fs::catalog::facts::DocumentFacts::default();
        facts.insert(decl, value);
        facts
    }

    /// #993 (C23): the attach-failures subkeys must carry the failed
    /// probe NAMES as JSON-array-in-string, not a count. A count is
    /// information a consumer cannot recover. The empty case is
    /// symmetric across formats and already covered by the parity
    /// goldens; this locks the NON-EMPTY case, which no fixture
    /// exercises because the corpus is scan-mode.
    #[test]
    fn trace_integrity_attach_failures_carry_names_not_counts() {
        let integ = TraceIntegrity {
            uprobe_attach_failures: vec!["libssl.so:SSL_write".to_string()],
            kprobe_attach_failures: vec!["sys_connect".to_string(), "sys_accept".to_string()],
            ..TraceIntegrity::default()
        };
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &integ,
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        let prop = |name: &str| -> String {
            meta["properties"]
                .as_array()
                .expect("properties array")
                .iter()
                .find(|p| p["name"] == name)
                .unwrap_or_else(|| panic!("missing property {name}"))["value"]
                .as_str()
                .expect("property value is a string")
                .to_string()
        };
        assert_eq!(
            prop("waybill:trace-integrity-uprobe-attach-failures"),
            r#"["libssl.so:SSL_write"]"#,
        );
        assert_eq!(
            prop("waybill:trace-integrity-kprobe-attach-failures"),
            r#"["sys_connect","sys_accept"]"#,
        );
    }

    /// #992 (C22): JSON-array-in-string, matching the SPDX twins and
    /// the shared convention for list-valued properties.
    #[test]
    fn os_release_missing_fields_is_json_array_in_string() {
        let integ = TraceIntegrity::default();
        let mut facts = waybill_scan::scan_fs::catalog::facts::DocumentFacts::default();
        facts.insert(&waybill_scan::scan_fs::os_release::MISSING_FIELDS_DOC, vec!["ID".to_string(), "VERSION_ID".to_string()]);
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &integ,
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras { document_facts: Some(&facts), ..Default::default() },
        );
        let value = meta["properties"]
            .as_array()
            .expect("properties array")
            .iter()
            .find(|p| p["name"] == "waybill:os-release-missing-fields")
            .expect("C22 property present")["value"]
            .as_str()
            .expect("string value")
            .to_string();
        assert_eq!(value, r#"["ID","VERSION_ID"]"#);
    }

    #[test]
    fn metadata_has_required_fields() {
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );

        assert!(meta["timestamp"].is_string());
        assert_eq!(meta["tools"]["components"][0]["name"], "waybill");
        assert_eq!(meta["component"]["name"], "myapp");
        assert_eq!(meta["component"]["version"], "0.1.0");
        assert_eq!(
            meta["properties"][0]["name"],
            "waybill:generation-context"
        );
        assert_eq!(
            meta["properties"][0]["value"],
            "build-time-trace"
        );
    }

    // --- sbomqs score lift: metadata completeness (Fixes 3-6) ------------

    #[test]
    fn metadata_includes_authors_for_sbom_authors_score() {
        let meta =
            build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        let authors = meta["authors"].as_array().expect("authors must be array");
        assert!(!authors.is_empty(), "authors must be non-empty");
        assert!(authors[0]["name"].is_string());
    }

    #[test]
    fn metadata_includes_supplier_for_sbom_supplier_score() {
        let meta =
            build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        assert!(
            meta["supplier"]["name"].is_string(),
            "supplier.name must be present as a string"
        );
    }

    #[test]
    fn metadata_includes_cc0_data_license() {
        // sbomqs sbom_data_license scores the SBOM's own license. SPDX
        // convention is CC0-1.0 so SBOM content is free to redistribute.
        let meta =
            build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        let licenses = meta["licenses"].as_array().expect("licenses must be array");
        assert!(!licenses.is_empty());
        assert_eq!(licenses[0]["license"]["id"], "CC0-1.0");
    }

    #[test]
    fn metadata_component_has_synthetic_purl() {
        // sbomqs flags metadata.component as invalid without a purl.
        // Waybill synthesizes pkg:generic/<name>@<version>.
        let meta =
            build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        assert_eq!(meta["component"]["purl"], "pkg:generic/myapp@0.1.0");
    }

    #[test]
    fn a_synthetic_subject_carries_no_cpe() {
        // #1402 — no `waybill`-vendor placeholder; the field is absent.
        let meta =
            build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        assert!(meta["component"].get("cpe").is_none(), "{}", meta["component"]);
    }

    #[test]
    fn metadata_component_purl_encodes_special_chars() {
        // Ensure target names / versions with special chars are
        // percent-encoded via encode_purl_segment.
        let meta = build_metadata(
            MetadataSubject {
                target_name: "my app with spaces",
                target_version: "1.0+build-1",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        let purl = meta["component"]["purl"].as_str().unwrap();
        assert!(
            purl.starts_with("pkg:generic/"),
            "purl must start with pkg:generic/, got {purl}"
        );
        // The `+` in `1.0+build-1` must be encoded.
        assert!(
            purl.contains("%20") || purl.contains("%2B") || !purl.contains(' '),
            "special chars must be encoded: {purl}"
        );
    }

    #[test]
    fn metadata_bom_ref_format() {
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        assert_eq!(meta["component"]["bom-ref"], "myapp@0.1.0");
    }

    // =====================================================================
    // Milestone 160 (T037/T038): doc-scope C110/C111 emission behavior
    // =====================================================================

    #[test]
    fn t037_c110_emitted_when_coverage_present() {
        // SC-005: doc-scope C110 present iff `go_transitive_coverage` is Some.
        use waybill_scan::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage;
        let coverage = GoTransitiveCoverage::Complete;
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                document_facts: Some(&facts_with(&waybill_scan::scan_fs::package_db::golang::graph_resolver::TRANSITIVE_COVERAGE_DOC, coverage.clone())),
                ..Default::default()
            },
        );
        let props = meta["properties"].as_array().expect("properties array");
        let c110 = props.iter().find(|p| p["name"] == "waybill:go-transitive-coverage");
        assert!(c110.is_some(), "T037: C110 must be present when coverage is Some");
        assert_eq!(c110.unwrap()["value"], "complete");
        // C111 absent on Complete variant (Q1: reason is None).
        let c111 = props.iter().find(|p| p["name"] == "waybill:go-transitive-coverage-reason");
        assert!(c111.is_none(), "T037: C111 must be absent on Complete");
    }

    #[test]
    fn t037_c110_absent_when_coverage_none() {
        // SC-003 byte-identity guard: no Go scan → no C110/C111.
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        let props = meta["properties"].as_array().expect("properties array");
        assert!(
            props.iter().all(|p| p["name"] != "waybill:go-transitive-coverage"),
            "SC-003: C110 must be absent on Go-free scans"
        );
        assert!(
            props.iter().all(|p| p["name"] != "waybill:go-transitive-coverage-reason"),
            "SC-003: C111 must be absent on Go-free scans"
        );
    }

    #[test]
    fn t038_c111_present_on_partial_coverage() {
        // FR-005: reason accompanies C110 iff value != Complete.
        use waybill_scan::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage;
        let coverage = GoTransitiveCoverage::Partial(
            "proxy-fetch-degraded: 45 of 300 modules unresolved".to_string(),
        );
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                document_facts: Some(&facts_with(&waybill_scan::scan_fs::package_db::golang::graph_resolver::TRANSITIVE_COVERAGE_DOC, coverage.clone())),
                ..Default::default()
            },
        );
        let props = meta["properties"].as_array().expect("properties array");
        let c110 = props.iter().find(|p| p["name"] == "waybill:go-transitive-coverage");
        assert_eq!(c110.expect("C110 present").as_object().unwrap()["value"], "partial");
        let c111 = props.iter().find(|p| p["name"] == "waybill:go-transitive-coverage-reason");
        assert_eq!(
            c111.expect("C111 present").as_object().unwrap()["value"],
            "proxy-fetch-degraded: 45 of 300 modules unresolved"
        );
    }

    #[test]
    fn t038_c111_present_on_unknown_coverage() {
        // FR-005: Unknown variant emits reason too.
        use waybill_scan::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage;
        let coverage = GoTransitiveCoverage::Unknown(
            "offline-mode: transitive edges from proxy fetches unavailable".to_string(),
        );
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                document_facts: Some(&facts_with(&waybill_scan::scan_fs::package_db::golang::graph_resolver::TRANSITIVE_COVERAGE_DOC, coverage.clone())),
                ..Default::default()
            },
        );
        let props = meta["properties"].as_array().expect("properties array");
        let c110 = props.iter().find(|p| p["name"] == "waybill:go-transitive-coverage");
        assert_eq!(c110.expect("C110 present").as_object().unwrap()["value"], "unknown");
        let c111 = props.iter().find(|p| p["name"] == "waybill:go-transitive-coverage-reason");
        assert!(
            c111.expect("C111 present").as_object().unwrap()["value"]
                .as_str().unwrap()
                .starts_with("offline-mode:"),
            "T038: Unknown reason must retain offline-mode: prefix"
        );
    }

    // =====================================================================
    // Milestone 161 (T047/T048/T049): doc-scope C112 emission behavior
    // =====================================================================

    #[test]
    fn t047_c112_emitted_when_workspace_mode_detected() {
        // SC-004: doc-scope C112 present iff `go_workspace_mode` is Some
        // and variant is `Detected`. Value follows the C112 wire vocab.
        use waybill_scan::scan_fs::package_db::golang::gowork::WorkspaceMode;
        let mode = WorkspaceMode::Detected { use_count: 5 };
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                document_facts: Some(&facts_with(&waybill_scan::scan_fs::package_db::golang::gowork::WORKSPACE_MODE_DOC, mode.clone())),
                ..Default::default()
            },
        );
        let props = meta["properties"].as_array().expect("properties array");
        let c112 = props.iter().find(|p| p["name"] == "waybill:go-workspace-mode");
        assert!(c112.is_some(), "T047: C112 must be present when workspace_mode is Detected");
        assert_eq!(c112.unwrap()["value"], "detected: 5 use-modules");
    }

    #[test]
    fn t048_c112_absent_when_workspace_mode_absent() {
        // SC-003 byte-identity guard: no go.work file → no C112.
        // Even when `go_workspace_mode` is Some(Absent), the annotation
        // must be absent to preserve byte-identity on non-workspace scans.
        use waybill_scan::scan_fs::package_db::golang::gowork::WorkspaceMode;
        let mode = WorkspaceMode::Absent;
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                document_facts: Some(&facts_with(&waybill_scan::scan_fs::package_db::golang::gowork::WORKSPACE_MODE_DOC, mode.clone())),
                ..Default::default()
            },
        );
        let props = meta["properties"].as_array().expect("properties array");
        assert!(
            props.iter().all(|p| p["name"] != "waybill:go-workspace-mode"),
            "SC-003: C112 must be absent when WorkspaceMode is Absent"
        );
    }

    #[test]
    fn t048_c112_absent_when_workspace_mode_none() {
        // Complementary: None workspace mode also emits no C112.
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        let props = meta["properties"].as_array().expect("properties array");
        assert!(
            props.iter().all(|p| p["name"] != "waybill:go-workspace-mode"),
            "SC-003: C112 must be absent when go_workspace_mode is None"
        );
    }

    #[test]
    fn t049_c112_malformed_variant_emits_reason() {
        // FR-004: Malformed variant emits `malformed: <reason>` value.
        use waybill_scan::scan_fs::package_db::golang::gowork::WorkspaceMode;
        let mode = WorkspaceMode::Malformed {
            reason: "missing-use-close-paren".to_string(),
        };
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                document_facts: Some(&facts_with(&waybill_scan::scan_fs::package_db::golang::gowork::WORKSPACE_MODE_DOC, mode.clone())),
                ..Default::default()
            },
        );
        let props = meta["properties"].as_array().expect("properties array");
        let c112 = props.iter().find(|p| p["name"] == "waybill:go-workspace-mode");
        assert_eq!(
            c112.expect("C112 present").as_object().unwrap()["value"],
            "malformed: missing-use-close-paren",
        );
    }

    #[test]
    fn metadata_context_varies_per_variant() {
        let fs = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        assert_eq!(fs["properties"][0]["value"], "filesystem-scan");

        let img = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "1.0",
                context: GenerationContext::ContainerImageScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        assert_eq!(img["properties"][0]["value"], "container-image-scan");
    }

    #[test]
    fn metadata_omits_lifecycles_when_no_tiers_present() {
        // A component without a sbom_tier value contributes nothing.
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        assert!(meta.get("lifecycles").is_none());
    }

    #[test]
    fn metadata_aggregates_lifecycles_from_component_tiers() {
        use waybill_common::resolution::{
            ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
        };
        use waybill_common::types::purl::Purl;

        let mk = |purl: &str, tier: &str| ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            purl: Purl::new(purl).expect("valid purl"),
            name: "x".to_string(),
            version: "1.0".to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                source_connection_ids: vec![],
                source_file_paths: vec![],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
            hashes: vec![],
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            sbom_tier: Some(tier.parse().unwrap()),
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
        };

        let components = vec![
            mk("pkg:deb/debian/jq@1.6", "deployed"),
            mk("pkg:pypi/requests@2.31.0", "source"),
            mk("pkg:npm/foo@1.0.0", "design"),
            // Duplicate tier should collapse.
            mk("pkg:apk/alpine/musl@1.2.4-r2", "deployed"),
        ];

        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::ContainerImageScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                components: &components,
                ..Default::default()
            },
        );

        let lifecycles = meta["lifecycles"]
            .as_array()
            .expect("lifecycles array");
        let phases: Vec<&str> = lifecycles
            .iter()
            .map(|p| p["phase"].as_str().unwrap())
            .collect();

        // Sorted alphabetically, duplicates collapsed.
        assert_eq!(phases, vec!["design", "operations", "pre-build"]);
    }

    #[test]
    /// Spec 1954: an unknown tier can no longer be built, so this uses `image`,
    /// a real tier with no lifecycle phase.
    fn metadata_tier_without_a_phase_is_dropped_from_lifecycles() {
        use waybill_common::resolution::{
            ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
        };
        use waybill_common::types::purl::Purl;

        let c = ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            purl: Purl::new("pkg:generic/weird@1.0").expect("valid purl"),
            name: "weird".to_string(),
            version: "1.0".to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                source_connection_ids: vec![],
                source_file_paths: vec![],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
            hashes: vec![],
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Image),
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
        };

        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::BuildTimeTrace,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                components: std::slice::from_ref(&c),
                ..Default::default()
            },
        );
        assert!(
            meta.get("lifecycles").is_none(),
            "a tier with no phase should not produce a lifecycle entry"
        );
    }

    // -------- Milestone 073 — source identifier emission --------

    #[test]
    fn metadata_emits_builtin_identifier_in_external_references() {
        use crate::binding::identifiers::Identifier;
        let auto = {
            let mut id = Identifier::parse("repo:git@github.com:foo/bar.git").unwrap();
            id.source_label = Some("auto-detected from git remote `origin`".to_string());
            id
        };
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                identifiers: std::slice::from_ref(&auto),
                ..Default::default()
            },
        );
        let refs = meta["component"]["externalReferences"]
            .as_array()
            .expect("externalReferences emitted");
        let vcs_entry = refs
            .iter()
            .find(|r| r.get("type").and_then(|v| v.as_str()) == Some("vcs"))
            .expect("vcs entry present");
        assert_eq!(
            vcs_entry["url"].as_str(),
            Some("git@github.com:foo/bar.git")
        );
        assert_eq!(
            vcs_entry["comment"].as_str(),
            Some("auto-detected from git remote `origin`")
        );
    }

    #[test]
    fn metadata_emits_user_defined_identifier_in_properties() {
        use crate::binding::identifiers::Identifier;
        let m1 = Identifier::parse("acme_corp_id:abc123").unwrap();
        let m2 = Identifier::parse("internal_ticket:PROJ-456").unwrap();
        let ids = vec![m1, m2];
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras {
                identifiers: &ids,
                ..Default::default()
            },
        );
        let props = meta["properties"].as_array().expect("properties");
        let entry = props
            .iter()
            .find(|p| p.get("name").and_then(|v| v.as_str()) == Some("waybill:identifiers"))
            .expect("waybill:identifiers entry present");
        let value_str = entry["value"].as_str().unwrap();
        let parsed: serde_json::Value =
            serde_json::from_str(value_str).expect("value is JSON-encoded array");
        let arr = parsed.as_array().expect("array");
        assert_eq!(arr.len(), 2);
        // Sorted lex by (scheme, value): acme_corp_id < internal_ticket.
        assert_eq!(arr[0]["scheme"].as_str(), Some("acme_corp_id"));
        assert_eq!(arr[1]["scheme"].as_str(), Some("internal_ticket"));
    }

    #[test]
    fn metadata_omits_user_defined_property_when_set_is_empty() {
        let meta = build_metadata(
            MetadataSubject {
                target_name: "myapp",
                target_version: "0.1.0",
                context: GenerationContext::FilesystemScan,
                integrity: &TraceIntegrity::default(),
                root_override: &RootComponentOverride::default(),
                user_metadata: &crate::binding::user_metadata::UserMetadata::default(),
                graph_completeness: &crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete(),
            },
            MetadataExtras::default(),
        );
        let props = meta["properties"].as_array().expect("properties");
        let found = props
            .iter()
            .any(|p| p.get("name").and_then(|v| v.as_str()) == Some("waybill:identifiers"));
        assert!(!found, "annotation must be absent when no user-defined identifiers");
    }
}