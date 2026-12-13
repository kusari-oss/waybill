//! SBOM output generation — format dispatch layer (milestone 010).
//!
//! The [`SbomSerializer`] trait is the sole extension point for
//! adding a new SBOM output format. Every concrete emitter
//! ([`cyclonedx::CycloneDxJsonSerializer`] today; SPDX 2.3 +
//! SPDX 3.0.1 stub + OpenVEX sidecar land in later phases of this
//! milestone) consumes a neutral [`ScanArtifacts`] bundle and a shared
//! [`OutputConfig`] and returns one or more [`EmittedArtifact`] byte
//! buffers — the CLI layer owns filesystem placement.
//!
//! Per feature 010 FR-019, adding a future format (or extending the
//! SPDX 3 stub to more ecosystems) is a single-line registration in
//! [`SerializerRegistry::with_defaults`] plus a new module; the scan,
//! resolution, and other format implementations do not have to change.
//!
//! Determinism contract (data-model.md §8):
//!   - serializers MUST be pure functions of `(scan, cfg)`;
//!   - [`OutputConfig::created`] is the single timestamp source
//!     shared across every format emitted in one invocation;
//!   - any `HashMap` use is forbidden on the serialization path —
//!     use `BTreeMap` or an explicitly sorted `Vec`.

pub mod bsi;
pub mod compiler_pipeline_annotation;
pub mod cpe_source;
pub mod cpe;
pub(crate) mod cpe_table;
pub mod cross_ecosystem_edges;
pub mod cyclonedx;
pub mod divergence_annotation;
pub mod graph_completeness;
pub mod lifecycle_phases;
pub mod openvex;
pub mod orphan_reason;
pub mod project_discovery;
pub(crate) mod root_edges;
pub mod root_selector;
pub mod spdx;
pub(crate) mod split;
pub(crate) mod split_manifest;
pub mod workspace_detected;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};

use waybill_common::attestation::integrity::TraceIntegrity;
use waybill_common::attestation::metadata::GenerationContext;
use waybill_common::resolution::{Relationship, ResolvedComponent};

