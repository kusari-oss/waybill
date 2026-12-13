use serde_json::json;
use uuid::Uuid;

use waybill_common::attestation::integrity::TraceIntegrity;
use waybill_common::attestation::metadata::GenerationContext;
use waybill_common::resolution::{BinaryRole, Relationship, ResolvedComponent};

use super::compositions::build_compositions;
use super::dependencies::build_dependencies;
use super::evidence::{build_evidence, evidence_to_properties};
use super::metadata::{build_metadata, MetadataExtras, MetadataSubject};
use super::vex::build_vulnerabilities;

/// Configuration for CycloneDX BOM generation.
#[derive(Clone, Debug)]
pub struct CycloneDxConfig {
    /// Whether to include per-component content hashes.
    pub include_hashes: bool,
    /// #1170: see `ScanArtifacts::scan_target_kind`.
    pub scan_target_kind: crate::generate::root_selector::ScanTargetKind,
    /// Whether to include source file paths in evidence.
    pub include_source_files: bool,
    /// #1084: see `ScanArtifacts::scan_roots`.
    pub scan_roots: Vec<std::path::PathBuf>,
    /// How this SBOM was produced. Gets surfaced in the CycloneDX
    /// `waybill:generation-context` property so downstream consumers can
    /// distinguish a build-time trace from a post-hoc filesystem scan.
    pub generation_context: GenerationContext,
    /// Whether the caller ran the scan with `--include-dev`. Controls
    /// emission of the `waybill:dev-dependency` property on dev-flagged
    /// components — the flag is only ever emitted when dev components
    /// were intentionally included, so downstream consumers can trust
    /// the absence of the property to mean "this component is prod".
    pub include_dev: bool,
    /// Milestone 221 US4 (feature 221-cisa-2026-elements-audit /
    /// FR-013) — operator-supplied SBOM document version. Threaded
    /// through to `metadata.version` in the emitted CDX document.
    /// `None` preserves the pre-m221 hardcoded `1` per FR-009.
    pub sbom_version: Option<waybill_common::types::SbomVersion>,
    /// Milestone 839 (FR-017a) — C158 degradation annotation value.
    pub enrichment_degraded: Option<String>,
    /// Spec 1708: the `specVersion` written.
    pub version: super::CycloneDxVersion,
    /// Spec 1712 (FR-010): `--profile bsi-tr-03183` — the TR's placement of
    /// each file component's SHA-512 and filename.
    pub bsi: bool,
}

impl Default for CycloneDxConfig {
    fn default() -> Self {
        Self {
            include_hashes: true,
            scan_target_kind: crate::generate::root_selector::ScanTargetKind::Path,
            include_source_files: false,
            scan_roots: Vec::new(),
            generation_context: GenerationContext::BuildTimeTrace,
            include_dev: false,
            sbom_version: None,
            enrichment_degraded: None,
            version: crate::generate::cyclonedx::CycloneDxVersion::V1_6,
            bsi: false,
        }
    }
}

/// Builder that assembles a complete CycloneDX BOM document (1.6 or 1.7).
pub struct CycloneDxBuilder {
    config: CycloneDxConfig,
    /// Spec 1722: the scan's document facts (a clone shares their values).
    document_facts: crate::scan_fs::catalog::facts::DocumentFacts,
    /// Feature 005 SC-009 — names of `/etc/os-release` fields that were
    /// missing during the scan. Populated by the caller via
    /// `set_os_release_missing_fields`; emitted into the SBOM's
    /// `metadata.properties` as `waybill:os-release-missing-fields`
    /// when non-empty.
    os_release_missing_fields: Vec<String>,
    /// Milestone 160 (T034/T035): doc-scope Go-transitive coverage
    /// signal. Distinct from `go_graph_completeness` per research.md R1.
    /// `None` ⇒ no Go scan (annotation absent).
    go_transitive_coverage:
        Option<crate::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage>,
    /// Milestone 172: doc-scope Go step-5 fallback count for the C117
    /// `waybill:go-transitive-fallback-count` annotation. Sibling of
    /// `go_transitive_coverage`; both are Go-gated. `None` iff no Go
    /// scan happened.
    go_transitive_fallback_count: Option<usize>,
    unresolved_declared_dep_count: usize,
    /// Milestone 868 (#887) — doc-scope Pants resolve-ownership counts.
    pants_resolve_summary: Option<crate::scan_fs::package_db::pants::PantsResolveSummary>,
    /// Issue #914 (m912) — C163 per-document resolve identity.
    resolve_identity: Option<Vec<String>>,
    /// Milestone 895 (#891) — doc-scope Haskell skipped-entry count.
    haskell_parse_summary: Option<crate::scan_fs::package_db::haskell::HaskellParseSummary>,
    /// Milestone 173: doc-scope Go cache-warming outcome for the C118
    /// (`waybill:go-cache-warming-mode`) + C119
    /// (`waybill:go-cache-warming-failed`) annotations. Sibling of
    /// `go_transitive_coverage`; both are Go-gated. `None` iff no Go
    /// scan happened.
    go_cache_warming:
        Option<crate::scan_fs::package_db::golang::CacheWarmingResult>,
    /// Milestone 161 (T041): doc-scope Go-workspace-mode signal.
    /// Distinct from `go_transitive_coverage` per research.md R1.
    /// `None` ⇒ no `go.work` at scanned root (C112 absent).
    go_workspace_mode:
        Option<crate::scan_fs::package_db::golang::gowork::WorkspaceMode>,
    /// Milestone 217 (waybill#631): doc-scope Go-toolchain-detected
    /// signal for the C136 `waybill:go-toolchain-detected` annotation.
    /// `None` ⇒ no Go toolchain observed in the scanned rootfs
    /// (C136 absent — byte-identity for non-Go and Go-project-only
    /// scans).
    go_toolchains_detected: Option<Vec<std::path::PathBuf>>,
    /// Milestone 218 (waybill#633): cross-ecosystem edges report
    /// for C137/C138 per-edge annotations + C139 doc-scope
    /// unresolved annotation. `None` when FR-000 flag OFF.
    cross_ecosystem_edges_report: Option<
        crate::generate::cross_ecosystem_edges::CrossEcosystemEdgesReport,
    >,
    /// Milestone 1035 (#1034, #1040): doc-scope record of a `--nix-closure`
    /// query, driving C184 `waybill:nix-closure` and C183
    /// `waybill:patch-evidence-grade`. `None` ⇒ the flag was absent or the
    /// tier degraded (both annotations absent).
    nix_closure_summary: Option<
        crate::scan_fs::package_db::nix::closure::summary::NixClosureSummary,
    >,
    /// Milestone 1050 — the declaration pass's record, driving C187/C188/C189.
    nixpkgs_security_summary: Option<
        crate::scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary,
    >,
    /// Milestone 204 (#554): doc-scope helm image-extraction-mode
    /// signal for the C123 `waybill:image-extraction-completeness`
    /// annotation. `None` ⇒ no helm reader ran (C123 absent).
    helm_extraction_mode:
        Option<crate::scan_fs::package_db::HelmExtractionMode>,
    /// Milestone 235 US4: doc-scope Gradle-resolution-tier signal for
    /// the C146 `waybill:gradle-resolution-tier` annotation. `None` ⇒
    /// no Gradle project touched (C146 absent).
    gradle_scan_summary:
        Option<crate::scan_fs::package_db::gradle::ladder::GradleScanSummary>,
    /// Milestone 665: doc-scope `--no-binary-scan=<MODE>` suppression
    /// signal for the C-row `waybill:binary-scan-suppressed=<mode>`
    /// annotation. `None` ⇒ flag unset ⇒ annotation absent per FR-003.
    no_binary_scan_mode:
        Option<crate::cli::scan_cmd::BinaryScanMode>,
    /// Milestone 206 (#440): doc-scope image-source signal for the
    /// C124 `waybill:image-source` annotation. Conditional emission
    /// (podman-only) preserves FR-005 byte-identity for docker/remote
    /// scans.
    image_source: Option<crate::cli::scan_cmd::ImageSource>,
    /// Milestone 072 / T010: source-tier SBOM identity for the
    /// document-level cross-document reference
    /// (`metadata.component.externalReferences[type:bom]`). `None`
    /// when the scan was NOT invoked with `--bind-to-source`.
    source_document_binding: Option<waybill::binding::SourceDocumentId>,
    /// Milestone 073: identifiers (auto-detected `repo:` /
    /// `image:` plus manual `--repo` / `--git-ref` / `--image` /
    /// `--attestation` / `--id <scheme>=<value>` flags). Built-in
    /// identifiers ride `metadata.component.externalReferences[]`;
    /// user-defined identifiers ride a `metadata.properties[]` entry
    /// under `waybill:identifiers`. The Vec is already
    /// deduplicated and ordered by the resolution pipeline in
    /// `cli/scan_cmd.rs::resolve_identifiers`.
    identifiers: Vec<waybill::binding::identifiers::Identifier>,
    /// Milestone 076 — per-component user-defined identifiers from
    /// `--component-id <PURL>=<scheme>:<value>` flags. Threaded into
    /// `build_components` so each per-component `properties[]` array
    /// gains entries for matching PURLs.
    component_identifiers:
        Vec<waybill::binding::identifiers::component_id::ComponentIdentifierFlag>,
    /// Milestone 077 — operator-supplied overrides for the root
    /// component's name + version. When `is_active()`, the override
    /// values replace the auto-derived ones in `metadata.component`
    /// AND any manifest-derived main-module components are filtered
    /// from the emitted `components[]` array (clean replacement per
    /// the 2026-05-06 Q2 clarification).
    root_override: crate::generate::RootComponentOverride,
    /// Milestone 149 (issue #151): when `true` AND `root_override.is_active()`,
    /// preserve the manifest-derived main-module as a `library`-typed
    /// entry in `components[]` rather than dropping it per the milestone-
    /// 077 clean-replacement default. Default `false` preserves milestone-
    /// 077 byte-identity (SC-002 regression guard).
    preserve_manifest_main_module: bool,
    /// Milestone 080 — user-provided SBOM metadata aggregated from the
    /// `--creator` / `--annotator` / `--annotation-comment` /
    /// `--metadata-comment` / `--scan-target-name` / `--metadata-file`
    /// flags. Threaded into `build_metadata` so each entry lands at
    /// the format's standards-native carrier.
    user_metadata: waybill::binding::user_metadata::UserMetadata,
    /// Milestone 081 — operator-asserted CISA SBOM Type from the new
    /// `--sbom-type <type>` flag. When `Some(_)`, the CDX
    /// `metadata.lifecycles[]` aggregator returns a single-element
    /// array with the asserted phase via the equivalence table; when
    /// `None`, the milestone-047 per-component aggregation continues
    /// unchanged. Per-component `waybill:sbom-tier` annotations are
    /// preserved in either case (operator override is document-level
    /// only).
    sbom_type_override:
        Option<crate::generate::lifecycle_phases::SbomType>,
    /// Milestone 133 US3 — file-tier walker diagnostic counters. `None`
    /// when `--file-inventory=off`; `Some(_)` for orphan/full modes.
    file_inventory_stats:
        Option<crate::scan_fs::file_tier::walker::WalkerStats>,
    /// Milestone 926 (#947, C173) — reason the nixpkgs-backed Haskell
    /// resolution degraded, for the document-scope record.
    nixpkgs_haskell_degraded: Option<String>,
    /// Issue #973 (C174) — the nixpkgs-backed Haskell resolution pass as
    /// a whole, pre-rendered as JSON. `Some` exactly when the pass ran.
    nixpkgs_haskell_resolution: Option<String>,
    nix_eval_tier: Option<String>,
    nix_eval_degraded: Option<String>,
    nix_closure_degraded: Option<String>,
    /// C222 (spec 1530) — the git-submodule coverage record, pre-rendered.
    git_submodule_coverage: Option<String>,
    /// C223 (#1524) — binaries skipped under test-input directories.
    binary_test_inputs_skipped: usize,
    installed_library_coverage: Option<String>,
    /// C226 (spec 1533) — the test-scope coverage record.
    test_scope_coverage: Option<String>,
    /// C228 (spec 1534).
    bundled_source_trees: Option<String>,
    /// C252 (spec 1683).
    archives_not_opened: Option<String>,
    /// C264 (spec 1713).
    licence_coverage: Option<String>,
    /// Spec 1692 (C255).
    cataloger_failures: Vec<crate::scan_fs::catalog::failures::CatalogFailure>,
    /// C256 (spec 1703).
    catalogers_selected: Option<String>,
    /// C229 (spec 1535).
    declared_downloads: Option<String>,
    cmake_fetch_coverage: Option<String>,
    cmake_build_tree_coverage: Option<String>,
    cmake_find_coverage: Option<String>,
    /// C230 (spec 1536).
    python_owned_binaries: Option<String>,
    /// C208 (m1366) — the closure ecosystem identity record, pre-rendered.
    closure_ecosystem_identity: Option<String>,
    /// C209 (m1367) — the CPE synthesis coverage record, pre-rendered.
    cpe_coverage: Option<String>,
    /// C210 (m1372) — the build-graph admission record, pre-rendered.
    closure_graph_admission: Option<String>,
    /// Milestone 1283 (C217).
    nix_evaluation_policy: Option<String>,
    /// Milestone 966 (C219).
    ghc_boot_libraries: Option<String>,
    compiler_advisory_identity: Option<String>,
    /// C213 (m1378) — the closure contents read record, pre-rendered, and
    /// whether it has unread members.
    nix_closure_contents: Option<String>,
    nix_closure_contents_unread: Option<crate::generate::graph_completeness::ContentsUnread>,
    /// C195/C196 (#1154) — the `go mod why` pass's outcome.
    go_mod_why: Option<crate::scan_fs::package_db::GoModWhyStatus>,
    /// C192 (m1067) — the deps.dev pass ran online.
    deps_dev_online: bool,
    /// m1068 (#1039) — the scan's VEX statements, the same ones the OpenVEX
    /// sidecar carries.
    vex_statements: Vec<crate::generate::openvex::statements::OpenVexStatement>,
    nix_eval_system: Option<String>,
    /// Milestone 985 (#962, C175) — the closure's record, pre-rendered JSON.
    nixpkgs_haskell_closure: Option<String>,
    scope_exemptions: Option<String>,
    /// Milestone 133 US4 — `--file-inventory` mode label. Only
    /// `Some("full")` triggers the document-level override marker
    /// (Constitution Strict Boundary §5).
    file_inventory_mode: Option<String>,
    /// Milestone 671 (C156) — sorted-lex list of `SourceShape` names
    /// from `--file-inventory-source-shapes=<...>`. Meaningful only
    /// when `file_inventory_mode == Some("source-tree")`; `None` else.
    /// See [`ScanArtifacts::file_inventory_source_shapes`].
    file_inventory_source_shapes: Option<Vec<String>>,
    /// Milestone 134 — document-scope aggregate of divergent-PURL
    /// collision records detected in the scan. `None` ⇒ no
    /// collisions ⇒ no document-scope annotation (FR-009).
    collisions_summary:
        Option<waybill_common::divergence::CollisionsSummary>,
    /// Milestone 210 — compiler-pipeline data captured from the
    /// eBPF trace. When `Some(_)`, `build_components` walks each
    /// component through `map_component_to_source_read_set` and
    /// emits per-component `waybill:source-read-set` (C130) +
    /// `waybill:read-set-source` (C131) `properties[]` entries
    /// per contracts/annotations.md A-1/A-2. `None` ⇒ scan ran
    /// without eBPF ⇒ neither property emitted (byte-identity
    /// preserved for the non-trace code path per m208 defensive-
    /// default pattern).
    compiler_pipeline:
        Option<waybill_common::attestation::compiler_pipeline::CompilerPipelineData>,
    /// Milestone 220 — doc-scope project-discovery mode driving the
    /// C140 `waybill:project-discovery-mode` metadata property. `None`
    /// under default `All` mode (SC-005 byte-identity gate — annotation
    /// absent). `Some(mode)` for `RootOnly` / `Strict` populated at
    /// scan time when the `--project-discovery` flag was non-default.
    project_discovery_mode:
        Option<crate::generate::project_discovery::ProjectDiscoveryMode>,
    /// Spec 1652 (FR-004, FR-005): what that mode dropped. Feeds C244 and the
    /// `project-discovery-scope` completeness reason. `None` emits nothing.
    project_discovery_dropped: Option<crate::generate::project_discovery::ProjectDiscoveryDrop>,
}

impl CycloneDxBuilder {
    /// Create a new builder with the given configuration.
    pub fn new(config: CycloneDxConfig) -> Self {
        Self {
            config,
            document_facts: Default::default(),
            os_release_missing_fields: Vec::new(),
            go_transitive_coverage: None,
            go_transitive_fallback_count: None,
            unresolved_declared_dep_count: 0,
            pants_resolve_summary: None,
            resolve_identity: None,
            haskell_parse_summary: None,
            go_cache_warming: None,
            go_workspace_mode: None,
            go_toolchains_detected: None,
            cross_ecosystem_edges_report: None,
            nixpkgs_security_summary: None,
            nix_closure_summary: None,
            helm_extraction_mode: None,
            gradle_scan_summary: None,
            no_binary_scan_mode: None,
            image_source: None,
            source_document_binding: None,
            identifiers: Vec::new(),
            component_identifiers: Vec::new(),
            root_override: crate::generate::RootComponentOverride::default(),
            preserve_manifest_main_module: false,
            user_metadata: waybill::binding::user_metadata::UserMetadata::default(),
            sbom_type_override: None,
            file_inventory_stats: None,
            nixpkgs_haskell_degraded: None,
            nixpkgs_haskell_resolution: None,
            nix_eval_tier: None,
            nix_eval_degraded: None,
            nix_closure_degraded: None,
            git_submodule_coverage: None,
            binary_test_inputs_skipped: 0,
            installed_library_coverage: None,
            test_scope_coverage: None,
            bundled_source_trees: None,
            archives_not_opened: None,
            licence_coverage: None,
            cataloger_failures: Vec::new(),
            catalogers_selected: None,
            declared_downloads: None,
            cmake_fetch_coverage: None,
            cmake_build_tree_coverage: None,
            cmake_find_coverage: None,
            python_owned_binaries: None,
            closure_ecosystem_identity: None,
            cpe_coverage: None,
            closure_graph_admission: None,
            nix_evaluation_policy: None,
            ghc_boot_libraries: None,
            compiler_advisory_identity: None,
            nix_closure_contents: None,
            nix_closure_contents_unread: None,
            go_mod_why: None,
            deps_dev_online: false,
            vex_statements: Vec::new(),
            nix_eval_system: None,
            nixpkgs_haskell_closure: None,
            scope_exemptions: None,
            file_inventory_mode: None,
            file_inventory_source_shapes: None,
            collisions_summary: None,
            compiler_pipeline: None,
            project_discovery_mode: None,
            project_discovery_dropped: None,
        }
    }

