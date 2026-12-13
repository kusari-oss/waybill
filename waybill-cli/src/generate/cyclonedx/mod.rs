//! CycloneDX JSON serializer: 1.6 by default, 1.7 on request (spec 1708).
//!
//! Existing build logic lives in the per-section modules
//! ([`builder`], [`metadata`], [`evidence`], [`compositions`],
//! [`dependencies`], [`vex`]) — milestone 010 left that code
//! untouched. [`CycloneDxJsonSerializer`] wraps those helpers behind
//! the shared [`super::SbomSerializer`] trait so the CLI can dispatch
//! to it alongside SPDX and future formats, without changing the
//! output bytes (FR-022 / SC-006).

mod licenses;
pub mod builder;
pub mod compositions;
pub mod dependencies;
pub mod evidence;
pub mod metadata;
pub mod pedigree;
pub mod serializer;
pub mod services;
pub mod vex;

use std::path::PathBuf;

use anyhow::Context;

use super::{EmittedArtifact, OutputConfig, SbomSerializer, ScanArtifacts};
use builder::{CycloneDxBuilder, CycloneDxConfig};

/// The CycloneDX specification version a document is written as (spec
/// 1708). 1.6 is the default; 1.7 is emitted on request. Every document
/// waybill writes is valid as either (`specs/1708-cyclonedx-1-7/
/// measurements/probe.md`), so only `specVersion` depends on it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum CycloneDxVersion {
    #[default]
    #[value(name = "1.6")]
    V1_6,
    #[value(name = "1.7")]
    V1_7,
}

impl CycloneDxVersion {
    /// The document's `specVersion`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::V1_6 => "1.6",
            Self::V1_7 => "1.7",
        }
    }
}


/// CycloneDX JSON serializer (spec version from `ScanArtifacts::cyclonedx_version`).
///
/// Delegates unchanged to [`CycloneDxBuilder`] and
/// `serde_json::to_string_pretty`; byte-for-byte identical to
/// pre-milestone-010 output for the same inputs (the inherently
/// volatile `serialNumber` and `metadata.timestamp` fields remain
/// generated internally, so cross-run byte-identity requires
/// normalization — see `tests/cdx_regression.rs`).
pub struct CycloneDxJsonSerializer;