/// Format-neutral bundle of everything a serializer might consume.
///
/// Mirrors the inputs the existing
/// [`cyclonedx::builder::CycloneDxBuilder::build`] has always taken,
/// so the CDX refactor behind [`SbomSerializer`] does not need to
/// change its output bytes — the load-bearing protection for
/// FR-022 / SC-006.
#[derive(Clone)]
pub struct ScanArtifacts<'a> {
    pub target_name: &'a str,
    pub components: &'a [ResolvedComponent],
    pub relationships: &'a [Relationship],
    /// Spec 1722: the scan's document facts. Each emitter writes a fact's
    /// rows where they belong (`DocumentFacts::rows`).
    pub document_facts: &'a crate::scan_fs::catalog::facts::DocumentFacts,
    pub integrity: &'a TraceIntegrity,
    /// Spec 1677 — `ScanResult::inventory_evidence`; read through
    /// [`ScanArtifacts::coverage`] and the CycloneDX builder.
    pub inventory_evidence: &'a [String],
    pub os_release_missing_fields: &'a [String],
    pub scan_target_coord:
        Option<&'a crate::scan_fs::package_db::maven::ScanTargetCoord>,
    pub generation_context: GenerationContext,
    pub include_dev: bool,
    pub include_hashes: bool,
    pub include_source_files: bool,
    /// #1084: the scan root's spellings (canonical, then as given), used to
    /// make `path+file://` main-module markers root-relative where
    /// `waybill:source-files` is written. Empty means "leave paths as is".
    pub scan_roots: Vec<std::path::PathBuf>,
    /// Milestone 221 US4 (feature 221-cisa-2026-elements-audit /
    /// FR-013) — operator-supplied SBOM document version from
    /// `--sbom-version <N>`. Threaded through to:
    /// - CDX `metadata.version` (native integer slot)
    /// - SPDX 2.3 doc-scope `Annotation` (`waybill:sbom-version=<N>`)
    /// - SPDX 3 doc-scope `Annotation` (`waybill:sbom-version=<N>`)
    ///
    /// `None` preserves the pre-m221 defaults per FR-009: CDX
    /// `metadata.version: 1` and no SPDX annotation.
    pub sbom_version: Option<waybill_common::types::SbomVersion>,
    /// Spec 1708: the CycloneDX `specVersion` written (1.6 unless asked).
    /// SPDX formats ignore it.
    pub cyclonedx_version: crate::generate::cyclonedx::CycloneDxVersion,
    /// Spec 1712 (FR-010): `--profile`; `None` writes nothing profile-only.
    /// Inherited by every split document.
    pub profile: Option<crate::generate::bsi::Profile>,
    /// Milestone 839 (FR-017a) — set when the enrichment phase
    /// completed in a degraded state. Value is
    /// `<mode>[,<mode>…];unenriched=<n>`; `None` on a clean scan, which
    /// emits no annotation at all rather than an explicit "no
    /// degradation" marker.
    ///
    /// Threaded rather than computed in-emitter, unlike
    /// `graph-completeness`: an emitter cannot observe that deps.dev
    /// stopped answering, only the enrichment phase can. Constitution
    /// Principles XI and XII.3 both require this signal.
    pub enrichment_degraded: Option<&'a str>,
    /// Milestone 926 (#947) — document-scope record that nixpkgs-backed
    /// Haskell version resolution degraded, carrying the reason.
    ///
    /// Deliberately NOT folded into `enrichment_degraded`: that field belongs
    /// to the deps.dev phase, and a single slot cannot say which of two
    /// independent enrichments degraded. A consumer reading one
    /// `source-unreachable` would have no way to tell them apart.
    pub nixpkgs_haskell_degraded: Option<&'a str>,
    /// Issue #973 (C174) — document-scope record of the nixpkgs-backed
    /// Haskell resolution pass: revision, resolved count, unresolved counts
    /// by reason, disagreements. Pre-rendered JSON.
    ///
    /// `Some` exactly when the pass ran, which is the same gate `enrich`
    /// uses, so a scan with no Haskell dependencies, no `flake.lock`, or
    /// `--no-nixpkgs-haskell` stays byte-identical.
    ///
    /// Distinct from `nixpkgs_haskell_degraded` (C173), which names a
    /// failure and is kept unchanged for consumers already keyed on it.
    pub nixpkgs_haskell_resolution: Option<&'a str>,
    /// Milestone 985 (#962) — document-scope record of the transitive runtime
    /// closure: declared count, transitive count, unresolved by reason, and
    /// relations walked. Pre-rendered JSON.
    ///
    /// `Some` exactly when the closure ran, so a scan with no Haskell
    /// dependencies, no `flake.lock`, or `--no-nixpkgs-haskell-closure` stays
    /// byte-identical to the pre-feature output (FR-015, FR-017).
    pub nixpkgs_haskell_closure: Option<&'a str>,
    /// Milestone 1276 (#1340) — how many components a scope rule exempted,
    /// as a JSON object encoded for the wire. `Some("{}")` when nothing was
    /// exempted; `None` only when the pass did not run.
    ///
    /// Appended at the end, like its two predecessors: this list is
    /// positional in several construction sites and a mid-list insertion
    /// could silently re-bind an adjacent `Option<&str>` with no type error
    /// (#844).
    pub scope_exemptions: Option<&'a str>,
    /// Milestone 1034 (#971 part A, C178) — document-scope record of what the
    /// opt-in `nix eval` tier did: the revision and platform it evaluated
    /// for, how many attributes it resolved, and how many file-parsed
    /// versions it superseded. Pre-rendered JSON.
    ///
    /// `Some` exactly when the tier ran, so a scan without `--nix-eval` stays
    /// byte-identical. Deliberately NOT folded into
    /// `nixpkgs_haskell_resolution` (C174), which records the *file-parsing*
    /// pass: both can be present in one document, and a consumer reading one
    /// must not be led to think it describes the other.
    pub nix_eval_tier: Option<&'a str>,
    /// Milestone 1034 (#971 part A, C180) — why the `nix eval` tier
    /// contributed nothing, when it did not. Closed set of wire forms.
    ///
    /// Separate from `nixpkgs_haskell_degraded` (C173) for the reason C173 is
    /// itself separate from `enrichment_degraded`: one slot cannot say which
    /// of several independent mechanisms degraded, and more than one can.
    pub nix_eval_degraded: Option<&'a str>,
    /// Milestone 1066 (#1052, #1115; C190) — why a requested `--nix-closure`
    /// recorded no closure. `None` when the flag was absent or a closure was
    /// recorded. Constitution XII.3: degraded enrichment is disclosed in the
    /// document, not only logged.
    pub nix_closure_degraded: Option<&'a str>,
    /// Spec 1530 FR-011 (C222): the git-submodule coverage record, as its
    /// wire value. `None` when no `.gitmodules` file was seen.
    pub git_submodule_coverage: Option<&'a str>,
    /// #1524 (C223): binaries a directory scan did not read because they sit
    /// under a test-input directory. Zero on image scans and under
    /// `--include-test-binaries`; the annotation is absent at zero.
    pub binary_test_inputs_skipped: usize,
    /// Spec 1531 FR-008 (C225): the installed-library coverage record, as its wire
    /// value. `None` when no `.pc` or CMake version file was matched.
    pub installed_library_coverage: Option<&'a str>,
    /// Spec 1533 (C226): the test-scope coverage record, as its wire value.
    /// `None` when no test declaration was read and nothing was scoped.
    pub test_scope_coverage: Option<&'a str>,
    /// Spec 1534 (C228): bundled trees named by binaries' embedded paths.
    pub bundled_source_trees: Option<&'a str>,
    /// Spec 1683 (C252): archives not descended into, with their reasons.
    pub archives_not_opened: Option<&'a str>,
    /// Spec 1713 (C264): licence files found and not attached, and
    /// Homebrew's formula-licence counts. `None` when nothing to report.
    pub licence_coverage: Option<&'a str>,
    /// Spec 1692 (C255): catalogers whose results are not in the document.
    pub cataloger_failures: &'a [crate::scan_fs::catalog::failures::CatalogFailure],
    /// Spec 1703 (C256): which catalogers ran, when not the default set.
    pub catalogers_selected: Option<&'a str>,
    /// Spec 1535 (C229): declared CMake downloads.
    pub declared_downloads: Option<&'a str>,
    /// Spec 1538 (C231): CMake fetch-declaration counts.
    pub cmake_fetch_coverage: Option<&'a str>,
    pub cmake_build_tree_coverage: Option<&'a str>,
    /// Spec 1614 (C237): CMake package-search counts.
    pub cmake_find_coverage: Option<&'a str>,
    /// Spec 1536 (C230): binaries a Python package owns.
    pub python_owned_binaries: Option<&'a str>,
    /// Milestone 1366 (#1365; C208) — what the closure's ecosystem identity
    /// pass did: how many candidates it found, confirmed, declined and could
    /// not check, and why if any went unchecked. `None` when no closure was
    /// recorded, so its presence alone says the pass was reached.
    ///
    /// Its own slot rather than a flag inside C204, because a zero-candidate
    /// closure and a confirmation step that did nothing must be
    /// distinguishable, which is the whole of FR-008.
    pub closure_ecosystem_identity: Option<&'a str>,
    /// Milestone 1367 (#1371; C209) — what CPE synthesis did: how many
    /// components carry candidates, and how many were eligible and unmapped.
    ///
    /// Emitted on **every** scan, not only closure scans, because the pass it
    /// describes runs for every component from every reader. Gating it would
    /// reintroduce for non-closure scans the blind spot it exists to close:
    /// without the second count, "this scan has no mapped software" and "the
    /// synthesis pass never reached these components" are the same document.
    pub cpe_coverage: Option<&'a str>,
    /// Milestone 1372 (#1366; C210) — what the closure's build-graph
    /// admission signal did. Both counts are **derivations**. Emitted only
    /// where a closure was recorded, like C204 and C208.
    pub closure_graph_admission: Option<&'a str>,
    /// Milestone 1283 (#1283; C217) — the import-from-derivation policy the
    /// scan's Nix evaluations ran under, whether a pre-flight verified it,
    /// and nix's sandbox setting, as a JSON object encoded for the wire.
    /// `Some` whenever a Nix tier (`--nix-closure` or `--nix-eval`) was
    /// admitted, degraded or not; `None` with no tier and under `--offline`,
    /// which is what leaves every other document untouched.
    pub nix_evaluation_policy: Option<&'a str>,
    /// Milestone 966 (#966; C219) — which GHCs the derivation closure named,
    /// whether the boot-library table has each, the closure's system and the
    /// table's observation date, as a JSON object encoded for the wire.
    /// `Some` iff `--nix-closure` produced a closure and Haskell is in play
    /// (the nixpkgs-Haskell pass ran, or the closure names a GHC); `None`
    /// otherwise, which leaves every other document untouched.
    pub ghc_boot_libraries: Option<&'a str>,
    /// Spec 1670 (#1707; C249) — that the closure's GHC compilers' advisories
    /// are in OSV's `GHC` ecosystem, which no identity in the document
    /// reaches. `Some` iff the closure named a GHC.
    pub compiler_advisory_identity: Option<&'a str>,
    /// Milestone 1378 (#1396; C213) — how many closure members had their
    /// outputs read for embedded build information. Emitted wherever a
    /// closure was recorded, including when nothing was read: "493 members,
    /// 0 read" and "this scan never looked" are different documents.
    pub nix_closure_contents: Option<&'a str>,
    /// Whether that record has members whose contents this scan cannot
    /// vouch for. Carried beside the rendered record so the CycloneDX
    /// builder can withhold a completeness claim without parsing it back.
    pub nix_closure_contents_unread: Option<graph_completeness::ContentsUnread>,
    /// Milestone 1067 (#1058; C192) — the deps.dev enrichment pass ran
    /// online. Gates the document-scope outcome counts, which are computed
    /// in each emitter from the components it emits so they always agree
    /// with the per-component C191 values. `false` keeps offline and
    /// deps.dev-disabled scans byte-identical (FR-007).
    pub deps_dev_online: bool,
    /// Milestone 1034 (#971 part A, C179) — the Nix platform the evaluated
    /// results describe.
    ///
    /// Also present inside `nix_eval_tier`'s JSON, and carried separately on
    /// purpose. It is the single fact that changes what the whole document
    /// *means* — `hinotify` is 0.4.2 on `x86_64-linux` and 0.1.8 on
    /// `aarch64-darwin` at one revision — and a consumer should not have to
    /// parse a nested JSON string out of a property value to find it.
    pub nix_eval_system: Option<&'a str>,
    /// Document-level scope mode. Resolved from
    /// `--include-declared-deps` (with the `--path`/`--image`
    /// auto-default rule). Surfaced in CDX `metadata.lifecycles[]`
    /// (component-derived, indirect) and SPDX
    /// `creationInfo.comment` / `SpdxDocument.comment` (direct).
    /// Milestone 047.
    pub scope_mode: ScopeMode,
    /// Milestone 160 (T034/T035): doc-scope Go-transitive coverage
    /// signal. Distinct from `go_graph_completeness` per research.md R1
    /// — this reports what fraction of Go modules had per-module
    /// TRANSITIVE requires resolved via the milestone-055/091 ladder.
    /// `None` when no Go scan happened (C110 annotation absent).
    pub go_transitive_coverage: Option<
        &'a crate::scan_fs::package_db::golang::graph_resolver::GoTransitiveCoverage,
    >,
    /// Milestone 172: doc-scope count of Go modules whose FINAL
    /// resolution step was the m091 step-5 go.sum flat fallback.
    /// Sibling of `go_transitive_coverage`; both are Go-gated (`None`
    /// iff no Go scan happened). `Some(0)` on healthy Go scans (per Q1
    /// clarification, annotation is emitted with value `"0"`).
    /// `Some(N > 0)` on degraded scans. Consumed by
    /// `waybill:go-transitive-fallback-count` annotation emitters in
    /// CDX 1.6, SPDX 2.3, and SPDX 3.0.1.
    pub go_transitive_fallback_count: Option<usize>,
    /// Milestone 867 (#886) — how many declared dependency names resolved to
    /// no component in this scan. Always emitted, including zero (FR-005a):
    /// an absent count is indistinguishable from a document that had no
    /// declarations to resolve, which is the distinction this exists to make.
    pub unresolved_declared_dep_count: usize,
    /// Milestone 173: doc-scope Go cache-warming outcome. `None` iff
    /// no Go scan happened (annotation absent for non-Go scans, per
    /// FR-011). `Some(_)` on Go-containing scans, with `mode`
    /// reflecting the effective `--warm-go-cache` setting and
    /// `failures` naming any workspaces where `go mod download`
    /// failed. Consumed by the C118
    /// (`waybill:go-cache-warming-mode`) emission code
    /// unconditionally when populated + C119
    /// (`waybill:go-cache-warming-failed`) conditionally when
    /// `failures` is non-empty. Reference lifetime matches the other
    /// borrowed `ScanArtifacts` fields.
    /// #1154 — C195 `waybill:go-mod-why` and C196 `waybill:go-mod-why-reason`.
    /// `None` iff no Go main module was found (annotations absent).
    pub go_mod_why: Option<crate::scan_fs::package_db::GoModWhyStatus>,
    pub go_cache_warming: Option<
        &'a crate::scan_fs::package_db::golang::CacheWarmingResult,
    >,
    /// Milestone 161 (T013): workspace-mode detection outcome for the
    /// C112 doc-scope annotation. Distinct from
    /// `go_transitive_coverage` per research.md R1. `None` iff no
    /// `go.work` at scanned root (C112 absent per SC-003).
    pub go_workspace_mode: Option<
        &'a crate::scan_fs::package_db::golang::gowork::WorkspaceMode,
    >,
    /// Milestone 217 (waybill#631): document-scope Go-toolchain-detected
    /// signal driving the C136 `waybill:go-toolchain-detected` annotation.
    /// `Some(&[<path>, ...])` when the Go walker skipped one or more
    /// `module std` / `module cmd` `go.mod` files during scan (i.e., the
    /// scanned rootfs contains a Go toolchain install at those paths).
    /// Values are toolchain-root paths (parent-of-src, i.e., `$GOROOT`),
    /// sorted lex + deduplicated. `None` when no toolchain was observed
    /// (byte-identity for non-Go and Go-project-only scans). Mirrors the
    /// borrowed-slice pattern of `go_cache_warming` above.
    pub go_toolchains_detected: Option<&'a [PathBuf]>,
    /// Milestone 218 (waybill#633): scan-scoped cross-ecosystem
    /// dep-name edge resolution report. `None` when the
    /// FR-000 `--experimental-cross-ecosystem-edges` flag is OFF
    /// (byte-identity for pre-m218 behavior). `Some(_)` when the
    /// flag is ON; the report drives C137/C138 per-edge annotations
    /// and the C139 doc-scope unresolved annotation across CDX,
    /// SPDX 2.3, and SPDX 3 emitters.
    pub cross_ecosystem_edges_report:
        Option<&'a cross_ecosystem_edges::CrossEcosystemEdgesReport>,
    /// Milestone 1050 (#1039, #1040): what nixpkgs itself declares about the
    /// packages this build contains. Drives the declaration-derived VEX
    /// statements and the document-scope coverage record. `None` iff
    /// `--nix-closure` was absent or the declaration pass degraded.
    pub nixpkgs_security_summary: Option<
        &'a crate::scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary,
    >,
    /// Milestone 1035 (#1034, #1040): document-scope record of a
    /// `--nix-closure` query — the attribute evaluated, derivations seen,
    /// counts by role, and the patch totals. Drives the C184
    /// `waybill:nix-closure` and C183 `waybill:patch-evidence-grade`
    /// annotations across all three formats. `None` iff the flag was absent
    /// or the tier degraded, in which case neither annotation is emitted and
    /// output is byte-identical to a scan without the flag.
    pub nix_closure_summary: Option<
        &'a crate::scan_fs::package_db::nix::closure::summary::NixClosureSummary,
    >,
    /// Milestone 204 (#554): document-scope Helm image-extraction-mode
    /// signal driving the C123 `waybill:image-extraction-completeness`
    /// annotation. `None` when no helm reader ran during the scan
    /// (byte-identity per FR-004). `Some(Unrendered)` → wire value
    /// `"partial"`. `Some(Rendered)` → wire value `"full"`. Consumed by
    /// each format's document-scope emit code (CDX
    /// `metadata.properties[]`, SPDX 2.3 doc-scope `Annotation`, SPDX 3
    /// `Annotation` element).
    pub helm_extraction_mode: Option<
        &'a crate::scan_fs::package_db::HelmExtractionMode,
    >,
    /// Milestone 868 (#887) — Pants resolve-ownership counts driving the
    /// doc-scope C161 `waybill:resolve-ownership` annotation. `None` iff no
    /// Pex lockfile was discovered (annotation absent; contract A-7).
    pub pants_resolve_summary:
        Option<crate::scan_fs::package_db::pants::PantsResolveSummary>,
    /// Issue #914 (m912) — **which resolve this document is**, as
    /// namespace-qualified identities (`python:default`).
    ///
    /// The one document-scope value on this struct that is genuinely
    /// document-scoped. Everything else here describes the repository and is
    /// copied verbatim into every split sub-document, which is precisely the
    /// confusion #914 exists to fix — so this is set by the split, per
    /// projection, and is `None` everywhere else.
    ///
    /// `None` on an unsplit document and on `--split=workspace` /
    /// `--split=directory`, where the question has no answer (FR-008). Absent
    /// rather than empty, so "no resolve" and "not a per-resolve document"
    /// stay distinguishable (FR-009, Principle III).
    ///
    /// Plural only in the #919 collision case, where one document really does
    /// represent two resolves and naming either alone would be false (C-6).
    pub resolve_identity: Option<Vec<String>>,
    /// Milestone 895 (#891) — doc-scope Haskell skipped-entry count.
    pub haskell_parse_summary:
        Option<crate::scan_fs::package_db::haskell::HaskellParseSummary>,
    /// Milestone 235 US4: aggregate Gradle-resolution tier summary
    /// driving the C146 `waybill:gradle-resolution-tier` doc-scope
    /// annotation. `None` iff no Gradle project was touched
    /// (byte-identity for non-Gradle scans per FR-006). `Some(_)`
    /// when the m235 walker discovered at least one Gradle project.
    /// Consumed by each format's document-scope emit code (CDX
    /// `metadata.properties[]`, SPDX 2.3 doc-scope `Annotation`,
    /// SPDX 3 `Annotation` element).
    pub gradle_scan_summary: Option<
        &'a crate::scan_fs::package_db::gradle::ladder::GradleScanSummary,
    >,
    /// Milestone 665: the operator's `--no-binary-scan=<MODE>` choice
    /// driving the C-row `waybill:binary-scan-suppressed=<mode>`
    /// document-scope annotation across CDX, SPDX 2.3, and SPDX 3.
    /// `None` when the flag was absent — the annotation is elided per
    /// FR-003 (byte-identity default path). `Some(_)` triggers
    /// emission in every format.
    pub no_binary_scan_mode:
        Option<crate::cli::scan_cmd::BinaryScanMode>,
    /// Milestone 206 (#440): document-scope image-source signal
    /// driving the C124 `waybill:image-source` annotation. `None`
    /// when scanning `--path` (not an image); `Some(ImageSource::
    /// <variant>)` when an image source won the `--image-src`
    /// dispatch. Emission is CONDITIONAL per FR-005 byte-identity:
    /// annotation is emitted ONLY when the value is `Podman` in
    /// m206 MVP. Docker + Remote scans emit nothing to preserve
    /// pre-m206 golden byte-identity.
    pub image_source: Option<&'a crate::cli::scan_cmd::ImageSource>,
    /// #1170 — what the operator pointed waybill at. Drives the root
    /// selector's explicit-target rung so a package inside an image's
    /// rootfs cannot become the document's subject.
    ///
    /// Distinct from `image_source` above, which stays `None` for
    /// `--image <local-archive>` because no `--image-src` dispatch
    /// runs for a tarball. This field is `ExplicitImage` for every
    /// `--image` form.
    pub scan_target_kind: crate::generate::root_selector::ScanTargetKind,
    /// Milestone 072 / T010-T014: when the scan was invoked with
    /// `--bind-to-source <path>` AND the source SBOM was loaded
    /// successfully, this field carries the source SBOM's stable
    /// identifier (SHA-256 + optional IRI). Each format's metadata
    /// builder emits a standards-native cross-document reference
    /// (CDX `metadata.component.externalReferences[type:bom]`,
    /// SPDX 2.3 `externalDocumentRefs` + `DESCENDANT_OF` relationship,
    /// SPDX 3 `import[]` ExternalMap + `Relationship[descendantOf]`)
    /// when populated. Per `contracts/source-document-binding-annotation.md`
    /// C-2; per Constitution Principle V (standards-native first).
    /// `None` for every pre-072 / non-bind-to-source scan.
    pub source_document_binding: Option<&'a waybill::binding::SourceDocumentId>,
    /// Milestone 073: identifiers attached at scan invocation
    /// (auto-detected `repo:` / `image:` plus manual flags
    /// `--repo` / `--git-ref` / `--image` / `--attestation` / `--id
    /// <scheme>=<value>`). Auto-detected entries appear FIRST in the
    /// Vec; manual entries follow in supply order, with the
    /// override-position rule applied (manual entries that
    /// deduplicate against auto-detected entries on `(scheme, value)`
    /// inherit the auto-detected entry's position) per FR-009.
    /// Already deduplicated by `(scheme, value)` pre-emit. Built-in
    /// identifiers ride per-format standards-native carriers (CDX
    /// `metadata.component.externalReferences[]`, SPDX 2.3
    /// dual-carrier on main-module `Package.externalRefs[
    /// PERSISTENT-ID]` + `creationInfo.creators` text, SPDX 3
    /// `Element.externalIdentifier[]`). User-defined identifiers
    /// ride the `waybill:identifiers` annotation envelope
    /// (parity-catalog row C47); SPDX 3 also carries them natively
    /// in `Element.externalIdentifier[]` per
    /// `contracts/identifiers-annotation.md` C-1.
    pub identifiers:
        &'a [waybill::binding::identifiers::Identifier],
    /// Milestone 076: per-component user-defined identifiers from
    /// `--component-id <PURL>=<scheme>:<value>` flags. Threaded to
    /// per-format emitters which match `selector_purl` byte-equally
    /// against emitted `components[].purl` and append the identifier
    /// to every match in the per-format native carrier (CDX
    /// `components[].properties[]`, SPDX 2.3
    /// `Package.externalRefs[PERSISTENT-ID]`, SPDX 3
    /// `Element.externalIdentifier[]`). Emission is deterministic per
    /// FR-012 — pre-existing entries preserve their original
    /// positions; new per-component identifier entries append after
    /// in lexical order by `(scheme, value)`. Built-in scheme names
    /// (`repo`, `git`, `image`, `attestation`, `subject`) are rejected
    /// at CLI parse time per FR-009. Default empty for callers not
    /// using the flag — backwards-compatible.
    pub component_identifiers:
        &'a [waybill::binding::identifiers::component_id::ComponentIdentifierFlag],
    /// Milestone 133 US3: file-tier walker diagnostic counters.
    /// `None` when the walker didn't run (`--file-inventory=off`).
    /// `Some(_)` when `orphan` or `full` ran — each non-zero
    /// counter projects onto one `waybill:file-inventory-skipped-*`
    /// document-level annotation per Constitution Principle X.
    pub file_inventory_stats:
        Option<&'a crate::scan_fs::file_tier::walker::WalkerStats>,
    /// Milestone 133 US4 (Constitution Strict Boundary §5):
    /// operator-supplied `--file-inventory` mode label (`"off"` /
    /// `"orphan"` / `"full"`). `Some("full")` triggers a mandatory
    /// document-level `waybill:file-inventory-mode` annotation so
    /// consumers can detect when the FR-011 dedupe was bypassed.
    /// `None` for pre-feature scans and tests; `Some("off")` /
    /// `Some("orphan")` permit transparent passthrough without
    /// emitting the override marker (preserves byte-identity on
    /// default-mode SBOMs).
    pub file_inventory_mode: Option<&'a str>,
    /// Milestone 671 (C156) — sorted-lex list of `SourceShape` names
    /// from `--file-inventory-source-shapes=<...>` (or `None` if that
    /// flag was absent). Only meaningful when
    /// `file_inventory_mode == Some("source-tree")` — the C156 emission
    /// site gates on the mode string. `Some(vec![])` is not
    /// distinguished from `None` for emission purposes (both project
    /// to `"restriction": null`); use `None` for both to avoid
    /// spurious struct-literal churn. Sorted lex per T003/T004.
    pub file_inventory_source_shapes: Option<Vec<String>>,
    /// Milestone 077: operator-supplied overrides for the root
    /// component's name + version. When `name` or `version` is
    /// `Some(_)`, the override replaces the corresponding auto-derived
    /// value in `metadata.component` (CDX) / main-module Package
    /// (SPDX 2.3) / root element (SPDX 3). When both are `None`, the
    /// existing auto-derivation flow runs unchanged (byte-identical to
    /// alpha.17 per FR-009). Default `RootComponentOverride::default()`
    /// keeps existing struct-literal call sites compiling.
    pub root_override: RootComponentOverride,
    /// Milestone 149 (issue #151): when `true` AND `root_override.is_active()`,
    /// preserve the manifest-derived main-module as a `library`-typed
    /// entry in `components[]` rather than dropping it per the milestone-077
    /// clean-replacement default. Demoted entries carry a
    /// `waybill:demoted-from-main-module = "true"` annotation per
    /// Constitution Principle V parity-bridging audit. Default `false`
    /// preserves milestone-077 byte-identity (SC-002 regression guard).
    /// Read by the three per-format emitters and passed to
    /// [`crate::generate::root_selector::apply_main_module_drop_or_demote`].
    pub preserve_manifest_main_module: bool,
    /// Milestone 080: user-provided SBOM metadata aggregated from the
    /// `--creator` / `--annotator` / `--annotation-comment` /
    /// `--metadata-comment` / `--scan-target-name` / `--metadata-file`
    /// flags. Per-format builders consume `&UserMetadata` verbatim and
    /// route each entry to the format's standards-native landing slot
    /// (CDX 1.6 `bom.annotations[]` + `metadata.tools.components[]` +
    /// `metadata.authors[]` + `metadata.manufacturer`; SPDX 2.3
    /// `creationInfo.creators[]` + `creationInfo.comment` +
    /// `annotations[]`; SPDX 3 new `Tool` / `Organization` / `Person`
    /// / `Annotation` elements in `@graph`). When `is_active()` is
    /// false, builders short-circuit so pre-080 invocations stay
    /// byte-identical to alpha.20.
    pub user_metadata: waybill::binding::user_metadata::UserMetadata,
    /// Milestone 081: operator-asserted CISA SBOM Type from the
    /// `--sbom-type <type>` flag. When `Some(_)`, all three formats'
    /// document-level lifecycle aggregations collapse to a single-
    /// element output corresponding to the asserted value (CDX
    /// `metadata.lifecycles[{phase: "<cdx-phase>"}]`, SPDX 2.3
    /// `creationInfo.comment` "Observed lifecycle phases:
    /// <single-phase>", SPDX 3 `software_Sbom.software_sbomType:
    /// ["<short-name>"]`). When `None`, the milestone-047
    /// per-component aggregation continues unchanged. Per-component
    /// `waybill:sbom-tier` annotations are NEVER overridden — the
    /// operator-assert is document-level only per research §4 +
    /// FR-005 + VR-081-005. Default `None` keeps existing
    /// struct-literal call sites compiling.
    pub sbom_type_override:
        Option<crate::generate::lifecycle_phases::SbomType>,
    /// Issue #228 — selects the SPDX 2.3 relationship-type vocabulary
    /// the emitter uses for scoped dependency edges (dev / build /
    /// test). Both modes are spec-conformant; the flag exists because
    /// some downstream SBOM consumers only implement the basic
    /// relationship vocabulary (`DEPENDS_ON` / `CONTAINS` /
    /// `DESCRIBES`) and ignore the typed scoped variants. `Full`
    /// (default) emits the spec-native typed reversed-direction
    /// variants (`DEV_DEPENDENCY_OF` / `BUILD_DEPENDENCY_OF` /
    /// `TEST_DEPENDENCY_OF`). `Basic` collapses every dep — runtime,
    /// dev, build, test — into natural-direction `DEPENDS_ON` for
    /// compatibility with the basic-vocabulary consumer set. Scope
    /// info still rides on the target Package's
    /// `waybill:lifecycle-scope` annotation in both modes. CDX and
    /// SPDX 3 are unaffected. See
    /// `docs/reference/sbom-format-mapping.md` C42 + the
    /// `--spdx2-relationship-compat` CLI flag.
    pub spdx2_relationship_compat: Spdx2RelationshipCompat,
    /// Milestone 134 (closes #125): document-scope aggregate of every
    /// divergent-PURL collision detected in the scan. `None` when no
    /// divergence was detected — emitters MUST omit the
    /// `waybill:purl-collisions-detected` annotation entirely in
    /// that case (FR-009: no SBOM bloat, no spurious signal on
    /// clean scans). `Some(_)` triggers a document-level annotation
    /// in CDX `metadata.properties[]`, SPDX 2.3 top-level
    /// `annotations[]`, and SPDX 3 `SpdxDocument` element-level
    /// `annotations` via the standard envelope plumbing.
    pub collisions_summary:
        Option<&'a waybill_common::divergence::CollisionsSummary>,
    /// Milestone 210 — compiler-pipeline data captured from the
    /// eBPF trace (`sched_process_exec` tracepoint + descendant
    /// file-op tracking). `None` when the trace ran without
    /// eBPF (default features) OR the operator's build didn't
    /// invoke a whitelisted compiler. When `Some(_)`, each per-
    /// format emitter walks `components` + emits per-component
    /// `waybill:source-read-set` (C130) and `waybill:read-set-source`
    /// (C131) annotations per contracts/annotations.md A-1/A-2.
    pub compiler_pipeline:
        Option<&'a waybill_common::attestation::compiler_pipeline::CompilerPipelineData>,
    /// Milestone 220: document-scope project-discovery mode when the
    /// scan ran under a non-default `--project-discovery=<mode>`
    /// value. `None` under the default `All` mode (SC-005 byte-
    /// identity gate — C140 annotation absent). `Some(mode)` where
    /// mode ∈ {`RootOnly`, `Strict`} drives the C140
    /// `waybill:project-discovery-mode` doc-scope annotation across
    /// CDX / SPDX 2.3 / SPDX 3 emitters. Silence-on-default matches
    /// the m217 C136 precedent.
    pub project_discovery_mode:
        Option<project_discovery::ProjectDiscoveryMode>,
    /// Spec 1652 (FR-004, FR-005): what that mode dropped. `None` under
    /// `All`, on the #1045 fall-back, and when nothing was dropped — so C244,
    /// the `project-discovery-scope` reason and C200's
    /// `manifests-dropped-by-scope` are all absent there.
    pub project_discovery_dropped: Option<&'a project_discovery::ProjectDiscoveryDrop>,
}