    /// Milestone 210 — record the compiler-pipeline data captured
    /// from the eBPF trace so `build_components` can emit per-
    /// component C130 + C131 properties. `None` ⇒ no trace ⇒ no
    /// annotations (byte-identical to the pre-m210 code path).
    pub fn with_compiler_pipeline(
        mut self,
        pipeline: Option<waybill_common::attestation::compiler_pipeline::CompilerPipelineData>,
    ) -> Self {
        self.compiler_pipeline = pipeline;
        self
    }

    /// Milestone 220 — record the doc-scope project-discovery mode
    /// signal so `build_metadata` can emit the C140
    /// `waybill:project-discovery-mode` annotation. `None` ⇒ default
    /// `All` mode ⇒ no annotation (SC-005 byte-identity gate).
    pub fn with_project_discovery_mode(
        mut self,
        mode: Option<crate::generate::project_discovery::ProjectDiscoveryMode>,
    ) -> Self {
        self.project_discovery_mode = mode;
        self
    }

    /// Spec 1652 — record what `--project-discovery` dropped (C244, and the
    /// `project-discovery-scope` completeness reason).
    pub fn with_project_discovery_dropped(
        mut self,
        dropped: Option<crate::generate::project_discovery::ProjectDiscoveryDrop>,
    ) -> Self {
        self.project_discovery_dropped = dropped;
        self
    }

    /// Milestone 134 — record the document-scope `CollisionsSummary`
    /// aggregating every divergent-PURL collision detected in the
    /// scan. `None` ⇒ no collisions ⇒ no annotation emitted.
    pub fn with_collisions_summary(
        mut self,
        summary: Option<waybill_common::divergence::CollisionsSummary>,
    ) -> Self {
        self.collisions_summary = summary;
        self
    }

    /// Milestone 133 US3 — record the file-tier walker's diagnostic
    /// counters so the CDX `metadata.properties[]` emitter can surface
    /// non-zero skip counts as Principle-X transparency annotations.
    pub fn with_file_inventory_stats(
        mut self,
        stats: Option<crate::scan_fs::file_tier::walker::WalkerStats>,
    ) -> Self {
        self.file_inventory_stats = stats;
        self
    }

    /// Milestone 926 (#947) — record why nixpkgs-backed Haskell version
    /// resolution degraded, if it did.
    pub fn with_nixpkgs_haskell_degraded(mut self, reason: Option<String>) -> Self {
        self.nixpkgs_haskell_degraded = reason;
        self
    }

    /// Issue #973 (C174) — record what the nixpkgs-backed Haskell
    /// resolution pass did, not only whether it failed.
    /// C178 — what the opt-in `nix eval` tier did.
    pub fn with_nix_eval_tier(mut self, value: Option<String>) -> Self {
        self.nix_eval_tier = value;
        self
    }

    /// C180 — why the `nix eval` tier degraded.
    pub fn with_nix_eval_degraded(mut self, value: Option<String>) -> Self {
        self.nix_eval_degraded = value;
        self
    }

    /// C190 (m1066) — why a requested `--nix-closure` recorded no closure.
    /// Milestone 1283 (C217) — the Nix evaluation policy record.
    pub fn with_nix_evaluation_policy(mut self, value: Option<String>) -> Self {
        self.nix_evaluation_policy = value;
        self
    }

    /// Milestone 966 (C219) — the GHC boot-library record.
    pub fn with_ghc_boot_libraries(mut self, value: Option<String>) -> Self {
        self.ghc_boot_libraries = value;
        self
    }

    /// Spec 1670 (C249) — the compiler advisory-identity statement.
    pub fn with_compiler_advisory_identity(mut self, value: Option<String>) -> Self {
        self.compiler_advisory_identity = value;
        self
    }

    pub fn with_closure_graph_admission(mut self, value: Option<String>) -> Self {
        self.closure_graph_admission = value;
        self
    }

    /// C213 (m1378, #1396) — which closure members had their outputs read.
    pub fn with_nix_closure_contents(
        mut self,
        value: Option<String>,
        unread: Option<crate::generate::graph_completeness::ContentsUnread>,
    ) -> Self {
        self.nix_closure_contents = value;
        self.nix_closure_contents_unread = unread;
        self
    }

    pub fn with_cpe_coverage(mut self, value: Option<String>) -> Self {
        self.cpe_coverage = value;
        self
    }

    pub fn with_closure_ecosystem_identity(mut self, value: Option<String>) -> Self {
        self.closure_ecosystem_identity = value;
        self
    }

    pub fn with_nix_closure_degraded(mut self, value: Option<String>) -> Self {
        self.nix_closure_degraded = value;
        self
    }

    /// C222 (spec 1530 FR-011).
    pub fn with_git_submodule_coverage(mut self, value: Option<String>) -> Self {
        self.git_submodule_coverage = value;
        self
    }
    /// C225 (spec 1531 FR-008).
    pub fn with_installed_library_coverage(mut self, value: Option<String>) -> Self {
        self.installed_library_coverage = value;
        self
    }
    /// C226 (spec 1533).
    pub fn with_test_scope_coverage(mut self, value: Option<String>) -> Self {
        self.test_scope_coverage = value;
        self
    }
    /// C228 (spec 1534).
    pub fn with_bundled_source_trees(mut self, value: Option<String>) -> Self {
        self.bundled_source_trees = value;
        self
    }
    /// C252 (spec 1683).
    pub fn with_archives_not_opened(mut self, value: Option<String>) -> Self {
        self.archives_not_opened = value;
        self
    }
    /// C264 (spec 1713).
    pub fn with_licence_coverage(mut self, value: Option<String>) -> Self {
        self.licence_coverage = value;
        self
    }
    /// C255 (spec 1692).
    pub fn with_cataloger_failures(mut self, value: Vec<crate::scan_fs::catalog::failures::CatalogFailure>) -> Self {
        self.cataloger_failures = value;
        self
    }
    /// C256 (spec 1703).
    pub fn with_catalogers_selected(mut self, value: Option<String>) -> Self {
        self.catalogers_selected = value;
        self
    }
    /// C229 (spec 1535).
    pub fn with_cmake_find_coverage(mut self, value: Option<String>) -> Self {
        self.cmake_find_coverage = value;
        self
    }

    pub fn with_cmake_fetch_coverage(mut self, value: Option<String>) -> Self {
        self.cmake_fetch_coverage = value;
        self
    }

    /// C246 (spec 1653).
    pub fn with_cmake_build_tree_coverage(mut self, value: Option<String>) -> Self {
        self.cmake_build_tree_coverage = value;
        self
    }

    pub fn with_declared_downloads(mut self, value: Option<String>) -> Self {
        self.declared_downloads = value;
        self
    }
    /// C230 (spec 1536).
    pub fn with_python_owned_binaries(mut self, value: Option<String>) -> Self {
        self.python_owned_binaries = value;
        self
    }

    /// C223 (#1524).
    pub fn with_binary_test_inputs_skipped(mut self, count: usize) -> Self {
        self.binary_test_inputs_skipped = count;
        self
    }

    /// C195/C196 (#1154) — the `go mod why` pass's outcome.
    pub fn with_go_mod_why(mut self, value: Option<crate::scan_fs::package_db::GoModWhyStatus>) -> Self {
        self.go_mod_why = value;
        self
    }

    /// C192 (m1067) — the deps.dev pass ran online.
    pub fn with_deps_dev_online(mut self, online: bool) -> Self {
        self.deps_dev_online = online;
        self
    }

    /// m1068 (#1039) — the VEX statements to carry in `vulnerabilities[]`.
    pub fn with_vex_statements(
        mut self,
        statements: Vec<crate::generate::openvex::statements::OpenVexStatement>,
    ) -> Self {
        self.vex_statements = statements;
        self
    }

    /// C179 — the platform the evaluated results describe.
    pub fn with_nix_eval_system(mut self, value: Option<String>) -> Self {
        self.nix_eval_system = value;
        self
    }

    pub fn with_nixpkgs_haskell_resolution(mut self, value: Option<String>) -> Self {
        self.nixpkgs_haskell_resolution = value;
        self
    }

    /// Milestone 985 (#962) — record what the transitive runtime closure did.
    /// Milestone 1276 (#1340) — the scope-exemption record.
    pub fn with_scope_exemptions(mut self, value: Option<String>) -> Self {
        self.scope_exemptions = value;
        self
    }

    pub fn with_nixpkgs_haskell_closure(mut self, value: Option<String>) -> Self {
        self.nixpkgs_haskell_closure = value;
        self
    }

    /// Milestone 133 US4 — record the operator-supplied
    /// `--file-inventory` mode label. Only `Some("full")` triggers
    /// the document-level override marker.
    pub fn with_file_inventory_mode(mut self, mode: Option<String>) -> Self {
        self.file_inventory_mode = mode;
        self
    }

    /// Milestone 671 (C156) — record the operator-supplied
    /// `--file-inventory-source-shapes` restriction (already parsed +
    /// sorted lex). `None` on non-source-tree paths.
    pub fn with_file_inventory_source_shapes(
        mut self,
        shapes: Option<Vec<String>>,
    ) -> Self {
        self.file_inventory_source_shapes = shapes;
        self
    }

    /// Milestone 081 — record the operator-supplied CISA SBOM Type
    /// override from `--sbom-type <type>`. When present, all CDX
    /// emission paths collapse `metadata.lifecycles[]` to a single-
    /// element array via the equivalence table.
    pub fn with_sbom_type_override(
        mut self,
        t: Option<crate::generate::lifecycle_phases::SbomType>,
    ) -> Self {
        self.sbom_type_override = t;
        self
    }

    /// Milestone 080 — record the user-supplied SBOM metadata. When
    /// `user_metadata.is_active()`, `build_metadata` routes each
    /// entry to the CDX 1.6 standards-native carrier per
    /// `specs/080-user-sbom-metadata/contracts/`.
    pub fn with_user_metadata(
        mut self,
        m: waybill::binding::user_metadata::UserMetadata,
    ) -> Self {
        self.user_metadata = m;
        self
    }

    /// Milestone 077 — record the operator-supplied root-component
    /// override. When the override `is_active()`, the per-format
    /// build path uses the operator-supplied name/version verbatim
    /// (with PURL percent-encoding applied at emission) and drops
    /// manifest-derived main-module components from the emitted
    /// `components[]` array per the 2026-05-06 clean-replacement
    /// clarification.
    pub fn with_root_override(
        mut self,
        ov: crate::generate::RootComponentOverride,
    ) -> Self {
        self.root_override = ov;
        self
    }

    /// Milestone 149 (issue #151) — record the operator-supplied
    /// `--preserve-manifest-main-module` flag. When `true` AND
    /// `root_override.is_active()`, the manifest-derived main-module
    /// is preserved as a `library`-typed entry in `components[]` with
    /// a `waybill:demoted-from-main-module = "true"` annotation rather
    /// than being dropped per the milestone-077 clean-replacement
    /// default. No-op without an active root override (silent + INFO
    /// log per spec FR-006) and on multi-main-module scans (silent +
    /// INFO log per FR-013).
    pub fn with_preserve_manifest_main_module(
        mut self,
        preserve: bool,
    ) -> Self {
        self.preserve_manifest_main_module = preserve;
        self
    }

    /// Milestone 072 / T010 — record the source-tier SBOM identifier
    /// for the document-level
    /// `metadata.component.externalReferences[type:bom]` cross-document
    /// reference. Pass `None` when `--bind-to-source` was not supplied.
    pub fn with_source_document_binding(
        mut self,
        id: Option<waybill::binding::SourceDocumentId>,
    ) -> Self {
        self.source_document_binding = id;
        self
    }

    /// Milestone 073 — record the identifiers for the emitted SBOM.
    /// Built-in schemes ride
    /// `metadata.component.externalReferences[]` per scheme; user-
    /// defined schemes ride a `waybill:identifiers` property
    /// at metadata level.
    pub fn with_identifiers(
        mut self,
        ids: Vec<waybill::binding::identifiers::Identifier>,
    ) -> Self {
        self.identifiers = ids;
        self
    }

    /// Milestone 076 — record per-component user-defined identifiers
    /// from `--component-id <PURL>=<scheme>:<value>` flags. Each
    /// matching component gets the identifier appended to its
    /// `properties[]` array per research §2 + FR-008. Zero-match
    /// selectors warn and the scan continues per FR-010.
    pub fn with_component_identifiers(
        mut self,
        ids: Vec<
            waybill::binding::identifiers::component_id::ComponentIdentifierFlag,
        >,
    ) -> Self {
        self.component_identifiers = ids;
        self
    }

    /// Feature 005 — record diagnostic fields observed during the scan.
    /// When non-empty, they drive the `waybill:os-release-missing-fields`
    /// CycloneDX metadata property.
    pub fn with_os_release_missing_fields(mut self, fields: Vec<String>) -> Self {
        self.os_release_missing_fields = fields;
        self
    }

    /// Milestone 160 (T034/T035) — record the doc-scope Go-transitive
    /// coverage signal per FR-004/FR-005. Drives the C110/C111
    /// document-scope annotations. `None` ⇒ no Go scan happened
    /// (annotations absent per SC-003).
    pub fn with_go_transitive_coverage(
        mut self,
        coverage: Option<crate::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage>,
    ) -> Self {
        self.go_transitive_coverage = coverage;
        self
    }

    /// Milestone 172 — record the doc-scope Go step-5 fallback count
    /// per FR-002 + Q1. Drives the C117
    /// `waybill:go-transitive-fallback-count` annotation. `None` iff no
    /// Go scan happened (annotation absent). `Some(0)` on healthy scans
    /// (annotation emitted with `"0"`).
    /// Milestone 867 (#886) — document-scope count of declared dependency
    /// names that resolved to no component. Always emitted, including zero.
    pub fn with_unresolved_declared_dep_count(mut self, count: usize) -> Self {
        self.unresolved_declared_dep_count = count;
        self
    }

    /// Spec 1722: the scan's document facts, whose rows the metadata writes.
    pub(crate) fn with_document_facts(mut self, facts: crate::scan_fs::catalog::facts::DocumentFacts) -> Self {
        self.document_facts = facts;
        self
    }

    /// Milestone 868 (#887) — document-scope Pants resolve-ownership counts.
    /// `None` iff no Pex lockfile was discovered (annotation absent).
    pub fn with_pants_resolve_summary(
        mut self,
        summary: Option<crate::scan_fs::package_db::pants::PantsResolveSummary>,
    ) -> Self {
        self.pants_resolve_summary = summary;
        self
    }

    /// Issue #914 (m912) — C163 per-document resolve identity. `None` on
    /// any document that is not a per-resolve split (FR-008).
    pub fn with_resolve_identity(mut self, identity: Option<Vec<String>>) -> Self {
        self.resolve_identity = identity;
        self
    }

    /// Milestone 895 (#891) — doc-scope Haskell skipped-entry count.
    pub fn with_haskell_parse_summary(
        mut self,
        summary: Option<crate::scan_fs::package_db::haskell::HaskellParseSummary>,
    ) -> Self {
        self.haskell_parse_summary = summary;
        self
    }

    pub fn with_go_transitive_fallback_count(
        mut self,
        count: Option<usize>,
    ) -> Self {
        self.go_transitive_fallback_count = count;
        self
    }

    /// Milestone 173 — record the doc-scope Go cache-warming outcome.
    /// Drives the C118 (`waybill:go-cache-warming-mode`) unconditional
    /// annotation + C119 (`waybill:go-cache-warming-failed`) conditional
    /// annotation. `None` iff no Go scan happened.
    pub fn with_go_cache_warming(
        mut self,
        warming: Option<crate::scan_fs::package_db::golang::CacheWarmingResult>,
    ) -> Self {
        self.go_cache_warming = warming;
        self
    }

    /// Milestone 161 (T041) — record the doc-scope Go-workspace-mode
    /// signal per FR-004. Drives the C112 document-scope annotation.
    /// `None` ⇒ no `go.work` at scanned root (annotation absent per
    /// SC-003).
    pub fn with_go_workspace_mode(
        mut self,
        mode: Option<crate::scan_fs::package_db::golang::gowork::WorkspaceMode>,
    ) -> Self {
        self.go_workspace_mode = mode;
        self
    }

    /// Milestone 217 (waybill#631) — record the doc-scope
    /// Go-toolchain-detected signal. Drives the C136 document-scope
    /// `waybill:go-toolchain-detected` annotation. `None` ⇒ no Go
    /// toolchain observed (annotation absent — byte-identity).
    pub fn with_go_toolchains_detected(
        mut self,
        detected: Option<Vec<std::path::PathBuf>>,
    ) -> Self {
        self.go_toolchains_detected = detected;
        self
    }

    /// Milestone 218 (waybill#633) — record the cross-ecosystem
    /// edges report for C137/C138/C139 emission. `None` when the
    /// FR-000 experimental flag is OFF (byte-identity preserved).
    pub fn with_cross_ecosystem_edges_report(
        mut self,
        report: Option<crate::generate::cross_ecosystem_edges::CrossEcosystemEdgesReport>,
    ) -> Self {
        self.cross_ecosystem_edges_report = report;
        self
    }

    /// Milestone 1035 (#1034, #1040) — record the doc-scope closure query.
    /// Drives C184 and C183. `None` ⇒ flag absent or tier degraded, and
    /// output is byte-identical to a scan without `--nix-closure`.
    /// Milestone 1050 — record what nixpkgs declared. `None` ⇒ the flag was
    /// absent or the pass degraded, and none of C187–C189 is emitted.
    pub fn with_nixpkgs_security_summary(
        mut self,
        summary: Option<
            crate::scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary,
        >,
    ) -> Self {
        self.nixpkgs_security_summary = summary;
        self
    }

    pub fn with_nix_closure_summary(
        mut self,
        summary: Option<
            crate::scan_fs::package_db::nix::closure::summary::NixClosureSummary,
        >,
    ) -> Self {
        self.nix_closure_summary = summary;
        self
    }

    /// Milestone 204 (#554) — record the doc-scope helm image-extraction
    /// mode signal per FR-005. Drives the C123
    /// `waybill:image-extraction-completeness` document-scope
    /// annotation. `None` ⇒ no helm reader ran (annotation absent per
    /// FR-004 / SC-004 byte-identity for non-Helm scans).
    pub fn with_helm_extraction_mode(
        mut self,
        mode: Option<crate::scan_fs::package_db::HelmExtractionMode>,
    ) -> Self {
        self.helm_extraction_mode = mode;
        self
    }