impl SbomSerializer for CycloneDxJsonSerializer {
    fn id(&self) -> &'static str {
        "cyclonedx-json"
    }

    fn default_filename(&self) -> &'static str {
        "waybill.cdx.json"
    }

    fn serialize(
        &self,
        scan: &ScanArtifacts<'_>,
        _cfg: &OutputConfig,
    ) -> anyhow::Result<Vec<EmittedArtifact>> {
        let cdx_config = CycloneDxConfig {
            include_hashes: scan.include_hashes,
            scan_target_kind: scan.scan_target_kind,
            include_source_files: scan.include_source_files,
            scan_roots: scan.scan_roots.clone(),
            generation_context: scan.generation_context.clone(),
            include_dev: scan.include_dev,
            // Milestone 221 US4 — propagate operator-supplied SBOM
            // version through to `metadata.version`. None ⇒
            // pre-m221 hardcoded 1 (FR-009 byte-identity).
            sbom_version: scan.sbom_version,
            enrichment_degraded: scan.enrichment_degraded.map(str::to_string),
            version: scan.cyclonedx_version,
            bsi: scan.profile == Some(crate::generate::bsi::Profile::BsiTr03183),
        };
        let builder = CycloneDxBuilder::new(cdx_config)
            .with_os_release_missing_fields(scan.os_release_missing_fields.to_vec())
            // Milestone 160 (T034/T035) — propagate the doc-scope
            // Go-transitive coverage signal from ScanArtifacts into
            // the builder for the C110/C111 metadata properties.
            .with_go_transitive_coverage(scan.go_transitive_coverage.cloned())
            // Milestone 172 — propagate the doc-scope Go step-5 fallback
            // count from ScanArtifacts into the builder for the C117
            // `waybill:go-transitive-fallback-count` metadata property.
            .with_go_transitive_fallback_count(scan.go_transitive_fallback_count)
            .with_unresolved_declared_dep_count(scan.unresolved_declared_dep_count)
            .with_document_facts(scan.document_facts.clone())
            .with_pants_resolve_summary(scan.pants_resolve_summary.clone())
            .with_resolve_identity(scan.resolve_identity.clone())
            .with_haskell_parse_summary(scan.haskell_parse_summary.clone())
            // Milestone 173 — propagate the doc-scope Go cache-warming
            // outcome from ScanArtifacts into the builder for the
            // C118 (mode) + C119 (failed) metadata properties.
            .with_go_cache_warming(scan.go_cache_warming.cloned())
            // Milestone 161 (T043) — propagate the doc-scope
            // Go-workspace-mode signal from ScanArtifacts into the
            // builder for the C112 metadata property.
            .with_go_workspace_mode(scan.go_workspace_mode.cloned())
            // Milestone 217 (waybill#631) — propagate the doc-scope
            // Go-toolchain-detected signal from ScanArtifacts into the
            // builder for the C136 `waybill:go-toolchain-detected`
            // metadata property.
            .with_go_toolchains_detected(scan.go_toolchains_detected.map(|s| s.to_vec()))
            // Milestone 218 (waybill#633) — propagate the cross-ecosystem
            // edges report from ScanArtifacts into the builder for the
            // C137/C138 per-edge annotations (emitted by dependencies.rs)
            // + C139 doc-scope unresolved annotation (emitted by
            // metadata.rs).
            .with_cross_ecosystem_edges_report(scan.cross_ecosystem_edges_report.cloned())
            // Milestone 204 (#554) — propagate the doc-scope helm
            // image-extraction-mode signal from ScanArtifacts into the
            // builder for the C123
            // `waybill:image-extraction-completeness` metadata property.
            .with_nixpkgs_security_summary(scan.nixpkgs_security_summary.cloned())
            .with_nix_closure_summary(scan.nix_closure_summary.cloned())
            .with_helm_extraction_mode(scan.helm_extraction_mode.copied())
            // Milestone 235 US4 — propagate the doc-scope
            // Gradle-resolution-tier signal from ScanArtifacts for the
            // C146 `waybill:gradle-resolution-tier` metadata property.
            .with_gradle_scan_summary(scan.gradle_scan_summary.cloned())
            // Milestone 665 T021 — propagate the operator's
            // `--no-binary-scan=<MODE>` choice from ScanArtifacts to the
            // builder for the C-row `waybill:binary-scan-suppressed=<mode>`
            // metadata property.
            .with_no_binary_scan_mode(scan.no_binary_scan_mode)
            // Milestone 206 (#440) — propagate the doc-scope
            // image-source signal from ScanArtifacts for the C124
            // metadata property.
            .with_image_source(scan.image_source.copied())
            // Milestone 072 / T010 — propagate the source-tier SBOM
            // identifier so the metadata builder can emit the
            // standards-native `externalReferences[type:bom]` row.
            .with_source_document_binding(scan.source_document_binding.cloned())
            // Milestone 073 — propagate identifiers (built-in +
            // user-defined). Built-in identifiers ride
            // `metadata.component.externalReferences[]` per scheme;
            // user-defined identifiers ride a single
            // `metadata.properties[]` entry under
            // `waybill:identifiers`. The Vec is already
            // deduplicated and ordered by the resolution pipeline.
            .with_identifiers(scan.identifiers.to_vec())
            // Milestone 076 — propagate per-component user-defined
            // identifiers from `--component-id <PURL>=<scheme>:<value>`
            // flags. Matched against `components[].purl` byte-equally
            // and appended as additional `properties[]` entries per
            // research §2.
            .with_component_identifiers(scan.component_identifiers.to_vec())
            // Milestone 077 — propagate operator-supplied overrides
            // for the root component's name + version. When active,
            // replaces the auto-derived metadata.component identity
            // and drops manifest-derived main-module components from
            // the emitted components[] array (clean replacement).
            .with_root_override(scan.root_override.clone())
            // Milestone 149 (issue #151) — propagate the new
            // `--preserve-manifest-main-module` flag to the helper that
            // consolidates the drop logic across all three emitters.
            .with_preserve_manifest_main_module(scan.preserve_manifest_main_module)
            // Milestone 080 — propagate user-supplied SBOM metadata
            // (`--creator`, `--annotator`/`--annotation-comment`,
            // `--metadata-comment`, `--scan-target-name`,
            // `--metadata-file`). The CDX builder routes each entry
            // to its standards-native landing slot (research §2 +
            // contracts/user-sbom-metadata.md) — `Tool` to
            // `metadata.tools.components[]`, `Organization` to
            // `metadata.manufacturer`, `Person` to `metadata.authors[]`,
            // `--metadata-comment` and `--annotator`/`--annotation-comment`
            // pairs to `bom.annotations[]`, `--scan-target-name` to
            // `metadata.component.name`. SPDX 2.3 + SPDX 3 read
            // `scan.user_metadata` directly off `ScanArtifacts`; the CDX
            // builder mirrors that data into its own field so the
            // existing `build_metadata` / `build_user_annotations`
            // call sites (which were already wired to read
            // `self.user_metadata`) get populated values.
            .with_user_metadata(scan.user_metadata.clone())
            // Milestone 081 — propagate the operator-asserted CISA
            // SBOM Type override from `--sbom-type <type>`. When set,
            // CDX `metadata.lifecycles[]` collapses to a single-
            // element array via the equivalence table; per-component
            // `waybill:sbom-tier` annotations preserve auto-detected
            // values per research §4.
            .with_sbom_type_override(scan.sbom_type_override)
            // Milestone 133 US3 — file-tier walker diagnostic counters.
            .with_file_inventory_stats(scan.file_inventory_stats.cloned())
            .with_nixpkgs_haskell_degraded(scan.nixpkgs_haskell_degraded.map(str::to_string))
            .with_nixpkgs_haskell_resolution(
                scan.nixpkgs_haskell_resolution.map(str::to_string),
            )
            .with_scope_exemptions(scan.scope_exemptions.map(str::to_string))
            .with_nixpkgs_haskell_closure(
                scan.nixpkgs_haskell_closure.map(str::to_string),
            )
            // Milestone 1034 (#971 part A) — the opt-in `nix eval` tier.
            .with_nix_eval_tier(scan.nix_eval_tier.map(str::to_string))
            .with_nix_eval_degraded(scan.nix_eval_degraded.map(str::to_string))
            .with_nix_closure_degraded(scan.nix_closure_degraded.map(str::to_string))
            .with_git_submodule_coverage(scan.git_submodule_coverage.map(str::to_string))
            .with_binary_test_inputs_skipped(scan.binary_test_inputs_skipped)
            .with_installed_library_coverage(scan.installed_library_coverage.map(str::to_string))
            .with_test_scope_coverage(scan.test_scope_coverage.map(str::to_string))
            .with_bundled_source_trees(scan.bundled_source_trees.map(str::to_string))
            .with_archives_not_opened(scan.archives_not_opened.map(str::to_string))
            .with_licence_coverage(scan.licence_coverage.map(str::to_string))
            .with_cataloger_failures(scan.cataloger_failures.to_vec())
            .with_catalogers_selected(scan.catalogers_selected.map(str::to_string))
            .with_declared_downloads(scan.declared_downloads.map(str::to_string))
            .with_cmake_fetch_coverage(scan.cmake_fetch_coverage.map(str::to_string))
            .with_cmake_build_tree_coverage(scan.cmake_build_tree_coverage.map(str::to_string))
            .with_cmake_find_coverage(scan.cmake_find_coverage.map(str::to_string))
            .with_python_owned_binaries(scan.python_owned_binaries.map(str::to_string))
            .with_closure_ecosystem_identity(
                scan.closure_ecosystem_identity.map(str::to_string),
            )
            .with_cpe_coverage(scan.cpe_coverage.map(str::to_string))
            .with_closure_graph_admission(scan.closure_graph_admission.map(str::to_string))
            .with_nix_evaluation_policy(scan.nix_evaluation_policy.map(str::to_string))
            .with_ghc_boot_libraries(scan.ghc_boot_libraries.map(str::to_string))
            .with_compiler_advisory_identity(scan.compiler_advisory_identity.map(str::to_string))
            .with_nix_closure_contents(
                scan.nix_closure_contents.map(str::to_string),
                scan.nix_closure_contents_unread,
            )
            .with_go_mod_why(scan.go_mod_why)
            .with_deps_dev_online(scan.deps_dev_online)
            .with_vex_statements(crate::generate::openvex::vex_statements(scan))
            .with_nix_eval_system(scan.nix_eval_system.map(str::to_string))
            // Milestone 133 US4 — propagate `--file-inventory` mode
            // label so `metadata.properties[]` carries the
            // `waybill:file-inventory-mode = "full"` override marker
            // when the operator opted into the dedupe bypass.
            .with_file_inventory_mode(scan.file_inventory_mode.map(String::from))
            // Milestone 671 (C156) — propagate the parsed
            // `--file-inventory-source-shapes` restriction so the
            // metadata builder can emit
            // `waybill:file-inventory-source-shapes-active` when the
            // mode is `source-tree`.
            .with_file_inventory_source_shapes(
                scan.file_inventory_source_shapes.clone(),
            )
            // Milestone 134 — document-scope divergent-PURL summary.
            // `None` when no collisions were detected (FR-009 — no
            // annotation in clean SBOMs; bytes stay identical to
            // alpha.51 emissions).
            .with_collisions_summary(scan.collisions_summary.cloned())
            // Milestone 210 — propagate compiler-pipeline data
            // captured from the eBPF trace so `build_components`
            // can emit per-component `waybill:source-read-set` (C130)
            // + `waybill:read-set-source` (C131) properties per
            // contracts/annotations.md A-1/A-2. `None` when scan
            // ran without eBPF (default features) OR the trace
            // captured zero compiler invocations — either case
            // preserves scan-mode byte-identity.
            .with_compiler_pipeline(scan.compiler_pipeline.cloned())
            // Milestone 220 — propagate the doc-scope project-discovery
            // mode signal from ScanArtifacts into the builder for the
            // C140 `waybill:project-discovery-mode` metadata property.
            // `None` under default `All` mode (SC-005 byte-identity).
            .with_project_discovery_mode(scan.project_discovery_mode)
            // Spec 1652 — what that mode dropped (C244, completeness).
            .with_project_discovery_dropped(scan.project_discovery_dropped.cloned());
        let bom = builder.build(
            scan.components,
            scan.relationships,
            scan.integrity,
            scan.target_name,
            scan.inventory_evidence,
            scan.scan_target_coord,
        )?;
        let json_str = serde_json::to_string_pretty(&bom)
            .context("serializing CycloneDX BOM to JSON")?;
        Ok(vec![EmittedArtifact {
            relative_path: PathBuf::from(self.default_filename()),
            bytes: json_str.into_bytes(),
        }])
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1708_version_tests {
    use super::CycloneDxVersion;
    use clap::ValueEnum;

    #[test]
    fn s1708_versions_parse_and_print() {
        assert_eq!(CycloneDxVersion::default(), CycloneDxVersion::V1_6);
        for (text, v) in [("1.6", CycloneDxVersion::V1_6), ("1.7", CycloneDxVersion::V1_7)] {
            assert_eq!(CycloneDxVersion::from_str(text, false).unwrap(), v);
            assert_eq!(v.as_str(), text);
        }
        for bad in ["1.5", "1.8", "17", "v1.7", ""] {
            assert!(CycloneDxVersion::from_str(bad, false).is_err(), "{bad:?}");
        }
    }
}