impl<'a> ScanArtifacts<'a> {
    /// Milestones 1278 (#1348) and 1378 (#1396): the closure read skipped a
    /// declaration, or left members' outputs unread, so the root's
    /// dependency-completeness claim is withheld. CycloneDX's builder computes
    /// the same from its own fields; spec 1654 routes every SPDX reader of it
    /// through here.
    pub(crate) fn closure_read_partial(&self) -> bool {
        self.closure_read_gaps().any()
    }

    /// Spec 1677 (#1765, #1766): the coverage decision CycloneDX
    /// `compositions` is emitted from, for the SPDX bridges' E1 annotation.
    /// Over the same component set the CycloneDX builder decides from: under
    /// an active root override, the main modules dropped or demoted
    /// (`DocumentGraph::effective`).
    pub(crate) fn coverage(
        &self,
        graph: &graph_completeness::GraphCompletenessResult,
    ) -> cyclonedx::compositions::Coverage {
        let dropped;
        let effective: &[waybill_common::resolution::ResolvedComponent] = if self.root_override.is_active() {
            dropped = root_selector::apply_main_module_drop_or_demote(self.components, &self.root_override)
                .effective_components;
            &dropped
        } else {
            self.components
        };
        cyclonedx::compositions::coverage(
            effective,
            self.inventory_evidence,
            Some(graph),
            self.integrity,
            self.closure_read_partial(),
            self.archives_not_opened.is_some(),
            cyclonedx::compositions::root_loss(self.cataloger_failures),
        )
    }