    /// Milestone 235 US4 — record the doc-scope Gradle-resolution tier
    /// summary. Drives the C146 `waybill:gradle-resolution-tier`
    /// document-scope annotation. `None` ⇒ no Gradle project touched
    /// (annotation absent per FR-006 byte-identity for non-Gradle scans).
    pub fn with_gradle_scan_summary(
        mut self,
        summary: Option<crate::scan_fs::package_db::gradle::ladder::GradleScanSummary>,
    ) -> Self {
        self.gradle_scan_summary = summary;
        self
    }

    /// Milestone 665 — record the operator's `--no-binary-scan=<MODE>`
    /// choice. Drives the doc-scope `waybill:binary-scan-suppressed=<mode>`
    /// annotation across CDX / SPDX 2.3 / SPDX 3. `None` ⇒ flag unset ⇒
    /// annotation absent per FR-003 (byte-identity default path).
    pub fn with_no_binary_scan_mode(
        mut self,
        mode: Option<crate::cli::scan_cmd::BinaryScanMode>,
    ) -> Self {
        self.no_binary_scan_mode = mode;
        self
    }

    /// Milestone 206 (#440) — record the doc-scope image-source signal
    /// per FR-014. Drives the C124 `waybill:image-source` annotation.
    /// Conditional emission (podman-only in MVP) preserves FR-005
    /// byte-identity for docker/remote/path scans.
    pub fn with_image_source(
        mut self,
        source: Option<crate::cli::scan_cmd::ImageSource>,
    ) -> Self {
        self.image_source = source;
        self
    }

    /// Build a complete CycloneDX 1.6 JSON BOM.
    ///
    /// Assembles all sections: metadata, components, compositions,
    /// dependencies, and vulnerabilities.
    pub fn build(
        &self,
        components: &[ResolvedComponent],
        relationships: &[Relationship],
        integrity: &TraceIntegrity,
        target_name: &str,
        inventory_evidence: &[String],
        scan_target_coord: Option<&crate::scan_fs::package_db::maven::ScanTargetCoord>,
    ) -> anyhow::Result<serde_json::Value> {
        let serial_number = format!("urn:uuid:{}", Uuid::new_v4());

        // Milestone 077 — when the operator supplied --root-name and/or
        // --root-version, the override values become the BOM-subject
        // identity AND any manifest-derived main-module components are
        // dropped from the emitted components[] array (clean replacement
        // per Q2 clarification). The unset half (when only one flag is
        // passed) falls through to the existing auto-derivation.
        let override_active = self.root_override.is_active();
        let effective_target_name: String = self
            .root_override
            .name
            .clone()
            .unwrap_or_else(|| target_name.to_string());
        let effective_target_version: String = self
            .root_override
            .version
            .clone()
            .unwrap_or_else(|| "0.0.0".to_string());
        if override_active {
            tracing::info!(
                name = %effective_target_name,
                version = %effective_target_version,
                "root component override active: name='{}' (replacing '{}'), version='{}' (replacing '0.0.0')",
                effective_target_name,
                target_name,
                effective_target_version,
            );
        }

        // Milestone 1273 FR-005 — manifests a reader found and could not
        // read. Carried from the reader because the completeness pass cannot
        // infer why a component set is thin.
        let m1273_unread: Vec<(&str, usize)> = self
            .haskell_parse_summary
            .as_ref()
            .map(|s| vec![("haskell", s.hpack_unread)])
            .unwrap_or_default();
        // Spec 1541 (#1593): the main-module drop, root selection, graph root
        // and anchoring rewrites, prepared once for every format and for the
        // orphan classifier.
        let document_graph = crate::generate::graph_completeness::for_document(
            components,
            relationships,
            &crate::generate::graph_completeness::DocumentSubject {
                root_override: &self.root_override,
                scan_target_coord,
                target_name,
                target_kind: self.config.scan_target_kind,
            },
            &m1273_unread,
            self.project_discovery_dropped.as_ref(),
            // Spec 1656 (#1720): the predicate the root claim below uses.
            Some(&crate::generate::graph_completeness::closure_read_gaps(
                self.nix_closure_summary.as_ref().map(|s| &s.read_outcome),
                self.nix_closure_contents_unread,
            )),
            &self.cataloger_failures,
        );
        let effective_components: &[ResolvedComponent] = document_graph.effective(components);
        let retained_main_module_purls: Vec<String> = document_graph.retained_main_module_purls.clone();
        let target_ref: String = document_graph.target_ref.clone();
        let m158_workspace_peer_edges: &[Relationship] = &document_graph.workspace_peer_edges;
        let graph_completeness = document_graph.completeness.clone();

        // FR-013 tracing log line (research §R8). Grep-friendly for
        // CI-log analysis, follows the milestone-157 FR-007 precedent.
        tracing::info!(
            value = %graph_completeness.value,
            reachable_count = graph_completeness.reachable_count,
            total_count = graph_completeness.total_count,
            orphan_count = graph_completeness.orphan_count,
            reason_codes = ?graph_completeness.reason_codes,
            "graph completeness computed"
        );

        // C192 (m1067) — counted over the components this document emits,
        // as the SPDX emitters do, so all three formats agree.
        // C193 (m1068) — VEX claims this document cannot carry. Counted over
        // the components it emits, as the SPDX emitters count theirs.
        let vex_claims_omitted: Option<String> = Some(
            crate::generate::openvex::claims::omitted_claims(&self.vex_statements, effective_components),
        )
        .filter(|n| *n > 0)
        .map(|n| n.to_string());
        // C220 (m1436) — counted over the components this document emits, as
        // the SPDX emitters count theirs.
        let vex_claims_unscoped: Option<String> =
            Some(crate::generate::openvex::claims::unscoped_claims(effective_components))
                .filter(|n| *n > 0)
                .map(|n| n.to_string());
        let deps_dev_outcomes: Option<String> = if self.deps_dev_online {
            crate::enrich::deps_dev_outcome::document_value(effective_components)
        } else {
            None
        };
        let mut metadata = build_metadata(
            MetadataSubject {
                target_name,
                target_version: "0.0.0",
                context: self.config.generation_context.clone(),
                integrity,
                root_override: &self.root_override,
                user_metadata: &self.user_metadata,
                graph_completeness: &graph_completeness,
            },
            MetadataExtras {
                components: effective_components,
                scan_target_kind: self.config.scan_target_kind,
                scan_roots: &self.config.scan_roots,
                nix_closure_summary: self.nix_closure_summary.as_ref(),
                nixpkgs_security_summary: self.nixpkgs_security_summary.as_ref(),
                os_release_missing_fields: &self.os_release_missing_fields,
                scan_target_coord,
                source_document_binding: self.source_document_binding.as_ref(),
                identifiers: &self.identifiers,
                sbom_type_override: self.sbom_type_override,
                file_inventory_stats: self.file_inventory_stats.as_ref(),
                nixpkgs_haskell_degraded: self.nixpkgs_haskell_degraded.as_deref(),
                file_inventory_mode: self.file_inventory_mode.as_deref(),
                file_inventory_source_shapes: self.file_inventory_source_shapes.as_deref(),
                collisions_summary: self.collisions_summary.as_ref(),
                go_transitive_coverage: self.go_transitive_coverage.as_ref(),
                go_workspace_mode: self.go_workspace_mode.as_ref(),
                go_transitive_fallback_count: self.go_transitive_fallback_count,
                unresolved_declared_dep_count: self.unresolved_declared_dep_count,
                pants_resolve_summary: self.pants_resolve_summary.as_ref(),
                document_facts: Some(&self.document_facts),
                haskell_parse_summary: self.haskell_parse_summary.as_ref(),
                go_cache_warming: self.go_cache_warming.as_ref(),
                go_toolchains_detected: self.go_toolchains_detected.as_deref(),
                cross_ecosystem_edges_report: self.cross_ecosystem_edges_report.as_ref(),
                helm_extraction_mode: self.helm_extraction_mode.as_ref(),
                gradle_scan_summary: self.gradle_scan_summary.as_ref(),
                no_binary_scan_mode: self.no_binary_scan_mode,
                image_source: self.image_source.as_ref(),
                compiler_pipeline: self.compiler_pipeline.as_ref(),
                project_discovery_mode: self.project_discovery_mode,
                project_discovery_dropped: self.project_discovery_dropped.as_ref(),
                sbom_version: // Milestone 221 US4 — thread operator-supplied SBOM
            // document version into the metadata block for the
            // C142 `waybill:sbom-version` property.
            self.config.sbom_version,
                enrichment_degraded: self.config.enrichment_degraded.as_deref(),
                resolve_identity: self.resolve_identity.as_deref(),
                nixpkgs_haskell_resolution: self.nixpkgs_haskell_resolution.as_deref(),
                nix_eval_tier: self.nix_eval_tier.as_deref(),
                nix_eval_degraded: self.nix_eval_degraded.as_deref(),
                nix_closure_degraded: self.nix_closure_degraded.as_deref(),
                git_submodule_coverage: self.git_submodule_coverage.as_deref(),
                binary_test_inputs_skipped: self.binary_test_inputs_skipped,
                installed_library_coverage: self.installed_library_coverage.as_deref(),
                test_scope_coverage: self.test_scope_coverage.as_deref(),
                bundled_source_trees: self.bundled_source_trees.as_deref(),
                archives_not_opened: self.archives_not_opened.as_deref(),
                licence_coverage: self.licence_coverage.as_deref(),
                cataloger_failures: crate::scan_fs::catalog::failures::wire(&self.cataloger_failures).as_deref(),
                catalogers_selected: self.catalogers_selected.as_deref(),
                profile: self.config.bsi.then(|| crate::generate::bsi::Profile::BsiTr03183.as_str()),
                declared_downloads: self.declared_downloads.as_deref(),
                cmake_fetch_coverage: self.cmake_fetch_coverage.as_deref(),
                cmake_build_tree_coverage: self.cmake_build_tree_coverage.as_deref(),
                cmake_find_coverage: self.cmake_find_coverage.as_deref(),
                python_owned_binaries: self.python_owned_binaries.as_deref(),
                closure_ecosystem_identity: self.closure_ecosystem_identity.as_deref(),
                cpe_coverage: self.cpe_coverage.as_deref(),
                closure_graph_admission: self.closure_graph_admission.as_deref(),
                nix_evaluation_policy: self.nix_evaluation_policy.as_deref(),
                ghc_boot_libraries: self.ghc_boot_libraries.as_deref(),
                compiler_advisory_identity: self.compiler_advisory_identity.as_deref(),
                nix_closure_contents: self.nix_closure_contents.as_deref(),
                go_mod_why: self.go_mod_why,
                deps_dev_outcomes: deps_dev_outcomes.as_deref(),
                vex_claims_omitted: vex_claims_omitted.as_deref(),
                nix_eval_system: self.nix_eval_system.as_deref(),
                nixpkgs_haskell_closure: self.nixpkgs_haskell_closure.as_deref(),
                scope_exemptions: self.scope_exemptions.as_deref(),
                vex_claims_unscoped: vex_claims_unscoped.as_deref(),
            },
        );
        // Milestone 076 — track per-component identifier matches so
        // we can emit a warn for any selector that matched zero
        // components (FR-010 / VR-076-004).
        let mut match_counts: std::collections::BTreeMap<usize, usize> =
            std::collections::BTreeMap::new();
        for i in 0..self.component_identifiers.len() {
            match_counts.insert(i, 0);
        }
        let (cdx_components, bom_refs) =
            self.build_components(effective_components, &mut match_counts, document_graph.subject_main_module.as_deref())?;
        // Spec 1654 (#1695, R7): a main module promoted to
        // `metadata.component` has no `components[]` entry, so its
        // properties came only from `metadata.rs`'s hand-picked list, which
        // lacked `waybill:source-type` (C1), `waybill:evidence-kind` (C4),
        // `waybill:closure-role` (C182) and the scope source (C203) that both
        // SPDX formats carry on the same package. Append what `components[]`
        // would emit for it, keeping the list's own entries first.
        //
        // Only when the subject has no twin in `components[]`. With several
        // main modules, milestone 860 keeps the promoted one there too, and
        // that entry already carries every property; the document then stays
        // as it was.
        if let Some(subject) = document_graph
            .subject_main_module
            .as_deref()
            .and_then(|p| effective_components.iter().find(|c| c.purl.as_str() == p))
        {
            let has_twin = cdx_components
                .as_array()
                .is_some_and(|cs| cs.iter().any(|c| c["bom-ref"].as_str() == Some(subject.purl.as_str())));
            if !has_twin {
                merge_subject_properties(&mut metadata, self.component_properties(subject, None));
            }
        }
        for (idx, count) in &match_counts {
            if *count == 0 {
                let flag = &self.component_identifiers[*idx];
                tracing::warn!(
                    selector = %flag.selector_purl,
                    scheme = flag.scheme.as_str(),
                    value = flag.value.as_str(),
                    "--component-id selector `{}` matched zero components; \
                     identifier `{}:{}` not attached",
                    flag.selector_purl,
                    flag.scheme.as_str(),
                    flag.value.as_str(),
                );
            }
        }
        // Spec 1677 (#1765, #1766): one coverage decision per document. It
        // covers every ecosystem, decides `assemblies` from inventory evidence
        // and the reason codes, and keeps milestone 866's `dependencies` rule
        // (reachable, not degraded). The SPDX bridges and SPDX 3's
        // dependency-claims read the same decision.
        let coverage = super::compositions::coverage(
            effective_components,
            inventory_evidence,
            Some(&graph_completeness),
            integrity,
            // Milestone 1278 (#1348) / 1378 (#1396): a closure read that skipped
            // a declaration, or left members' outputs unread, withholds the
            // root's dependency-completeness claim. Spec 1656 (#1720): the one
            // predicate, shared with the SPDX bridges and C105.
            crate::generate::graph_completeness::closure_read_gaps(
                self.nix_closure_summary.as_ref().map(|s| &s.read_outcome),
                self.nix_closure_contents_unread,
            )
            .any(),
            // Spec 1683 (FR-004): an archive was not descended into.
            self.archives_not_opened.is_some(),
            // Spec 1692 (FR-008): a cataloger's results are missing.
            super::compositions::root_loss(&self.cataloger_failures),
        );
        let compositions = build_compositions(integrity, &target_ref, &coverage);
        // Milestone 084 — when override has dropped main-module components,
        // closure-invariant fix: relationships whose `from` is one of the
        // dropped PURLs would otherwise leave a dangling `dependencies[].ref`
        // entry (the dropped PURL isn't in `components[]` and isn't
        // `metadata.component.bom-ref` under override).
        //
        // Milestone 086 — REWRITE rather than FILTER. The original
        // milestone-084 fix dropped these relationships entirely (Option A
        // in research §2), which left target_ref empty and triggered the
        // `dependencies.rs:78-91` primary-dep fallback to synthesize
        // edges from "components nothing else depends on". For projects
        // whose direct deps form a non-tree DAG (some direct deps are
        // also transitively depended on by other deps), the synthesis
        // silently dropped legitimate edges. Real-world reproduction:
        // hosted-guac-mgmt under `--root-name slack-notifier --root-
        // version narsa` lost 3 of 15 direct edges. Option B (rewrite)
        // re-anchors each dropped-main-module-keyed edge onto target_ref,
        // preserving every edge with the override identity and still
        // satisfying the closure invariant.
        // Milestone 860 (#863): retained main modules keep their own
        // edges, and the root is anchored TO them. This block used to
        // rewrite every edge sourced at a dropped module onto
        // `target_ref`; with the modules retained that would flatten the
        // workspace layer. Same helper the graph-completeness pre-pass
        // uses, so classification and emission see one topology.
        // Milestone 868 (#887): computed unconditionally now. The m860
        // guard keyed on `retained_main_module_purls` being non-empty, but a
        // project can declare resolves without having a retained main module
        // — on the measured target the resolve components would then never
        // be anchored, which is the defect this feature exists to fix. Both
        // helpers are no-ops when their respective inputs are absent, so the
        // unconditional form is equivalent for every pre-868 scan.
        let filtered_relationships_owned: Option<Vec<Relationship>> =
            Some(crate::generate::graph_completeness::anchor_resolve_components(
                &crate::generate::graph_completeness::anchor_retained_mainmod_edges(
                    relationships,
                    &retained_main_module_purls,
                    document_graph.subject_alias.as_deref(),
                    &target_ref,
                ),
                effective_components,
                &target_ref,
            ));
        let effective_relationships_base: &[Relationship] = filtered_relationships_owned
            .as_deref()
            .unwrap_or(relationships);
        // Milestone 158 US1 — append the workspace-peer synthetic
        // edges computed above so `build_dependencies` naturally
        // emits root → each-loser edges in the CDX `dependencies[]`
        // output. Reuses the same edge set the graph-completeness
        // BFS was run against for internal consistency.
        let effective_relationships_owned: Option<Vec<Relationship>> =
            if !m158_workspace_peer_edges.is_empty() {
                Some(
                    effective_relationships_base
                        .iter()
                        .cloned()
                        .chain(m158_workspace_peer_edges.iter().cloned())
                        .collect(),
                )
            } else {
                None
            };
        let effective_relationships: &[Relationship] = effective_relationships_owned
            .as_deref()
            .unwrap_or(effective_relationships_base);
        let deps = build_dependencies(effective_components, effective_relationships, &target_ref, self.cross_ecosystem_edges_report.as_ref(), Some(&bom_refs));
        // m1068 (#1039): the scan's VEX, against this document's `bom-ref`s.
        let mut vex_refs = super::vex::BomRefIndex::new(
            metadata
                .get("component")
                .and_then(|c| c.get("bom-ref"))
                .and_then(|v| v.as_str())
                .unwrap_or(target_ref.as_str())
                .to_string(),
        );
        vex_refs.add_components(cdx_components.as_array().map(Vec::as_slice).unwrap_or(&[]));
        for purl in retained_main_module_purls.iter().chain(&document_graph.subject_alias) {
            vex_refs.alias_root(purl);
        }
        let (vulnerabilities, vex_carried_omitted) =
            build_vulnerabilities(&self.vex_statements, &vex_refs);
        if vex_carried_omitted
            != vex_claims_omitted.as_deref().and_then(|v| v.parse().ok()).unwrap_or(0)
        {
            tracing::warn!(
                carried_omitted = vex_carried_omitted,
                counted_omitted = ?vex_claims_omitted,
                "VEX claims omitted from vulnerabilities[] differ from the C193 count",
            );
        }

        // Milestone 080 — build CDX 1.6 `bom.annotations[]` for the
        // user-supplied --metadata-comment, --annotator + --annotation-
        // comment pairs, and any 2nd+ Organization creators that don't
        // fit in metadata.manufacturer. Empty when user_metadata is
        // not active. Subjects[] points at the root component's bom-
        // ref so the CDX 1.6 schema's `subjects: required, uniqueItems`
        // contract is satisfied.
        let user_annotations = if self.user_metadata.is_active() {
            let root_bom_ref = metadata
                .get("component")
                .and_then(|c| c.get("bom-ref"))
                .and_then(|v| v.as_str())
                .unwrap_or(target_ref.as_str())
                .to_string();
            let timestamp = metadata
                .get("timestamp")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            super::metadata::build_user_annotations(
                &self.user_metadata,
                &root_bom_ref,
                &timestamp,
            )
        } else {
            Vec::new()
        };

        // Milestone 221 US4 — thread caller-supplied SBOM document
        // version (via `--sbom-version <N>`) into the CDX
        // `metadata.version` slot. `None` preserves the pre-m221
        // hardcoded `1` per FR-009 byte-identity.
        let bom_version: u32 = self
            .config
            .sbom_version
            .map(|v| v.as_u32())
            .unwrap_or(1);

        let mut bom = json!({
            "bomFormat": "CycloneDX",
            "specVersion": self.config.version.as_str(),
            "serialNumber": serial_number,
            "version": bom_version,
            "metadata": metadata,
            "components": cdx_components,
            "compositions": compositions,
            "dependencies": deps,
            "vulnerabilities": vulnerabilities
        });
        // Milestone 119 (#326) — supplement-declared `services[]`. The
        // section is omitted entirely when no supplement is in effect
        // OR the supplement declared zero services, preserving byte-
        // identity with pre-119 emission per FR-013 / SC-006.
        let supplement_services =
            crate::supplement::current_services().unwrap_or_default();
        let services_value = super::services::build_services(&supplement_services);
        if !services_value.is_null() {
            if let Some(obj) = bom.as_object_mut() {
                obj.insert("services".to_string(), services_value);
            }
        }
        if !user_annotations.is_empty() {
            if let Some(obj) = bom.as_object_mut() {
                obj.insert("annotations".to_string(), json!(user_annotations));
            }
        }

        Ok(bom)
    }