    /// Spec 1656 (#1720): the gaps behind [`Self::closure_read_partial`], with
    /// their counts, for C105.
    pub(crate) fn closure_read_gaps(&self) -> graph_completeness::ClosureReadGaps {
        graph_completeness::closure_read_gaps(
            self.nix_closure_summary.map(|s| &s.read_outcome),
            self.nix_closure_contents_unread,
        )
    }

    /// This same view, with `components` swapped for a filtered slice.
    ///
    /// Issue #964. Three emitters need a components-only view, and all three used
    /// to hand-copy every field. That copy still compiles when a field is added to
    /// the struct — it just silently drops it — so the same defect was found three
    /// times, years apart, each time by someone touching an unrelated field:
    ///
    /// | Field dropped | Fixed by | How it surfaced |
    /// |---|---|---|
    /// | `file_inventory_mode` | m671 T010 | adding the C156 mode marker |
    /// | `file_inventory_stats` | #934 | C168 emission went missing from SPDX 2.3 |
    /// | all three inventory fields (SPDX 3) | #947 | threading an unrelated new field |
    ///
    /// The m671 fix even left a comment at the copy sites stating the principle —
    /// *"the view swap is a components-only rewrite; doc-scope inventory metadata
    /// should NOT be dropped"* — directly above a line that dropped it.
    ///
    /// `..self.clone()` makes the omission impossible rather than discouraged: a
    /// new field is carried by construction, with nothing to remember. The struct
    /// has 45 fields, so "remember to update three call sites" was never a
    /// realistic invariant.
    pub fn with_components(&self, components: &'a [ResolvedComponent]) -> Self {
        self.narrow(components, self.relationships)
    }
    /// Milestone 215 — return a new `ScanArtifacts` whose `components`
    /// and `relationships` are the caller-supplied narrowed slices;
    /// every other field is preserved verbatim (borrowed fields share
    /// the same lifetime; owned fields are cloned).
    ///
    /// Issue #964: that sentence used to be a promise the code could not keep.
    /// This was a 45-field hand-copy, so a field added to the struct compiled
    /// fine here and was silently dropped — the same shape of defect that was
    /// found three times in the SPDX emitters' view swaps. `..self.clone()` makes
    /// the claim true by construction.
    ///
    /// Used by the `--split` emit-dispatch fan-out to build one
    /// per-subproject artifacts bundle without re-plumbing every field
    /// through the CLI layer.
    pub(crate) fn narrow(
        &self,
        components: &'a [ResolvedComponent],
        relationships: &'a [Relationship],
    ) -> ScanArtifacts<'a> {
        Self {
            components,
            relationships,
            ..self.clone()
        }
    }
}


/// Milestone 077 — operator-supplied overrides for the root component
/// identity. See `ScanArtifacts::root_override`.
///
/// When `is_active()` returns true, per-format builders MUST:
/// 1. Replace the auto-derived root component name/version with the
///    override values (where each is `Some(_)`); the unset half falls
///    through to the existing auto-derivation.
/// 2. Filter manifest-derived main-module components (identified by
///    `waybill:component-role = main-module`) from the emitted
///    `components[]` array per the 2026-05-06 clean-replacement
///    clarification (Q2). The future demote-to-library follow-up is
///    tracked as GitHub issue #151.
#[derive(Debug, Clone, Default)]
pub struct RootComponentOverride {
    /// When `Some(name)`, replaces the auto-derived
    /// `metadata.component.name` (CDX) / main-module `Package.name`
    /// (SPDX 2.3) / root element name (SPDX 3) with `name`. Validated
    /// at CLI parse per VR-077-001.
    pub name: Option<String>,
    /// When `Some(version)`, replaces the auto-derived version field
    /// across all three formats. Validated at CLI parse per VR-077-001.
    pub version: Option<String>,
    /// Override the type segment of the root component's PURL.
    /// `None` keeps the default `generic`. `Some("golang")` produces
    /// `pkg:golang/<name>@<version>` instead of `pkg:generic/...`.
    /// Validated at CLI parse against the purl-spec type charset
    /// (`^[a-z][a-z0-9.+-]*$`). REQUIRES `name` to be `Some`.
    /// Mutually exclusive with `omit_purl`.
    pub purl_type: Option<String>,
    /// When `true`, the root component is emitted WITHOUT a PURL at
    /// all. CDX: `metadata.component.purl` field absent. SPDX 2.3: no
    /// `purl` entry in the root Package's `externalRefs[]`. SPDX 3:
    /// no `software_packageUrl` AND no `externalIdentifier[]` entry
    /// with `externalIdentifierType: "packageUrl"`. REQUIRES `name`
    /// to be `Some`. Mutually exclusive with `purl_type`.
    pub omit_purl: bool,
    /// Issue #359 — operator-supplied full PURL string. When `Some(_)`,
    /// it WINS over every other field on this struct:
    /// `build_subject_purl` returns the value verbatim, and the BOM
    /// subject's name/version are parsed from the PURL itself (the
    /// `Purl` newtype validates at construction time, so the parse
    /// can't fail at emission). Mutually exclusive at the CLI layer
    /// with `name`/`version`/`purl_type`/`omit_purl` (clap
    /// `conflicts_with`) so combinations of "full PURL" + "override
    /// one piece of the PURL" can't reach the emission code.
    pub full_purl: Option<String>,
    /// Name parsed out of `full_purl` at CLI-flag construction time.
    /// Surfaces in `metadata.component.name` (CDX) / root
    /// `Package.name` (SPDX 2.3) / root element name (SPDX 3). Set
    /// only when `full_purl` is `Some(_)`.
    pub full_purl_name: Option<String>,
    /// Version parsed out of `full_purl` at CLI-flag construction
    /// time. Surfaces in `metadata.component.version` / `versionInfo`
    /// / `software_packageVersion`. Set only when `full_purl` is
    /// `Some(_)`.
    pub full_purl_version: Option<String>,
    /// Spec 1491 (#1413): `--root-cpe` values, for a subject that is not a
    /// scanned component (a synthetic placeholder, or one named by
    /// `--root-name` / `--root-purl`). The first is the primary CPE. Empty
    /// for a main-module subject, whose component carries them instead.
    /// Not part of `is_active`: a CPE names the subject, it does not replace
    /// it.
    pub cpes: Vec<waybill_common::types::cpe::Cpe>,
}