    /// Build the CycloneDX components array from resolved components.
    ///
    /// Components carrying `parent_purl = Some(parent)` are emitted
    /// nested under their parent's `component.components[]` array per
    /// CDX 1.6's nested-components shape — used today for Maven
    /// shade-plugin fat-jar vendored coords. Nested entries get a
    /// composite bom-ref (`<child-purl>#<parent-purl>`) so the CDX
    /// document's bom-ref uniqueness invariant holds even when the
    /// same coord appears nested under multiple parents AND
    /// standalone. Top-level entries (parent_purl = None) keep their
    /// plain-PURL bom-ref.
    ///
    /// If a component's declared parent_purl doesn't match any
    /// top-level component's PURL (orphan), we gracefully fall back to
    /// emitting it top-level with its plain-PURL bom-ref — better than
    /// losing the component entirely. This can happen when the Maven
    /// scanner couldn't identify a fat-jar's primary coord but still
    /// extracted vendored children.
    /// The `properties[]` of one component, as `components[]` emits them.
    ///
    /// Spec 1654 (#1695, R7): also called for a main module promoted to
    /// `metadata.component`, which copied a hand-picked subset of these and
    /// so dropped `waybill:source-type`, `waybill:evidence-kind`, the closure
    /// role and the scope source that SPDX carries on the same package.
    /// `match_counts` is `None` there: `--component-id` matches are counted,
    /// and their identifiers attached, only for `components[]`.
    fn component_properties(
        &self,
        component: &ResolvedComponent,
        mut match_counts: Option<&mut std::collections::BTreeMap<usize, usize>>,
    ) -> Vec<serde_json::Value> {
        let mut properties: Vec<serde_json::Value> = Vec::new();
        if !component.cpes.is_empty() {
            if component.cpes.len() > 1 {
                properties.push(json!({
                    "name": "waybill:cpe-candidates",
                    "value": serde_json::to_string(&component.cpes).unwrap_or_default()
                }));
            }
            // #1430 — grype reads `component.cpe` and `syft:cpe23`, so
            // a curated row's second vendor needs this to be matched.
            for cpe in crate::generate::cpe::secondary_cpes(component) {
                properties.push(json!({ "name": "syft:cpe23", "value": cpe }));
            }
        }

        // Include source file paths if configured and present.
        // Milestone 133 US2.1 (FR-012 Defect B): emit as JSON array
        // instead of pre-133's comma-separated string. Path
        // normalization (Defects A + C — rootfs-prefix-strip and
        // leading-`/`-strip) is done at source-population time in
        // `scan_fs::mod.rs`, so consumers here just serialize the
        // already-clean `source_file_paths` Vec.
        if self.config.include_source_files {
            if let Some(value) = crate::scan_fs::sbom_path::source_files_as_json_array(
                &crate::scan_fs::sbom_path::emitted_source_files(
                    &component.evidence.source_file_paths,
                    &self.config.scan_roots,
                ),
            ) {
                properties.push(json!({
                    "name": "waybill:source-files",
                    "value": value,
                }));
            }
        }

        // Milestone 052: `waybill:lifecycle-scope` property carrying
        // the finer-grained dev/build/test distinction that CDX 1.6's
        // 3-value native `scope` enum cannot express. The native
        // `scope: "excluded"` field is set on the component itself
        // (in the component-builder block above the properties array
        // — see the lifecycle_scope branch on `Component::scope`).
        // Constitution Principle V (v1.4.0): native fields take
        // precedence; this property carries the carve-out for
        // information the standard doesn't natively express.
        if self.config.include_dev {
            if let Some(scope) = component.lifecycle_scope.filter(|s| s.is_non_runtime()) {
                properties.push(json!({
                    "name": "waybill:lifecycle-scope",
                    "value": scope.as_str()
                }));
            }
        }
        // Milestone 112: `waybill:build-inclusion` property from
        // the typed `BuildInclusion` field. `unknown` carries no
        // native CDX construct (the 3-value `scope` enum cannot
        // express "undetermined"); `not-needed`'s PRIMARY signal is
        // the native `scope: "excluded"` set in the scope block —
        // this property carries the finer-grained reason
        // (contracts/annotations.md, Constitution V/X). The
        // companion `waybill:build-inclusion-derivation` flows
        // through the extra_annotations bag.
        if let Some(inclusion) = component.build_inclusion {
            properties.push(json!({
                "name": "waybill:build-inclusion",
                "value": inclusion.as_str()
            }));
        }
        // C203 — milestone 1277: which analysis concluded the component
        // is not in the artifact. Emitted only where the closure role
        // concluded it, so absence is a claim about this feature rather
        // than about the component (FR-009).
        if let Some(src) =
            crate::resolve::closure_role_scope::classification_source(component)
        {
            properties.push(json!({
                "name": crate::resolve::closure_role_scope::CLASSIFICATION_SOURCE,
                "value": src
            }));
        }
        // Milestone 199 — always-array shape. CDX `properties[].value`
        // is a string; the JSON array is serialized-into-string per
        // the m197 contracts/annotation-shapes.md wire contract.
        if !component.requirement_ranges.is_empty() {
            properties.push(json!({
                "name": "waybill:requirement-ranges",
                "value": serde_json::to_string(&component.requirement_ranges).unwrap_or_default(),
            }));
        }
        if let Some(ref src_type) = component.source_type {
            properties.push(json!({
                "name": "waybill:source-type",
                "value": src_type
            }));
        }
        // `waybill:co-owned-by` — set by the Maven JAR walker on
        // coords extracted from JARs whose bytes are ALSO claimed
        // by an OS package-db reader (RPM/deb/apk). Value is the
        // owner ecosystem. Downstream consumers can filter on this
        // property to collapse dual-identity components to a
        // single view (e.g. drop the Maven coord when they only
        // want distro-level CVE tracking via the RPM component).
        // See docs/ecosystems.md ("Dual-identity: JAR-embedded
        // Maven coords in RPM-owned artifacts" for rationale.
        if let Some(ref owner) = component.co_owned_by {
            properties.push(json!({
                "name": "waybill:co-owned-by",
                "value": owner
            }));
        }
        // Evidence-derived provenance properties. Replaces the
        // former `evidence.identity[].tools` entries — those fail
        // CDX 1.6 schema because `tools[]` must be bom-refs to
        // declared BOM elements, which source_connection_ids and
        // deps.dev markers are not. Properties are the idiomatic
        // home for scanner-specific provenance data.
        properties.extend(evidence_to_properties(&component.evidence));
        // `waybill:sbom-tier` — the traceability-ladder classifier
        // introduced in milestone 002 (spec FR-021a, research R13).
        // Emitted on every component that carries one. Values:
        // build | deployed | analyzed | source | design.
        if let Some(ref tier) = component.sbom_tier {
            properties.push(json!({
                "name": "waybill:sbom-tier",
                "value": tier
            }));
        }
        // `waybill:npm-role` — feature 005 US1 (spec FR-001, FR-003).
        // Emitted only on npm components discovered inside npm's own
        // bundled tree (`**/node_modules/npm/node_modules/**`) during
        // --image scans. Value: `internal`. Absent on application
        // deps (the vast majority) and on all --path-mode scans,
        // where the internals are filtered out before they reach
        // the builder. See data-model.md §PackageDbEntry.npm_role.
        if let Some(ref role) = component.npm_role {
            properties.push(json!({
                "name": "waybill:npm-role",
                "value": role
            }));
        }
        // `waybill:raw-version` — feature 005 US4 (spec FR-013).
        // Verbatim `VERSION-RELEASE` string from the rpmdb header.
        // Populated on every rpm component so downstream consumers
        // can cross-reference `rpm -qa`'s `%{VERSION}-%{RELEASE}`
        // column without re-parsing the PURL. Absent on non-rpm
        // components today; reserved for other ecosystems to opt
        // in later via the same field on `PackageDbEntry`.
        if let Some(ref raw) = component.raw_version {
            properties.push(json!({
                "name": "waybill:raw-version",
                "value": raw
            }));
        }
        // `waybill:buildinfo-status` — milestone 003 (spec FR-015).
        // Emitted ONLY on file-level Go binary components where
        // `runtime/debug.BuildInfo` couldn't be recovered. Operators
        // distinguish "no modules found" from "scan failed" via the
        // value: `"missing"` (stripped binary, magic absent) or
        // `"unsupported"` (Go <1.18 pre-inline format).
        if let Some(ref status) = component.buildinfo_status {
            properties.push(json!({
                "name": "waybill:buildinfo-status",
                "value": status
            }));
        }
        // `waybill:evidence-kind` — milestone 004 (spec FR-004,
        // contracts/schema.md). Canonical enum identifying how the
        // component was discovered. Consumers filter by this.
        // Valid values enforced by `debug_assert!` per data-model.md
        // §Validation rules.
        //
        // Binary-reader kinds come from `BINARY_EVIDENCE_KINDS` rather
        // than a copy here: a copy omitted `cargo-auditable` and panicked
        // debug builds on every cargo-auditable binary (#1399). That
        // constant is checked against the readers' source by
        // `binary_evidence_kind_drift`. Package-database kinds are still
        // listed by hand below.
        if let Some(ref kind) = component.evidence_kind {
            debug_assert!(
                crate::scan_fs::binary::BINARY_EVIDENCE_KINDS.contains(&kind.as_str())
                    || matches!(
                        kind.as_str(),
                        "rpm-file"
                            | "rpmdb-sqlite"
                            | "rpmdb-bdb"
                            | "alpm-local-db"
                            | "brew-install-receipt"
                            | "brew-cask-metadata"
                            | "pubspec-lock"
                            | "pubspec-yaml"
                            | "composer-lock"
                            | "composer-json"
                            | "composer-installed-json"
                            | "cocoapods-podfile-lock"
                            | "cocoapods-podfile"
                            | "cocoapods-manifest-lock"
                            | "mix-lock"
                            | "mix-exs"
                            | "rebar-lock"
                            | "rebar-config"
                            | "app-src"
                            | "sbt-lock"
                            | "sbt-build"
                            | "cabal-freeze"
                            | "stack-yaml-lock"
                            | "cabal-pkg-descriptor"
                            // Milestone 1273 (#1278) — the hpack reader. A
                            // component described from a `package.yaml` is
                            // distinguishable from one described from a
                            // `*.cabal`, which is how FR-002's "the document
                            // MUST record which" is satisfied per component.
                            | "hpack-manifest"
                            // Milestone 925 (#946) — Nix flake.lock reader.
                            | "nix-flake-lock"
                            // Milestone 169 (T013, closes #500) — ipk
                            // archive-file reader + opkg installed-DB
                            // hardening. See spec.md FR-009 + FR-015.
                            | "ipk-file"
                            | "opkg-status-db"
                            // Milestone 188 (#455) — Helm chart reader.
                            // Chart-level components carry
                            // `helm-chart-yaml` or `helm-chart-lock`;
                            // image-ref components extracted from
                            // `templates/*.yaml` carry
                            // `helm-template-image-ref`.
                            | "helm-chart-yaml"
                            | "helm-chart-lock"
                            | "helm-template-image-ref"
                    ),
                "waybill:evidence-kind value '{kind}' is neither a binary evidence \
                 kind (`BINARY_EVIDENCE_KINDS`, scan_fs/binary/mod.rs) nor a \
                 package-database kind listed at this assertion"
            );
            properties.push(json!({
                "name": "waybill:evidence-kind",
                "value": kind
            }));
        }
        // Milestone 004 US2 binary-component properties. Each is
        // emitted only when Some(...) — the absence of the property
        // is itself informative (e.g. no `waybill:binary-class` =
        // non-binary component).
        if let Some(ref confidence) = component.confidence {
            debug_assert!(
                crate::scan_fs::binary::BINARY_CONFIDENCE_VALUES
                    .contains(&confidence.as_str()),
                "waybill:confidence value '{confidence}' is not in \
                 `BINARY_CONFIDENCE_VALUES` (scan_fs/binary/mod.rs)"
            );
            properties.push(json!({
                "name": "waybill:confidence",
                "value": confidence
            }));
        }
        if let Some(ref class) = component.binary_class {
            debug_assert!(
                matches!(class.as_str(), "elf" | "macho" | "pe" | "llvm-bitcode" | "clang-offload-bundle" | "archive" | "ar"),
                "waybill:binary-class value '{class}' is not in {{elf, macho, pe, llvm-bitcode, clang-offload-bundle, archive, ar}}"
            );
            properties.push(json!({
                "name": "waybill:binary-class",
                "value": class
            }));
        }
        if let Some(stripped) = component.binary_stripped {
            properties.push(json!({
                "name": "waybill:binary-stripped",
                "value": if stripped { "true" } else { "false" }
            }));
        }
        if let Some(ref linkage) = component.linkage_kind {
            debug_assert!(
                matches!(linkage.as_str(), "dynamic" | "static" | "mixed"),
                "waybill:linkage-kind value '{linkage}' is not in {{dynamic, static, mixed}}"
            );
            properties.push(json!({
                "name": "waybill:linkage-kind",
                "value": linkage
            }));
        }
        if component.detected_go == Some(true) {
            properties.push(json!({
                "name": "waybill:detected-go",
                "value": "true"
            }));
        }
        if component.shade_relocation == Some(true) {
            properties.push(json!({
                "name": "waybill:shade-relocation",
                "value": "true"
            }));
        }
        if let Some(ref packed) = component.binary_packed {
            debug_assert!(
                matches!(packed.as_str(), "upx" | "none"),
                "waybill:binary-packed value '{packed}' is not in the canonical \
                 enum (upx | none); milestone-096 Q2 always-emits 'none' on \
                 file-level components when no packer is detected"
            );
            properties.push(json!({
                "name": "waybill:binary-packed",
                "value": packed
            }));
        }

        // Milestone 023: generic per-component annotation bag.
        // Each entry surfaces as a CycloneDX property. Strings
        // pass through verbatim; other JSON values are
        // serde_json-stringified (matches the existing convention
        // for array- and object-shaped CDX property values).
        //
        // Milestone 127: filter out internal-only keys (the
        // `waybill:is-workspace-root` signal that drives root-selector
        // logic but is NOT meant to surface in emitted SBOMs).
        // Issue #940: a property name already emitted from a typed field
        // must not be emitted again from the bag.
        //
        // Seven readers populate BOTH slots for the same fact — cocoapods,
        // composer, dart, elixir, erlang, haskell and scala — and the
        // emitter rendered each, so `waybill:source-type` appeared twice on
        // every component they produced: 61 components across the public
        // corpus, 21 on one reference repository.
        //
        // The m145 US3 guard below covers this, but only for a hardcoded
        // list (`waybill:source-files`) and only by skipping the bag entry
        // UNCONDITIONALLY. That is unsafe to extend: `source_type` is an
        // `Option`, so a reader may write the annotation without setting
        // the typed field, and an unconditional skip would then drop the
        // value entirely rather than deduplicate it. Composer and dart do
        // write more annotations than typed fields.
        //
        // So the check is what was already emitted, not what might be. It
        // needs no list, cannot lose a value that has no other source, and
        // covers keys added later — which matters because this defect was
        // reintroduced in new code (the m925 nix reader) days after the
        // issue describing it was written.
        let emitted_names: std::collections::HashSet<String> = properties
            .iter()
            .filter_map(|p| p.get("name").and_then(|n| n.as_str()).map(str::to_string))
            .collect();
        for (key, value) in &component.extra_annotations {
            if crate::generate::root_selector::is_internal_emission_key(key)
                || crate::generate::root_selector::is_field_owned_annotation_key(key)
            {
                // Milestone 145 US3 (FR-009): skip keys already
                // emitted from a field-derived source (e.g.,
                // `waybill:source-files` comes from
                // `c.evidence.source_file_paths` higher up in
                // this function — re-emitting from the bag
                // would double-stamp and produce value drift.
                continue;
            }
            if key == crate::scan_fs::package_db::licence_files::ANN_LICENCE_FILES {
                // Spec 1713: CycloneDX carries these paths natively, as each
                // licence's `url` (above). C263 is the SPDX formats' bridge.
                continue;
            }
            if key == crate::scan_fs::package_db::nix::closure::emit::ANN_CLOSURE_PATCHES {
                // Milestone 1035: CycloneDX carries these in native
                // `pedigree.patches[]` just above, so re-emitting the
                // annotation here would state the same fact twice in one
                // document. SPDX 2.3 and SPDX 3 have no `pedigree` and do
                // carry the annotation — the one place the three formats
                // differ in capability rather than spelling. This cannot
                // use `is_field_owned_annotation_key`, which both the CDX
                // and SPDX pass-throughs consult and which would therefore
                // drop it from SPDX too.
                continue;
            }
            if emitted_names.contains(key.as_str()) {
                // Already emitted from a typed field above (#940). The
                // typed slot wins: it is emitted first, and where the two
                // have diverged it was the typed one that carried the
                // current value (m925's requirement-ranges, where the bag
                // held a stale subset after the dedup pass unioned the
                // typed field).
                tracing::debug!(
                    component = %component.purl.as_str(),
                    key = key.as_str(),
                    "cdx: annotation duplicates a field-derived property; keeping the field value (#940)"
                );
                continue;
            }
            let value_str = match value {
                serde_json::Value::String(s) => s.clone(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            properties.push(json!({
                "name": key,
                "value": value_str,
            }));
        }

        // Milestone 210: per-component compiler-pipeline attribution
        // (C130 + C131 + C134). Only emitted when the scan was
        // invoked via `waybill trace` AND at least one compiler
        // invocation was captured. Matched via write-set intersection
        // with the component's known file paths per
        // contracts/annotations.md A-1/A-2/A-5. `Traced` ⇒ both C130
        // (source-read-set payload) + C131 (source label).
        // `Unknown` ⇒ C131 only. C134 = `"true"` when the doc-scope
        // completeness is `Partial(AttachLate)` — the trace attached
        // mid-build so every captured component potentially has a
        // partial read-set (best-effort per-component signal from
        // doc-scope truth; per-invocation granularity is a future
        // milestone). No pipeline ⇒ none of the three, preserving
        // byte-identity for scan-mode consumers.
        if let Some(ref pipeline) = self.compiler_pipeline {
            let mapping = crate::generate::compiler_pipeline_annotation::map_component_to_source_read_set(
                component,
                pipeline,
            );
            if let Some(payload) = mapping.payload {
                properties.push(json!({
                    "name": "waybill:source-read-set",
                    "value": serde_json::to_string(&payload).unwrap_or_default(),
                }));
            }
            properties.push(json!({
                "name": "waybill:read-set-source",
                "value": mapping.source.as_wire_str(),
            }));
            if matches!(
                pipeline.completeness,
                waybill_common::attestation::compiler_pipeline::CompletenessState::Partial {
                    reason: waybill_common::attestation::compiler_pipeline::PartialReason::AttachLate,
                }
            ) {
                properties.push(json!({
                    "name": "waybill:trace-attach-late",
                    "value": "true",
                }));
            }
        }

        // Milestone 076: per-component user-defined identifiers
        // from `--component-id <PURL>=<scheme>:<value>` flags.
        // Match by byte-equality of `purl` per research §5; append
        // matching entries AFTER pre-existing properties (research
        // §6 — preserve original positions, lex-sort the new
        // entries by `(scheme, value)`).
        let mut new_per_component_props: Vec<(String, String)> = Vec::new();
        for (idx, flag) in self.component_identifiers.iter().enumerate() {
            if flag.selector_purl == component.purl.as_str() {
                let Some(counts) = match_counts.as_deref_mut() else { continue };
                *counts.entry(idx).or_insert(0) += 1;
                new_per_component_props.push((
                    flag.scheme.as_str().to_string(),
                    flag.value.as_str().to_string(),
                ));
            }
        }
        new_per_component_props.sort();
        new_per_component_props.dedup();
        for (name, value) in new_per_component_props {
            properties.push(json!({
                "name": name,
                "value": value,
            }));
        }
        properties
    }

    fn build_components(
        &self,
        components: &[ResolvedComponent],
        match_counts: &mut std::collections::BTreeMap<usize, usize>,
        subject_main_module: Option<&str>,
    ) -> anyhow::Result<(serde_json::Value, BomRefIndex)> {
        // Milestones 053 (Go) + 064 (cargo) FR-001a: a main-module is
        // emitted via CDX `metadata.component` per Constitution
        // Principle V (native BOM-subject construct). Skip it here so
        // it does NOT also appear as a sibling in the top-level
        // `components[]` array — sibling-emission is the pre-053
        // pattern these milestones replace. Edges from the main-
        // module to direct deps continue to emit via `dependencies[]`
        // because the existing edge-emission loop reads relationships
        // keyed by the main-module's PURL, which
        // `metadata.component.bom-ref` matches.
        //
        // **Multi-main-module case (cargo workspace, polyglot)**:
        // when N > 1 main-modules exist, NONE are promoted to
        // `metadata.component` (see `metadata.rs` — the placeholder
        // path is used instead). In that case all N main-modules
        // MUST emit normally in `components[]` so consumers can find
        // every workspace member. We detect this by counting the
        // main-modules: skip from `components[]` only when there's
        // exactly one (matching `metadata.rs`'s promotion predicate).
        // Spec 1618 (#1616): counted over the root candidates, as
        // `select_root` counts them, so a CMake project that cannot be the
        // subject is neither counted nor held back. Without CMake projects
        // this is every main module, as before.
        let candidate_purls: std::collections::HashSet<&str> = crate::generate::root_selector::root_candidates(
            components,
            components
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str()) == Some("main-module")
                })
                .map(|(i, _)| i)
                .collect(),
        )
        .into_iter()
        .map(|i| components[i].purl.as_str())
        .collect();
        let main_module_count = candidate_purls.len();
        let is_main_module = |c: &ResolvedComponent| candidate_purls.contains(c.purl.as_str());
        // #1170 — `main_module_count == 1` is no longer sufficient to
        // mean "promoted". When the operator names `--image`, the image
        // itself is the subject (root_selector ladder branch 1b), so the
        // lone main module is NOT in `metadata.component` and must emit
        // in `components[]` like any other package. Skipping it on count
        // alone dropped it from the document entirely: it was neither
        // the subject nor a sibling, and its manifest then resurfaced as
        // an unattributed file-tier component.
        //
        // Milestone 1377 — the same failure under the evaluated-package
        // rung: when the closure root is the subject, a lone main module
        // that is not that root is a sibling and must stay in
        // `components[]`. Only the root itself is promoted, and only when
        // it is a main module (the moat shape), as before.
        let subject_is_a_main_module =
            self.config.scan_target_kind != crate::generate::root_selector::ScanTargetKind::ExplicitImage;
        let evaluated = crate::generate::root_selector::evaluated_nix_package(
            components,
            self.config.scan_target_kind,
        )
        .and_then(|i| components.get(i))
        .map(|c| c.purl.as_str().to_string());
        // Spec 1618: a CMake project the selector made the subject is in
        // `metadata.component` whatever the count, so it is held back here
        // too. Other ecosystems keep the count rule unchanged, which lists a
        // root chosen from several main modules twice (#1633).
        let subject_cmake_project = subject_main_module.filter(|p| {
            components.iter().any(|c| c.purl.as_str() == *p && crate::scan_fs::package_db::cmake::projects::is_cmake_project(c))
        });
        let is_promoted_main_module = |c: &ResolvedComponent| {
            (subject_is_a_main_module
                && main_module_count == 1
                && is_main_module(c)
                // Spec 1695 (#1851) — the same failure a third time: a lone
                // main module the selector did not make the subject, because
                // it does not contain what the scan lost, is a sibling of the
                // placeholder root and stays in `components[]`.
                && !crate::generate::root_selector::is_uncontained(c)
                && evaluated.as_deref().is_none_or(|p| p == c.purl.as_str()))
                || subject_cmake_project == Some(c.purl.as_str())
        };

        // First pass: the PURLs a child can nest under — every emitted
        // component, not only top-level ones (spec 1536: package → binary →
        // identification is three levels). Orphans fall back to top-level.
        let present_purls: std::collections::HashSet<String> = components
            .iter()
            .filter(|c| !is_promoted_main_module(c))
            .map(|c| c.purl.as_str().to_string())
            .collect();

        // Build one JSON entry per component up front, keyed by the
        // component's canonical PURL (plus its parent_purl, so two
        // nested siblings with the same PURL under different parents
        // don't collide). We'll fold children into their parents
        // in a second pass.
        let mut cdx_components: Vec<serde_json::Value> = Vec::new();
        // Map from parent PURL to list of child entry indices into
        // cdx_components. Children get stripped from cdx_components
        // after folding.
        let mut children_indices_by_parent: std::collections::BTreeMap<
            String,
            Vec<usize>,
        > = std::collections::BTreeMap::new();
        // Per entry: its PURL and whether it nests. The final `bom-ref`,
        // which carries the ancestor chain, is set when the tree is built.
        let mut entry_purls: Vec<String> = Vec::new();
        let mut entry_nests: Vec<bool> = Vec::new();

        for component in components {
            // Milestone 053: skip the Go main-module — it lives in
            // `metadata.component`, not `components[]`.
            if is_promoted_main_module(component) {
                continue;
            }
            // This entry's parent, when the parent is emitted. Orphans
            // (declared parent absent) are demoted to top-level. The plain
            // PURL is a placeholder `bom-ref`: a nested entry's is rewritten
            // to `<purl>#<parent bom-ref>` when the tree is assembled.
            let effective_parent: Option<&String> = component
                .parent_purl
                .as_ref()
                .filter(|p| present_purls.contains(p.as_str()) && p.as_str() != component.purl.as_str());
            let bom_ref = component.purl.as_str().to_string();
            // Milestone 133 US1.B: file-tier components carry a
            // `waybill:component-tier = "file"` annotation. When
            // present, override `type` to the CDX-native `"file"`
            // (per FR-001) and OMIT `purl` (per FR-009 — the
            // placeholder PURL is in-process identity only; the
            // wire shape has no PURL for file-tier).
            let is_file_tier = component
                .extra_annotations
                .get(crate::scan_fs::file_tier::COMPONENT_TIER_KEY)
                .and_then(|v| v.as_str())
                == Some(crate::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE);
            let mut entry = if is_file_tier {
                json!({
                    "type": crate::scan_fs::file_tier::FILE_TIER_CDX_TYPE,
                    "name": component.name,
                    "version": component.version,
                    "bom-ref": bom_ref,
                    "evidence": build_evidence(&component.evidence, &component.occurrences, None)
                })
            } else {
                // Milestone 105 phase 2E: extra (None, &[]) params are
                // the cross-reader-dedup emission slots. Wired through
                // by US1-US6 reader phases — until then the call shape
                // produces byte-identical output to the pre-milestone-
                // 105 builder.
                //
                // Milestone 191 (#558): omit `version` field entirely
                // when component.version is empty (design-tier
                // component with no source-tier resolution). Matches
                // purl-spec convention where the versionless PURL is
                // the canonical shape. Build the entry via
                // `serde_json::Map` so the version key can be
                // conditionally absent (vs `json!({...})` which always
                // materializes every listed key).
                let mut base = serde_json::Map::new();
                base.insert(
                    "type".to_string(),
                    // Spec 1535: a declared dataset is CycloneDX's native `data`.
                    json!(if is_dataset(component) { "data" } else { binary_role_to_cdx_type(component.binary_role) }),
                );
                base.insert("name".to_string(), json!(component.name));
                if !component.version.is_empty() {
                    base.insert("version".to_string(), json!(component.version));
                }
                base.insert("purl".to_string(), json!(component.purl.as_str()));
                base.insert("bom-ref".to_string(), json!(bom_ref));
                // Milestone 1366 (#1365) — a derived identifier is recorded in
                // CycloneDX's own `evidence.identity[]`, per Constitution
                // Principle V's native-field precedence. The C207 evidence tag
                // itself is the generic `waybill:closure-ecosystem-identity`
                // property emitted below (#1442).
                let derived_identity = component
                    .extra_annotations
                    .get(crate::scan_fs::package_db::nix::closure::ecosystem_identity::ANN_ECOSYSTEM_IDENTITY)
                    .and_then(|v| v.as_str())
                    .map(|_| super::evidence::DerivedIdentity {
                        concluded_value: component.purl.as_str(),
                    });
                base.insert(
                    "evidence".to_string(),
                    build_evidence(
                        &component.evidence,
                        &component.occurrences,
                        derived_identity,
                    ),
                );
                serde_json::Value::Object(base)
            };

            // Milestone 1035 (#1034, #1040): native `pedigree.patches[]` for
            // closure members that apply patches. waybill's first use of
            // `pedigree`. Matched on (name, version) because that is the
            // identity nix records and the identity the component carries;
            // the closure's own store hashes do not survive into the
            // document. Absent entirely for components with no patches, and
            // for every component when `--nix-closure` is off.
            if let Some(p) = super::pedigree::from_annotation(component) {
                entry["pedigree"] = p;
            }

            // Milestone 1377 (FR-008) — where this closure component's CPE
            // came from, in CycloneDX's own `evidence.identity[]`.
            if let Some(ev) = entry.get_mut("evidence") {
                super::evidence::append_cpe_identity(ev, component);
            }

            // Milestone 052/part-2: native CDX `scope` field. Per
            // FR-010, components with non-Runtime lifecycle_scope
            // emit `scope: "excluded"` (CDX 1.6 enum value meaning
            // "not in deployment footprint"). Runtime + None omit
            // the field (default = `required`). The dev-vs-build-
            // vs-test distinction lives in the
            // `waybill:lifecycle-scope` property emitted later in
            // the properties[] block — CDX's 3-value `scope` enum
            // doesn't express that finer split.
            if self.config.include_dev {
                if let Some(scope) = component.lifecycle_scope {
                    if scope.is_non_runtime() {
                        entry["scope"] = json!("excluded");
                    }
                }
            }

            // Milestone 112 (T016): `BuildInclusion::NotNeeded`
            // components emit the native `scope: "excluded"`
            // UNCONDITIONALLY — independent of the include-dev gate
            // above (clarification 2026-06-11). Rationale: `go mod
            // why` proved the production build does not need this
            // module, which is a build-graph fact, not a lifecycle-
            // scope preference the operator can toggle. The component
            // is kept in the SBOM (never dropped by scope filtering —
            // its lifecycle_scope stays `None`, so `--exclude-scope`
            // can't match it) with the finer-grained reason carried by
            // the `waybill:build-inclusion` property below.
            if component.build_inclusion
                == Some(waybill_common::resolution::BuildInclusion::NotNeeded)
            {
                entry["scope"] = json!("excluded");
            }

            // Milestone 1277 (#1342): a closure member whose nix role says it
            // is not in the artifact emits `scope: "excluded"` — the CDX 1.6
            // enum value defined as "not reachable within a call graph at
            // runtime".
            //
            // **Unconditional, like the m112 block above and for the same
            // reason.** How nix referenced a derivation is a build-graph
            // fact read from nix's own dependency fields, not a
            // lifecycle-scope preference the operator can toggle. Routing it
            // through `lifecycle_scope` instead would have put it inside the
            // `include_dev` gate, so a default scan would set no scope at
            // all — and would have made `--exclude-scope build` able to drop
            // these components, which is the opposite of the intent: the
            // `unreferenced` ones are emitted precisely because m1035
            // measured `jq` and `lua` there carrying 6 of one project's 18
            // CVEs. See specs/1277-closure-role-scope/research.md R1-R2.
            //
            // The four-way role distinction stays in `waybill:closure-role`,
            // which CDX's three-value enum cannot express; this field
            // carries only what it can.
            if component
                .artifact_presence
                .is_some_and(|p| p.is_absent_from_artifact())
            {
                entry["scope"] = json!("excluded");
            }

            // Include hashes if configured.
            if self.config.include_hashes && !component.hashes.is_empty() {
                let hashes: Vec<serde_json::Value> = component
                    .hashes
                    .iter()
                    .map(|h| {
                        json!({
                            "alg": format!("{}", h.algorithm).to_uppercase().replace("SHA", "SHA-"),
                            "content": h.value.as_str()
                        })
                    })
                    .collect();
                entry["hashes"] = json!(hashes);
            }

            // CDX 1.6 license emission. Two shapes per item:
            // - `{"license": {"id": "<SPDX>", "acknowledgement": "..."}}`
            //   for single-identifier licenses on the SPDX list.
            //   sbomqs's `comp_with_valid_licenses` requires this form.
            // - `{"expression": "<expr>", "acknowledgement": "..."}` for
            //   compound (AND/OR/WITH), unknown identifiers, LicenseRefs.
            //
            // The `acknowledgement` enum (CDX 1.6) distinguishes:
            // - "declared" — what the package author asserted in their
            //   manifest (waybill: `component.licenses`)
            // - "concluded" — result of comprehensive analysis
            //   (waybill: `component.concluded_licenses`, populated by
            //   the ClearlyDefined enrichment source)
            // sbomqs's `comp_with_licenses`, `comp_with_valid_licenses`,
            // `comp_no_deprecated_licenses`, `comp_no_restrictive_licenses`
            // all read concluded; `comp_with_declared_licenses` reads
            // declared.
            // CDX 1.6 `licenses` schema is oneOf:
            // - An array of `{license: {id/name, ...}}` objects (any
            //   length), OR
            // - An array of exactly ONE `{expression: ...}` entry.
            // Mixing the two shapes, or emitting multiple expression
            // entries, is a schema error. We accumulate both declared
            // + concluded sources, split `A OR B` compounds into
            // individual ids when possible, and fall back to a single
            // expression entry (concluded > declared) only when a
            // genuine compound remains.
            let mut final_licenses = super::licenses::render_licenses(
                &component.licenses,
                &component.concluded_licenses,
            );
            // Spec 1713 (FR-005, FR-007): a declared licence read from a
            // licence file carries that file as its native `url`, and a
            // text licence its text. The `expression` form has no `url`.
            if let Some(sources) = component
                .extra_annotations
                .get(crate::scan_fs::package_db::licence_files::LICENCE_SOURCES_KEY)
                .and_then(|v| v.as_object())
            {
                for l in &mut final_licenses {
                    let Some(lic) = l.get_mut("license").and_then(|v| v.as_object_mut()) else { continue };
                    if lic.get("acknowledgement").and_then(|v| v.as_str()) != Some("declared") {
                        continue;
                    }
                    let key = lic.get("id").or_else(|| lic.get("name")).and_then(|v| v.as_str()).map(str::to_string);
                    let Some(source) = key.and_then(|k| sources.get(&k)) else { continue };
                    if let Some(text) = source.get("text").and_then(|v| v.as_str()) {
                        lic.insert("text".into(), json!({ "content": text, "contentType": "text/plain" }));
                    }
                    if let Some(path) = source.get("path").and_then(|v| v.as_str()) {
                        lic.insert("url".into(), json!(crate::generate::bsi::iri_path(path)));
                    }
                }
            }
            if !final_licenses.is_empty() {
                entry["licenses"] = json!(final_licenses);
            }

            // Include supplier if present.
            if let Some(ref supplier) = component.supplier {
                entry["supplier"] = json!({
                    "name": supplier
                });
            }

            // External references — VCS repos, homepages, etc.
            // Drives sbomqs `comp_with_source_code` when a `vcs`
            // entry is present.
            if !component.external_references.is_empty() {
                let refs: Vec<serde_json::Value> = component
                    .external_references
                    .iter()
                    .map(|r| json!({ "type": r.ref_type, "url": r.url }))
                    .collect();
                entry["externalReferences"] = json!(refs);
            }

            // Spec 1712 (#1906, FR-006): under `--profile bsi-tr-03183`, the
            // TR's `distribution` reference for a component's deployable
            // file, with its SHA-512 and a schema-valid relative `url`.
            let deployable = if self.config.bsi { crate::generate::bsi::deployable(component) } else { None };
            if let Some(d) = &deployable {
                let mut r = json!({ "type": "distribution", "url": d.url });
                if let (true, Some(h)) = (self.config.include_hashes, &d.sha512) {
                    r["hashes"] = json!([{ "alg": "SHA-512", "content": h }]);
                }
                match entry["externalReferences"].as_array_mut() {
                    Some(refs) => refs.push(r),
                    None => entry["externalReferences"] = json!([r]),
                }
            }

            // CycloneDX `component.cpe` is single-valued. Emit the first
            // (highest-signal) synthesized candidate there; stash the full
            // vendor-candidate list under a property so downstream NVD
            // matchers can take the union of heuristics instead of being
            // locked to one guess.
            if !component.cpes.is_empty() {
                entry["cpe"] = json!(component.cpes[0]);
            }
            let mut properties = self.component_properties(component, Some(&mut *match_counts));
            if let Some(d) = &deployable {
                properties.push(json!({ "name": crate::generate::bsi::FILENAME_PROPERTY, "value": d.filename }));
            }

            if !properties.is_empty() {
                entry["properties"] = json!(properties);
            }

            // Record index for parent-child folding. Orphans whose
            // declared parent isn't in the top-level set get routed
            // to top-level (effective_parent is None).
            let pushed_index = cdx_components.len();
            cdx_components.push(entry);
            entry_purls.push(component.purl.as_str().to_string());
            entry_nests.push(effective_parent.is_some());
            if let Some(parent) = effective_parent {
                children_indices_by_parent
                    .entry(parent.clone())
                    .or_default()
                    .push(pushed_index);
            }
        }