impl RootComponentOverride {
    /// Returns true iff at least one field is set. Used by per-format
    /// builders to decide whether to filter manifest-derived main-
    /// module components from the emitted `components[]` array per
    /// the 2026-05-06 clean-replacement clarification.
    pub fn is_active(&self) -> bool {
        self.name.is_some()
            || self.version.is_some()
            || self.purl_type.is_some()
            || self.omit_purl
            || self.full_purl.is_some()
    }

    /// Build the PURL string for the BOM subject given the resolved
    /// name + version. Issue #359 takes precedence: when `full_purl`
    /// is `Some(_)` the operator's verbatim PURL string is returned
    /// (already validated by `Purl::new` at CLI parse time, so
    /// downstream emission can trust it). Otherwise the existing
    /// milestone-077 behavior applies — `None` for `omit_purl`,
    /// `pkg:<type>/<name>@<version>` for everything else, with name +
    /// version percent-encoded per RFC 3986.
    pub fn build_subject_purl(&self, name: &str, version: &str) -> Option<String> {
        if let Some(full) = &self.full_purl {
            return Some(full.clone());
        }
        if self.omit_purl {
            return None;
        }
        let type_token = self.purl_type.as_deref().unwrap_or("generic");
        Some(format!(
            "pkg:{type_token}/{}@{}",
            percent_encode_purl_name(name),
            percent_encode_purl_name(version),
        ))
    }

    /// Issue #359 — resolved BOM-subject name. Returns the
    /// PURL-parsed name when `full_purl` is set; otherwise falls back
    /// to the discrete `name` override; otherwise `None` (caller uses
    /// the auto-derived name). Callers MUST prefer this over reading
    /// `self.name` directly so the new flag's parsed name is honored.
    pub fn resolved_name(&self) -> Option<&str> {
        if let Some(n) = self.full_purl_name.as_deref() {
            return Some(n);
        }
        self.name.as_deref()
    }

    /// Issue #359 — resolved BOM-subject version. See
    /// [`Self::resolved_name`] for the precedence contract.
    pub fn resolved_version(&self) -> Option<&str> {
        if let Some(v) = self.full_purl_version.as_deref() {
            return Some(v);
        }
        self.version.as_deref()
    }
}

/// Milestone 077 — RFC 3986 percent-encoding for the PURL `name`
/// segment when the operator-supplied `--root-name` / `--root-version`
/// override is in play.
///
/// Per RFC 3986 §2.3 (Unreserved Characters), preserves
/// `[A-Za-z0-9._~-]` verbatim and percent-encodes everything else
/// (UTF-8-aware: non-ASCII characters expand to multi-byte
/// percent-encoded runs of `%XX` per RFC 3986 §2.5).
///
/// This helper is **only** used on the override-active emission path.
/// Non-override paths continue to use `encode_purl_segment` (CDX) or
/// `url_friendly` (SPDX 3) to preserve byte-identical alpha.17 output
/// per FR-009 / SC-002 / SC-010. Per research §1, the existing helpers
/// are not refactored to use percent-encoding because consolidating
/// would risk regressing existing fixture goldens.
pub fn percent_encode_purl_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            // Uppercase hex per RFC 3986 §2.1 ("uppercase letters
            // SHOULD be used"); matches the CDX `encode_purl_segment`
            // helper's case convention.
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Issue #228 — SPDX 2.3 relationship-vocabulary compatibility
/// selector. Both modes are spec-conformant, but they are not
/// equivalent: `Full` (default) preserves more information than
/// `Basic`. Per Constitution Principle X (Transparency), waybill
/// defaults to the spec-native mechanism that carries the most
/// consumer-actionable signal, and the SPDX 2.3 spec defines the
/// typed scoped relationship variants for exactly the purpose of
/// expressing dev/build/test scope on a dependency edge. Choosing
/// `Basic` is a deliberate downshift — accept the information loss
/// when targeting consumers that don't implement those variants.
///
/// `Full` (default): each scoped dep emits the spec-native typed
/// reversed-direction variant — `DEV_DEPENDENCY_OF` /
/// `BUILD_DEPENDENCY_OF` / `TEST_DEPENDENCY_OF`. Runtime deps emit
/// as natural-direction `DEPENDS_ON`. The SPDX 2.3 spec's
/// purpose-built field for the dev/build/test distinction — a
/// consumer that implements the full SPDX 2.3 relationshipType enum
/// sees the scope on every edge directly.
///
/// `Basic`: every dep — runtime, dev, build, test — emits as natural-
/// direction `DEPENDS_ON`. The scope distinction lives entirely on
/// the target Package via the `waybill:lifecycle-scope` annotation
/// (which is also emitted under `Full`, so consumers can rely on it
/// in either mode). Use only when emitting for downstream tooling
/// that doesn't implement the typed scoped variants (Trivy, Syft,
/// and tooling built on top of them — empirically the dominant
/// consumer set, but spec-incomplete).
///
/// CDX and SPDX 3 emission are unaffected — CDX always carries scope
/// on the component (`scope: "excluded"` plus the
/// `waybill:lifecycle-scope` property), and SPDX 3 always uses
/// `LifecycleScopedRelationship` with `relationshipType: "dependsOn"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spdx2RelationshipCompat {
    /// Full SPDX 2.3 relationship vocabulary — typed
    /// reversed-direction edges for scoped deps;
    /// natural-direction `DEPENDS_ON` for runtime. Default.
    #[default]
    Full,
    /// Basic SPDX 2.3 vocabulary only — every dep emits as natural-
    /// direction `DEPENDS_ON` regardless of scope. Scope info lives
    /// on the target Package's `waybill:lifecycle-scope` annotation.
    Basic,
}

/// Document-level scope mode for a single waybill scan. Surfaced
/// in SPDX 2.3 `creationInfo.comment` and SPDX 3
/// `SpdxDocument.comment` so consumers reading metadata-only know
/// whether the document represents on-disk-only emission
/// (`Artifact`) or includes declared transitives that may not be
/// on disk yet (`Manifest`).
///
/// The value derives from the resolution of
/// `--include-declared-deps`: when that flag resolves true (the
/// default for `--path` scans), the scan is `Manifest`; when
/// false (the default for `--image` scans), the scan is
/// `Artifact`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeMode {
    /// On-disk components only — every emitted component has its
    /// bytes physically present in the scanned tree or image.
    /// Default for `--image`. CDX phase aggregation typically
    /// shows `operations` (deployed runtime) plus whatever
    /// build-time tiers happen to be present in installed
    /// packages.
    Artifact,
    /// On-disk components plus declared-but-not-on-disk
    /// transitives (lockfile-pinned but absent from local
    /// caches, deps.dev-resolved, Maven cache-miss BFS, etc.).
    /// Default for `--path` scans (source trees) so SBOM
    /// consumers get the full "what would this build pull in"
    /// view.
    Manifest,
}

/// Per-invocation configuration threaded through every serializer.
///
/// `created` is the single timestamp source used for any `timestamp`
/// / `creationInfo.created` / `annotationDate` field in any format —
/// serializers MUST NOT call `Utc::now()` directly. `overrides` is
/// the per-format output-path map built by the CLI layer from
/// `--output <fmt>=<path>` flags.
///
/// Note: today's [`cyclonedx::CycloneDxJsonSerializer`] does not
/// consume these fields — pre-milestone-010 CDX output uses its own
/// internal `Utc::now()` + `Uuid::new_v4()` to preserve byte-identity
/// (FR-022 / SC-006). SPDX 2.3, SPDX 3.0.1-experimental, and the
/// OpenVEX sidecar all consume them in later phases of this milestone.
#[allow(dead_code)]
pub struct OutputConfig {
    pub mikebom_version: &'static str,
    pub created: DateTime<Utc>,
    pub overrides: BTreeMap<String, PathBuf>,
}