        // Fold children into their parents, recursively. A child goes under
        // every emitted copy of its parent's PURL: one binary vendored by
        // two packages holds the same identifications in each (spec 1536
        // V4). Each nested `bom-ref` is `<purl>#<parent bom-ref>`, so the
        // ancestor chain keeps it unique. Roots keep the plain PURL; that is
        // the pre-1536 shape for every one-level nesting.
        let mut placed = vec![false; cdx_components.len()];
        let mut bom_refs = BomRefIndex::default();
        let mut tops: Vec<(usize, serde_json::Value)> = Vec::new();
        let mut path: Vec<usize> = Vec::new();
        let ctx = FoldCtx {
            entries: &cdx_components,
            purls: &entry_purls,
            children: &children_indices_by_parent,
        };
        for (i, nests) in entry_nests.iter().enumerate() {
            if !nests {
                tops.push((i, ctx.assemble(i, None, &mut path, &mut placed, &mut bom_refs)));
            }
        }
        // Entries no root reaches (a parent cycle) are emitted top-level
        // rather than lost.
        for i in 0..cdx_components.len() {
            if !placed[i] {
                tops.push((i, ctx.assemble(i, None, &mut path, &mut placed, &mut bom_refs)));
            }
        }
        tops.sort_by_key(|(i, _)| *i);
        let cdx_components: Vec<serde_json::Value> = tops.into_iter().map(|(_, v)| v).collect();

        Ok((json!(cdx_components), bom_refs))
    }
}

/// Spec 1536: each PURL's emitted copies, as `(bom-ref, parent bom-ref)`.
/// `dependencies` resolves edges, which are keyed by PURL, through it.
pub(crate) type BomRefIndex = std::collections::BTreeMap<String, Vec<(String, Option<String>)>>;

struct FoldCtx<'a> {
    entries: &'a [serde_json::Value],
    purls: &'a [String],
    children: &'a std::collections::BTreeMap<String, Vec<usize>>,
}

impl FoldCtx<'_> {
    fn assemble(
        &self,
        i: usize,
        parent_ref: Option<&str>,
        path: &mut Vec<usize>,
        placed: &mut [bool],
        refs: &mut BomRefIndex,
    ) -> serde_json::Value {
        let mut e = self.entries[i].clone();
        let bom_ref = match parent_ref {
            Some(p) => format!("{}#{}", self.purls[i], p),
            None => self.purls[i].clone(),
        };
        e["bom-ref"] = json!(bom_ref);
        placed[i] = true;
        refs.entry(self.purls[i].clone())
            .or_default()
            .push((bom_ref.clone(), parent_ref.map(str::to_string)));
        path.push(i);
        let mut nested: Vec<serde_json::Value> = Vec::new();
        for &k in self.children.get(&self.purls[i]).into_iter().flatten() {
            if !path.contains(&k) {
                nested.push(self.assemble(k, Some(&bom_ref), path, placed, refs));
            }
        }
        path.pop();
        if !nested.is_empty() {
            e["components"] = json!(nested);
        }
        e
    }
}

/// Split an SPDX expression of the shape `A OR B OR C` OR
/// `A AND B AND C` into its constituent identifiers. Returns `None`
/// for expressions that mix operators, contain `WITH`, parentheses,
/// license refs, or any component that isn't a bare SPDX-list
/// identifier — those can't be represented as a set of independent
/// `{license: {id}}` entries without losing semantics.
///
/// Motivation: CDX 1.6 allows only ONE `{expression}` entry per
/// `licenses[]` array, and sbomqs `comp_with_licenses` scores credit
/// on `license.id` / `license.name` only, not on `expression`. So
/// `Apache-2.0 OR MIT` (cargo dual-licensed pattern) and
/// `BSD-2-Clause AND BSD-3-Clause` (ClearlyDefined curated-AND
/// pattern) both become multiple `{license: {id}}` entries.
///
/// For AND the split is semantically faithful (both licenses apply →
/// list both). For OR it's a compromise (the disjunction relation is
/// lost) but downstream readers still see every candidate ID.
/// Milestone 104 — map a `BinaryRole` to the CycloneDX 1.6
/// `Component.type` enum value. See
/// `specs/104-binary-role-classification/contracts/binary-role-cross-format-mapping.md`.
///
/// `None` (component did not come from the binary reader) and the
/// `Other` bucket both fall back to `"library"` — the historic
/// default that every binary-reader component used pre-milestone-104.
/// This preserves backward compatibility for consumers reading the
/// `type` field on components waybill can't classify further.
/// Spec 1535 (#1565): a component the CMake reader built from a declared
/// dataset download (C160 `waybill:component-kind: dataset`).
/// Append to `metadata.component.properties` each property whose name it
/// does not already carry (spec 1654, R7). A no-op when there is no
/// `metadata.component`.
fn merge_subject_properties(metadata: &mut serde_json::Value, extra: Vec<serde_json::Value>) {
    let Some(component) = metadata.get_mut("component").and_then(|c| c.as_object_mut()) else {
        return;
    };
    let props = component
        .entry("properties")
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    let Some(props) = props.as_array_mut() else {
        return;
    };
    // Names present before the merge: a repeatable property (`syft:cpe23`)
    // the list did not emit keeps every value.
    let names: std::collections::HashSet<String> = props
        .iter()
        .filter_map(|p| p.get("name").and_then(|n| n.as_str()).map(str::to_string))
        .collect();
    for p in extra {
        let Some(name) = p.get("name").and_then(|n| n.as_str()).map(str::to_string) else {
            continue;
        };
        if !names.contains(&name) {
            props.push(p);
        }
    }
    if props.is_empty() {
        component.remove("properties");
    }
}

pub(crate) fn is_dataset(c: &ResolvedComponent) -> bool {
    c.extra_annotations.get("waybill:component-kind").and_then(|v| v.as_str()) == Some("dataset")
}

pub(super) fn binary_role_to_cdx_type(role: Option<BinaryRole>) -> &'static str {
    match role {
        Some(BinaryRole::Application) => "application",
        Some(BinaryRole::SharedLibrary) | Some(BinaryRole::StaticLibrary) => "library",
        Some(BinaryRole::Object) | Some(BinaryRole::Archive) => "file",
        Some(BinaryRole::Other) | None => "library",
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
    use waybill_common::types::purl::Purl;

    fn clean_integrity() -> TraceIntegrity {
        TraceIntegrity {
            ring_buffer_overflows: 0,
            events_dropped: 0,
            uprobe_attach_failures: vec![],
            kprobe_attach_failures: vec![],
            partial_captures: vec![],
            bloom_filter_capacity: 100_000,
            bloom_filter_false_positive_rate: 0.01,
            filter_categories_applied: vec![],
            unresolved_relative_opens: 0,
            ..Default::default()
        }
    }

    fn make_component(name: &str, version: &str) -> ResolvedComponent {
        let purl_str = format!("pkg:cargo/{name}@{version}");
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            purl: Purl::new(&purl_str).expect("valid purl"),
            name: name.to_string(),
            version: version.to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::UrlPattern,
                confidence: 0.9,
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

    // ---- Milestone 202 (issue #579) contracts, ported ----
    //
    // `license_entry_for_token` and `try_split_or_compound` are gone: they
    // existed to split `A OR B` into one array entry per operand, which drops
    // the operator (see `licenses.rs`). Their per-operand routing tests went
    // with them, but two contracts they encoded still hold for whole values and
    // are asserted here against the shared renderer.

    #[test]
    fn m202_non_listed_single_value_uses_the_name_slot_not_expression() {
        // Was routed to a minted `LicenseRef-<sanitized>`; before that, a single
        // non-listed value fell through to `{expression: ...}`, which claims the
        // value is a valid SPDX expression when it is not.
        let got = super::super::licenses::render_licenses(
            &[waybill_common::types::license::SpdxExpression::new("bzip2-1.0.4").expect("ctor")],
            &[],
        );
        assert!(
            got[0]["license"]["name"].is_string(),
            "a non-listed value belongs in `name`: {got:?}"
        );
        assert_eq!(got[0]["license"]["name"], "bzip2-1.0.4");
        assert!(got[0].get("expression").is_none());
    }

    #[test]
    fn m202_pre_formed_license_ref_is_preserved_verbatim() {
        let got = super::super::licenses::render_licenses(
            &[waybill_common::types::license::SpdxExpression::new("LicenseRef-Acme-1.0")
                .expect("ctor")],
            &[],
        );
        assert_eq!(got[0]["license"]["name"], "LicenseRef-Acme-1.0");
    }

    #[test]
    fn bom_has_correct_top_level_structure() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let components = vec![make_component("serde", "1.0.197")];
        let integrity = clean_integrity();

        let bom = builder
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        assert_eq!(bom["bomFormat"], "CycloneDX");
        assert_eq!(bom["specVersion"], "1.6");
        assert_eq!(bom["version"], 1);
        assert!(bom["serialNumber"]
            .as_str()
            .expect("serial number")
            .starts_with("urn:uuid:"));
        assert!(bom["metadata"].is_object());
        assert!(bom["components"].is_array());
        assert!(bom["compositions"].is_array());
        assert!(bom["dependencies"].is_array());
        assert!(bom["vulnerabilities"].is_array());
    }

    /// Milestone 112 (T016): `BuildInclusion::NotNeeded` emits the
    /// native `scope: "excluded"` UNCONDITIONALLY — the default
    /// config has `include_dev: false`, so this proves the emission
    /// is independent of the include-dev gate, and that the
    /// component is kept in `components[]` rather than dropped by
    /// scope filtering (clarification 2026-06-11).
    #[test]
    fn not_needed_build_inclusion_emits_excluded_scope_without_include_dev() {
        let config = CycloneDxConfig::default();
        assert!(!config.include_dev, "test premise: include_dev off");
        let builder = CycloneDxBuilder::new(config);
        let mut excluded = make_component("excluded-mod", "1.0.0");
        excluded.build_inclusion =
            Some(waybill_common::resolution::BuildInclusion::NotNeeded);
        let kept = make_component("kept-mod", "2.0.0");
        let components = vec![excluded, kept];
        let integrity = clean_integrity();

        let bom = builder
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let comps = bom["components"].as_array().expect("components array");
        assert_eq!(comps.len(), 2, "NotNeeded component must never be dropped");
        let not_needed = comps
            .iter()
            .find(|c| c["name"] == "excluded-mod")
            .expect("NotNeeded component present in components[]");
        assert_eq!(not_needed["scope"], "excluded");
        let props = not_needed["properties"]
            .as_array()
            .expect("properties array");
        assert!(
            props.iter().any(|p| p["name"] == "waybill:build-inclusion"
                && p["value"] == "not-needed"),
            "waybill:build-inclusion: not-needed property must be emitted"
        );
        // The unaffected sibling has no scope field (default = required).
        let plain = comps
            .iter()
            .find(|c| c["name"] == "kept-mod")
            .expect("plain component present");
        assert!(plain.get("scope").is_none());
    }

    /// #1399: every evidence kind a binary reader can produce must survive
    /// CycloneDX emission. The `waybill:evidence-kind` `debug_assert!` kept its
    /// own copy of the binary kinds and omitted `cargo-auditable`, so a debug
    /// build panicked on any cargo-auditable binary. Tests compile with debug
    /// assertions on, so a stale allowlist fails here rather than in a scan.
    #[test]
    fn every_binary_evidence_kind_survives_cyclonedx_emission() {
        let kinds = crate::scan_fs::binary::BINARY_EVIDENCE_KINDS;
        assert!(!kinds.is_empty(), "control: an empty list makes this vacuous");
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let integrity = clean_integrity();
        for kind in kinds {
            let mut component = make_component("bin-dep", "1.0.0");
            component.evidence_kind = Some((*kind).to_string());
            let bom = builder
                .build(&[component], &[], &integrity, "myapp", &[], None)
                .expect("build bom");
            let emitted = bom["components"]
                .as_array()
                .expect("components array")
                .iter()
                .find(|c| c["name"] == "bin-dep")
                .expect("component emitted");
            let props = emitted["properties"].as_array().expect("properties array");
            assert!(
                props
                    .iter()
                    .any(|p| p["name"] == "waybill:evidence-kind" && p["value"] == *kind),
                "waybill:evidence-kind = {kind} must be emitted unchanged: {props:?}"
            );
        }
    }

    /// #1399, second half: the cargo-auditable reader also sets
    /// `confidence = "high"`, which a `debug_assert_eq!(confidence,
    /// "heuristic")` rejected. Every confidence a binary reader produces must
    /// survive emission.
    #[test]
    fn every_binary_confidence_value_survives_cyclonedx_emission() {
        let values = crate::scan_fs::binary::BINARY_CONFIDENCE_VALUES;
        assert!(!values.is_empty(), "control: an empty list makes this vacuous");
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let integrity = clean_integrity();
        for value in values {
            let mut component = make_component("bin-dep", "1.0.0");
            component.confidence = Some((*value).to_string());
            let bom = builder
                .build(&[component], &[], &integrity, "myapp", &[], None)
                .expect("build bom");
            let emitted = bom["components"]
                .as_array()
                .expect("components array")
                .iter()
                .find(|c| c["name"] == "bin-dep")
                .expect("component emitted");
            let props = emitted["properties"].as_array().expect("properties array");
            assert!(
                props
                    .iter()
                    .any(|p| p["name"] == "waybill:confidence" && p["value"] == *value),
                "waybill:confidence = {value} must be emitted unchanged: {props:?}"
            );
        }
    }

    /// Shade-jar nested emission (CDX 1.6 component.components[]).
    /// When a child carries parent_purl == some top-level component's
    /// PURL, it's folded under that parent's `components` array and
    /// gets a composite `<child>#<parent>` bom-ref.
    #[test]
    fn nested_components_fold_under_parent_with_composite_bom_ref() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let parent_purl_str = "pkg:cargo/fatjar@1.0.0";
        let parent = make_component("fatjar", "1.0.0");
        let mut child_a = make_component("guava", "31.1");
        child_a.parent_purl = Some(parent_purl_str.to_string());
        let mut child_b = make_component("commons-lang3", "3.14");
        child_b.parent_purl = Some(parent_purl_str.to_string());
        let components = vec![parent, child_a, child_b];
        let integrity = clean_integrity();

        let bom = builder
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let top = bom["components"].as_array().expect("top-level array");
        // 1 top-level component (the fat-jar), 2 nested under it.
        assert_eq!(top.len(), 1, "children should not appear at top level");
        assert_eq!(top[0]["name"], "fatjar");
        let nested = top[0]["components"].as_array().expect("nested array");
        assert_eq!(nested.len(), 2);
        let names: Vec<&str> = nested
            .iter()
            .map(|c| c["name"].as_str().unwrap())
            .collect();
        assert!(names.contains(&"guava"));
        assert!(names.contains(&"commons-lang3"));
        // Composite bom-refs on children.
        for c in nested {
            let bom_ref = c["bom-ref"].as_str().unwrap();
            assert!(
                bom_ref.contains('#'),
                "child bom-ref should be composite <child>#<parent>, got {bom_ref}"
            );
            assert!(bom_ref.ends_with(parent_purl_str));
        }
        // Parent's bom-ref stays as the plain PURL (no composite).
        assert_eq!(top[0]["bom-ref"], parent_purl_str);
    }

    /// Spec 1536 (#1567): every `bom-ref` in a CycloneDX document, nested
    /// ones included.
    fn all_bom_refs(v: &serde_json::Value, out: &mut Vec<String>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c["bom-ref"].as_str().unwrap().to_string());
            all_bom_refs(c, out);
        }
    }

    fn depends_on(edge_from: &str, to: &str) -> Relationship {
        Relationship {
            from: edge_from.to_string(),
            to: to.to_string(),
            relationship_type: waybill_common::resolution::RelationshipType::DependsOn,
            provenance: waybill_common::resolution::EnrichmentProvenance {
                source: "test".to_string(),
                data_type: "test".to_string(),
            },
        }
    }

    /// Spec 1536 (research R5): package → binary → identification nests
    /// three levels deep, each `bom-ref` carrying its ancestor chain.
    #[test]
    fn three_level_chain_nests_recursively_with_ancestor_chain_bom_refs() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let pkg = make_component("waybill-fixture-pkg", "1.2.3");
        let mut bin = make_component("waybill-fixture-lib", "0.0.0");
        bin.parent_purl = Some(pkg.purl.as_str().to_string());
        let mut lib = make_component("waybill-fixture-z", "1.3.1");
        lib.parent_purl = Some(bin.purl.as_str().to_string());
        let (p, b, l) = (pkg.purl.as_str().to_string(), bin.purl.as_str().to_string(), lib.purl.as_str().to_string());
        let bom = builder
            .build(&[pkg, bin, lib], &[], &clean_integrity(), "myapp", &[], None)
            .expect("build bom");
        let top = bom["components"].as_array().expect("top-level array");
        assert_eq!(top.len(), 1, "only the package is top-level: {top:?}");
        let b_entry = &top[0]["components"][0];
        assert_eq!(b_entry["bom-ref"], format!("{b}#{p}"));
        assert_eq!(b_entry["components"][0]["bom-ref"], format!("{l}#{b}#{p}"));
    }

    /// V4: one binary owned by two packages appears under each, and what it
    /// identifies appears under each copy, every `bom-ref` distinct.
    #[test]
    fn grandchild_of_a_binary_under_two_packages_appears_under_each_copy() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let pkg_a = make_component("waybill-fixture-a", "1.0.0");
        let pkg_b = make_component("waybill-fixture-b", "1.0.0");
        let mut bin_a = make_component("waybill-fixture-lib", "0.0.0");
        bin_a.parent_purl = Some(pkg_a.purl.as_str().to_string());
        let mut bin_b = bin_a.clone();
        bin_b.parent_purl = Some(pkg_b.purl.as_str().to_string());
        let mut lib = make_component("waybill-fixture-z", "1.3.1");
        lib.parent_purl = Some(bin_a.purl.as_str().to_string());
        let bom = builder
            .build(&[pkg_a, pkg_b, bin_a, bin_b, lib], &[], &clean_integrity(), "myapp", &[], None)
            .expect("build bom");
        let top = bom["components"].as_array().expect("top-level array");
        assert_eq!(top.len(), 2);
        for pkg in top {
            let bin = &pkg["components"][0];
            assert_eq!(bin["components"][0]["name"], "waybill-fixture-z", "under {}", pkg["name"]);
        }
        let mut refs = Vec::new();
        all_bom_refs(&bom, &mut refs);
        let n = refs.len();
        refs.sort();
        refs.dedup();
        assert_eq!((n, refs.len()), (6, 6), "six entries, all bom-refs distinct: {refs:?}");
    }

    /// V5: every `dependencies` ref and `dependsOn` value is a `bom-ref`
    /// in the document; an edge from a PURL with two copies is emitted
    /// from each, to the copy of its target under it.
    #[test]
    fn dependency_refs_resolve_to_nested_bom_refs() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let pkg_a = make_component("waybill-fixture-a", "1.0.0");
        let pkg_b = make_component("waybill-fixture-b", "1.0.0");
        let mut bin_a = make_component("waybill-fixture-lib", "0.0.0");
        bin_a.parent_purl = Some(pkg_a.purl.as_str().to_string());
        let mut bin_b = bin_a.clone();
        bin_b.parent_purl = Some(pkg_b.purl.as_str().to_string());
        let mut lib = make_component("waybill-fixture-z", "1.3.1");
        lib.parent_purl = Some(bin_a.purl.as_str().to_string());
        let (pa, pb, b, l) = (
            pkg_a.purl.as_str().to_string(),
            pkg_b.purl.as_str().to_string(),
            bin_a.purl.as_str().to_string(),
            lib.purl.as_str().to_string(),
        );
        let rels = vec![depends_on(&pa, &b), depends_on(&pb, &b), depends_on(&b, &l)];
        let bom = builder
            .build(&[pkg_a, pkg_b, bin_a, bin_b, lib], &rels, &clean_integrity(), "myapp", &[], None)
            .expect("build bom");
        let mut refs = Vec::new();
        all_bom_refs(&bom, &mut refs);
        let root = bom["metadata"]["component"]["bom-ref"].as_str().unwrap().to_string();
        let deps = bom["dependencies"].as_array().unwrap();
        for d in deps {
            let r = d["ref"].as_str().unwrap();
            assert!(r == root || refs.iter().any(|x| x == r), "ref {r} is not a bom-ref");
            for t in d["dependsOn"].as_array().unwrap() {
                let t = t.as_str().unwrap();
                assert!(refs.iter().any(|x| x == t), "dependsOn {t} is not a bom-ref");
            }
        }
        let of = |r: &str| -> Vec<String> {
            deps.iter()
                .find(|d| d["ref"] == r)
                .map(|d| d["dependsOn"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect())
                .unwrap_or_default()
        };
        assert_eq!(of(&pa), vec![format!("{b}#{pa}")]);
        assert_eq!(of(&pb), vec![format!("{b}#{pb}")]);
        assert_eq!(of(&format!("{b}#{pa}")), vec![format!("{l}#{b}#{pa}")]);
        assert_eq!(of(&format!("{b}#{pb}")), vec![format!("{l}#{b}#{pb}")]);
    }

    /// Orphan children (parent_purl pointing at a PURL absent from the
    /// component set) get demoted to top-level with a plain bom-ref
    /// rather than disappearing from the SBOM.
    #[test]
    fn orphan_children_degrade_to_top_level() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut orphan = make_component("orphan", "1.0.0");
        orphan.parent_purl = Some("pkg:cargo/non-existent-parent@9.9.9".to_string());
        let components = vec![orphan];
        let integrity = clean_integrity();

        let bom = builder
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let top = bom["components"].as_array().expect("array");
        assert_eq!(top.len(), 1);
        assert_eq!(top[0]["name"], "orphan");
        // Plain bom-ref, not composite — the orphan was demoted.
        let bom_ref = top[0]["bom-ref"].as_str().unwrap();
        assert!(!bom_ref.contains('#'));
    }

    /// Same child coord under two different parents surfaces as two
    /// distinct nested entries (CDX intended shape for fat-jars that
    /// each vendor the same library).
    #[test]
    fn same_coord_nested_under_two_parents_emits_twice() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let parent_a = make_component("parent-a", "1.0.0");
        let parent_b = make_component("parent-b", "2.0.0");
        let mut child_under_a = make_component("shared-lib", "1.0.0");
        child_under_a.parent_purl = Some(parent_a.purl.as_str().to_string());
        let mut child_under_b = make_component("shared-lib", "1.0.0");
        child_under_b.parent_purl = Some(parent_b.purl.as_str().to_string());
        let components = vec![parent_a, parent_b, child_under_a, child_under_b];
        let integrity = clean_integrity();

        let bom = builder
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let top = bom["components"].as_array().expect("array");
        assert_eq!(top.len(), 2, "both parents at top level");
        // Each parent carries one shared-lib child.
        for parent in top {
            let nested = parent["components"].as_array().expect("nested");
            assert_eq!(nested.len(), 1);
            assert_eq!(nested[0]["name"], "shared-lib");
        }
        // All bom-refs document-wide must be unique (CDX invariant).
        let mut all_refs: Vec<&str> = Vec::new();
        for parent in top {
            all_refs.push(parent["bom-ref"].as_str().unwrap());
            if let Some(nested) = parent["components"].as_array() {
                for c in nested {
                    all_refs.push(c["bom-ref"].as_str().unwrap());
                }
            }
        }
        let unique: std::collections::HashSet<&str> = all_refs.iter().copied().collect();
        assert_eq!(unique.len(), all_refs.len(), "bom-refs not unique: {all_refs:?}");
    }

    #[test]
    fn components_include_purl_and_evidence() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let components = vec![make_component("serde", "1.0.197")];
        let integrity = clean_integrity();

        let bom = builder
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let cdx_components = bom["components"].as_array().expect("components array");
        assert_eq!(cdx_components.len(), 1);

        let comp = &cdx_components[0];
        assert_eq!(comp["name"], "serde");
        assert_eq!(comp["version"], "1.0.197");
        assert_eq!(comp["type"], "library");
        assert!(comp["purl"].as_str().expect("purl").contains("serde"));
        assert!(comp["evidence"].is_object());
    }

    #[test]
    fn no_hashes_config_omits_hashes() {
        let config = CycloneDxConfig {
            include_hashes: false,
            scan_target_kind: Default::default(),
            include_source_files: false,
            scan_roots: Vec::new(),
            generation_context: GenerationContext::BuildTimeTrace,
            include_dev: false,
            // Milestone 221 US4 — test default preserves pre-m221 behavior.
            sbom_version: None,
            enrichment_degraded: None,
            version: crate::generate::cyclonedx::CycloneDxVersion::V1_6,
            bsi: false,
        };
        let builder = CycloneDxBuilder::new(config);

        let mut component = make_component("serde", "1.0.197");
        // Even with hashes on the component, they should be omitted.
        component.hashes = vec![
            waybill_common::types::hash::ContentHash::sha256(
                "3fb1c873e1b9b056a4dc4c0c198b24c3ffa59243c322bfd971d2d5ef4f463ee1",
            )
            .expect("valid hash"),
        ];

        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let cdx_components = bom["components"].as_array().expect("components array");
        assert!(cdx_components[0].get("hashes").is_none());
    }

    #[test]
    fn metadata_references_target() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let integrity = clean_integrity();

        let bom = builder
            .build(&[], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        assert_eq!(bom["metadata"]["component"]["name"], "myapp");
    }

    #[test]
    fn cpes_emit_primary_plus_candidate_property() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("jq", "1.6-2.1");
        component.cpes = vec![
            waybill_common::types::cpe::Cpe::parse("cpe:2.3:a:debian:jq:1.6-2.1:*:*:*:*:*:*:*").unwrap(),
            waybill_common::types::cpe::Cpe::parse("cpe:2.3:a:jq:jq:1.6-2.1:*:*:*:*:*:*:*").unwrap(),
        ];
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let cdx = bom["components"].as_array().expect("components");
        assert_eq!(cdx.len(), 1);
        assert_eq!(
            cdx[0]["cpe"].as_str().expect("cpe field"),
            "cpe:2.3:a:debian:jq:1.6-2.1:*:*:*:*:*:*:*"
        );
        let props = cdx[0]["properties"]
            .as_array()
            .expect("properties array");
        assert!(
            props.iter().any(|p| p["name"] == "waybill:cpe-candidates"
                && p["value"].as_str().unwrap().contains("jq:jq")),
            "expected cpe-candidates property, got {props:?}"
        );
    }

    fn property_values<'a>(component: &'a serde_json::Value, name: &str) -> Vec<&'a str> {
        component["properties"]
            .as_array()
            .map(|ps| {
                ps.iter()
                    .filter(|p| p["name"] == name)
                    .filter_map(|p| p["value"].as_str())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// #1430 — a curated second vendor rides `syft:cpe23`, the one carrier
    /// beside `component.cpe` that grype's CycloneDX decoder reads. The C19
    /// candidates property is unchanged.
    #[test]
    fn i1430_curated_secondary_cpes_ride_syft_cpe23() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("waybill-fixture-lib", "9.9.9");
        component.purl = Purl::new("pkg:generic/waybill-fixture-lib@9.9.9").expect("purl");
        let cpes = [
            "cpe:2.3:a:waybill-fixture-a:waybill-fixture-lib:9.9.9:*:*:*:*:*:*:*",
            "cpe:2.3:a:waybill-fixture-b:waybill-fixture-lib:9.9.9:*:*:*:*:*:*:*",
            "cpe:2.3:a:waybill-fixture-c:waybill-fixture-lib:9.9.9:*:*:*:*:*:*:*",
        ];
        component.cpes = cpes.iter().map(|s| waybill_common::types::cpe::Cpe::parse(s).unwrap()).collect();
        let bom = builder
            .build(&[component], &[], &clean_integrity(), "myapp", &[], None)
            .expect("build bom");
        let c = &bom["components"][0];
        assert_eq!(c["cpe"], cpes[0]);
        assert_eq!(property_values(c, "syft:cpe23"), vec![cpes[1], cpes[2]]);
        assert_eq!(
            property_values(c, "waybill:cpe-candidates"),
            vec![serde_json::to_string(&cpes).expect("json")]
        );
    }

    /// #1430 — heuristic candidates outside `pkg:generic` keep only C19.
    #[test]
    fn i1430_heuristic_candidates_get_no_syft_cpe23() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("jq", "1.6-2.1");
        component.cpes = vec![
            waybill_common::types::cpe::Cpe::parse("cpe:2.3:a:debian:jq:1.6-2.1:*:*:*:*:*:*:*").unwrap(),
            waybill_common::types::cpe::Cpe::parse("cpe:2.3:a:jq:jq:1.6-2.1:*:*:*:*:*:*:*").unwrap(),
        ];
        let bom = builder
            .build(&[component], &[], &clean_integrity(), "myapp", &[], None)
            .expect("build bom");
        let c = &bom["components"][0];
        assert_eq!(property_values(c, "waybill:cpe-candidates").len(), 1, "CONTROL");
        assert!(property_values(c, "syft:cpe23").is_empty());
    }

    #[test]
    fn single_cpe_omits_candidates_property() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("serde", "1.0.197");
        component.cpes = vec![waybill_common::types::cpe::Cpe::parse("cpe:2.3:a:serde:serde:1.0.197:*:*:*:*:*:*:*").unwrap()];
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let cdx = bom["components"].as_array().expect("components");
        assert_eq!(cdx[0]["cpe"], "cpe:2.3:a:serde:serde:1.0.197:*:*:*:*:*:*:*");
        // Only one candidate — no candidates property needed.
        let props = cdx[0].get("properties");
        if let Some(props) = props {
            assert!(
                !props
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p["name"] == "waybill:cpe-candidates"),
                "unexpected cpe-candidates property with single CPE"
            );
        }
    }

    #[test]
    fn buildinfo_status_missing_surfaces_property() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("stripped-hello", "unknown");
        component.buildinfo_status = Some("missing".to_string());
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let cdx = bom["components"].as_array().expect("components");
        let props = cdx[0]["properties"].as_array().expect("properties");
        let found = props
            .iter()
            .find(|p| p["name"] == "waybill:buildinfo-status")
            .expect("waybill:buildinfo-status property must be present");
        assert_eq!(found["value"], "missing");
    }

    #[test]
    fn buildinfo_status_unsupported_surfaces_property() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("pre118-hello", "unknown");
        component.buildinfo_status = Some("unsupported".to_string());
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let cdx = bom["components"].as_array().expect("components");
        let props = cdx[0]["properties"].as_array().expect("properties");
        let found = props
            .iter()
            .find(|p| p["name"] == "waybill:buildinfo-status")
            .expect("waybill:buildinfo-status property must be present");
        assert_eq!(found["value"], "unsupported");
    }

    #[test]
    fn buildinfo_status_none_does_not_surface_property() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let component = make_component("serde", "1.0.197");
        // buildinfo_status is None by default on non-Go components.
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let cdx = bom["components"].as_array().expect("components");
        let props = cdx[0].get("properties");
        if let Some(props) = props {
            assert!(
                !props
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|p| p["name"] == "waybill:buildinfo-status"),
                "non-Go component must not surface waybill:buildinfo-status"
            );
        }
    }

    // --- CDX 1.6 evidence serialization (sbomqs parse-failure fix) -----

    #[test]
    fn evidence_connection_ids_land_in_component_properties() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("serde", "1.0.197");
        component.evidence.source_connection_ids =
            vec!["conn-1".to_string(), "conn-2".to_string()];
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let comp = &bom["components"].as_array().expect("components")[0];
        let props = comp["properties"]
            .as_array()
            .expect("component must have properties");
        let conn_prop = props
            .iter()
            .find(|p| p["name"] == "waybill:source-connection-ids")
            .expect("source-connection-ids property must be present");
        assert_eq!(conn_prop["value"], "conn-1,conn-2");
    }

    #[test]
    fn evidence_tools_field_absent_from_serialized_output() {
        // Regression guard for sbomqs parse failure:
        // `cannot unmarshal object into Go struct field
        //  Component.components.evidence.tools of type cyclonedx.BOMReference`.
        // Build a component with every flavor of provenance populated
        // (connection IDs, deps.dev match) and confirm nothing surfaces
        // under `evidence.identity[].tools`.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("express", "4.19.2");
        component.evidence.source_connection_ids = vec!["conn-42".to_string()];
        component.evidence.deps_dev_match = Some(
            waybill_common::resolution::DepsDevMatch {
                system: "npm".to_string(),
                name: "express".to_string(),
                version: "4.19.2".to_string(),
            },
        );
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let comp = &bom["components"].as_array().expect("components")[0];
        let identity = comp["evidence"]["identity"]
            .as_array()
            .expect("evidence.identity must be an array (CDX 1.6)");
        assert_eq!(identity.len(), 1);
        assert!(
            identity[0].get("tools").is_none(),
            "evidence.identity[].tools must not be emitted; got {:?}",
            identity[0].get("tools")
        );
    }

    #[test]
    fn deps_dev_match_lands_in_component_properties() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("express", "4.19.2");
        component.evidence.deps_dev_match = Some(
            waybill_common::resolution::DepsDevMatch {
                system: "npm".to_string(),
                name: "express".to_string(),
                version: "4.19.2".to_string(),
            },
        );
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let comp = &bom["components"].as_array().expect("components")[0];
        let props = comp["properties"]
            .as_array()
            .expect("component must have properties");
        let dd_prop = props
            .iter()
            .find(|p| p["name"] == "waybill:deps-dev-match")
            .expect("deps-dev-match property must be present");
        assert_eq!(dd_prop["value"], "npm:express@4.19.2");
    }

    // --- License shape (sbomqs score lift Fix 1) -----------------------

    #[test]
    fn component_with_single_spdx_license_emits_id_form_with_acknowledgement() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("serde", "1.0.197");
        component.licenses = vec![
            waybill_common::types::license::SpdxExpression::new("MIT").unwrap(),
        ];
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 1);
        assert_eq!(licenses[0]["license"]["id"], "MIT");
        assert_eq!(licenses[0]["license"]["acknowledgement"], "declared");
    }

    #[test]
    fn compound_or_license_uses_one_expression_entry() {
        // Was `compound_or_license_splits_into_individual_ids`, whose comment
        // claimed splitting meant "the disjunction is preserved structurally".
        // It is not: CDX 1.6 does not define whether multiple `licenses[]`
        // entries are conjunctive or disjunctive, so an operator has nowhere to
        // live in the array form and `A OR B` became indistinguishable from
        // "both apply". The spec's remedy is the expression form, for exactly
        // the case where "the relationship between multiple licenses requires
        // specific logical operators".
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("anyhow", "1.0.80");
        component.licenses = vec![
            waybill_common::types::license::SpdxExpression::new("Apache-2.0 OR MIT")
                .unwrap(),
        ];
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 1, "must not split: {licenses:?}");
        assert_eq!(licenses[0]["expression"], "Apache-2.0 OR MIT");
        assert_eq!(licenses[0]["acknowledgement"], "declared");
    }

    #[test]
    fn compound_and_license_splits_into_matchable_ids() {
        // AND and OR are NOT symmetric, which took three attempts to settle.
        //
        // Splitting `A OR B` erases a choice — nothing in the array form says
        // "either", so it becomes indistinguishable from "both apply". That is
        // the defect this change set fixes, and OR now uses `expression`.
        //
        // AND is different. Multiple entries read as conjunctive, so splitting
        // states the same thing, and it keeps each listed operand in
        // `license.id` where a compliance tool can match it. Collapsing AND into
        // an expression (an earlier version of this change) hid `GPL-2.0-only`
        // from every id-matching consumer — caught by
        // `tests/ipk_license_splitter_m202.rs`, which is why milestone 202's
        // split survives for AND.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("anyhow", "1.0.80");
        component.licenses = vec![
            waybill_common::types::license::SpdxExpression::new("Apache-2.0 AND MIT")
                .unwrap(),
        ];
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 2, "AND splits: {licenses:?}");
        assert_eq!(licenses[0]["license"]["id"], "Apache-2.0");
        assert_eq!(licenses[1]["license"]["id"], "MIT");
        assert!(
            licenses.iter().all(|l| l.get("expression").is_none()),
            "AND must not use the expression slot: {licenses:?}"
        );
    }

    #[test]
    fn compound_with_expression_falls_back_to_single_expression() {
        // `X WITH exception` can't be split — the WITH operator is
        // a semantic modifier on a base license, not a disjunction
        // or conjunction of independent licenses. Stays as one
        // `{expression}` entry.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("openjdk", "21");
        component.concluded_licenses = vec![
            waybill_common::types::license::SpdxExpression::new(
                "GPL-2.0-only WITH Classpath-exception-2.0",
            )
            .unwrap(),
        ];
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 1);
        assert_eq!(
            licenses[0]["expression"],
            "GPL-2.0-only WITH Classpath-exception-2.0",
        );
    }

    #[test]
    fn compound_and_with_a_license_ref_operand_splits() {
        // `MIT AND LicenseRef-Acme` is an AND of single tokens, so it splits:
        // `MIT` stays matchable in `license.id`, and the reference goes to
        // `license.name`, which is where CDX puts a non-listed license.
        //
        // This test has been wrong twice in this change set, which is worth
        // recording. First it asserted `license.name` for the whole string, from
        // my assumption that a LicenseRef operand made the expression
        // unparseable — the parser probe in `licenses.rs` disproved that. Then it
        // asserted the `expression` slot, which was the over-correction that
        // collapsed AND. Both times the code was closer to right than the test.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("anyhow", "1.0.80");
        component.licenses = vec![
            waybill_common::types::license::SpdxExpression::new("MIT AND LicenseRef-Acme")
                .unwrap(),
        ];
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 2, "AND splits: {licenses:?}");
        assert_eq!(licenses[0]["license"]["id"], "MIT");
        assert_eq!(licenses[1]["license"]["name"], "LicenseRef-Acme");
    }

    #[test]
    fn bare_license_ref_emits_name_form() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("proprietary", "1.0.0");
        component.licenses = vec![
            waybill_common::types::license::SpdxExpression::new(
                "LicenseRef-internal-eula",
            )
            .unwrap(),
        ];
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 1);
        assert_eq!(licenses[0]["license"]["name"], "LicenseRef-internal-eula");
    }

    #[test]
    fn mixed_operators_fall_back_to_single_expression() {
        // `A AND B OR C` has ambiguous precedence without parens —
        // splitting would misrepresent either interpretation. Stays
        // as one `{expression}` entry.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("complex", "1.0.0");
        component.concluded_licenses = vec![
            waybill_common::types::license::SpdxExpression::new(
                "Apache-2.0 AND MIT OR BSD-3-Clause",
            )
            .unwrap(),
        ];
        let integrity = clean_integrity();
        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 1);
        assert!(licenses[0]["expression"].is_string());
    }

    #[test]
    fn component_license_unknown_identifier_uses_the_name_slot() {
        // Was `..._falls_back_to_expression`, which asserted the defect: CDX
        // defines `expression` as a valid SPDX expression, and
        // `Custom-In-House-License` is not one. Putting it there tells a
        // consumer to parse it as an expression, and it will not parse.
        // `license.name` is the slot for a named, non-listed license.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("myapp", "0.1.0");
        component.licenses = vec![
            waybill_common::types::license::SpdxExpression::new("Custom-In-House-License")
                .unwrap(),
        ];
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses[0]["license"]["name"], "Custom-In-House-License");
        assert_eq!(licenses[0]["license"]["acknowledgement"], "declared");
        assert!(
            licenses[0].get("expression").is_none(),
            "a non-SPDX value must not claim the expression slot: {licenses:?}"
        );
    }

    #[test]
    fn concluded_licenses_emit_with_acknowledgement_concluded() {
        // Simulates the ClearlyDefined enrichment having added a
        // concluded SPDX expression after the package's manifest
        // declared one.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("express", "4.18.2");
        component.licenses = vec![
            waybill_common::types::license::SpdxExpression::new("MIT").unwrap(),
        ];
        component.concluded_licenses = vec![
            waybill_common::types::license::SpdxExpression::new("MIT").unwrap(),
        ];
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 2);
        // First entry: declared MIT (from manifest).
        assert_eq!(licenses[0]["license"]["id"], "MIT");
        assert_eq!(licenses[0]["license"]["acknowledgement"], "declared");
        // Second entry: concluded MIT (from CD enrichment).
        assert_eq!(licenses[1]["license"]["id"], "MIT");
        assert_eq!(licenses[1]["license"]["acknowledgement"], "concluded");
    }

    #[test]
    fn concluded_licenses_can_differ_from_declared() {
        // CD's analysis may yield a different SPDX expression than the
        // package's own declared license — emit both side by side.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let mut component = make_component("foo", "1.0.0");
        component.licenses = vec![
            waybill_common::types::license::SpdxExpression::new("MIT").unwrap(),
        ];
        component.concluded_licenses = vec![
            waybill_common::types::license::SpdxExpression::new("Apache-2.0").unwrap(),
        ];
        let integrity = clean_integrity();

        let bom = builder
            .build(&[component], &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let comp = &bom["components"].as_array().expect("components")[0];
        let licenses = comp["licenses"].as_array().unwrap();
        assert_eq!(licenses.len(), 2);
        let mut seen = std::collections::HashSet::new();
        for l in licenses {
            seen.insert((
                l["license"]["id"].as_str().unwrap().to_string(),
                l["license"]["acknowledgement"].as_str().unwrap().to_string(),
            ));
        }
        assert!(seen.contains(&("MIT".to_string(), "declared".to_string())));
        assert!(seen.contains(&("Apache-2.0".to_string(), "concluded".to_string())));
    }

    // -------- Milestone 077 — root component override --------

    fn make_main_module_component(
        ecosystem: &str,
        name: &str,
        version: &str,
    ) -> ResolvedComponent {
        let mut c = make_component(name, version);
        let purl_str = format!("pkg:{ecosystem}/{name}@{version}");
        c.purl = Purl::new(&purl_str).expect("valid purl");
        c.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        c
    }

    #[test]
    fn override_active_replaces_metadata_component_identity() {
        // FR-001 + FR-002 + FR-004 — name/version override drives all
        // derived fields verbatim through the percent-encode helper.
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default())
            .with_root_override(crate::generate::RootComponentOverride {
                name: Some("widget-svc".to_string()),
                version: Some("1.2.3".to_string()),
            ..Default::default()
        });
        let components = vec![make_component("serde", "1.0.0")];
        let integrity = clean_integrity();
        let bom = builder
            .build(&components, &[], &integrity, "abc123-snapshot", &[], None)
            .expect("build bom");
        let comp = &bom["metadata"]["component"];
        assert_eq!(comp["name"], "widget-svc");
        assert_eq!(comp["version"], "1.2.3");
        assert_eq!(comp["bom-ref"], "widget-svc@1.2.3");
        assert_eq!(comp["purl"], "pkg:generic/widget-svc@1.2.3");
        // #1402 — an override names the subject; it does not invent a CPE.
        assert!(comp.get("cpe").is_none(), "{comp}");
    }

    /// T017 — C-2.3. The component set emitted WITH an override is a
    /// superset of the set emitted without one.
    ///
    /// Runs the real builder both ways rather than asserting a count,
    /// so a component silently swapped for another cannot pass.
    #[test]
    fn m860_override_emits_a_superset_of_the_unoverridden_set() {
        let components = vec![
            make_main_module_component("cargo", "crate-a", "0.1.0"),
            make_main_module_component("cargo", "crate-b", "0.2.0"),
            make_component("serde", "1.0.0"),
        ];
        let integrity = clean_integrity();

        let plain = CycloneDxBuilder::new(CycloneDxConfig::default())
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build without override");
        let overridden = CycloneDxBuilder::new(CycloneDxConfig::default())
            .with_root_override(crate::generate::RootComponentOverride {
                name: Some("widget-svc".to_string()),
                version: Some("1.2.3".to_string()),
                ..Default::default()
            })
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build with override");

        let purls = |b: &serde_json::Value| -> std::collections::HashSet<String> {
            b["components"].as_array().map(|a| a.iter()
                .filter_map(|c| c["purl"].as_str().map(str::to_string))
                .collect()).unwrap_or_default()
        };
        let (a, b) = (purls(&plain), purls(&overridden));
        let missing: Vec<&String> = a.difference(&b).collect();
        assert!(
            missing.is_empty(),
            "C-2.3: naming the subject removed {missing:?} from the inventory",
        );
    }

    /// T020 — FR-005 convergence at N=1, through the real emitter.
    ///
    /// No corpus target has exactly one main module (research R6), so
    /// this is the only coverage the N=1 path gets. It deliberately runs
    /// `build()` rather than the helper: milestone 856 shipped a bug for
    /// months underneath a unit test that hand-assembled its input and
    /// therefore exercised a function that was never broken.
    #[test]
    fn m860_single_main_module_converges_on_the_same_policy() {
        let components = vec![
            make_main_module_component("cargo", "only-one", "0.5.1"),
            make_component("serde", "1.0.0"),
        ];
        let integrity = clean_integrity();
        let bom = CycloneDxBuilder::new(CycloneDxConfig::default())
            .with_root_override(crate::generate::RootComponentOverride {
                name: Some("widget-svc".to_string()),
                version: Some("1.2.3".to_string()),
                ..Default::default()
            })
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");

        let comps = bom["components"].as_array().expect("components[]");
        let one = comps.iter()
            .find(|c| c["purl"].as_str() == Some("pkg:cargo/only-one@0.5.1"))
            .expect("FR-005: N=1 retains, exactly as N>1 does");
        assert_eq!(
            one["type"].as_str(), Some("library"),
            "FR-005: N=1 demotes, exactly as N>1 does",
        );
        // FR-003: the subject is the override, and nothing else claims it.
        assert_eq!(bom["metadata"]["component"]["name"].as_str(), Some("widget-svc"));
        let roots: Vec<&str> = comps.iter()
            .filter(|c| c["type"].as_str() == Some("application"))
            .filter_map(|c| c["purl"].as_str())
            .collect();
        assert!(roots.is_empty(), "FR-003: no second root in components[]; got {roots:?}");
    }

    /// Was a milestone-077 pin: the manifest-derived main module was
    /// filtered OUT of `components[]` when an override was active.
    ///
    /// **Superseded by milestone 860 (#863).** The module is retained and
    /// demoted, and the root is anchored to it. Inverted rather than
    /// deleted so the supersession stays visible.
    #[test]
    fn override_retains_manifest_main_module_in_components_array_m860() {
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default())
            .with_root_override(crate::generate::RootComponentOverride {
                name: Some("widget-svc".to_string()),
                version: Some("1.2.3".to_string()),
            ..Default::default()
        });
        let components = vec![
            make_main_module_component("cargo", "foo-internal", "0.5.1"),
            make_component("serde", "1.0.0"),
        ];
        let integrity = clean_integrity();
        let bom = builder
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        let cdx_components = bom["components"].as_array().expect("components[]");
        // m860: the main module is retained, demoted, and anchored.
        let purls: Vec<&str> = cdx_components
            .iter()
            .filter_map(|c| c["purl"].as_str())
            .collect();
        assert!(
            purls.contains(&"pkg:cargo/foo-internal@0.5.1"),
            "m860/FR-002: main-module PURL must be RETAINED; got: {purls:?}"
        );
        let demoted = cdx_components
            .iter()
            .find(|c| c["purl"].as_str() == Some("pkg:cargo/foo-internal@0.5.1"))
            .expect("retained main module");
        assert_eq!(
            demoted["type"].as_str(), Some("library"),
            "m860/FR-003: the retained module must be a library, not a second root",
        );
        assert!(
            purls.contains(&"pkg:cargo/serde@1.0.0"),
            "regular dep must be preserved; got: {purls:?}"
        );
    }

    /// Spec 1654 (#1695, R7): a main module promoted to `metadata.component`
    /// carries the properties `components[]` would give it, which SPDX
    /// carries on the same package: C1, C4, C182 and C203. The hand-picked
    /// list's own entries stay first, and none is duplicated.
    #[test]
    fn s1654_promoted_main_module_keeps_its_component_properties() {
        let mut root = make_main_module_component("hackage", "waybill-fixture-app", "0.1.0");
        root.source_type = Some("manifest".to_string());
        root.evidence_kind = Some("cabal-pkg-descriptor".to_string());
        root.scope_evidence = Some(waybill_common::resolution::ScopeEvidence::RuntimeClosure);
        root.extra_annotations.insert(
            crate::resolve::closure_role_scope::CLOSURE_ROLE.to_string(),
            serde_json::Value::String("subject".to_string()),
        );
        let bom = CycloneDxBuilder::new(CycloneDxConfig::default())
            .build(&[root, make_component("serde", "1.0.0")], &[], &clean_integrity(), "app", &[], None)
            .expect("build bom");
        let meta = &bom["metadata"]["component"];
        assert_eq!(meta["name"], "waybill-fixture-app", "{meta}");
        let props: Vec<(&str, &str)> = meta["properties"]
            .as_array()
            .expect("properties")
            .iter()
            .map(|p| (p["name"].as_str().unwrap(), p["value"].as_str().unwrap()))
            .collect();
        for (name, value) in [
            ("waybill:source-type", "manifest"),
            ("waybill:evidence-kind", "cabal-pkg-descriptor"),
            (crate::resolve::closure_role_scope::CLOSURE_ROLE, "subject"),
            (
                crate::resolve::closure_role_scope::CLASSIFICATION_SOURCE,
                waybill_common::resolution::ScopeEvidence::RuntimeClosure.as_str(),
            ),
        ] {
            assert!(props.contains(&(name, value)), "{name}={value} missing: {props:?}");
        }
        assert_eq!(props[0], ("waybill:component-role", "main-module"), "{props:?}");
        let mut names: Vec<&str> = props.iter().map(|p| p.0).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total, "a property was emitted twice: {props:?}");
        // The subject is not also a `components[]` entry.
        assert!(
            bom["components"].as_array().unwrap().iter().all(|c| c["name"] != "waybill-fixture-app"),
            "{bom}"
        );
    }

    #[test]
    fn no_override_preserves_main_module() {
        // FR-009 — no-flag case preserves manifest-derived main-module
        // (no regression).
        let builder = CycloneDxBuilder::new(CycloneDxConfig::default());
        let components = vec![
            make_main_module_component("cargo", "foo-internal", "0.5.1"),
            make_component("serde", "1.0.0"),
        ];
        let integrity = clean_integrity();
        let bom = builder
            .build(&components, &[], &integrity, "myapp", &[], None)
            .expect("build bom");
        // With one main-module + no override, it gets promoted to
        // metadata.component (CDX 053-style placement) so it's NOT in
        // components[]. The override-aware test above is about the
        // override path. Here we verify the auto-derivation: the
        // metadata.component MUST be the main-module (not a synthesized
        // override identity).
        assert_eq!(
            bom["metadata"]["component"]["name"], "foo-internal",
            "auto-derived metadata.component should be the main-module"
        );
        assert_eq!(
            bom["metadata"]["component"]["version"], "0.5.1"
        );
    }

    #[test]
    fn override_on_build_tier_with_identifiers_orthogonal() {
        // T011(b) US2 — synthetic build-tier scenario: override is
        // active, build-tier identifiers (`repo:` + `subject:`) are
        // also attached, and BOTH coexist independently in the emitted
        // SBOM. Verifies FR-011 (orthogonality with milestones 073/076).
        use waybill::binding::identifiers::Identifier;
        let repo_id = Identifier::parse("repo:git@github.com:acme/widget-svc.git")
            .expect("parse repo");
        let subject_id = Identifier::parse(
            "subject:sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        )
        .expect("parse subject");
        let identifiers = vec![repo_id, subject_id];

        let builder = CycloneDxBuilder::new(CycloneDxConfig {
            include_hashes: true,
            scan_target_kind: Default::default(),
            include_source_files: false,
            scan_roots: Vec::new(),
            generation_context: GenerationContext::BuildTimeTrace,
            include_dev: false,
            // Milestone 221 US4 — test default preserves pre-m221 behavior.
            sbom_version: None,
            enrichment_degraded: None,
            version: crate::generate::cyclonedx::CycloneDxVersion::V1_6,
            bsi: false,
        })
        .with_identifiers(identifiers)
        .with_root_override(crate::generate::RootComponentOverride {
            name: Some("widget-svc".to_string()),
            version: Some("1.2.3".to_string()),
        ..Default::default()
    });
        let components = vec![make_component("serde", "1.0.0")];
        let integrity = clean_integrity();
        let bom = builder
            .build(
                &components,
                &[],
                &integrity,
                "build-tier-target",
                &[],
                None,
            )
            .expect("build bom");

        // Override identity drives metadata.component.
        assert_eq!(bom["metadata"]["component"]["name"], "widget-svc");
        assert_eq!(bom["metadata"]["component"]["version"], "1.2.3");

        // Identifiers ride the orthogonal externalReferences[] slot —
        // unaffected by the override.
        let ext_refs = bom["metadata"]["component"]["externalReferences"]
            .as_array()
            .expect("externalReferences[]");
        let urls: Vec<&str> = ext_refs
            .iter()
            .filter_map(|r| r["url"].as_str())
            .collect();
        assert!(
            urls.contains(&"git@github.com:acme/widget-svc.git"),
            "repo: identifier preserved; got: {urls:?}"
        );
        assert!(
            urls.iter()
                .any(|u| u.starts_with("sha256:0123456789")),
            "subject: identifier preserved; got: {urls:?}"
        );
    }
}