/// One serialized file produced by a serializer.
///
/// Multi-artifact returns let a single serializer emit a primary
/// document plus side artifacts — e.g. the SPDX 2.3 emitter co-emits
/// the OpenVEX sidecar when a scan produces VEX, with the
/// cross-reference baked into the primary doc.
pub struct EmittedArtifact {
    /// Suggested filename relative to the output root. The CLI layer
    /// uses this when the user did not pass a `--output <fmt>=<path>`
    /// override for this format.
    pub relative_path: PathBuf,
    pub bytes: Vec<u8>,
}

/// One concrete SBOM output format.
pub trait SbomSerializer: Send + Sync {
    /// Stable identifier matching the CLI `--format` value (e.g.
    /// `"cyclonedx-json"`). Returned strings are compared case-sensitive.
    fn id(&self) -> &'static str;

    /// Default output filename when no per-format `--output` override
    /// is set. Distinct per format, so default paths never collide.
    fn default_filename(&self) -> &'static str;

    /// Whether this serializer is labeled experimental (FR-019b).
    fn experimental(&self) -> bool {
        false
    }

    /// Serialize a scan result into one or more output artifacts.
    fn serialize(
        &self,
        artifacts: &ScanArtifacts<'_>,
        cfg: &OutputConfig,
    ) -> anyhow::Result<Vec<EmittedArtifact>>;
}

/// Registry of every SBOM output format the CLI can dispatch to.
///
/// [`with_defaults`](Self::with_defaults) is the single registration
/// site for built-in serializers (FR-019). Adding a new format in a
/// future milestone is a one-line insertion here plus the serializer
/// implementation.
pub struct SerializerRegistry {
    by_id: BTreeMap<&'static str, Arc<dyn SbomSerializer>>,
}

impl SerializerRegistry {
    /// Register every built-in serializer: three stable formats
    /// (`cyclonedx-json`, `spdx-2.3-json`, `spdx-3-json`) plus the
    /// deprecation alias `spdx-3-json-experimental` that delegates
    /// verbatim to the stable SPDX 3 serializer (research.md §R6).
    ///
    /// The `experimental()` flag is surfaced in the CLI's `--help`
    /// text via `SbomSerializer::experimental()`. During milestone
    /// 011 Phase 2 (foundational) both SPDX 3 entries return
    /// `experimental() = true`; the flag flips to `false` in US3
    /// (T029 stable / T030 alias) once full parity is achieved.
    pub fn with_defaults() -> Self {
        let mut by_id: BTreeMap<&'static str, Arc<dyn SbomSerializer>> =
            BTreeMap::new();
        let cdx: Arc<dyn SbomSerializer> =
            Arc::new(cyclonedx::CycloneDxJsonSerializer);
        by_id.insert(cdx.id(), cdx);
        let spdx23: Arc<dyn SbomSerializer> =
            Arc::new(spdx::Spdx2_3JsonSerializer);
        by_id.insert(spdx23.id(), spdx23);
        let spdx3: Arc<dyn SbomSerializer> = Arc::new(spdx::Spdx3JsonSerializer);
        by_id.insert(spdx3.id(), spdx3);
        let spdx3_alias: Arc<dyn SbomSerializer> =
            Arc::new(spdx::Spdx3JsonExperimentalSerializer);
        by_id.insert(spdx3_alias.id(), spdx3_alias);
        Self { by_id }
    }

    /// Iterator over every registered format id, in deterministic order.
    pub fn ids(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.by_id.keys().copied()
    }

    /// Look up one serializer by format id.
    pub fn get(&self, id: &str) -> Option<Arc<dyn SbomSerializer>> {
        self.by_id.get(id).cloned()
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn defaults_include_cyclonedx_json() {
        let reg = SerializerRegistry::with_defaults();
        let ids: Vec<&str> = reg.ids().collect();
        assert!(
            ids.contains(&"cyclonedx-json"),
            "default registry must include cyclonedx-json, got {ids:?}"
        );
        let s = reg.get("cyclonedx-json").expect("cyclonedx-json registered");
        assert_eq!(s.id(), "cyclonedx-json");
        assert_eq!(s.default_filename(), "waybill.cdx.json");
        assert!(!s.experimental());
    }

    #[test]
    fn unknown_id_returns_none() {
        let reg = SerializerRegistry::with_defaults();
        assert!(reg.get("not-a-real-format").is_none());
    }

    #[test]
    fn ids_are_in_deterministic_order() {
        // Two independent registries must iterate identically.
        let a: Vec<&str> = SerializerRegistry::with_defaults().ids().collect();
        let b: Vec<&str> = SerializerRegistry::with_defaults().ids().collect();
        assert_eq!(a, b);
    }

    // -------- Milestone 077 — RootComponentOverride::is_active --------

    #[test]
    fn root_override_default_is_inactive() {
        let o = RootComponentOverride::default();
        assert!(!o.is_active());
    }

    #[test]
    fn root_override_name_only_is_active() {
        let o = RootComponentOverride {
            name: Some("widget-svc".to_string()),
            version: None,
        ..Default::default()
    };
        assert!(o.is_active());
    }

    #[test]
    fn root_override_version_only_is_active() {
        let o = RootComponentOverride {
            name: None,
            version: Some("1.2.3".to_string()),
        ..Default::default()
    };
        assert!(o.is_active());
    }

    #[test]
    fn root_override_both_fields_is_active() {
        let o = RootComponentOverride {
            name: Some("widget-svc".to_string()),
            version: Some("1.2.3".to_string()),
        ..Default::default()
    };
        assert!(o.is_active());
    }

    // -------- Milestone 077 — percent_encode_purl_name --------

    #[test]
    fn percent_encode_purl_name_passthrough_for_unreserved() {
        // RFC 3986 §2.3 unreserved set: ALPHA / DIGIT / "-" / "." / "_" / "~"
        let s = "abc-123_xyz.foo~bar";
        assert_eq!(percent_encode_purl_name(s), s);
    }

    #[test]
    fn percent_encode_purl_name_encodes_ascii_reserved() {
        // npm-scoped name shape: `@` and `/` percent-encoded.
        assert_eq!(
            percent_encode_purl_name("@acme/widget-svc"),
            "%40acme%2Fwidget-svc"
        );
    }

    #[test]
    fn percent_encode_purl_name_encodes_utf8_multibyte() {
        // UTF-8 multi-byte run for an emoji (4 bytes) → four `%XX`
        // sequences.
        let encoded = percent_encode_purl_name("foo🎉bar");
        // The emoji 🎉 (U+1F389) encodes as 0xF0 0x9F 0x8E 0x89.
        assert_eq!(encoded, "foo%F0%9F%8E%89bar");
    }

    #[test]
    fn percent_encode_purl_name_empty_returns_empty() {
        assert_eq!(percent_encode_purl_name(""), "");
    }

    #[test]
    fn percent_encode_purl_name_all_url_syntax_chars() {
        // `?` and `#` are rejected at parse, but other URL-reserved
        // characters (e.g., `@`, `/`, `:`, `+`, ` `) MUST encode.
        assert_eq!(
            percent_encode_purl_name("a@b/c:d+e f"),
            "a%40b%2Fc%3Ad%2Be%20f"
        );
    }
}
