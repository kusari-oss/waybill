//! Filesystem-based SBOM generation.
//!
//! Two entry points:
//! - [`walker::walk_and_hash`] — cross-platform directory traversal that
//!   returns a set of artifact files with their SHA-256 hashes. Shared
//!   with trace mode's post-exit scan.
//! - [`scan_path`] — end-to-end orchestrator: walks a root, runs the
//!   path resolver over each captured file, and returns a
//!   `Vec<ResolvedComponent>` ready for the CycloneDX builder. Used by
//!   the standalone `waybill sbom scan` subcommand.

pub mod archive;
pub mod binary;
pub mod catalog;
pub(crate) mod also_detected;
pub mod docker_daemon;
pub mod docker_image;
// Milestone 206 (#440) — local podman image scanning via
// filesystem read of the c/storage overlay layout.
pub mod podman_source;
// Milestone 133 US1.A scaffolding — orphan file-tier walker,
// content-shape classifier, hybrid dedupe. The submodules are
// pub(crate) and their entry points are reachable from inside
// `scan_fs::file_tier` but the production scan pipeline does NOT
// yet invoke them. US1.B wires the walker into `scan_cmd::scan`
// alongside the new `--file-inventory` CLI flag, multi-format
// SBOM emission, and the new C-rows.
pub(crate) mod declared_attach;
pub(crate) mod cmake_fetch_attach;
pub(crate) mod cmake_link_attach;
pub(crate) mod cmake_search_pair;
pub(crate) mod component_passes;
pub(crate) mod joined_entry_passes;
pub(crate) mod file_tier;
pub mod root_access;
pub(crate) mod library_identity;
pub(crate) mod inventory_evidence;
pub(crate) mod lock_scope;
pub(crate) mod passed_over;
#[cfg(feature = "oci-registry")]
pub mod oci_pull;
pub mod os_release;
pub mod package_db;
pub(crate) mod produces_binaries;
pub(crate) mod registry;
pub mod repository;
pub(crate) mod root_writes;
pub(crate) mod ci_scope;
pub(crate) mod test_scope;
pub mod sbom_path;
pub(crate) use waybill_catalog::walk;
pub mod walker;
pub(crate) use waybill_catalog::walk_registry;
pub(crate) mod workspace_root;

use std::path::Path;

use rayon::prelude::*;
use waybill_common::resolution::{
    EnrichmentProvenance, FileOccurrence, Relationship, RelationshipType, ResolutionEvidence,
    ResolutionTechnique, ResolvedComponent,
};
use waybill_common::types::hash::ContentHash;

use crate::resolve::deduplicator::deduplicate;

/// Spec 2006 (#2157): the provenance of an edge to a provided name's
/// provider, or to an opkg group's later member.
const PROVIDES_EDGE: &str = "package-database-provides";
use crate::resolve::path_resolver::resolve_path_with_context;

/// Confidence assigned to components discovered by a filesystem walk.
/// Mirrors the value used by the `resolve_path` branch of
/// `ResolutionPipeline` so the resulting SBOM is directly comparable to a
/// trace-sourced one where the artifact-dir scan fired.
pub const FILE_PATH_CONFIDENCE: f64 = 0.70;

/// How the caller invoked waybill — image-tarball extraction vs. plain
/// directory. Drives scan-mode-aware scoping decisions like npm-internals
/// inclusion (feature 005 US1): `Image` includes npm's own internal
/// packages because the container IS the target; `Path` excludes them
/// because the target is the application, not the tooling that installed
/// its dependencies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScanMode {
    /// `waybill sbom scan --path <dir>` — target is an application source tree.
    Path,
    /// `waybill sbom scan --image <tarball>` — target is a full container filesystem.
    Image,
}

/// Confidence assigned to components read from an OS installed-package
/// database. Higher than `FILE_PATH_CONFIDENCE` because the db is
/// authoritative about what's installed (not a guess from a filename),
/// and lower than instrumentation (0.95) because we didn't observe the
/// install event itself.
pub const PACKAGE_DB_CONFIDENCE: f64 = 0.85;

/// Spec 1966 (#1999, FR-002): the confidence of a library identified by the
/// symbols a file defines (evidence kind `symbol-fingerprint`). Deliberate
/// and ordinal, as milestone 1366's 0.8: own-symbol evidence at a set's
/// `min_share` establishes that the library's code is present, below what a
/// version banner or a package record states.
pub const SYMBOL_EVIDENCE_CONFIDENCE: f64 = 0.8;

/// Everything a scan produces, ready to be fed to the CycloneDX builder.
/// The relationships list is populated from installed-package-database
/// Depends fields (dpkg) when available; it's empty for filesystem
/// walks that only find artefact files.
pub struct ScanResult {
    pub components: Vec<ResolvedComponent>,
    /// Spec 1961: cryptographic assets (with `--cbom`), beside the
    /// components; no pass keyed on package URLs sees them.
    pub crypto_assets: Vec<waybill_common::crypto::CryptoAsset>,
    /// Milestone 867 (#886) — how many declared dependency names resolved to
    /// no component in this scan. Always present, including zero: an absent
    /// count cannot be told apart from a scan that had nothing to resolve,
    /// which is the distinction an auditor needs (FR-005a).
    pub unresolved_declared_dep_count: usize,
    pub relationships: Vec<Relationship>,
    /// Spec 1677 — PURL types with whole-inventory evidence: an entry that
    /// enumerates the whole ecosystem (a package database, a lockfile, a build
    /// closure, a binary's BuildInfo), first-party main modules excluded
    /// (`inventory_evidence.rs`). CycloneDX `compositions` marks an
    /// ecosystem's `assemblies` `complete` only with it. Sorted.
    pub inventory_evidence: Vec<String>,
    /// Spec 1537 (research R4): PURLs declared by a requirements file at the
    /// scan root, or with no owning project below it. `scan_cmd` installs
    /// them as reader root anchors.
    pub declared_root_anchors: Vec<String>,
    /// Spec 1642 (research R5): the `declared_root_anchors` that only
    /// non-runtime requirements files declare (`requirements-dev.txt` and
    /// the like). They anchor to the root but protect nothing from
    /// transitive non-runtime scope.
    pub non_runtime_declared_anchors: Vec<String>,
    /// Spec 1536 (C230): binaries a Python package owns, analysed and
    /// identified, as the wire value. `None` when none was analysed.
    pub python_owned_binaries: Option<String>,
    /// Spec 1531 FR-008 (C225): the installed-library coverage record, as its
    /// wire value. `None` when no `.pc` or CMake version file was matched.
    pub installed_library_coverage: Option<String>,
    /// Spec 1713 (C264): licence files found and not attached, and
    /// Homebrew's formula-licence counts. Rendered by `scan_cmd`.
    pub(crate) licence_coverage: package_db::licence_files::attach::Coverage,
    /// Spec 1533: what the test-scope post-pass needs (declarations, whether
    /// this is an installed tree, the OS claims). Applied in `scan_cmd` after
    /// file-tier emission.
    pub(crate) test_scope_inputs: test_scope::Inputs,
    /// Spec 2021: who owns which files (`catalog::Ownership`).
    pub(crate) ownership: catalog::Ownership,
    /// Spec 1534 (C228): the bundled-tree count, as its wire value. `None`
    /// when no binary named a bundled tree.
    pub bundled_source_trees: Option<String>,
    /// Milestone 218 (waybill#633): scan-scoped cross-ecosystem
    /// dep-name edge resolution report. `None` when the
    /// `--experimental-cross-ecosystem-edges` flag is OFF. Mirrored
    /// from `scan_result.diagnostics.cross_ecosystem_edges_report`
    /// below.
    pub cross_ecosystem_edges_report:
        Option<crate::generate::cross_ecosystem_edges::CrossEcosystemEdgesReport>,


    /// Spec 1692 (C255): catalogers whose results are not in the document.
    pub cataloger_failures: Vec<catalog::failures::CatalogFailure>,
    /// Milestone 665: the operator's `--no-binary-scan=<MODE>` choice
    /// echoed back from the CLI layer so every emitter can attach a
    /// document-scope `waybill:binary-scan-suppressed=<mode>`
    /// annotation. `None` when the flag was absent — the annotation
    /// is elided per FR-003 (byte-identity default path).
    pub no_binary_scan_mode: Option<crate::cli::scan_cmd::BinaryScanMode>,
    /// #1524: root-relative paths of the binaries the binary scan did not
    /// read because they sit under a test-input directory. Empty on image
    /// scans and under `--include-test-binaries`. Its length is the C223
    /// count; the paths keep the file-tier walker from emitting them instead.
    pub binary_test_inputs_skipped: Vec<std::path::PathBuf>,
    /// Spec 1992 (#1875): root-relative `package.json` files the npm reader
    /// read as projects. With `binary_test_inputs_skipped` they are the paths
    /// accounted for without a component of their own, which the file-tier
    /// walker does not emit; only the latter is counted by C223.
    pub project_manifests: Vec<std::path::PathBuf>,
    /// Spec 1683 (#1530): the archives this scan found, and those it
    /// declined with their reasons (C252). `archive::descend` opens the
    /// rest and merges their contents.
    pub archives: archive::ArchiveFindings,
    /// Spec 1701: the Nix closure read's result. `None` when it was not
    /// requested, and always for an archive member's scan.
    pub nix_closure: Option<package_db::nix::closure::ClosureRead>,
    /// Spec 1721: what the dispatcher decided for the closure read, for the
    /// pass that declares it as an input (`pass:closure-compilers`).
    pub nix_closure_status: Option<catalog::inputs::CatalogerStatus>,
    /// Spec 1722: the document facts, in place of a field per fact. The
    /// archive merge combines a member's by each fact's declared rule.
    pub document_facts: catalog::facts::DocumentFacts,
}

// Issue #910's `DEPENDS_SCOPE_ANNOTATION` constant moved to
// `package_db::pants_resolve::ANNOTATION_KEY` in #911, along with every read
// of it. The rationale is unchanged and now lives beside the accessor: any
// reader that records a resolution scope gets scope-qualified edge lookup,
// and a reader that records none is unaffected.

/// Spec 1530 research R6: a `depends` entry that is a full canonical PURL
/// matching an emitted component resolves to that component exactly.
/// Anything else (a bare name, or a `pkg:` string matching nothing) returns
/// `None` and goes through the name lookup as before.
/// The technique of a component converted from a scanned entry.
pub(crate) fn entry_technique(entry: &package_db::PackageDbEntry) -> ResolutionTechnique {
    entry_evidence(entry).0
}

/// The technique and confidence of a component converted from a scanned
/// entry.
///
/// Spec 1964 (#2000): an entry named by its own file's hash (`?file-sha256=`,
/// the marker every pass uses for a file-level component, as in
/// `installed_lib/contain.rs` and `generate/bsi.rs`) is `HashMatch` at 1.0,
/// as the file tier's components are. That is checked first, because the
/// identity is the hash whatever else the entry carries. Otherwise the
/// binary evidence kind decides (spec 1646, spec 1648:
/// `binary::binary_kind_technique`), else `PackageDatabase`, at
/// `PACKAGE_DB_CONFIDENCE`.
pub(crate) fn entry_evidence(entry: &package_db::PackageDbEntry) -> (ResolutionTechnique, f64) {
    if entry.purl.as_str().contains("?file-sha256=") {
        return (ResolutionTechnique::HashMatch, 1.0);
    }
    let technique = entry
        .evidence_kind
        .and_then(crate::scan_fs::binary::binary_kind_technique)
        .unwrap_or(ResolutionTechnique::PackageDatabase);
    // Spec 1966 (FR-002): symbol evidence alone is below a banner's.
    if entry.evidence_kind == Some(waybill_common::types::vocab::EvidenceKind::SymbolFingerprint) {
        return (technique, SYMBOL_EVIDENCE_CONFIDENCE);
    }
    (technique, PACKAGE_DB_CONFIDENCE)
}

/// Spec 1646 census (research R6): `binary_derived_kind` for the other
/// binary-derived evidence, which keeps its technique here and is counted for
/// the follow-up issue (clarification 2).
pub(crate) fn census_entry_technique(entry: &package_db::PackageDbEntry) {
    if !tracing::enabled!(target: "waybill::version_census", tracing::Level::DEBUG) {
        return;
    }
    let kind = entry.evidence_kind;
    let now = entry_technique(entry);
    // Spec 1648 (research R3): `detected_go` is set on a Go binary's
    // file-level component and on a Go source-tree main module, not on the
    // components read from BuildInfo, so it is reported as what it is,
    // `detected-go`. BuildInfo is counted where `go_binary.rs` emits it.
    let other = match kind {
        Some(
            k @ (waybill_common::types::vocab::EvidenceKind::DynamicLinkage
            | waybill_common::types::vocab::EvidenceKind::EmbeddedSourcePath
            | waybill_common::types::vocab::EvidenceKind::CargoAuditable
            | waybill_common::types::vocab::EvidenceKind::ElfNotePackage),
        ) => Some(k.as_str()),
        _ if entry.detected_go == Some(true) => Some("detected-go"),
        // Intended default: the census counts only the kinds above and
        // Go's `detected-go`.
        _ => None,
    };
    if let Some(k) = other {
        let j = serde_json::json!({ "evidence_kind": k, "purl": entry.purl.as_str(), "technique": now.kebab_name() });
        tracing::debug!(target: "waybill::version_census", binary_derived_kind = %j);
    }
}

fn resolve_exact_purl_dep<'a>(
    dep_name: &'a str,
    emitted_purls: &std::collections::HashSet<&str>,
) -> Option<&'a str> {
    (dep_name.starts_with("pkg:") && emitted_purls.contains(dep_name)).then_some(dep_name)
}

/// One scan's flags (spec 1700): [`scan_path`]'s arguments by name, and
/// what [`scan`] adds (the archive budget, the file tier's options).
#[derive(Clone, Copy)]
pub struct ScanRequest<'a> {
    pub root: &'a Path,
    pub deb_codename: Option<&'a str>,
    pub size_cap: u64,
    pub read_package_db: bool,
    pub deep_hash: bool,
    pub include_dev: bool,
    pub scan_mode: ScanMode,
    pub include_declared_deps: bool,
    pub scan_target_name: Option<&'a str>,
    pub max_rpm_bytes: Option<u64>,
    pub rpm_distro: Option<&'a str>,
    pub exclude_set: &'a package_db::exclude_path::ExclusionSet,
    /// Spec 2003 (#1881): what an archive member's scan excludes: the
    /// operator's patterns, without the root-relative literals
    /// (`ExclusionSet::patterns_only`).
    pub member_exclude_set: &'a package_db::exclude_path::ExclusionSet,
    pub no_binary_scan: Option<crate::cli::scan_cmd::BinaryScanMode>,
    /// Spec 1718: the scan's flags, for what they keep out.
    pub(crate) flags: catalog::selection::FlagState,
    pub archive_budget: archive::Budget,
    pub file_tier: &'a file_tier::FileTierOptions,
    /// Spec 1701: the Nix closure read's options.
    pub nix_closure: &'a package_db::nix::closure::ClosureOptions,
    /// Spec 1703: the catalogers of the default set the operator chose not
    /// to run. An archive member's scan inherits them.
    pub deselected: &'a std::collections::BTreeSet<crate::scan_fs::walk_registry::ReaderId>,
    /// Spec 1957: where `--dump-catalogers` collects each cataloger's
    /// document. An archive member's scan has none.
    pub dump: Option<&'a catalog::document::DumpSink>,
    /// Spec 1958: documents `--import-catalogers` read, each joining the
    /// scan as a cataloger. An archive member's scan has none (FR-013).
    pub imports: &'a [catalog::import::ImportedDocument],
    /// Spec 1962: the identity catalog in use. An archive member's scan
    /// shares its parent's.
    pub identity: &'static binary::identity::IdentityCatalog,
    /// Spec 1976: the operator's per-crate cargo build configurations. An
    /// archive member's scan applies none.
    pub cargo: &'a package_db::cargo::configured::CargoOptions,
}

impl ScanResult {
    /// Spec 1992: the paths accounted for without a component (the file
    /// tier's `ResolvedSet::accounted`): the skipped test binaries (#1524)
    /// and the npm project manifests (#1875).
    pub(crate) fn accounted_paths(&self) -> Vec<std::path::PathBuf> {
        self.binary_test_inputs_skipped.iter().chain(&self.project_manifests).cloned().collect()
    }
}

impl<'a> ScanRequest<'a> {
    /// The scan of an opened archive's directory (spec 1683, research R8):
    /// the archive is not the subject, so there is no scan-target name.
    /// Spec 2003 (#1881): `--exclude-path` patterns apply inside it, and its
    /// root-relative literals, which can name nothing there, do not. Every
    /// other flag is the parent's.
    /// Spec 1701: and the closure is not read: it has only ever been read
    /// for the scan, and `nix` is not run for a member. Spec 1957: and its
    /// catalogers are not dumped; only the scan's own runs are.
    pub(crate) fn for_member(&self, dir: &'a Path) -> ScanRequest<'a> {
        ScanRequest {
            root: dir,
            scan_target_name: None,
            exclude_set: self.member_exclude_set,
            nix_closure: package_db::nix::closure::ClosureOptions::off(),
            dump: None,
            imports: &[],
            cargo: &package_db::cargo::configured::CARGO_OPTIONS_OFF,
            ..*self
        }
    }

    fn scan_path(&self) -> Result<ScanResult, ScanError> {
        scan_path_with(
            self.root,
            self.deb_codename,
            self.size_cap,
            self.read_package_db,
            self.deep_hash,
            self.include_dev,
            self.scan_mode,
            self.include_declared_deps,
            self.scan_target_name,
            self.max_rpm_bytes,
            self.rpm_distro,
            self.exclude_set,
            self.no_binary_scan,
            self.flags,
            self.nix_closure,
            self.deselected,
            self.dump,
            self.imports,
            self.identity,
            self.cargo,
        )
    }
}

/// Spec 1700: the scan's one entry point. The tree phase ([`scan_path`]),
/// then the archive descent (spec 1683) over the archives the binary tier
/// found, each member scanned by [`scan_member`]. The resolved phase of
/// the scan itself runs later, after the scan command's passes
/// (`catalog::dispatch::run_resolved`).
pub fn scan(request: &ScanRequest<'_>) -> Result<ScanResult, ScanError> {
    let mut result = request.scan_path()?;
    let rescan = |dir: &Path| scan_member(request, dir);
    archive::descend(&mut result, request.root, &request.archive_budget, &rescan);
    Ok(result)
}

/// The scan of one opened archive's directory: the tree phase with the
/// member's flags, then the resolved phase over what it found. Each member
/// de-duplicates against its own components, because its scratch
/// directory is gone before the scan's own resolved phase runs
/// (`specs/1700-file-tier-archive-catalogers/measurements/resolved-sets.md`).
fn scan_member(request: &ScanRequest<'_>, dir: &Path) -> Result<ScanResult, ScanError> {
    let member = request.for_member(dir);
    let mut result = member.scan_path()?;
    let mut outputs = {
        let accounted = result.accounted_paths();
        let resolved = catalog::ResolvedSet {
            components: &result.components,
            accounted: &accounted,
        };
        let ctx = catalog::CatalogContext {
            deselected: member.deselected,
            flags: member.flags,
            ..catalog::CatalogContext::for_resolved_phase(dir, member.exclude_set, member.file_tier, &resolved)
        };
        catalog::dispatch::run_resolved(catalog::builtin::RESOLVED_CATALOGERS, &ctx)
            .map_err(|e| ScanError::PackageDb(package_db::PackageDbError::Catalog(e)))?
    };
    // Spec 2003 (#1880): a member's file-inventory counters are kept, and
    // the merge adds them to the parent's archive findings (spec 1700's D3
    // dropped them).
    if let Some(stats) = outputs.resolve(&file_tier::WALKER_STATS) {
        result.archives.member_file_inventory.add_skips(&stats);
    }
    result.cataloger_failures.extend(outputs.take_failures());
    let rest = outputs.finish();
    result.components.extend(rest.components);
    result.relationships.extend(rest.relationships.into_iter().map(|(_, r)| r));
    Ok(result)
}

/// Walk `root`, hash matching artifact files, match each against the path
/// resolver, optionally consult OS package databases, and return
/// components + a real dependency graph. The caller (typically the
/// `sbom scan` subcommand) then feeds this into the CycloneDX builder
/// just like the generate-from-attestation path does.
///
/// * `deb_codename` — optional value for the `distro=` qualifier on deb
///   PURLs. Supplied by the CLI or auto-detected from `/etc/os-release`
///   in the scanned root.
/// * `size_cap` — maximum per-file byte count for hashing.
/// * `read_package_db` — when true, attempt to parse
///   `<root>/var/lib/dpkg/status` and `<root>/lib/apk/db/installed` and
///   merge their entries with the artefact-file results. The CLI
///   defaults this to true; pass `--no-package-db` to disable.
/// * `deep_hash` — when true, deep-hash every file each db-installed
///   package owns (via `<pkg>.list`) with SHA-256 and emit per-file
///   occurrences. When false, fall back to a microsecond-cost hash of
///   the dpkg-provided `.md5sums` file content (no per-file detail).
///   Ignored when `read_package_db` is false.
///
/// Spec 1701: production scans go through [`scan`] and [`ScanRequest`]
/// (`scan_path_with`); this keeps the positional form for unit tests.
#[cfg(test)]
#[allow(clippy::too_many_arguments)] // entry-point flag bundle; keeps caller-side wiring shape stable across milestones.
pub fn scan_path(root: &Path, deb_codename: Option<&str>, size_cap: u64, read_package_db: bool, deep_hash: bool, include_dev: bool, scan_mode: ScanMode, include_declared_deps: bool, scan_target_name: Option<&str>, max_rpm_bytes: Option<u64>, rpm_distro: Option<&str>, exclude_set: &package_db::exclude_path::ExclusionSet, no_binary_scan: Option<crate::cli::scan_cmd::BinaryScanMode>) -> Result<ScanResult, ScanError> {
    scan_path_with(root, deb_codename, size_cap, read_package_db, deep_hash, include_dev, scan_mode, include_declared_deps, scan_target_name, max_rpm_bytes, rpm_distro, exclude_set, no_binary_scan, catalog::selection::FlagState::new(no_binary_scan, !read_package_db, false, false), package_db::nix::closure::ClosureOptions::off(), &catalog::NONE_DESELECTED, None, &[], binary::identity::embedded(), &package_db::cargo::configured::CARGO_OPTIONS_OFF)
}

/// [`scan_path`] with the Nix closure read's options (spec 1701), which only
/// [`ScanRequest`] sets.
#[allow(clippy::too_many_arguments)]
fn scan_path_with(root: &Path, deb_codename: Option<&str>, size_cap: u64, read_package_db: bool, deep_hash: bool, include_dev: bool, scan_mode: ScanMode, include_declared_deps: bool, scan_target_name: Option<&str>, max_rpm_bytes: Option<u64>, rpm_distro: Option<&str>, exclude_set: &package_db::exclude_path::ExclusionSet, no_binary_scan: Option<crate::cli::scan_cmd::BinaryScanMode>, flags: catalog::selection::FlagState, nix_closure: &package_db::nix::closure::ClosureOptions, deselected: &std::collections::BTreeSet<crate::scan_fs::walk_registry::ReaderId>, dump: Option<&catalog::document::DumpSink>, imports: &[catalog::import::ImportedDocument], identity: &'static binary::identity::IdentityCatalog, cargo_options: &package_db::cargo::configured::CargoOptions) -> Result<ScanResult, ScanError> {
    // Canonicalize the rootfs once at entry so downstream path
    // comparisons use a consistent base. Without this, macOS's
    // `/tmp` → `/private/tmp` symlink (and other host-level symlinks)
    // cause spurious mismatches between walker-emitted paths and
    // package-db claim paths. Milestone 004 post-ship fix.
    let canonical_root: std::path::PathBuf;
    let root = match std::fs::canonicalize(root) {
        Ok(c) => {
            canonical_root = c;
            canonical_root.as_path()
        }
        Err(_) => root,
    };
    // `include_dev` gates inclusion of packages marked dev-only by
    // ecosystems that carry the distinction (npm devDependencies,
    // Poetry `category = "dev"`, Pipfile `develop:`). Threaded through
    // to `package_db::read_all` so per-ecosystem readers can filter at
    // source.
    let artifacts = walker::walk_and_hash(root, None, size_cap, exclude_set);
    let mut components: Vec<ResolvedComponent> = Vec::with_capacity(artifacts.len());
    // Milestone 867 (#886) — declared names that resolved to nothing, across
    // every component in this scan. Surfaced document-scope so "this project
    // declares nothing" and "this project's declarations went nowhere" stop
    // looking identical to a consumer.
    let mut unresolved_declared_dep_count: usize = 0;

    // Artifact-file walk — confidence 0.70, carries a real SHA-256.
    for artifact in artifacts {
        // Spec 1996 (#2154, #1870): a packaged Helm subchart is the Helm
        // reader's, not an npm cache blob of the same `<name>-<version>.tgz`
        // shape; the binary walker skips it the same way.
        if package_db::helm::is_subchart_archive(&artifact.path) {
            continue;
        }
        let path_str = artifact.path.to_string_lossy();
        let Some(purl) = resolve_path_with_context(&path_str, deb_codename) else {
            continue;
        };
        let path_string = path_str.into_owned();
        // #1528: the size cap bounds hashing, not identification. An
        // artifact over it is still emitted, without a content hash,
        // and named here so the missing hash is explained.
        if artifact.hash.is_none() {
            tracing::warn!(
                path = %path_string,
                size = artifact.size,
                max_file_size = size_cap,
                purl = %purl,
                "artifact exceeds --max-file-size; identified from its path but not hashed"
            );
        }
        // G2: the `name` field must match the convention
        // installed-package-db readers use, or dedup misses coords
        // emitted by both paths. For Go, readers set
        // `name = "<namespace>/<last>"` (the full module path —
        // e.g. `github.com/davecgh/go-spew`); `purl.name()` alone
        // returns just the last segment (`go-spew`), which would
        // group differently in the deduplicator's
        // `(ecosystem, name, version, parent_purl)` key. For other
        // ecosystems (Maven, npm, pypi, cargo, etc.) `purl.name()`
        // is the canonical name the reader uses. Only Go needs the
        // namespace prefix here.
        let name = match purl.ecosystem() {
            "golang" => match purl.namespace() {
                Some(ns) => format!("{}/{}", ns, purl.name()),
                None => purl.name().to_string(),
            },
            _ => purl.name().to_string(),
        };
        components.push(ResolvedComponent {
            name,
            version: purl.version().unwrap_or("").to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::FilePathPattern,
                confidence: FILE_PATH_CONFIDENCE,
                source_connection_ids: vec![],
                // Milestone 133 US2.1 (FR-012 Defects A + C): normalize the
                // path to rootfs-relative + no-leading-`/` at the moment we
                // record it, so all three SBOM formats (CDX/SPDX 2.3/SPDX 3)
                // get the same clean value (holistic_parity test asserts the
                // C18 row's `SymmetricEqual` directionality across formats).
                //
                // NOTE (milestone 145 US3): `waybill:source-files` has TWO
                // emission sources — this field (canonical) AND
                // `extra_annotations["waybill:source-files"]` (legacy,
                // dedup'd at emit time via
                // `root_selector::is_field_owned_annotation_key`). DO NOT
                // stamp the latter from a new reader; if you need to carry
                // per-reader source provenance, use a distinct key like
                // `waybill:<reader>-source-url`.
                source_file_paths: vec![crate::scan_fs::sbom_path::normalize_sbom_path_relative(
                    &path_string,
                    Some(root),
                )],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
            // Spec 1712 (#1905): the artifact's SHA-512 beside its SHA-256.
            hashes: artifact.hash.into_iter().chain(artifact.sha512).collect(),
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            // Artefact-file walks identify packages by filename + content
            // hash but can't tell whether the file is installed: tier =
            // "analyzed" per R13. No dev/prod info, no range spec.
            lifecycle_scope: None,
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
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
            // Spec 1712 (research R14): the artifact file is this package's
            // deployable form; the BSI profile places its hash. Internal.
            extra_annotations: std::collections::BTreeMap::from([(
                crate::generate::bsi::DEPLOYABLE_ARTIFACT_KEY.to_string(),
                serde_json::Value::Bool(true),
            )]),
            binary_role: None,
        });
    }

    // Installed-package-db pass — confidence 0.85, no content hash
    // (the installed files are sprayed across /usr and there's no
    // one-hash-per-package source inside the db itself). Also the
    // source of the dependency graph.
    let mut relationships: Vec<Relationship> = Vec::new();
    let mut inventory_evidence: Vec<String> = Vec::new();
    // Spec 1537: submodule directories, for the declared-requirements pass.
    let mut git_submodule_dirs = package_db::git_submodule::SubmoduleDirs::new();
    let mut cmake_links: Vec<package_db::cmake::links::LinkDeclaration> = Vec::new();
    let mut cmake_compile_edges: Vec<(std::path::PathBuf, String)> = Vec::new();
    let mut python_owned_binaries: Option<String> = None;
    let mut installed_library_coverage: Option<String> = None;
    // Spec 1713 (C264): licence files attached and not, and Homebrew's counts.
    let mut licence_coverage = package_db::licence_files::attach::Coverage::default();
    let mut test_scope_inputs = test_scope::Inputs::default();
    let mut ownership = catalog::Ownership::default();
    let mut bundled_source_trees: Option<String> = None;
    // Milestone 218 (waybill#633): scan-scoped cross-ecosystem edges
    // report. `None` when `--experimental-cross-ecosystem-edges` is
    // OFF. Mirrored from ScanDiagnostics after the resolver pass.
    let mut cross_ecosystem_edges_report:
        Option<crate::generate::cross_ecosystem_edges::CrossEcosystemEdgesReport> = None;
    // Milestone 218 (waybill#633): FR-000 flag read via env var
    // (bridged from CLI in scan_cmd.rs). Hoisted here so both the
    // resolver loop inside `if read_package_db` AND the report
    // finalization at end-of-scan can access it.
    let xeco_enabled = std::env::var("WAYBILL_EXPERIMENTAL_CROSS_ECOSYSTEM_EDGES")
        .map(|v| !v.is_empty() && v != "0" && v.to_lowercase() != "false")
        .unwrap_or(false);
    // FR-000 scan-scoped report; populated inside the resolver.
    let mut xeco_report =
        crate::generate::cross_ecosystem_edges::CrossEcosystemEdgesReport::default();
    // Spec 1692: catalogers whose results are not in the document.
    let mut cataloger_failures: Vec<catalog::failures::CatalogFailure> = Vec::new();
    // Spec 1722: empty when the package readers did not run.
    let mut document_facts = catalog::facts::DocumentFacts::default();
    // Spec 1961: empty without --cbom or when the package readers did not run.
    let mut crypto_assets: Vec<waybill_common::crypto::CryptoAsset> = Vec::new();
    // Spec 1717: what became of each cataloger, for the component passes.
    // Empty when nothing was dispatched (`--no-package-db`). Kept to this
    // call: an opened archive member's scan runs its own passes on its own.
    let mut cataloger_statuses: std::collections::BTreeMap<catalog::CatalogerId, catalog::inputs::CatalogerStatus> =
        std::collections::BTreeMap::new();
    // Milestone 664 US2 T047: BUILD file list from the shared-walker
    // pilot, hoisted here so `pants_go::enrich` (called outside the
    // `if read_package_db` block below) can pick it up.
    let mut pants_go_build_files: Option<Vec<std::path::PathBuf>> = None;
    let mut binary_test_inputs_skipped: Vec<std::path::PathBuf> = Vec::new();
    let mut project_manifests: Vec<std::path::PathBuf> = Vec::new();
    let mut archives = archive::ArchiveFindings::default();
    if read_package_db {
        // Milestone 134 US2 — surface the `--deep-hash` choice to the
        // cargo reader via env var (same plumbing pattern as
        // `WAYBILL_INCLUDE_VENDORED`; avoids churning the 75-callsite
        // `scan_path -> read_all -> cargo::read` signature chain for
        // an opt-in observability feature).
        if deep_hash {
            std::env::set_var("WAYBILL_DEEP_HASH", "1");
        } else {
            std::env::remove_var("WAYBILL_DEEP_HASH");
        }
        // Milestone 144: thread `--max-rpm-bytes` + `--rpm-distro` to
        // the rpm-file reader via env vars (same convention as the
        // DEEP_HASH knob above). The reader builds `RpmReaderConfig`
        // from these in `package_db::read_all`.
        match max_rpm_bytes {
            Some(v) => std::env::set_var("WAYBILL_MAX_RPM_BYTES", v.to_string()),
            None => std::env::remove_var("WAYBILL_MAX_RPM_BYTES"),
        }
        match rpm_distro {
            Some(s) => std::env::set_var("WAYBILL_RPM_DISTRO", s),
            None => std::env::remove_var("WAYBILL_RPM_DISTRO"),
        }
        let _ = deb_codename; // `read_all` never used it (spec 1689).
        // Spec 1690: the scan command exported these flags to the
        // environment; they are read here, once, not by the reader.
        let gradle_options = catalog::context::gradle_options_from_env();
        // Spec 1694: read after the two rpm variables are set above, so
        // this scan's arguments are what the reader gets.
        let rpm_config = catalog::context::rpm_config_from_env();
        let go_options = catalog::context::go_options_from_env();
        let helm_options = catalog::context::helm_options_from_env();
        // Spec 1699: read once here, for the binary tier and for the
        // test-scope pass after it.
        let include_test_binaries = catalog::context::include_test_binaries_from_env();
        // Spec 1958: each imported document joins as a cataloger after the
        // built-in ones (research R1).
        let imported: Vec<catalog::import::ImportedCataloger<'_>> =
            imports.iter().map(|doc| catalog::import::ImportedCataloger { doc }).collect();
        let extra: Vec<&dyn catalog::Cataloger> = imported.iter().map(|c| c as &dyn catalog::Cataloger).collect();
        let mut scan_result = package_db::read_all_for_scan(&extra, &catalog::CatalogContext {
            root,
            include_dev,
            scan_mode,
            include_declared_deps,
            scan_target_name,
            exclude_set,
            flags,
            gradle: &gradle_options,
            offline: catalog::context::offline_from_env(),
            include_vendored: catalog::context::include_vendored_from_env(),
            inputs: &catalog::inputs::Inputs::NONE,
            rpm: &rpm_config,
            go: &go_options,
            helm: &helm_options,
            cargo: cargo_options,
            distro_version: None,
            os_id: None,
            claims: crate::scan_fs::catalog::PathClaims::none(),
            os_claims: crate::scan_fs::catalog::PathClaims::none(),
            imported_claims: crate::scan_fs::catalog::PathClaims::none(),
            include_test_binaries,
            file_tier: &file_tier::FileTierOptions::OFF,
            resolved: &catalog::ResolvedSet::EMPTY,
            nix_closure: crate::scan_fs::package_db::nix::closure::ClosureOptions::off(),
            deselected,
            dump,
            identity,
        })?;
        // Spec 1958 (FR-015): C326, when the scan imported anything.
        if !imports.is_empty() {
            scan_result.document_facts.insert(&catalog::import::IMPORTED_DOCUMENTS_DOC, imports.to_vec());
        }
        // Spec 1689: no built-in cataloger builds resolved components yet;
        // consuming them here is #1483 slice 3. The assertion keeps the
        // first producer from being dropped unnoticed. Spec 1960: the
        // relationships catalogers return join the graph below.
        debug_assert!(
            scan_result.catalog_components.is_empty() && scan_result.catalog_facts.is_empty(),
            "a cataloger returned resolved components, which scan_path does not consume yet (#1483)"
        );
        // Spec 1960: each with its cataloger, until they join the graph.
        let catalog_relationships = std::mem::take(&mut scan_result.catalog_relationships);
        // Spec 1961: cryptographic assets, carried beside the components.
        crypto_assets = std::mem::take(&mut scan_result.crypto_assets);
        git_submodule_dirs = std::mem::take(&mut scan_result.diagnostics.git_submodule_dirs);
        cmake_links = std::mem::take(&mut scan_result.diagnostics.cmake_links);
        cmake_compile_edges = std::mem::take(&mut scan_result.diagnostics.cmake_compile_edges);
        cataloger_failures = scan_result.cataloger_failures.clone();
        document_facts = std::mem::take(&mut scan_result.document_facts);
        cataloger_statuses = std::mem::take(&mut scan_result.cataloger_statuses);
        ownership = std::mem::take(&mut scan_result.ownership);
        // Milestone 664 US2 T047: capture the pilot-collected BUILD
        // file list before `scan_result.entries` is moved. Threaded to
        // `pants_go::enrich` below to skip the m226 double-walk.
        pants_go_build_files = scan_result.pants_go_build_files.take();
        // Spec 1718 (#1483 item 5, part 2b): the entries stage, from the
        // binary tier's join to the conversion, as declared passes
        // (`joined_entry_passes.rs`). Each cataloger's output enters at one
        // pass, which alone declares it; a refused built-in list is a
        // programming error, as in parts 1 and 2a.
        licence_coverage.homebrew = scan_result.homebrew_licences;
        project_manifests = scan_result.npm_project_manifests;
        let mut stage = joined_entry_passes::JoinedEntryState::new(
            scan_result.entries,
            scan_result.binary_tier,
            scan_result.installed_lib_records,
            scan_result.licence_files,
            root.to_path_buf(),
            scan_mode,
            scan_result.os_claimed_paths,
            #[cfg(unix)]
            scan_result.os_claimed_inodes,
            std::mem::take(&mut licence_coverage),
            cataloger_statuses.clone(),
            identity,
        );
        let order = catalog::passes::admit(&joined_entry_passes::list())
            .unwrap_or_else(|e| panic!("the built-in entries-stage passes are refused (a test guards this): {e}"));
        catalog::passes::run_passes(&order, &mut stage, &mut cataloger_failures).map_err(package_db::PackageDbError::from)?;
        // Spec 2008 (#2156): what installed-lib's post-pass lost, attached as
        // the pilot's sink was.
        {
            use package_db::identity_records::{normalised, UNNAMED_DECLARATIONS_DOC};
            let sink = std::mem::take(&mut stage.installed_lib_losses);
            let (failures, unnamed) = catalog::dispatch::sink_records(sink, root, &cataloger_statuses);
            cataloger_failures.extend(failures);
            if !unnamed.is_empty() {
                let mut items = document_facts.remove(&UNNAMED_DECLARATIONS_DOC).unwrap_or_default();
                items.extend(unnamed.into_iter().map(|(_, item)| item));
                document_facts.insert(&UNNAMED_DECLARATIONS_DOC, normalised(items));
            }
        }
        // Spec 1718 (clarification 2): summaries of the finished state.
        // Spec 1534 FR-006: C228, from the findings the binary scan reported.
        {
            let findings = &stage.embedded_findings;
            let binaries = findings.values().filter(|f| !f.bundled.is_empty()).count();
            // Spec 1687: components after BUNDLED_ALIASES, as emitted.
            let components: usize = findings.values().map(|f| f.bundled_components().len()).sum();
            let excluded: usize = findings.values().map(|f| f.bundled_excluded.len()).sum();
            if binaries > 0 || excluded > 0 {
                bundled_source_trees = Some(
                    serde_json::json!({ "binaries": binaries, "components": components, "excluded": excluded }).to_string(),
                );
            }
        }
        installed_library_coverage = stage.installed_lib_coverage.map(|c| c.wire());
        python_owned_binaries = stage.python_owned_coverage.map(|c| c.wire());
        binary_test_inputs_skipped = stage.binary_test_inputs_skipped;
        archives = stage.archives;
        licence_coverage = stage.licence_coverage;
        test_scope_inputs = test_scope::Inputs {
            installed_tree: stage.installed_tree,
            declarations: stage.test_declarations,
            os_claimed_paths: stage.os_claimed_paths,
            #[cfg(unix)]
            os_claimed_inodes: stage.os_claimed_inodes,
            include_test_binaries,
        };
        let db_entries = stage.entries;

        // Spec 1677 (#1765, #1766): the ecosystems with whole-inventory
        // evidence. CycloneDX `compositions` marks `assemblies` `complete` only
        // with it. Per-ecosystem rules for the nine covered before, a default
        // for the rest, and a first-party main module never counts
        // (`inventory_evidence.rs`).
        inventory_evidence = self::inventory_evidence::inventory_evidence(&db_entries);

        // Index by (ecosystem, canonical-name) for dependency-edge
        // lookup. Keyed per-ecosystem so a `libc6` deb never collides
        // with a hypothetical `libc6` pypi package, and normalised
        // because pypi in particular stores dep tokens in varying
        // case / hyphen-vs-underscore forms (a dist-info `Name:
        // Requests` is referenced as `Requires-Dist: requests` in
        // every other package's metadata).
        let mut name_to_purl: std::collections::HashMap<(String, String), String> =
            std::collections::HashMap::with_capacity(db_entries.len());
        // Issue #910 — a second index qualified by RESOLUTION SCOPE, consulted
        // before the flat one.
        //
        // Some manifests name a dependency without enough information to
        // identify it. A Pex lockfile's `requires_dists` gives a bare project
        // name — no version, no resolve — so in a repository where several
        // resolves pin one package at different versions, the flat
        // `(ecosystem, name)` index holds whichever entry was inserted last
        // and EVERY edge naming that package, in any resolve, points at that
        // one component. Which one wins depends on `db_entries` ordering, so
        // the emitted graph is not even deterministic.
        //
        // This is the fourth instance of that defect. m087 (#172) added a
        // `<name> <version>` key for cargo, #262 for npm, m233 (#233) for
        // golang — each time by appending one ecosystem to the condition
        // below. A version key does not help here, because the dependency
        // token carries no version to match on; the scope is what makes the
        // name unambiguous again.
        //
        // Scope is read from the reader's own annotation rather than from a
        // new `PackageDbEntry` field. The field would mirror m867's
        // `depends_ecosystem` and is the better long-term shape, but
        // `PackageDbEntry` has no `Default` and 116 exhaustive struct
        // literals construct it, so it is deferred until a second reader
        // needs a scope. Built from `db_entries`, i.e. BEFORE dedup, so the
        // annotation is still the reader's own and has not been merged away.
        let mut scoped_name_to_purl: std::collections::HashMap<
            (String, String, String),
            String,
        > = std::collections::HashMap::new();
        // Spec 1669 (#1686) — for `Exact` ecosystems the two indexes above
        // are keyed by the name as written, and these twins by its
        // lowercase, filled in the same order so a folded lookup returns
        // exactly what the single index returned before. Read only after an
        // exact miss.
        let mut folded_name_to_purl: std::collections::HashMap<(String, String), String> =
            std::collections::HashMap::new();
        let mut folded_scoped_name_to_purl: std::collections::HashMap<
            (String, String, String),
            String,
        > = std::collections::HashMap::new();
        // Spec 1676 (#1761) — a third index, scoped by the LOCKFILE that
        // declared the entry, consulted after #910's resolve scope and before
        // the flat index. With two lockfiles pinning a shared name
        // differently, the flat index's last-inserted entry answered for both,
        // so an edge landed on the other lockfile's version (hpack-ogmios:
        // 95 edges). Same mechanism, same case rule (spec 1669), same
        // fallback as #910; only the scope differs. Entries with no lock
        // scope are not indexed and resolve exactly as before.
        let lock_scopes = lock_scope::LockScopes::new(
            db_entries.iter().map(|e| (e.purl.ecosystem(), e.source_path.as_str())),
        );
        let mut lock_scoped_name_to_purl: std::collections::HashMap<
            (String, String, String),
            String,
        > = std::collections::HashMap::new();
        let mut folded_lock_scoped_name_to_purl: std::collections::HashMap<
            (String, String, String),
            String,
        > = std::collections::HashMap::new();
        for e in &db_entries {
            let ecosystem = e.purl.ecosystem().to_string();
            if let Some(lock) = lock_scope::LockScopes::own(&e.source_path) {
                let mut lock_insert = |name: &str| {
                    lock_scoped_name_to_purl.insert(
                        (ecosystem.clone(), lock.to_string(), normalize_dep_name(&ecosystem, name)),
                        e.purl.as_str().to_string(),
                    );
                    if let Some(folded) = folded_dep_name(&ecosystem, name) {
                        folded_lock_scoped_name_to_purl
                            .insert((ecosystem.clone(), lock.to_string(), folded), e.purl.as_str().to_string());
                    }
                };
                if ecosystem == "maven" {
                    if let Some(group_id) = e.purl.namespace() {
                        lock_insert(&format!("{}:{}", group_id, e.name));
                    }
                }
                lock_insert(&e.name);
            }
            // Issue #911 — read through the shared accessor. This used to
            // call `.as_str()` directly, which returns `None` once membership
            // is an array, silently disabling the whole scope index and
            // reverting #910 with nothing failing.
            //
            // `read_single`, not `read`: an entry comes from one lockfile, so
            // it belongs to exactly one resolve. Membership only becomes
            // plural at dedup (`mod.rs:1253`), which runs AFTER edges are
            // emitted below.
            if let Some(scope) =
                package_db::pants_resolve::read_single(&e.extra_annotations)
            {
                // Maven dependencies are `groupId:artifactId` (the coursier
                // and pom readers both write that form) while `e.name` is the
                // bare artifact, so the scoped index needs the same extra key
                // the flat index carries below (m085). Without it every
                // scoped maven lookup missed and fell back to the flat
                // index, where one resolve's version of an artifact
                // overwrites another's: a two-resolve repository wired one
                // app to the other resolve's library, nondeterministically.
                let mut scoped_insert = |name: &str| {
                    scoped_name_to_purl.insert(
                        (ecosystem.clone(), scope.clone(), normalize_dep_name(&ecosystem, name)),
                        e.purl.as_str().to_string(),
                    );
                    if let Some(folded) = folded_dep_name(&ecosystem, name) {
                        folded_scoped_name_to_purl.insert(
                            (ecosystem.clone(), scope.clone(), folded),
                            e.purl.as_str().to_string(),
                        );
                    }
                };
                if ecosystem == "maven" {
                    if let Some(group_id) = e.purl.namespace() {
                        scoped_insert(&format!("{}:{}", group_id, e.name));
                    }
                }
                scoped_insert(&e.name);
            }
            let mut flat_insert = |name: &str| {
                name_to_purl.insert(
                    (ecosystem.clone(), normalize_dep_name(&ecosystem, name)),
                    e.purl.as_str().to_string(),
                );
                if let Some(folded) = folded_dep_name(&ecosystem, name) {
                    folded_name_to_purl
                        .insert((ecosystem.clone(), folded), e.purl.as_str().to_string());
                }
            };
            flat_insert(&e.name);
            // Milestone 085 — maven main-modules emit `entry.depends`
            // entries in canonical `groupId:artifactId` form (per
            // `package_db/maven.rs:3451-3455`), but `e.name` is just
            // the artifact-id. Insert the disambiguated key so the
            // edge-emission loop below can resolve maven main-module
            // deps. Without this, every maven main-module → direct-dep
            // lookup misses, and SPDX 2.3 + SPDX 3 emit zero
            // DEPENDS_ON edges for maven (the gap milestone-084's
            // closure-invariant test surfaced via parity_maven row B1).
            if ecosystem == "maven" {
                if let Some(group_id) = e.purl.namespace() {
                    flat_insert(&format!("{}:{}", group_id, e.name));
                }
            }
            // Milestone 087 (issue #172) — cargo entries get a
            // "name version" disambiguation key so that
            // dependencies = ["clap_builder 4.5.21"] -style lookups
            // (used when Cargo.lock has multiple [[package]] blocks
            // for the same crate name) resolve to the correct
            // same-name same-version PURL. Without this, the
            // name-only key would last-write-win between e.g.
            // clap_builder@4.5.9 and clap_builder@4.5.21, producing
            // wrong-version edges in the emitted dep graph.
            // Cargo writes the `<name> <version>` form ONLY when
            // ambiguity exists; single-version deps are still
            // resolved via the existing name-only key above.
            //
            // Issue #262 — same pattern for npm. When a parent
            // package has a nested `node_modules/<parent>/node_modules/<dep>`
            // install, the lockfile parser at
            // `package_db/npm/package_lock.rs` emits the dep as
            // `<dep> <version>` (instead of bare `<dep>`) so this
            // disambiguation key resolves to the nested PURL rather
            // than the hoisted one. Without the nested entry, the
            // bare-name key from line 380 above still wins (matches
            // the hoisted version).
            if ecosystem == "cargo" || ecosystem == "npm" || ecosystem == "golang" {
                // Milestone 233 (FR-003) — golang joined the name-
                // version disambiguation set. Multi-module workspaces
                // where sibling go.mods require the same package at
                // different versions produce N components sharing a
                // name; name-only lookup last-writes-wins and mis-
                // attributes edges. See spec.md § Background.
                flat_insert(&format!("{} {}", e.name, e.version));
            }
        }

        // Milestone 039: build the apk per-package file-list map
        // once per scan. apk's installed-db carries file ownership
        // inline (F:/R: lines); we extract it here so the per-entry
        // loop can do per-package deep-hashing without re-parsing
        // the database. Returns an empty map for non-apk images
        // (file-not-found short-circuits cheaply) — the unconditional
        // call is fine.
        let apk_file_lists = package_db::apk::read_file_lists(root);
        // Milestone 040 US3: rpm per-file deep-hashing. Build the
        // per-package file-list map once per scan (mirrors the apk
        // pattern from milestone 039). `iter_rpmdb` underneath
        // handles SQLite-vs-BDB selection; an absent rpmdb returns
        // an empty map at zero cost.
        let rpm_file_lists = package_db::rpm::read_file_lists(root);

        // Milestone 133 US2.3 (FR-014): per-scan cache of manifest-file
        // SHA-256. Keyed by absolute `entry.source_path` (e.g. the
        // host-local tempdir path during image scans). Cached so a
        // single `Cargo.lock` shared by 500 cargo crates is hashed
        // once, not 500 times. `None` cached on read failure
        // (graceful skip per FR-014 second paragraph).
        let mut manifest_sha_cache: std::collections::HashMap<String, Option<String>> =
            std::collections::HashMap::new();
        // Spec 1532 FR-005a (research R5): a binary file component already
        // carries its file's SHA-256 in the `file-sha256` qualifier, computed
        // over the whole file. Seed the evidence-hash cache with it, so a
        // file attributed to a package (or the binary's own occurrence) is
        // not hashed again. Only files within `manifest_occurrence`'s 256 MB
        // cap are seeded, so an oversized file still gets no hash.
        {
            const SEED_CAP_BYTES: u64 = 256 * 1024 * 1024;
            let mut seeded: std::collections::HashSet<&str> = std::collections::HashSet::new();
            for e in &db_entries {
                let Some(hex) = e
                    .purl
                    .as_str()
                    .split_once("file-sha256=")
                    .map(|(_, rest)| rest.split(['&', '#']).next().unwrap_or(rest))
                else {
                    continue;
                };
                let within_cap = std::fs::metadata(&e.source_path).is_ok_and(|m| m.len() <= SEED_CAP_BYTES);
                if within_cap && !hex.is_empty() {
                    manifest_sha_cache.insert(e.source_path.clone(), Some(hex.to_string()));
                    seeded.insert(e.source_path.as_str());
                }
            }
            let reused = db_entries
                .iter()
                .flat_map(|e| e.extra_source_paths.iter())
                .filter(|p| seeded.contains(p.as_str()))
                .count();
            tracing::info!(seeded = seeded.len(), reused, "hash cache: seeded={} reused={}", seeded.len(), reused);
        }

        // Milestone 218 (waybill#633): FR-003 data-model E7 sibling-
        // ecosystem set = every ecosystem appearing on a non-generic
        // main-module in this scan. Precomputed once; consumed by the
        // tie-break rule for every generic-source ambiguous match.
        // Main-module-ness derived from
        // `extra_annotations["waybill:component-role"] == "main-module"`
        // (existing waybill convention set by every m216-alike reader).
        let xeco_sibling_ecos: std::collections::HashSet<String> = if xeco_enabled {
            db_entries
                .iter()
                .filter(|e| {
                    let is_main_module = e
                        .extra_annotations
                        .get("waybill:component-role")
                        .and_then(|v| v.as_str())
                        == Some("main-module");
                    is_main_module && e.purl.ecosystem() != "generic"
                })
                .map(|e| e.purl.ecosystem().to_string())
                .collect()
        } else {
            std::collections::HashSet::new()
        };
        // FR-001 candidate-ecosystem set = every distinct non-generic
        // ecosystem appearing anywhere in the resolver index. Precomputed
        // once so the inner cross-eco lookup avoids
        // `name_to_purl.iter().map()` per dep name.
        let xeco_candidate_ecos: std::collections::HashSet<String> = if xeco_enabled {
            name_to_purl
                .keys()
                .filter_map(|(eco, _)| if eco != "generic" { Some(eco.clone()) } else { None })
                .collect()
        } else {
            std::collections::HashSet::new()
        };

        // Perf follow-up to #732: parallel pre-computation of every
        // OS-package (dpkg/apk/rpm) deep-hash result BEFORE the
        // sequential loop starts. Each `hash_*_package_files` call is
        // independent (pure function over `root` + package inputs), so
        // rayon can schedule them across cores. The result vec is
        // aligned 1:1 with `db_entries` and consumed by index in the
        // sequential loop below via `.take()`. Preserves the loop's
        // mutable state (`manifest_sha_cache`, resolver-index lookups)
        // untouched — this is a pure work-shift optimization.
        //
        // Gated on both `deep_hash` AND presence of at least one
        // OS-package entry — source-tier-only scans (npm/cargo/pip/etc.)
        // hit this path with zero OS-package work, so we skip the
        // parallel dispatch entirely to avoid rayon setup overhead on
        // 40-50-entry source-tier vecs (measured +30% regression on
        // cargo/npm before adding this gate).
        let has_os_pkgs = db_entries.iter().any(|entry| {
            entry.source_path.contains("dpkg/status")
                || entry.source_path.contains("apk/db/installed")
                || entry.source_path.contains("lib/rpm/")
        });
        let mut precomputed_pkg_hashes: Vec<
            Option<(Vec<FileOccurrence>, Option<ContentHash>)>,
        > = if deep_hash && has_os_pkgs {
            db_entries
                .par_iter()
                .map(|entry| {
                    let is_dpkg = entry.source_path.contains("dpkg/status");
                    let is_apk = entry.source_path.contains("apk/db/installed");
                    let is_rpm = entry.source_path.contains("lib/rpm/");
                    if is_dpkg {
                        Some(package_db::file_hashes::hash_package_files(
                            root,
                            &entry.name,
                            entry.arch.as_deref(),
                        ))
                    } else if is_apk {
                        let files: &[package_db::apk::ApkFileEntry] = apk_file_lists
                            .get(&entry.name)
                            .map(|v| v.as_slice())
                            .unwrap_or(&[]);
                        Some(package_db::file_hashes::hash_apk_package_files(root, files))
                    } else if is_rpm {
                        let files: &[package_db::rpm::RpmFileListEntry] = rpm_file_lists
                            .get(&entry.name)
                            .map(|v| v.as_slice())
                            .unwrap_or(&[]);
                        Some(package_db::file_hashes::hash_rpm_package_files(root, files))
                    } else {
                        None
                    }
                })
                .collect()
        } else {
            (0..db_entries.len()).map(|_| None).collect()
        };

        // Spec 1530 (#1515), research R6: a `depends` entry that is a full
        // canonical PURL resolves by exact match. Name keys never start with
        // `pkg:`, so on the pre-1530 path such an entry resolved to nothing;
        // this adds only edges that were absent. Lets a reader name a
        // dependency of a different PURL type, or one whose bare name
        // collides across namespaces (nested git submodules).
        let emitted_purls: std::collections::HashSet<&str> =
            db_entries.iter().map(|e| e.purl.as_str()).collect();
        // Spec 2006 (#2157, D3): the packages that provide each name (deb,
        // opkg `Provides:`), consulted after every other lookup misses.
        let mut provides_to_purls: std::collections::HashMap<(String, String), Vec<String>> =
            std::collections::HashMap::new();
        for e in &db_entries {
            let ecosystem = e.purl.ecosystem();
            for name in package_db::dependency_hints::provides(&e.extra_annotations) {
                provides_to_purls
                    .entry((ecosystem.to_string(), normalize_dep_name(ecosystem, name)))
                    .or_default()
                    .push(e.purl.as_str().to_string());
            }
        }
        for providers in provides_to_purls.values_mut() {
            providers.sort();
            providers.dedup();
        }
        for (entry_idx, entry) in db_entries.iter().enumerate() {
            let purl_str = entry.purl.as_str().to_string();
            let ecosystem = entry.purl.ecosystem().to_string();
            // Only dpkg ships a per-package copyright file we can read.
            // apk packages have license info embedded in the install
            // db at varying quality (apk-license extraction is its own
            // follow-up). Detect the dpkg case via the source_path.
            let is_dpkg = entry.source_path.contains("dpkg/status");
            // Milestone 039: apk per-file deep-hashing — same shape
            // as the dpkg path. Detected via the standard apk
            // installed-db source_path.
            let is_apk = entry.source_path.contains("apk/db/installed");
            // Milestone 040 US3: rpm per-file deep-hashing.
            // Detector matches both legacy `var/lib/rpm/` and the
            // newer `usr/lib/sysimage/rpm/` paths via the common
            // `lib/rpm/` substring (verified to not collide with
            // any non-rpm source_path in waybill).
            let is_rpm = entry.source_path.contains("lib/rpm/");
            // dpkg licenses live out-of-band in /usr/share/doc/<pkg>/
            // copyright; other sources (e.g. Python dist-info METADATA)
            // embed them directly on the entry.
            let licenses = if is_dpkg {
                package_db::copyright::read_copyright(root, &entry.name)
            } else if !entry.licenses.is_empty() {
                entry.licenses.clone()
            } else {
                Vec::new()
            };
            // Deep hashing reads every file the package owns
            // (`<pkg>.list`) and stream-hashes them with SHA-256, also
            // capturing the dpkg-recorded MD5 per file for cross-ref.
            // The fast path SHA-256s the dpkg `.md5sums` file content
            // as a per-package fingerprint with no per-file occurrences.
            //
            // Milestone 039: apk gets the parallel treatment via
            // hash_apk_package_files (deep) / hash_apk_db_only (fast).
            let (occurrences, mut component_hashes) = if is_dpkg {
                if deep_hash {
                    // Deep-hash result was pre-computed in parallel above;
                    // move it out via `.take()` (avoids clone on large
                    // FileOccurrence vecs).
                    let (occs, root_hash) = precomputed_pkg_hashes[entry_idx]
                        .take()
                        .unwrap_or_default();
                    (occs, root_hash.into_iter().collect::<Vec<_>>())
                } else {
                    let h = package_db::file_hashes::hash_md5sums_only(
                        root,
                        &entry.name,
                        entry.arch.as_deref(),
                    );
                    (Vec::new(), h.into_iter().collect::<Vec<_>>())
                }
            } else if is_apk {
                if deep_hash {
                    let (occs, root_hash) = precomputed_pkg_hashes[entry_idx]
                        .take()
                        .unwrap_or_default();
                    (occs, root_hash.into_iter().collect::<Vec<_>>())
                } else {
                    let h = package_db::file_hashes::hash_apk_db_only(root, &entry.name);
                    (Vec::new(), h.into_iter().collect::<Vec<_>>())
                }
            } else if is_rpm {
                if deep_hash {
                    let (occs, root_hash) = precomputed_pkg_hashes[entry_idx]
                        .take()
                        .unwrap_or_default();
                    (occs, root_hash.into_iter().collect::<Vec<_>>())
                } else {
                    let h = package_db::file_hashes::hash_rpm_db_only(root, &entry.name);
                    (Vec::new(), h.into_iter().collect::<Vec<_>>())
                }
            } else {
                // Milestone 133 US2.3 (FR-014): language-ecosystem +
                // binary-tier readers populate a single FileOccurrence
                // at `entry.source_path` (the manifest file or binary
                // we read to discover this component). The location is
                // normalized to rootfs-relative + no-leading-`/` (the
                // same convention as `waybill:source-files` per
                // FR-012). The SHA-256 anchors the occurrence to the
                // exact manifest bytes we parsed — useful for cross-
                // host SBOM diffing and supply-chain integrity.
                let mut occs =
                    manifest_occurrence(&entry.source_path, root, &mut manifest_sha_cache);
                for extra in &entry.extra_source_paths {
                    occs.extend(manifest_occurrence(extra, root, &mut manifest_sha_cache));
                }
                (occs, Vec::new())
            };
            // Thread manifest-provided hashes (npm integrity, cargo
            // checksum) onto the component. `entry.hashes` is
            // populated by the npm / cargo readers; empty for other
            // ecosystems, in which case this is a no-op.
            component_hashes.extend(entry.hashes.iter().cloned());
            // OS-package ecosystems (deb/apk/rpm) read licenses
            // directly from the installed-package metadata or the
            // shipped copyright file — those sources ARE the
            // result of build-time analysis by the distro
            // maintainers. Emit them as both declared AND concluded
            // so sbomqs's `comp_with_licenses` / valid-licenses /
            // deprecated / restrictive checks (which key off
            // concluded) give full credit. Non-OS ecosystems are
            // filled by the CD enrichment pass and stay empty here.
            let os_ecosystem = matches!(entry.purl.ecosystem(), "deb" | "apk" | "rpm");
            let concluded_licenses_for_os = if os_ecosystem && !licenses.is_empty() {
                licenses.clone()
            } else {
                Vec::new()
            };
            census_entry_technique(entry);
            let (technique, confidence) = entry_evidence(entry);
            components.push(ResolvedComponent {
                name: entry.name.clone(),
                version: entry.version.clone(),
                purl: entry.purl.clone(),
                evidence: ResolutionEvidence {
                    technique,
                    confidence,
                    source_connection_ids: vec![],
                    // Milestone 133 US2.1 (FR-012 Defects A + C): see same-
                    // numbered comment above; normalize at source-population
                    // time so SPDX/CDX/SPDX3 all read the clean value.
                    //
                    // NOTE (milestone 145 US3): canonical source for
                    // `waybill:source-files` emission — see also
                    // `root_selector::is_field_owned_annotation_key`.
                    //
                    // #1060: plus every `extra_source_paths` entry, each
                    // normalised on its own.
                    source_file_paths: std::iter::once(&entry.source_path)
                        .chain(&entry.extra_source_paths)
                        .map(|p| {
                            crate::scan_fs::sbom_path::normalize_sbom_path_relative(p, Some(root))
                        })
                        .collect(),
                    deps_dev_match: None,
                    also: Vec::new(),
                },
                licenses,
                concluded_licenses: concluded_licenses_for_os,
                hashes: component_hashes,
                supplier: entry.maintainer.clone().or_else(|| {
                    // Spec 1989 (#2065, research R3): the scanned project's own
                    // package was not supplied by a registry.
                    let own = entry.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str())
                        == Some("main-module");
                    if own {
                        own_package_supplier(&entry.purl, entry.source_type.as_deref())
                    } else {
                        supplier_from_purl(&entry.purl, entry.source_type.as_deref())
                    }
                }),
                cpes: vec![],
                advisories: vec![],
                occurrences,
                // Propagate dev/range/source/tier from PackageDbEntry.
                // dpkg/apk leave is_dev/requirement_range/source_type as
                // None (set in their constructors); sbom_tier = "deployed"
                // because both read installed-package databases.
                lifecycle_scope: entry.lifecycle_scope,
                build_inclusion: entry.build_inclusion,
                // Spec 1640 (#1647, D20): a declared requirement can embed a URL.
                requirement_ranges: entry
                    .requirement_ranges
                    .iter()
                    .map(|r| waybill::identifiers::sanitize::sanitize_declared_text(r, &entry.source_path).into_owned())
                    .collect(),
                source_type: entry.source_type.clone(),
                sbom_tier: entry.sbom_tier,
                buildinfo_status: entry.buildinfo_status,
                evidence_kind: entry.evidence_kind,
                binary_class: entry.binary_class,
                binary_stripped: entry.binary_stripped,
                linkage_kind: entry.linkage_kind,
                detected_go: entry.detected_go,
                confidence: entry.confidence,
                binary_packed: entry.binary_packed,
                npm_role: entry.npm_role.clone(),
                raw_version: entry.raw_version.clone(),
                parent_purl: entry.parent_purl.clone(),
                co_owned_by: entry.co_owned_by.clone(),
                shade_relocation: entry.shade_relocation,
                external_references: external_refs_from_purl(&entry.purl, entry.source_type.as_deref(), &entry.extra_annotations),
                extra_annotations: entry.extra_annotations.clone(),
                // Milestone 104 — propagate role from PackageDbEntry
                // (set by the binary reader's `make_file_level_component`).
                binary_role: entry.binary_role,
                // Milestone 1277 — the closure-role pass runs at the resolve
                // stage, after this construction, so nothing is known here.
                artifact_presence: None,
                scope_evidence: None,
            });
            // Milestone 867 (#886) — index of the component just pushed, so
            // declared names that resolve to nothing can be localised on it
            // below (C115) without re-scanning the vec.
            let this_component_idx = components.len() - 1;

            // Emit a Relationship edge for each dependency that
            // resolved to another entry in this scan. Dangling targets
            // (Depends names we never saw) are silently dropped so the
            // CycloneDX `dependsOn[]` array only references bom-refs
            // that exist in this SBOM.
            //
            // Milestone 218 (waybill#633): when the FR-000
            // `--experimental-cross-ecosystem-edges` flag is enabled
            // AND `ecosystem == "generic"`, a failed same-ecosystem
            // lookup falls through to a cross-ecosystem search over
            // `name_to_purl.iter()` — bridging `pkg:generic/`
            // main-modules (m216 Ruby apps + future m216-alikes) to
            // matching non-generic components. See
            // `generate/cross_ecosystem_edges/tie_break.rs` +
            // `contracts/tie-break-rule.md`.
            // Milestone 867 (#886) — the ecosystem to search is the one the
            // READER recorded for these names, not the one implied by this
            // entry's own PURL type. A reader can legitimately emit a
            // component whose type differs from its dependencies' ecosystem
            // — a bundler application emitted as `pkg:generic/<dir>` whose
            // `depends` are gem names — and keying on the requirer's type
            // then misses every one of them, silently.
            //
            // `None` means the reader has not adopted, and resolution falls
            // back to the pre-867 behaviour exactly. That is what makes
            // per-reader rollout safe by construction rather than by test.
            //
            // The same value drives normalisation. `normalize_dep_name` is
            // ecosystem-keyed, so searching one ecosystem with a name
            // normalised under another produces a miss indistinguishable
            // from a genuine absence — which would then be counted as one.
            // Lookup and normalisation must not be split.
            let dep_ecosystem: &str = dep_lookup_ecosystem(
                entry.depends_ecosystem.as_deref(),
                ecosystem.as_str(),
            );
            // Milestone 867 (#886) — names this component declared that
            // resolved to nothing. Silence here is what let the ecosystem
            // mismatch survive across releases and two readers, so a drop
            // is now counted and localised rather than simply not happening.
            let mut unresolved_here: Vec<String> = Vec::new();
            // Issue #910 — the scope this entry's dependency names live in,
            // when its reader records one. `None` means the reader has not
            // adopted and lookup is byte-identical to before.
            // Issue #911 — same accessor, same reason as the index build.
            let dep_scope: Option<String> =
                package_db::pants_resolve::read_single(&entry.extra_annotations);
            // Spec 1676 — the lockfile this entry's dependency names resolve
            // within: its own, or a main module's governing lockfile.
            let dep_lock: Option<&str> = lock_scopes.of(dep_ecosystem, &entry.source_path);
            // Spec 1976 (#2020): a cargo entry's dependency kinds, from its
            // manifest sections or cargo's metadata (research R4).
            let dep_kinds = entry
                .extra_annotations
                .get(package_db::cargo::sections::DEPENDENCY_KINDS_KEY)
                .and_then(|v| v.as_object());
            let edge_type = |dep: &str| match dep_kinds.and_then(|m| m.get(dep)).and_then(|v| v.as_str()) {
                Some(package_db::cargo::sections::BUILD) => RelationshipType::BuildDependsOn,
                Some(package_db::cargo::sections::DEV) => RelationshipType::DevDependsOn,
                _ => RelationshipType::DependsOn,
            };
            // The scoped, lock-scoped and flat lookups of one name, in that
            // order (spec 2006 runs it for an opkg group's later members too).
            let lookup = |dep_name: &str| -> Option<&String> {
                let normalized = normalize_dep_name(dep_ecosystem, dep_name);
                let key = (dep_ecosystem.to_string(), normalized.clone());
                // Scope-qualified lookup first, flat index second. The
                // fallback matters: a resolve may legitimately depend on a
                // component no resolve owns (a workspace main-module, a
                // cross-ecosystem target), and dropping those edges to gain
                // resolve-scoping would trade one wrong graph for another.
                //
                // Spec 1669: an `Exact` ecosystem also tries the folded key,
                // in the order scoped exact, scoped folded, flat exact, flat
                // folded, so a scoped hit of either form still beats every
                // flat one (#910).
                let folded = folded_dep_name(dep_ecosystem, dep_name);
                let scoped_hit = dep_scope.as_ref().and_then(|scope| {
                    scoped_name_to_purl
                        .get(&(dep_ecosystem.to_string(), scope.clone(), normalized.clone()))
                        .or_else(|| {
                            folded.as_ref().and_then(|f| {
                                folded_scoped_name_to_purl.get(&(
                                    dep_ecosystem.to_string(),
                                    scope.clone(),
                                    f.clone(),
                                ))
                            })
                        })
                });
                // Spec 1676: lock-scoped (exact, folded), after the resolve
                // scope (#910 outranks it, FR-006) and before the flat index.
                let lock_hit = || {
                    dep_lock.and_then(|lock| {
                        lock_scoped_name_to_purl
                            .get(&(dep_ecosystem.to_string(), lock.to_string(), normalized.clone()))
                            .or_else(|| {
                                folded.as_ref().and_then(|f| {
                                    folded_lock_scoped_name_to_purl.get(&(
                                        dep_ecosystem.to_string(),
                                        lock.to_string(),
                                        f.clone(),
                                    ))
                                })
                            })
                    })
                };
                let flat_hit = || {
                    name_to_purl.get(&key).or_else(|| {
                        folded.as_ref().and_then(|f| {
                            folded_name_to_purl.get(&(dep_ecosystem.to_string(), f.clone()))
                        })
                    })
                };
                scoped_hit.or_else(lock_hit).or_else(flat_hit)
            };
            // Spec 2006 (#2157, D3): the installed packages providing a name.
            let providers = |dep_name: &str| {
                provides_to_purls.get(&(dep_ecosystem.to_string(), normalize_dep_name(dep_ecosystem, dep_name)))
            };
            let provides_edge = |to: &String| Relationship {
                from: purl_str.clone(),
                to: to.clone(),
                relationship_type: RelationshipType::DependsOn,
                provenance: EnrichmentProvenance {
                    source: entry.source_path.clone(),
                    data_type: PROVIDES_EDGE.to_string(),
                },
            };
            for dep_name in &entry.depends {
                if let Some(exact) = resolve_exact_purl_dep(dep_name, &emitted_purls) {
                    if exact != purl_str {
                        relationships.push(Relationship {
                            from: purl_str.clone(),
                            to: exact.to_string(),
                            relationship_type: edge_type(dep_name),
                            provenance: EnrichmentProvenance {
                                source: entry.source_path.clone(),
                                data_type: "package-database-depends".to_string(),
                            },
                        });
                    }
                    continue;
                }
                // A name that matches counts as resolved even when the edge
                // is suppressed as a self-loop: the scan knew what it named.
                let mut dep_resolved = false;
                if let Some(to) = lookup(dep_name) {
                    dep_resolved = true;
                    if to != &purl_str {
                        // Skip self-loops (can happen via provides).
                        relationships.push(Relationship {
                            from: purl_str.clone(),
                            to: to.clone(),
                            relationship_type: edge_type(dep_name),
                            provenance: EnrichmentProvenance {
                                source: entry.source_path.clone(),
                                data_type: "package-database-depends".to_string(),
                            },
                        });
                    }
                } else if let Some(provided_by) = providers(dep_name) {
                    // Spec 2006 (#2157, FR-002): a virtual name, an edge to
                    // each installed provider.
                    dep_resolved = true;
                    for to in provided_by.iter().filter(|to| **to != purl_str) {
                        relationships.push(provides_edge(to));
                    }
                } else if xeco_enabled && ecosystem == "generic" {
                    // FR-001 cross-ecosystem fallback. Build the
                    // candidate list by iterating every ecosystem in
                    // the resolver index (target-ecosystem's
                    // normalization applied per FR-012).
                    let mut candidates: Vec<(String, String)> = Vec::new();
                    for candidate_eco in xeco_candidate_ecos.iter() {
                        let cand_key = (
                            candidate_eco.clone(),
                            crate::generate::cross_ecosystem_edges::normalize::target_normalized_name(
                                candidate_eco,
                                dep_name,
                            ),
                        );
                        let folded_cand = || {
                            folded_dep_name(candidate_eco, dep_name).and_then(|f| {
                                folded_name_to_purl.get(&(candidate_eco.clone(), f))
                            })
                        };
                        if let Some(target_purl) =
                            name_to_purl.get(&cand_key).or_else(folded_cand)
                        {
                            candidates.push((candidate_eco.clone(), target_purl.clone()));
                        }
                    }
                    // Deterministic sort per contracts/tie-break-rule.md.
                    candidates.sort();
                    if candidates.is_empty() {
                        // FR-004: zero-match → record for the C139
                        // doc-scope unresolved annotation.
                        xeco_report.unresolved.push(
                            crate::generate::cross_ecosystem_edges::CrossEcosystemInferenceUnresolvedRecord {
                                source_purl: purl_str.clone(),
                                unresolved_name: dep_name.clone(),
                            },
                        );
                    } else {
                        for emission in crate::generate::cross_ecosystem_edges::tie_break::resolve_cross_ecosystem(
                            dep_name,
                            &purl_str,
                            candidates,
                            &xeco_sibling_ecos,
                            "gemfile-lock-dependencies",
                        ) {
                            use crate::generate::cross_ecosystem_edges::tie_break::EdgeEmission;
                            match emission {
                                EdgeEmission::Resolved(target_purl, payload) => {
                                    if target_purl != purl_str {
                                        relationships.push(Relationship {
                                            from: purl_str.clone(),
                                            to: target_purl.clone(),
                                            relationship_type: RelationshipType::DependsOn,
                                            provenance: EnrichmentProvenance {
                                                source: entry.source_path.clone(),
                                                data_type: "cross-ecosystem-bridge".to_string(),
                                            },
                                        });
                                        xeco_report.crossed_edges.insert(
                                            (purl_str.clone(), target_purl.clone()),
                                            payload,
                                        );
                                    }
                                }
                                EdgeEmission::Ambiguous(target_purl, base, ambig) => {
                                    if target_purl != purl_str {
                                        relationships.push(Relationship {
                                            from: purl_str.clone(),
                                            to: target_purl.clone(),
                                            relationship_type: RelationshipType::DependsOn,
                                            provenance: EnrichmentProvenance {
                                                source: entry.source_path.clone(),
                                                data_type: "cross-ecosystem-bridge-ambiguous".to_string(),
                                            },
                                        });
                                        xeco_report.crossed_edges.insert(
                                            (purl_str.clone(), target_purl.clone()),
                                            base,
                                        );
                                        xeco_report.ambiguous_edges.insert(
                                            (purl_str.clone(), target_purl.clone()),
                                            ambig,
                                        );
                                    }
                                }
                            }
                        }
                        dep_resolved = true;
                    }
                }
                if !dep_resolved {
                    unresolved_here.push(dep_name.clone());
                }
            }
            // Spec 2006 (#2157, FR-003, FR-004): an alternative group is one
            // dependency. One member resolving satisfies it; an opkg group's
            // later members (C116) are looked up only when its first missed,
            // and the first that resolves gets the edge (D5). A group none
            // of whose members resolve is one C115 entry, `a | b`.
            for group in package_db::dependency_hints::alternative_groups(&entry.extra_annotations) {
                let declared = |m: &String| entry.depends.contains(m);
                let mut satisfied = group.iter().any(|m| declared(m) && !unresolved_here.contains(m));
                if !satisfied {
                    for member in group.iter().filter(|m| !declared(m)) {
                        let targets: Vec<&String> = match lookup(member) {
                            Some(to) => vec![to],
                            None => providers(member).map(|p| p.iter().collect()).unwrap_or_default(),
                        };
                        if targets.is_empty() {
                            continue;
                        }
                        satisfied = true;
                        for to in targets.into_iter().filter(|to| **to != purl_str) {
                            relationships.push(provides_edge(to));
                        }
                        break;
                    }
                }
                for member in &group {
                    if let Some(i) = unresolved_here.iter().position(|n| n == member) {
                        unresolved_here.remove(i);
                    }
                }
                if !satisfied {
                    unresolved_here.push(group.join(" | "));
                }
            }
            // Spec 2006 (#2157, FR-001): a marker-gated requirement that
            // resolved to nothing was excluded by the resolution's
            // environment: C349, not C115.
            let mut marker_excluded: Vec<String> = Vec::new();
            unresolved_here.retain(|name| {
                match package_db::dependency_hints::marker_gated(&entry.extra_annotations, name) {
                    Some(requirement) => {
                        marker_excluded.push(requirement.to_string());
                        false
                    }
                    None => true,
                }
            });
            if !marker_excluded.is_empty() {
                marker_excluded.sort();
                marker_excluded.dedup();
                let value = if marker_excluded.len() == 1 {
                    serde_json::Value::String(marker_excluded[0].clone())
                } else {
                    serde_json::Value::String(serde_json::to_string(&marker_excluded).unwrap_or_else(|_| "[]".to_string()))
                };
                components[this_component_idx]
                    .extra_annotations
                    .insert(package_db::dependency_hints::MARKER_EXCLUDED_KEY.to_string(), value);
            }
            if !unresolved_here.is_empty() {
                unresolved_declared_dep_count += unresolved_here.len();
                // C115 — localise on the requirer. Value shape matches the
                // existing npm-workspace-peer emission: a bare string for a
                // single name, a JSON-encoded sorted array for several.
                unresolved_here.sort();
                unresolved_here.dedup();
                let value = if unresolved_here.len() == 1 {
                    serde_json::Value::String(unresolved_here[0].clone())
                } else {
                    serde_json::Value::String(
                        serde_json::to_string(&unresolved_here)
                            .unwrap_or_else(|_| "[]".to_string()),
                    )
                };
                components[this_component_idx]
                    .extra_annotations
                    .entry("waybill:unresolved-declared-dep".to_string())
                    .or_insert(value);
            }
        }
        // Spec 1960 (research R1): the relationships catalogers returned
        // join after the edges derived from entries and before the
        // component passes, so every pass and check applies.
        let edges = catalog::import::join_relationships(
            catalog_relationships,
            &components,
            &mut relationships,
            imports,
        );
        if !edges.kept.is_empty() || !edges.dropped.is_empty() {
            document_facts.insert(&catalog::import::IMPORTED_RELATIONSHIPS_DOC, edges);
        }
    }

    // Spec 1717 (#1483 item 5, part 2a): the components stage runs as
    // declared passes (`component_passes`), in the order they were called.
    let mut state = component_passes::ComponentPassState {
        components,
        crypto_assets,
        relationships,
        root: root.to_path_buf(),
        scan_mode,
        submodule_dirs: git_submodule_dirs,
        cmake_links,
        cmake_compile_edges,
        document_facts,
        search_pairings: Vec::new(),
        search_rewrites: Default::default(),
        pants_go_build_files,
        root_anchors: Vec::new(),
        non_runtime_root_anchors: Vec::new(),
        flake_root_anchors: Vec::new(),
        statuses: cataloger_statuses,
        identity,
    };
    let order = catalog::passes::admit(&component_passes::list())
        .unwrap_or_else(|e| panic!("the built-in component passes are refused (a test guards this): {e}"));
    catalog::passes::run_passes(&order, &mut state, &mut cataloger_failures).map_err(package_db::PackageDbError::from)?;
    let component_passes::ComponentPassState {
        components,
        crypto_assets,
        relationships,
        document_facts,
        root_anchors: declared_root_anchors,
        non_runtime_root_anchors: non_runtime_declared_anchors,
        ..
    } = state;

    // Milestone 218 (waybill#633): finalize the cross-ecosystem
    // report + emit the FR-013 INFO summary. Emission gated on the
    // FR-000 flag (no log line when flag OFF).
    if xeco_enabled {
        xeco_report.recompute_summary();
        tracing::info!(
            resolved = xeco_report.summary.edges_resolved,
            ambiguous = xeco_report.summary.edges_ambiguous,
            unresolved = xeco_report.summary.names_unresolved,
            "cross-ecosystem edges"
        );
        // Sort unresolved for byte-identity in the C139 annotation.
        xeco_report.unresolved.sort();
        cross_ecosystem_edges_report = Some(xeco_report);
    }

    if unresolved_declared_dep_count > 0 {
        tracing::warn!(
            unresolved_declared_dep_count,
            "waybill: {} declared dependency name(s) resolved to no component \
             in this scan and were dropped; see \
             `waybill:unresolved-declared-dep` on the declaring components",
            unresolved_declared_dep_count,
        );
    }
    // Spec 1701: the catalogers that run on every scan, whether or not the
    // package readers ran (the Nix closure read). Here, after the readers,
    // so the closure's log lines follow theirs.
    let (nix_closure, nix_closure_status) = {
        let resolved = catalog::ResolvedSet::EMPTY;
        let ctx = catalog::CatalogContext {
            nix_closure,
            deselected,
            dump,
            flags,
            ..catalog::CatalogContext::for_resolved_phase(root, exclude_set, &file_tier::FileTierOptions::OFF, &resolved)
        };
        let mut outputs = catalog::dispatch::run_unwalked(catalog::builtin::SCAN_WIDE_CATALOGERS, &ctx)
            .map_err(|e| ScanError::PackageDb(package_db::PackageDbError::Catalog(e)))?;
        cataloger_failures.extend(outputs.take_failures());
        let status = outputs.take_statuses().remove(&crate::scan_fs::walk_registry::ReaderId::NIX_CLOSURE);
        let read = outputs.resolve(&package_db::nix::closure::READ);
        let rest = outputs.finish();
        debug_assert!(rest.entries.is_empty() && rest.components.is_empty() && rest.facts.is_empty());
        (read, status)
    };
    Ok(ScanResult {
        crypto_assets,
        unresolved_declared_dep_count,
        declared_root_anchors,
        non_runtime_declared_anchors,
        components,
        relationships,
        inventory_evidence,
        python_owned_binaries,
        installed_library_coverage,
        licence_coverage,
        test_scope_inputs,
        ownership,
        bundled_source_trees,
        cross_ecosystem_edges_report,
        cataloger_failures,
        // Milestone 665: echo the operator's binary-scan suppression
        // mode from DbScanResult (populated at read_all entry, drawn
        // from the same CLI arg the pilot's registration gate reads).
        no_binary_scan_mode: no_binary_scan,
        binary_test_inputs_skipped,
        project_manifests,
        archives,
        nix_closure,
        nix_closure_status,
        document_facts,
    })
}

/// Milestone 127 FR-001 implementation. Walks every component once;
/// for main-module-tagged ones, computes whether the component's
/// defining manifest file's parent directory canonicalizes to
/// `scan_root` and writes the result to `waybill:is-workspace-root`.
///
/// Strict equality of canonicalized parent directories per research
/// R3. `canonicalize` failures on EITHER side degrade gracefully to
/// `false` (the affected main-module is just "not at the workspace
/// root" — ladder falls through to LCP or further). Matches the
/// permissive posture of milestone-114 `safe_walk`.
///
/// The annotation key is internal-only — `is_internal_emission_key`
/// strips it at every per-format `extra_annotations` iteration site
/// so it never appears in serialized SBOM output (preserves SC-003
/// byte-identity on the 33 alpha.48 goldens).
fn tag_main_modules_with_workspace_root(
    components: &mut [waybill_common::resolution::ResolvedComponent],
    scan_root: &Path,
) {
    let canonical_root = std::fs::canonicalize(scan_root).ok();

    for c in components.iter_mut() {
        let is_main_module = c
            .extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module");
        if !is_main_module {
            continue;
        }

        // Manifest path lookup: ecosystems vary on where they record it.
        // Go reader populates `evidence.source_file_paths`. Workspace-
        // synthesizer + Swift / Kotlin / NuGet readers use the
        // `waybill:source-files` annotation (as either a string OR an
        // array depending on the ecosystem). Read both, prefer evidence.
        let from_evidence: Option<String> = c
            .evidence
            .source_file_paths
            .first()
            .cloned();
        let from_annotation: Option<String> = c
            .extra_annotations
            .get("waybill:source-files")
            .and_then(|v| match v {
                serde_json::Value::String(s) => Some(s.clone()),
                serde_json::Value::Array(arr) => arr
                    .first()
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string()),
                _ => None,
            });
        let manifest_path: Option<String> = from_evidence.or(from_annotation);
        let manifest_path = manifest_path.as_deref();

        // Milestone 201 (FR-001, closes #587): positive-identifier
        // short-circuit for cargo workspace-toplevel crates. When the
        // cargo reader stamped `waybill:is-cargo-workspace-toplevel:
        // true` (its Cargo.toml has both [package] AND [workspace]
        // blocks), skip the filesystem-based check below — which
        // cannot distinguish workspace-ROOT from workspace-MEMBER
        // cargo crates because m064's augment-in-place makes both
        // types share the workspace Cargo.lock path in
        // evidence.source_file_paths. Non-cargo main-modules (and
        // cargo single-crate + workspace-member crates that lack the
        // annotation) fall through to the existing filesystem-based
        // logic unchanged, preserving FR-003 + FR-004.
        // Milestone 201 (FR-001, closes #587): positive-identifier
        // short-circuit for cargo workspace-toplevel crates + negative
        // guard for cargo workspace-members.
        //
        // Why both branches: cargo m064's augment-in-place populates
        // `evidence.source_file_paths` with the SHARED workspace
        // `Cargo.lock` path for EVERY cargo main-module in the scan
        // (root + members). The filesystem-based parent-dir check
        // below therefore returns TRUE for both root AND members —
        // the collision that broke root-election pre-m201.
        //
        // Two-part fix:
        //   (a) Cargo TOPLEVEL: annotation stamped by cargo reader →
        //       short-circuit is_workspace_root = true.
        //   (b) Cargo MEMBER: annotation absent + PURL is pkg:cargo/
        //       → short-circuit is_workspace_root = false (workspace
        //       members are never workspace roots, no matter what the
        //       shared-lockfile filesystem check says).
        //
        // Non-cargo main-modules skip both short-circuits and fall
        // through to the existing filesystem check (preserving FR-003
        // + FR-004 for npm/python/maven/etc.). Cargo single-crate
        // projects (no [workspace] block, so no annotation, but their
        // manifest IS at rootfs) get is_workspace_root = false from
        // branch (b) — but they typically only produce ONE main-
        // module, so the m127 RepoRoot ladder's `workspace_root_modules
        // .len() == 1` check falls through to the LCP or synthetic-
        // placeholder branch, which selects the single-crate main-
        // module anyway. Verified via existing single-crate integration
        // tests (FR-004 regression guard).
        let is_cargo_workspace_toplevel = c
            .extra_annotations
            .get("waybill:is-cargo-workspace-toplevel")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let is_cargo_purl = c.purl.as_str().starts_with("pkg:cargo/");
        let manifest_at_scan_root = match (manifest_path, canonical_root.as_ref()) {
            (Some(p), Some(canon_root)) => {
                // Milestone 133 US2.1 (FR-012): post-normalization, manifest
                // paths in `evidence.source_file_paths` are rootfs-relative
                // (e.g. `sub/go.mod`) rather than absolute. Re-join against
                // `scan_root` so `canonicalize` resolves the right
                // filesystem location. Absolute paths (legacy / annotation-
                // sourced) join correctly because `Path::join` returns the
                // absolute when given one.
                //
                // Several readers (npm, pip, gem, maven, nuget) record the
                // project directory as a `path+file://<absolute dir>` marker
                // rather than a manifest file. Joined as-is the marker never
                // resolved, so every one of them read as "not at the scan
                // root". The marker names the directory itself; any other
                // path is located by its parent, as before.
                let (abs_path, names_dir) = match p.strip_prefix("path+file://") {
                    Some(dir) => (scan_root.join(dir), true),
                    None => (scan_root.join(p), false),
                };
                let manifest_dir = if names_dir {
                    Some(abs_path.as_path())
                } else {
                    abs_path.parent()
                };
                manifest_dir
                    .and_then(|dir| std::fs::canonicalize(dir).ok())
                    .map(|canon_manifest_dir| canon_manifest_dir == *canon_root)
                    .unwrap_or(false)
            }
            _ => false,
        };
        let is_workspace_root = if is_cargo_workspace_toplevel {
            // The toplevel annotation says this crate owns its workspace, not
            // that the workspace is at the scan root. A self-workspace crate
            // nested in a monorepo (a test fixture, a vendored tool) would
            // otherwise outrank the project actually at the root. Its
            // lockfile sits beside its own Cargo.toml, so the location
            // check is exact here — unlike for members, which share it.
            manifest_at_scan_root
        } else if is_cargo_purl {
            // Cargo main-module without the toplevel annotation = workspace
            // member. Never a workspace root; skip filesystem check.
            false
        } else {
            manifest_at_scan_root
        };

        c.extra_annotations.insert(
            crate::generate::root_selector::IS_WORKSPACE_ROOT_KEY.to_string(),
            serde_json::Value::Bool(is_workspace_root),
        );
    }
}

/// Milestone 133 US2.2 (FR-013): stamp `waybill:layer-digest` on every
/// component whose source path (first entry of `evidence.source_file_paths`)
/// appears in the OCI image's path → layer-digest map. The map is built
/// by `scan_fs::docker_image::extract` during layer extraction and
/// captures later-layer-wins overlay semantics.
///
/// Only emitted for image scans (`--image`). Non-image scans (`--path`)
/// pass `None` for `layer_path_map`, and the function is a no-op.
///
/// The annotation goes into `extra_annotations`; the existing CDX +
/// SPDX 2.3 + SPDX 3 emission paths iterate that bag and emit the
/// annotation under the same key in all three formats (validated by
/// the `holistic_parity` test under the C-row's `SymmetricEqual`
/// directionality).
pub fn tag_components_with_layer_digest(
    components: &mut [waybill_common::resolution::ResolvedComponent],
    layer_path_map: Option<&std::collections::HashMap<String, String>>,
) {
    let Some(map) = layer_path_map else {
        return;
    };
    for c in components.iter_mut() {
        // First entry of source_file_paths is the canonical "where did
        // the reader identify this component from" path. After
        // milestone-133 PR US2.1 these paths are rootfs-relative with no
        // leading `/`, matching the keys in the layer map.
        let Some(source_path) = c.evidence.source_file_paths.first() else {
            continue;
        };
        if let Some(digest) = map.get(source_path.as_str()) {
            c.extra_annotations.insert(
                "waybill:layer-digest".to_string(),
                serde_json::Value::String(digest.clone()),
            );
        }
    }
}

/// Milestone 176 (US1 / FR-001): stamp per-component
/// `waybill:workspace-member` annotation on every component derived
/// from a workspace-scoped source. Value is a JSON-encoded array of
/// workspace root-relative paths that the component belongs to,
/// alphabetically sorted, deduplicated. Single-workspace components
/// emit a 1-element array (not a bare string) — matches the m147
/// peer-edge-targets shape precedent.
///
/// File-tier components (m133) and any other component whose
/// `evidence.source_file_paths` yields no derivable workspace root
/// via [`workspace_root::derive_workspace_root`] do NOT get the
/// annotation (per FR-002 / Q1). Absence is the wire-visible signal
/// for "no workspace attribution."
///
/// The annotation goes into `extra_annotations`; the existing CDX +
/// SPDX 2.3 + SPDX 3 emission paths iterate that bag and emit the
/// annotation under the same key in all three formats (validated by
/// the `holistic_parity` test under the C120 row's `SymmetricEqual`
/// directionality). Same emission mechanism as milestone 133's
/// [`tag_components_with_layer_digest`] above.
///
/// Runs post-resolution, before emission. Must be called AFTER the
/// resolution pipeline has populated `evidence.source_file_paths` for
/// every component (both root-relative filesystem paths for
/// manifest-derived components and `path+file://<abs>` URI-shape
/// paths for pip/cargo/npm main-modules).
/// `also_root` is the scan root as given, when that differs from
/// `scan_root_abs` (canonical). Spec 2003 (#1977): the archive merge places a
/// member's paths under the root as given, so a root reached through a link
/// is spelled both ways in one scan.
pub fn tag_components_with_workspace_member(
    components: &mut [waybill_common::resolution::ResolvedComponent],
    scan_root_abs: &Path,
    also_root: Option<&Path>,
    mode: ScanMode,
) {
    for c in components.iter_mut() {
        // #759: a binary found by walking was not declared by any
        // workspace's manifest, so it is not a member of one (m176
        // FR-002). Its source path is the executable itself, and the
        // executable's directory — a virtualenv's `bin/`, an image's
        // `usr/local/bin` — is not a workspace. A component detected in
        // both tiers survives dedup with the manifest tier, so it is
        // still tagged.
        if c.sbom_tier == Some(waybill_common::types::vocab::SbomTier::Analyzed) {
            continue;
        }
        // ...and the same holds when the binary reader produced a component
        // that is NOT `analyzed`. The tier was the wrong test on its own.
        //
        // An ELF `.note.package` section names a real distro package, so
        // milestone 129 emits it at `source` tier rather than `analyzed` —
        // correctly, it is not an inference. But it is still a component
        // obtained by reading an executable found by walking, so #759's
        // rationale applies verbatim: no workspace manifest declared it, and
        // the executable's directory is not a workspace.
        //
        // Measured: Ubuntu's runner image replaced `/bin/ls` with
        // rust-coreutils, whose binary carries that section. Any scan of a
        // tree with a Rust executable in it then reported that executable's
        // directory as a declared workspace — a virtualenv's `bin/` claiming
        // to be a workspace, which is the exact output #759 fixed. It
        // surfaced as `t759_binary_tier_components_are_not_workspace_members`
        // failing on the Linux lane for every commit, including commits that
        // had passed the day before.
        if crate::scan_fs::binary::is_binary_derived(c.evidence_kind) {
            continue;
        }
        let workspaces: std::collections::BTreeSet<String> = c
            .evidence
            .source_file_paths
            .iter()
            .filter_map(|p| {
                workspace_root::derive_workspace_root(p, scan_root_abs, mode)
                    .or_else(|| also_root.and_then(|r| workspace_root::derive_workspace_root(p, r, mode)))
            })
            .collect();
        if workspaces.is_empty() {
            continue;
        }
        let sorted: Vec<String> = workspaces.into_iter().collect();
        let value = serde_json::to_string(&sorted).unwrap_or_default();
        c.extra_annotations.insert(
            "waybill:workspace-member".to_string(),
            serde_json::Value::String(value),
        );
    }
}

/// Milestone 133 US2.3 (FR-014): build a single `FileOccurrence` for a
/// language-ecosystem or binary-tier `PackageDbEntry`. The occurrence's
/// `location` is the manifest's rootfs-relative path (e.g.
/// `app/Cargo.lock`); the `sha256` is the streamed SHA-256 of the file
/// at that path. `sha256_cache` is keyed by absolute `source_path` so
/// shared manifests (one `Cargo.lock` → 500 cargo crates) are hashed
/// once.
///
/// Returns an empty `Vec` when:
/// - the source file can't be read (permission denied, missing — the
///   spec degrades gracefully here per FR-014),
/// - the file exceeds the 256 MB size cap (large binaries; we emit the
///   occurrence sans SHA in this case rather than blowing the scan).
///
/// The 256 MB cap matches `crate::trace::hasher::sha256_file_hex`'s
/// recommended cap. Cargo.lock / package.json / .gemspec / etc. are all
/// well under 1 MB; binaries on this codepath (cargo-auditable, Go
/// binaries) are typically 5-80 MB. The cap exists to keep an
/// accidentally-classified gigabyte log from stalling the scan.
fn manifest_occurrence(
    source_path: &str,
    root: &Path,
    sha256_cache: &mut std::collections::HashMap<String, Option<String>>,
) -> Vec<waybill_common::resolution::FileOccurrence> {
    // Skip URL-scheme markers: the cargo / gem / maven / pip / npm
    // main-module path uses `path+file://<workspace>` as a marker
    // (`source_path` at e.g. `cargo.rs:387`) rather than a real
    // on-disk path. Treating it as an occurrence would leak a
    // placeholder string into `evidence.occurrences[].location` with
    // an empty `sha256`, and would also create a CDX/SPDX 2.3
    // asymmetry (CDX `metadata.component` isn't walked by the D2
    // extractor, SPDX's main-module Package is) which trips the
    // `holistic_parity::parity_*` SymmetricEqual assertion. The
    // workspace root is already surfaced via the existing
    // `waybill:source-files` annotation; we don't need to duplicate it
    // here.
    if source_path.starts_with("path+file://")
        || source_path.starts_with("git+")
        || source_path.starts_with("url+")
        || source_path.starts_with("http://")
        || source_path.starts_with("https://")
    {
        return Vec::new();
    }

    // Compute (or look up cached) SHA-256 of the manifest file.
    let sha = if let Some(cached) = sha256_cache.get(source_path) {
        cached.clone()
    } else {
        const MAX_BYTES: u64 = 256 * 1024 * 1024;
        let computed =
            crate::trace::hasher::sha256_file_hex(std::path::Path::new(source_path), MAX_BYTES)
                .ok();
        sha256_cache.insert(source_path.to_string(), computed.clone());
        computed
    };

    // Either branch — SHA present or absent — emits the occurrence so
    // path coverage stays at ≥95% per SC-002. When the SHA can't be
    // computed (file removed, oversized, unreadable) we emit an empty
    // string; the CDX evidence emission preserves the field shape and
    // downstream consumers can still rely on `location`.
    let location =
        crate::scan_fs::sbom_path::normalize_sbom_path_relative(source_path, Some(root));
    if location.is_empty() {
        return Vec::new();
    }
    vec![waybill_common::resolution::FileOccurrence {
        location,
        sha256: sha.unwrap_or_default(),
        md5_legacy: None,
        apk_sha1: None,
        rpm_file_digest: None,
    }]
}

/// Issue #363 — operator-asserted license-concluded promotion.
///
/// When the operator passes `--conclude-licenses`, waybill promotes every
/// component's declared licenses to concluded IF AND ONLY IF the
/// concluded field is currently empty (preserves earlier ClearlyDefined /
/// deps.dev enrichment, which sets it to a verified value).
///
/// **Operator-assertion semantic**: the flag is a formal operator claim
/// that the declared licenses have been reviewed. Downstream consumers
/// reading `licenseConcluded` (sbomqs, Kusari Inspector, syft-style
/// comparators) treat the value as analyst-verified per SPDX 2.3 § 7.13
/// / SPDX 3.0.1 semantics. The per-component annotation
/// `waybill:license-concluded-source = "operator-asserted"` records the
/// provenance so consumers can distinguish operator-asserted conclusions
/// from external-enrichment-derived ones.
///
/// Returns the count of components whose concluded set was updated. Used
/// by `scan_cmd::scan` for the post-pass info log.
pub fn apply_operator_asserted_conclusions(
    components: &mut [waybill_common::resolution::ResolvedComponent],
) -> usize {
    let mut promoted = 0usize;
    for c in components.iter_mut() {
        if c.concluded_licenses.is_empty() && !c.licenses.is_empty() {
            c.concluded_licenses = c.licenses.clone();
            c.extra_annotations.insert(
                "waybill:license-concluded-source".to_string(),
                serde_json::Value::String("operator-asserted".to_string()),
            );
            promoted += 1;
        }
    }
    promoted
}

/// Milestone 127 FR-012 implementation. When a Maven main-module
/// component exists whose PURL matches the JAR walker's
/// `scan_target_coord`, return `None` (suppress the duplicate
/// signal). Otherwise return the input untouched.
fn maybe_suppress_scan_target_coord(
    components: &[waybill_common::resolution::ResolvedComponent],
    scan_target_coord: Option<package_db::maven::ScanTargetCoord>,
) -> Option<package_db::maven::ScanTargetCoord> {
    let coord = scan_target_coord.as_ref()?;
    let expected_purl =
        format!("pkg:maven/{}/{}@{}", coord.group, coord.artifact, coord.version);

    let dup = components.iter().any(|c| {
        let role = c
            .extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str());
        role == Some("main-module")
            && c.purl.ecosystem() == "maven"
            && c.purl.as_str() == expected_purl
    });

    if dup {
        tracing::debug!(
            coord = %expected_purl,
            "Milestone 127 FR-012: suppressed JAR-walker scan_target_coord (covered by Maven main-module)"
        );
        None
    } else {
        scan_target_coord
    }
}

/// Normalise a dependency name to the canonical form used as the
/// `name_to_purl` index key. Each ecosystem has its own rules; keeping
/// both the index side and the lookup side on this function guarantees
/// they stay in sync.
///
/// - **pypi** — PEP 503: case-insensitive, and any run of `-`, `_` and
///   `.` is one `-`. Both `Name: Requests` and `Requires-Dist: requests`
///   must hit the same bucket, and so must `pantsbuild.pants` (how a
///   requirement is written) and `pantsbuild-pants` (how pex locks it).
///   Deliberately stricter than `pip::normalize_pypi_name_for_purl`,
///   which keeps dots to match packageurl-python: this is a matching
///   key, never emitted.
/// - **npm** — lowercase (registry is case-insensitive). Scoped
///   `@scope/name` kept intact; only the case is normalised.
/// - **deb / apk / everything else** — lowercase. Debian and Alpine
///   treat names case-insensitively in practice; the installed db
///   stores them lowercase anyway but we stay tolerant.
///
/// Feature 008 US2 (G6): drop `pkg:golang` analyzed-tier components
/// whose source files are exclusively under `/go/pkg/mod/cache/download/`
/// when a non-cache analyzed-tier Go entry (from a binary's BuildInfo)
/// is also present on the rootfs. Cache-ZIP entries reflect what
/// `go mod tidy` downloaded — a superset of linked modules — and leak
/// test-scope transitives. BuildInfo reflects what the linker actually
/// embedded.
///
/// When no non-cache analyzed-tier Go entry exists at all (pure scratch
/// scan: cache present, no binary), the filter no-ops and cache-ZIP
/// entries remain the authoritative signal. This matches the design
/// comment at `path_resolver::resolve_go_path` line 284-294.
///
/// A component's source files are considered "from cache" when EVERY
/// path listed in `evidence.source_file_paths` contains
/// `/cache/download/`. A mixed entry (one cache source + one BuildInfo
/// source, merged by upstream dedup) is NOT from cache and passes
/// through.
fn apply_go_cache_zip_filter(components: &mut Vec<waybill_common::resolution::ResolvedComponent>) {
    use std::collections::HashSet;
    let buildinfo_linked: HashSet<(String, String)> = components
        .iter()
        .filter(|c| {
            c.purl.ecosystem() == "golang"
                && c.sbom_tier == Some(waybill_common::types::vocab::SbomTier::Analyzed)
                && !c
                    .evidence
                    .source_file_paths
                    .iter()
                    .all(|p| p.contains("/cache/download/"))
        })
        .map(|c| (c.name.clone(), c.version.clone()))
        .collect();
    if buildinfo_linked.is_empty() {
        return;
    }
    let before = components.len();
    components.retain(|c| {
        if c.purl.ecosystem() != "golang" {
            return true;
        }
        let from_cache_only = !c.evidence.source_file_paths.is_empty()
            && c.evidence
                .source_file_paths
                .iter()
                .all(|p| p.contains("/cache/download/"));
        if !from_cache_only {
            return true;
        }
        buildinfo_linked.contains(&(c.name.clone(), c.version.clone()))
    });
    let dropped = before.saturating_sub(components.len());
    if dropped > 0 {
        tracing::info!(
            dropped,
            buildinfo_linked_count = buildinfo_linked.len(),
            "G6 filter: dropped cache-ZIP Go components not confirmed by BuildInfo",
        );
    }
}

/// Milestone 052/part-2: rewrite generic `DependsOn` relationship
/// edges to typed `DevDependsOn` / `BuildDependsOn` / `TestDependsOn`
/// variants based on the target component's `lifecycle_scope`. The
/// SPDX 2.3 serializer (`spdx/relationships.rs`) maps each typed
/// variant to its native `DEV/BUILD/TEST_DEPENDENCY_OF` SPDX
/// relationship type; the SPDX 3 serializer
/// (`spdx/v3_relationships.rs`) emits the `lifecycleScope` parameter
/// on `dependsOn` relationships using the same source signal.
///
/// Runs after all component-resolution and filtering steps so each
/// target's `lifecycle_scope` is final by the time we type the edges.
/// `Runtime` and `None` leave edges as `DependsOn`.
///
/// `pub(crate)` since #1209: the transitive scope-propagation pass
/// assigns scope to components this call has already walked past, so
/// `cli/scan_cmd.rs` runs it a second time after that pass. Both
/// passes below skip any edge that is no longer `DependsOn`, which
/// makes the second call type exactly the newly-marked targets' edges
/// and a no-op on everything the first call already typed — so the
/// call did not need to move, and the tests below still pin it here.
/// Spec 1543 R1 (#1601): a synthesized workspace root that nothing depends
/// on is a direct dependency of the document root.
///
/// The uv, bun and Kotlin DSL readers synthesize one. Until now only the
/// graph-top fallback attached it, and anything that gave the root an edge
/// closed the fallback: `--root-name` always does, by anchoring the retained
/// main modules. Measured, 7 of 12 reader/shape combinations left the
/// workspace root stranded (`specs/1543-therock-last-orphans/measurements/
/// trace.md`). An anchor is added after the fallback gate is decided and is
/// dropped when the workspace root is itself the chosen root.
fn workspace_root_anchors(components: &[ResolvedComponent], relationships: &[Relationship]) -> Vec<String> {
    let targeted: std::collections::HashSet<&str> = relationships.iter().map(|r| r.to.as_str()).collect();
    components
        .iter()
        .filter(|c| {
            c.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str()) == Some("workspace-root")
        })
        .map(|c| c.purl.as_str())
        .filter(|p| !targeted.contains(p))
        .map(str::to_string)
        .collect()
}

pub(crate) fn apply_lifecycle_scope_to_edges(
    components: &[waybill_common::resolution::ResolvedComponent],
    relationships: &mut [waybill_common::resolution::Relationship],
) {
    use waybill_common::resolution::{BuildInclusion, LifecycleScope, RelationshipType};
    let scope_by_purl: std::collections::HashMap<&str, LifecycleScope> = components
        .iter()
        .filter_map(|c| c.lifecycle_scope.map(|s| (c.purl.as_str(), s)))
        .collect();
    // Milestone 179 T006 — companion lookup for the m112 fallthrough
    // (Pass 2 below). Same shape as `scope_by_purl` but populated
    // from `build_inclusion` instead. The two lookups are independent
    // and consulted in strict precedence order: Pass 1 (lifecycle)
    // wins over Pass 2 (build-inclusion) whenever both are set (per
    // FR-014 and the m112 "never downgrade an existing test tag"
    // invariant at `scan_fs/package_db/mod.rs:1201-1204`).
    let inclusion_by_purl: std::collections::HashMap<&str, BuildInclusion> = components
        .iter()
        .filter_map(|c| c.build_inclusion.map(|b| (c.purl.as_str(), b)))
        .collect();
    // Pass 1: manifest-declared lifecycle scope. Existing m052/part-2
    // pass plus the new `Optional` arm (m179 FR-002 dispatch table
    // row 4).
    let mut rewrites = 0usize;
    for rel in relationships.iter_mut() {
        // Only rewrite edges that haven't already been typed by a
        // reader (the existing readers all emit `DependsOn`; this is
        // an invariant defense against future reader changes).
        if !matches!(rel.relationship_type, RelationshipType::DependsOn) {
            continue;
        }
        let Some(scope) = scope_by_purl.get(rel.to.as_str()) else {
            continue;
        };
        rel.relationship_type = match scope {
            LifecycleScope::Runtime => continue,
            LifecycleScope::Development => RelationshipType::DevDependsOn,
            LifecycleScope::Build => RelationshipType::BuildDependsOn,
            LifecycleScope::Test => RelationshipType::TestDependsOn,
            LifecycleScope::Optional => RelationshipType::OptionalDependsOn,
        };
        rewrites += 1;
    }
    if rewrites > 0 {
        tracing::info!(
            rewrites,
            "rewrote DependsOn → typed (Dev|Build|Test|Optional)DependsOn edges based on target lifecycle_scope",
        );
    }
    // Pass 2 (milestone 179 US1 flagship): m112 `build_inclusion =
    // NotNeeded` targets that were NOT also lifecycle-scope-classified
    // by Pass 1. This closes the pico filter-parity gap by ensuring
    // Go `go mod why`-flagged not-in-production transitives emit as
    // SPDX 2.3 `TEST_DEPENDENCY_OF` (via the internal `TestDependsOn`
    // variant) rather than generic `DEPENDS_ON`. The `lifecycle_scope
    // = None` guard on the Pass 1 lookup enforces FR-014's precedence:
    // if a target has both signals set, Pass 1's typed rewrite already
    // happened and this pass has no `DependsOn` left to rewrite.
    // Semantic overload note: emitting `TEST_DEPENDENCY_OF` for every
    // m112 NotNeeded is a deliberate simplification (spec.md Assumption
    // 4) because m112 doesn't currently carry a "why NotNeeded" reason
    // code; a follow-up milestone MAY refine the dispatch once it does.
    // Spec 1976 (research R7): a crate an operator's cargo configuration
    // leaves out is not a test dependency; its edges keep their type.
    let cargo_configured: std::collections::HashSet<&str> = components
        .iter()
        .filter(|c| {
            c.extra_annotations
                .get(crate::resolve::cargo_scope::BUILD_INCLUSION_DERIVATION_KEY)
                .and_then(|v| v.as_str())
                == Some(crate::resolve::cargo_scope::DERIVATION_CARGO_CONFIGURATION)
        })
        .map(|c| c.purl.as_str())
        .collect();
    let mut not_needed_rewrites = 0usize;
    for rel in relationships.iter_mut() {
        if !matches!(rel.relationship_type, RelationshipType::DependsOn) {
            continue;
        }
        if cargo_configured.contains(rel.to.as_str()) {
            continue;
        }
        // Guard: skip if Pass 1 would have typed this (or already did).
        // Since Pass 1 runs first, any target with `lifecycle_scope =
        // Some(non-Runtime)` is no longer `DependsOn` here. Targets
        // with `lifecycle_scope = Some(Runtime)` are runtime and MUST
        // NOT be reclassified. So this guard specifically skips the
        // `Runtime` case; the `None` case falls through to Pass 2.
        if matches!(
            scope_by_purl.get(rel.to.as_str()),
            Some(LifecycleScope::Runtime)
        ) {
            continue;
        }
        let Some(inclusion) = inclusion_by_purl.get(rel.to.as_str()) else {
            continue;
        };
        if matches!(inclusion, BuildInclusion::NotNeeded) {
            rel.relationship_type = RelationshipType::TestDependsOn;
            not_needed_rewrites += 1;
        }
    }
    if not_needed_rewrites > 0 {
        tracing::info!(
            not_needed_rewrites,
            "milestone 179: rewrote DependsOn → TestDependsOn for m112 NotNeeded transitives (SPDX 2.3 TEST_DEPENDENCY_OF)",
        );
    }
    // Pass 3 (spec 1654). A no-op here on every scan: `artifact_presence` is
    // set later, by the closure role pass, which calls it again itself.
    type_artifact_absent_edges(components, relationships);
}

/// Spec 1654 (#1695) — the scope a synthesized document-root edge into `c`
/// carries. Both SPDX emitters add root edges after the typing passes have
/// run, and typed them from `lifecycle_scope` alone, so pass 3 never reached
/// them: on nix-closure-shellcheck, 494 root edges into members CycloneDX
/// marks `scope: excluded` stayed runtime in SPDX.
///
/// Same answer as pass 1 then pass 3 give a reader edge: a dev, build or test
/// lifecycle scope, else `Build` for a member absent from the artifact (which
/// wins over `optional`, as in pass 3).
/// Pass 2 (`NotNeeded`) is not applied here; that predates this spec.
pub(crate) fn synthesized_edge_scope(
    c: &waybill_common::resolution::ResolvedComponent,
) -> Option<waybill_common::resolution::LifecycleScope> {
    use waybill_common::resolution::LifecycleScope;
    let absent = c.artifact_presence.is_some_and(|p| p.is_absent_from_artifact());
    match c.lifecycle_scope {
        // Absence wins over `optional`, as in pass 3.
        Some(LifecycleScope::Optional) if absent => Some(LifecycleScope::Build),
        Some(s) if s.is_non_runtime() => Some(s),
        _ if absent => Some(LifecycleScope::Build),
        other => other,
    }
}

/// Spec 1654 (#1695, R4b) — pass 3 of the edge typing: an edge still
/// `DependsOn`, or typed `OptionalDependsOn`, into a component the nix
/// closure marked absent from the artifact (milestone 1277) becomes
/// `BuildDependsOn`.
///
/// CycloneDX marks such a member `scope: excluded` unconditionally, so its
/// incoming edges read as non-runtime there; SPDX typed them from lifecycle
/// scope and build inclusion only, and called all of them runtime. Measured
/// on the five closure goldens: 5,442 to 10,040 edges per target differed
/// on exactly this (research R4).
///
/// `BUILD_DEPENDENCY_OF` is the nearest SPDX type for every such member: the
/// closure keeps it because a build needed it, whether as tooling or as a
/// member the artifact does not reference. Members exempted from the rule
/// (`is_absent_from_artifact() == false`) are left alone, as are edges a
/// previous pass typed dev, build or test. Runtime-evidence withdrawal only applies to members
/// with no presence at all, so it and this pass never touch the same edge.
///
/// Called by [`apply_lifecycle_scope_to_edges`] and again by the scan after
/// the closure role pass and the boot-library edges, which is when presence
/// is known. Returns the number of edges re-typed.
pub(crate) fn type_artifact_absent_edges(
    components: &[waybill_common::resolution::ResolvedComponent],
    relationships: &mut [waybill_common::resolution::Relationship],
) -> usize {
    use waybill_common::resolution::RelationshipType;
    let absent: std::collections::HashSet<&str> = components
        .iter()
        .filter(|c| c.artifact_presence.is_some_and(|p| p.is_absent_from_artifact()))
        .map(|c| c.purl.as_str())
        .collect();
    if absent.is_empty() {
        return 0;
    }
    let mut rewrites = 0usize;
    for rel in relationships.iter_mut() {
        // `OptionalDependsOn` too: absence wins over `optional`, the one typed
        // kind in neither SPDX bucket. SPDX 2.3 B2 counts only dev, build and
        // test, and SPDX 3 gives `optional` no scope, while CycloneDX marks
        // the absent member `scope: excluded`. Measured: 14 edges on
        // nix-closure-slack-web. The target keeps its `waybill:lifecycle-scope:
        // optional` annotation.
        if matches!(rel.relationship_type, RelationshipType::DependsOn | RelationshipType::OptionalDependsOn)
            && absent.contains(rel.to.as_str())
        {
            rel.relationship_type = RelationshipType::BuildDependsOn;
            rewrites += 1;
        }
    }
    if rewrites > 0 {
        tracing::info!(
            rewrites,
            "spec 1654: rewrote DependsOn → BuildDependsOn for edges into members absent from the artifact",
        );
    }
    rewrites
}

/// Milestone 867 (#886) — which ecosystem a component's declared dependency
/// names should be looked up in.
///
/// `recorded` is the reader's assertion about the names it read. When it is
/// absent the reader has not adopted, and the requirer's own PURL ecosystem
/// is used, which is exactly the pre-867 behaviour — this is the property
/// that makes per-reader rollout safe by construction (FR-001a, contract
/// D-2).
///
/// An absent recording is never an invitation to infer. Inference across
/// ecosystems is a separate, opt-in capability that annotates what it
/// guessed; this function only ever returns something a reader asserted or
/// the status quo.
pub(crate) fn dep_lookup_ecosystem<'a>(
    recorded: Option<&'a str>,
    requirer_ecosystem: &'a str,
) -> &'a str {
    recorded.unwrap_or(requirer_ecosystem)
}

/// How an ecosystem matches a dependency name to a package (spec 1669,
/// #1686). Decided per ecosystem from purl-spec's `case_sensitive` and a
/// registry probe (`specs/1669-case-sensitive-edges/research.md` R2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CaseRule {
    /// Names that differ only in case are different packages.
    Exact,
    /// Lowercased. Also the rule for an ecosystem with no recorded
    /// decision, which keeps the behaviour it had before spec 1669.
    Fold,
    /// PEP 503 normalisation.
    Pep503,
}

pub(crate) fn case_rule(ecosystem: &str) -> CaseRule {
    match ecosystem {
        "pypi" => CaseRule::Pep503,
        "hackage" | "maven" | "golang" | "npm" => CaseRule::Exact,
        _ => CaseRule::Fold,
    }
}

/// The lowercased key an `Exact` ecosystem also indexes under, so a name
/// that matched only by folding before spec 1669 still matches after an
/// exact miss (FR-006). `None` for every other rule: their primary key is
/// already the folded one.
pub(crate) fn folded_dep_name(ecosystem: &str, name: &str) -> Option<String> {
    (case_rule(ecosystem) == CaseRule::Exact).then(|| name.to_lowercase())
}

pub(crate) fn normalize_dep_name(ecosystem: &str, name: &str) -> String {
    match case_rule(ecosystem) {
        CaseRule::Exact => name.to_string(),
        CaseRule::Fold => name.to_lowercase(),
        CaseRule::Pep503 => {
            let mut out = String::with_capacity(name.len());
            let mut in_separator_run = false;
            for c in name.chars() {
                if matches!(c, '-' | '_' | '.') {
                    if !in_separator_run {
                        out.push('-');
                    }
                    in_separator_run = true;
                } else {
                    out.extend(c.to_lowercase());
                    in_separator_run = false;
                }
            }
            out
        }
    }
}

/// Derive a best-effort supplier string from a PURL when the
/// component's source didn't carry explicit maintainer metadata.
/// Drives CycloneDX `component.supplier.name` (sbomqs
/// `comp_with_supplier`) + SPDX 2.3 `Package.originator` + SPDX 3
/// `software:supplier`.
///
/// Precedence (highest first):
/// 1. Reader-populated `entry.maintainer` (FR-006) — applied at the
///    callsite via `entry.maintainer.clone().or_else(supplier_from_purl)`.
/// 2. Namespace-derived heuristic for ecosystems whose PURL namespace
///    carries informative supplier signal:
///    - `pkg:golang/<host>/<org>/<repo>` → `<host>/<org>`.
///    - `pkg:maven/<group>/<artifact>` → `<group>`.
///    - `pkg:npm/@<scope>/<name>` → `@<scope>`.
/// 3. **Milestone 132 US1 (FR-005)**: canonical PURL-ecosystem →
///    registry-name table fallback. Fills the Supplier Attribution gap
///    for ecosystems whose PURLs don't carry a discriminating namespace
///    (cargo, nuget, pypi, gem, apk, deb, rpm) and for unscoped npm.
///    Sets the emitted `supplier.name` field via the existing
///    `entry.maintainer.or_else` chain at `scan_fs/mod.rs:572`.
///
/// Spec 1971 (#2013): a cargo crate is given `crates.io` only when it is a
/// crates.io crate ([`package_db::cargo::from_crates_io`]); `source_type` is
/// the component's C1 value.
pub(crate) fn supplier_from_purl(purl: &waybill_common::types::purl::Purl, source_type: Option<&str>) -> Option<String> {
    let ecosystem = purl.ecosystem();
    // Spec 1978 (R5): no registry supplier for an artifact the reader records
    // as coming from elsewhere (spec 1971 did this for cargo).
    if !registry::may_claim_registry(purl, source_type) {
        return None;
    }
    if let Some(namespace) = namespace_supplier(purl) {
        return Some(namespace);
    }

    // Milestone 132 US1 (FR-005): canonical registry-name lookup table.
    const SUPPLIER_TABLE: &[(&str, &str)] = &[
        ("cargo", "crates.io"),
        ("nuget", "nuget.org"),
        ("maven", "Maven Central"),
        ("npm", "npmjs.com"),
        ("pypi", "PyPI"),
        ("gem", "RubyGems"),
        ("apk", "Alpine Package Maintainer"),
        ("deb", "Debian Package Maintainer"),
        ("rpm", "RPM Package Maintainer"),
    ];

    SUPPLIER_TABLE
        .iter()
        .find(|(eco, _)| *eco == ecosystem)
        .map(|(_, supplier)| (*supplier).to_string())
}

/// Existing namespace-derived heuristics (milestone 001) — preserved
/// because they emit MORE-specific supplier strings than the canonical
/// table can. Apply only when the PURL carries a namespace segment: a Go
/// module path's host and owner, a Maven group, an npm `@scope`.
fn namespace_supplier(purl: &waybill_common::types::purl::Purl) -> Option<String> {
    let namespace = purl.namespace()?;
    match purl.ecosystem() {
        "golang" => {
            let segments: Vec<&str> = namespace.split('/').collect();
            if segments.len() >= 2 {
                return Some(format!("{}/{}", segments[0], segments[1]));
            }
            Some(namespace.to_string())
        }
        "maven" => Some(namespace.to_string()),
        "npm" if namespace.starts_with('@') => Some(namespace.to_string()),
        _ => None,
    }
}

/// Spec 1989 (#2065, research R3): the supplier of the scanned project's own
/// package (a `main-module` entry): [`supplier_from_purl`] without its
/// registry table. The scanned tree is the project's own source, not a
/// registry's copy, as spec 1971 decided for cargo. A namespace supplier (a
/// Maven group, a Go host and owner, an npm `@scope`) names the project's own
/// organisation, so it is kept.
pub(crate) fn own_package_supplier(purl: &waybill_common::types::purl::Purl, source_type: Option<&str>) -> Option<String> {
    if !registry::may_claim_registry(purl, source_type) {
        return None;
    }
    namespace_supplier(purl)
}

/// Derive VCS / website external references from a PURL when the
/// module path embeds them. Currently limited to Go modules whose
/// canonical form starts with a known repo host — that's where the
/// signal is unambiguous.
///
/// Milestone 131 US3: extended to synthesize canonical registry
/// `website` URLs for `pkg:cargo`, `pkg:nuget`, and nested
/// `pkg:maven` components (FR-017..019), plus a `vcs` URL parsed
/// from cargo-auditable's `source` field when carried via the C98
/// `waybill:cargo-vcs-source-url` plumbing annotation (FR-020).
pub(crate) fn external_refs_from_purl(
    purl: &waybill_common::types::purl::Purl,
    source_type: Option<&str>,
    extra_annotations: &std::collections::BTreeMap<String, serde_json::Value>,
) -> Vec<waybill_common::resolution::ExternalReference> {
    use waybill_common::resolution::ExternalReference;
    let mut out = Vec::new();
    let ecosystem = purl.ecosystem();
    let name = purl.name();
    let version = purl.version().unwrap_or_default();
    // Spec 1971 (#2013): only a crates.io crate has a crates.io page or
    // download. A git, path, workspace or alternate-registry crate, or a
    // binary's crate not from `crates.io`, would get another package's, or
    // a dead link (64 of caliptra-sw's 66 workspace pages were 404s).
    let crates_io = package_db::cargo::from_crates_io(purl, source_type);
    // Spec 1978 (R5, #2037): a git, local, workspace or tarball npm dependency
    // has no npm registry tarball; deriving one names an artifact that is not
    // the dependency (or that does not exist).
    let npm_registry = registry::may_claim_registry(purl, source_type);
    match ecosystem {
        "golang" => {
            // Existing milestone-001 heuristic.
            if let Some(namespace) = purl.namespace() {
                let segments: Vec<&str> = namespace.split('/').collect();
                if segments.len() >= 2 {
                    let host = segments[0];
                    if matches!(host, "github.com" | "gitlab.com" | "bitbucket.org") {
                        let org = segments[1];
                        let repo = name;
                        out.push(ExternalReference {
                            ref_type: "vcs".to_string(),
                            url: format!("https://{host}/{org}/{repo}"),
                        });
                    }
                }
            }
        }
        "cargo" if crates_io && !name.is_empty() && !version.is_empty() => {
            // FR-017: crates.io registry website.
            out.push(ExternalReference {
                ref_type: "website".to_string(),
                url: format!("https://crates.io/crates/{name}/{version}"),
            });
        }
        "nuget" if !name.is_empty() && !version.is_empty() => {
            // FR-018: nuget.org registry website.
            out.push(ExternalReference {
                ref_type: "website".to_string(),
                url: format!("https://www.nuget.org/packages/{name}/{version}"),
            });
        }
        "maven" => {
            // FR-019: search.maven.org canonical per-artifact URL.
            // Gated on `waybill:source-mechanism = "maven-jar-nested"` so the
            // existing top-level milestone-009 reader's sidecar-derived URLs
            // aren't clobbered.
            let is_nested = waybill_common::types::vocab::source_mechanism(extra_annotations) == Some(waybill_common::types::vocab::SourceMechanism::MavenJarNested);
            if is_nested {
                if let Some(namespace) = purl.namespace() {
                    if !namespace.is_empty() && !name.is_empty() && !version.is_empty() {
                        out.push(ExternalReference {
                            ref_type: "website".to_string(),
                            url: format!(
                                "https://search.maven.org/artifact/{namespace}/{name}/{version}/jar"
                            ),
                        });
                    }
                }
            }
        }
        _ => {}
    }
    // ── Milestone 776 (FR-009 / FR-010): distribution URLs ──────────
    //
    // Emitted ONLY where the registry download URL is fully determined
    // by the PURL. Each scheme below was verified against a live
    // request during implementation (T026), not inferred from a
    // pattern that looked plausible.
    //
    // REJECTED — pypi, as a PURL DERIVATION.
    // `https://pypi.org/packages/source/{f}/{name}/{name}-{version}.tar.gz`
    // resolves for some packages and not others: the sdist filename
    // uses the PROJECT's own spelling, which the PURL does not carry
    // (PURL normalizes to hyphens, so `typing-extensions` 404s where
    // `typing_extensions` succeeds), and wheel-only projects publish no
    // sdist at all. Deriving it would fabricate dead URLs for a large
    // share of Python packages (FR-010, Principle IX).
    //
    // Still true, and still the reason there is no pypi arm in the
    // match below. #800 does not weaken it -- it removes the need for
    // it, for one reader: `uv.lock` RECORDS the artifact URL that the
    // resolve produced, so the pypi arm further down reads a measured
    // value instead of deriving one. Nothing is spelled, guessed or
    // normalized. Readers with no recorded URL still get nothing.
    //
    // DEFERRED — golang. `https://proxy.golang.org/{module}/@v/
    // {version}.zip` is valid, but the proxy requires `!x`
    // case-escaping for uppercase module paths, and Go modules
    // already receive a `vcs` reference above. Marginal gain against a
    // real transform risk; revisit if a consumer asks for it.
    // A placeholder version is semantically "no version" (FR-010) —
    // waybill stamps these when a reader could not resolve one. Left
    // unguarded they produce confidently-wrong URLs: the maven arm was
    // caught emitting `.../aopalliance/unknown/aopalliance-unknown.jar`,
    // a live 404, during T032's spot-check. A dead link is worse than
    // an absent one (Principle IX).
    //
    // #1119: shared with deps.dev enrichment, so the two cannot drift. A
    // private list here once missed `0.0.0-unknown`, the form twelve
    // readers synthesise.
    let version_is_placeholder = crate::enrich::request_key::is_placeholder_version(version);
    // A derived distribution URL asserts "this artifact is published at
    // this public registry path". Two cases make that assertion false
    // no matter how well-formed the URL is, and both were caught by
    // T032's live spot-check rather than by reasoning:
    //
    //  1. SNAPSHOT versions are never published to Maven Central — they
    //     live on separate snapshot repositories.
    //  2. The main module is the project BEING SCANNED, not a
    //     dependency fetched from a registry. `com.example/guice-demo`
    //     is not on Central and never will be.
    //
    // Both produced live 404s. Emitting them would be fabrication
    // (FR-010, Principle IX).
    let is_snapshot = version.to_ascii_uppercase().ends_with("-SNAPSHOT");
    // Same discriminator the website arm above uses; recomputed here
    // because that one is scoped to its match arm.
    let is_nested_jar = waybill_common::types::vocab::source_mechanism(extra_annotations) == Some(waybill_common::types::vocab::SourceMechanism::MavenJarNested);
    let is_main_module = extra_annotations
        .get("waybill:component-role")
        .and_then(|v| v.as_str())
        == Some("main-module");
    if !version_is_placeholder && !is_snapshot && !is_main_module {
        match ecosystem {
            // Verified: crates.io download endpoint (requires a
            // User-Agent when fetched, which is the consumer's
            // concern, not ours).
            "cargo" if crates_io && !name.is_empty() => {
                out.push(ExternalReference {
                    ref_type: "distribution".to_string(),
                    url: format!(
                        "https://crates.io/api/v1/crates/{name}/{version}/download"
                    ),
                });
            }
            // Verified for both plain and scoped names. The tarball
            // basename is the segment AFTER any `@scope/` prefix:
            // `@babel/code-frame` -> `code-frame-<version>.tgz`.
            "npm" if npm_registry && !name.is_empty() => {
                let full = match purl.namespace() {
                    Some(ns) if !ns.is_empty() => format!("{ns}/{name}"),
                    _ => name.to_string(),
                };
                out.push(ExternalReference {
                    ref_type: "distribution".to_string(),
                    url: format!(
                        "https://registry.npmjs.org/{full}/-/{name}-{version}.tgz"
                    ),
                });
            }
            // Verified: the v3 flat container. Both id and version
            // MUST be lowercased — a mixed-case path 404s, and the
            // deprecated v2 `nuget.org/api/v2/package/...` endpoint
            // 404s outright.
            "nuget" if !name.is_empty() => {
                let n = name.to_ascii_lowercase();
                let v = version.to_ascii_lowercase();
                out.push(ExternalReference {
                    ref_type: "distribution".to_string(),
                    url: format!(
                        "https://api.nuget.org/v3-flatcontainer/{n}/{v}/{n}.{v}.nupkg"
                    ),
                });
            }
            // #800: NOT derived. The URL is whatever `uv.lock` recorded
            // for the resolve, carried here by the uv reader on an
            // internal annotation and promoted to the native
            // `distribution` reference. The pypi rejection documented
            // above applies to derivation and does not apply here --
            // there is no spelling to guess, because the lockfile has
            // the filename.
            //
            // Scoped to the annotation's presence rather than to the
            // ecosystem: a pypi component from any other reader has no
            // recorded URL and correctly gets no reference. That also
            // makes this arm inert for the editable and virtual uv
            // shapes, which are the project being scanned rather than a
            // published artifact.
            "pypi" => {
                if let Some(url) = extra_annotations
                    .get(crate::scan_fs::package_db::pip::uv_lock::ARTIFACT_URL_KEY)
                    .and_then(|v| v.as_str())
                {
                    if !url.is_empty() {
                        out.push(ExternalReference {
                            ref_type: "distribution".to_string(),
                            url: url.to_string(),
                        });
                    }
                }
            }
            // Verified: Maven Central layout, groupId dots -> slashes.
            //
            // Gated on the same `maven-jar-nested` discriminator the
            // website arm uses. A top-level JAR found on disk has
            // unknown provenance — we cannot establish it came from
            // Central, so claiming a Central URL for it is the same
            // unsupportable assertion that produced live 404s for
            // SNAPSHOT and main-module artifacts (FR-010).
            "maven" if !name.is_empty() && is_nested_jar => {
                if let Some(group) = purl.namespace() {
                    if !group.is_empty() {
                        let group_path = group.replace('.', "/");
                        out.push(ExternalReference {
                            ref_type: "distribution".to_string(),
                            url: format!(
                                "https://repo1.maven.org/maven2/{group_path}/{name}/{version}/{name}-{version}.jar"
                            ),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    // Spec 1705 FR-007: the TheRock submodule(s) a component was built
    // from, as `git+<repository>@<commit>`.
    if let Some(list) = extra_annotations
        .get(crate::scan_fs::package_db::therock::join::SOURCE_VCS_KEY)
        .and_then(|v| v.as_array())
    {
        for url in list.iter().filter_map(|v| v.as_str()) {
            out.push(ExternalReference { ref_type: "vcs".to_string(), url: url.to_string() });
        }
    }
    // Spec 1971 (#2013): a git crate's location, as its package URL's
    // `vcs_url` names it (row A10's homes in every format).
    if ecosystem == "cargo" {
        if let Some(location) = purl.qualifier("vcs_url") {
            out.push(ExternalReference { ref_type: "vcs".to_string(), url: location });
        }
    }
    // FR-020: emit a `vcs`-type ExternalReference when cargo-auditable
    // carried a parseable `git+https://...` source field. The URL
    // itself flows through the C98 `waybill:cargo-vcs-source-url`
    // plumbing annotation, populated upstream at
    // `binary/entry.rs::cargo_auditable_packages_to_entries`.
    if let Some(vcs_url) = extra_annotations
        .get("waybill:cargo-vcs-source-url")
        .and_then(|v| v.as_str())
    {
        out.push(ExternalReference {
            ref_type: "vcs".to_string(),
            url: vcs_url.to_string(),
        });
    }
    // m776 FR-006 + FR-013: dedup + deterministic order over the
    // derived set before it leaves this function.
    waybill_common::resolution::normalize_external_references(&mut out);
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod supplier_tests {
    use super::supplier_from_purl;
    use waybill_common::types::purl::Purl;

    #[test]
    fn golang_host_and_org() {
        let p = Purl::new("pkg:golang/github.com/sirupsen/logrus@v1.9.3").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("github.com/sirupsen".to_string()));
    }

    #[test]
    fn maven_group_id() {
        let p = Purl::new("pkg:maven/com.fasterxml.jackson.core/jackson-core@2.17.2").unwrap();
        assert_eq!(
            supplier_from_purl(&p, None),
            Some("com.fasterxml.jackson.core".to_string()),
        );
    }

    #[test]
    fn npm_scoped_has_supplier() {
        let p = Purl::new("pkg:npm/%40types/node@20.1.0").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("@types".to_string()));
    }

    // Milestone 132 US1: FR-005 SUPPLIER_TABLE fallback flips these from
    // None to canonical registry names. Tests updated in-place rather than
    // duplicated so the assertions remain the source of truth for the
    // function's current behavior.

    #[test]
    fn npm_unscoped_resolves_via_table() {
        let p = Purl::new("pkg:npm/express@4.22.1").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("npmjs.com".to_string()));
    }

    #[test]
    fn cargo_resolves_via_table() {
        let p = Purl::new("pkg:cargo/serde@1.0.197").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("crates.io".to_string()));
    }

    #[test]
    fn nuget_resolves_via_table() {
        let p = Purl::new("pkg:nuget/Newtonsoft.Json@13.0.3").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("nuget.org".to_string()));
    }

    #[test]
    fn pypi_resolves_via_table() {
        let p = Purl::new("pkg:pypi/requests@2.31.0").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("PyPI".to_string()));
    }

    #[test]
    fn gem_resolves_via_table() {
        let p = Purl::new("pkg:gem/rails@7.1.2").unwrap();
        assert_eq!(supplier_from_purl(&p, None), Some("RubyGems".to_string()));
    }

    /// Spec 1989 (#2065, research R3): a main module gets no registry
    /// supplier; its namespace supplier is kept.
    #[test]
    fn s1989_an_own_package_has_no_registry_supplier() {
        use waybill_common::types::purl::Purl;
        for p in ["pkg:npm/app@1.2.0", "pkg:pypi/app@1.2.0", "pkg:gem/app@1.2.0", "pkg:nuget/App@1.2.0", "pkg:cargo/app@1.2.0"] {
            let purl = Purl::new(p).unwrap();
            assert_eq!(crate::scan_fs::own_package_supplier(&purl, None), None, "{p}");
            assert!(p.starts_with("pkg:cargo") || crate::scan_fs::supplier_from_purl(&purl, None).is_some(), "{p}: a dependency keeps the table");
        }
        let cases = [
            ("pkg:maven/com.example/app@1.0", "com.example"),
            ("pkg:golang/github.com/acme/app@v1.0.0", "github.com/acme"),
            ("pkg:npm/%40acme/app@1.2.0", "@acme"),
        ];
        for (p, want) in cases {
            assert_eq!(crate::scan_fs::own_package_supplier(&Purl::new(p).unwrap(), None).as_deref(), Some(want), "{p}");
        }
    }

    #[test]
    fn apk_resolves_via_table() {
        let p = Purl::new("pkg:apk/alpine/ca-certificates@20240226-r0").unwrap();
        // apk has a namespace (the distro) but it is not a golang/maven/npm
        // ecosystem; falls through to the SUPPLIER_TABLE.
        assert_eq!(
            supplier_from_purl(&p, None),
            Some("Alpine Package Maintainer".to_string()),
        );
    }

    #[test]
    fn deb_resolves_via_table() {
        let p = Purl::new("pkg:deb/debian/curl@7.74.0-1.3+deb11u14").unwrap();
        assert_eq!(
            supplier_from_purl(&p, None),
            Some("Debian Package Maintainer".to_string()),
        );
    }

    #[test]
    fn rpm_resolves_via_table() {
        let p = Purl::new("pkg:rpm/redhat/openssl@1.1.1k-12.el8_9").unwrap();
        assert_eq!(
            supplier_from_purl(&p, None),
            Some("RPM Package Maintainer".to_string()),
        );
    }

    #[test]
    fn bitbake_not_in_table_returns_none() {
        // FR-001 edge case: ecosystems not in the FR-005 table return None;
        // existing readers populate entry.maintainer instead.
        let p = Purl::new("pkg:bitbake/openssl@1.1.1w-r0").unwrap();
        assert_eq!(supplier_from_purl(&p, None), None);
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod external_refs_tests {
    use super::external_refs_from_purl;
    use waybill_common::types::purl::Purl;
    use std::collections::BTreeMap;

    fn no_annotations() -> BTreeMap<String, serde_json::Value> {
        BTreeMap::new()
    }

    /// m776: references are now additive — a component can carry both
    /// the registry landing page and a distribution URL. These helpers
    /// assert PRESENCE of the reference each test is really about,
    /// rather than an exact vector, so an additive change does not
    /// look like a regression (FR-011).
    fn find<'a>(
        refs: &'a [waybill_common::resolution::ExternalReference],
        ty: &str,
    ) -> Option<&'a waybill_common::resolution::ExternalReference> {
        refs.iter().find(|r| r.ref_type == ty)
    }

    /// Spec 1971 (#2013): a workspace, path or git crate gets no crates.io
    /// page or download, whatever its manifest's `publish` says (it replaces
    /// #1748's `publish` rule); a git crate gets its `vcs_url` as a `vcs`
    /// reference. Control: the crates.io crate of the same name keeps both.
    #[test]
    fn s1971_only_crates_io_crates_get_crates_io_references() {
        let bare = Purl::new("pkg:cargo/serde@1.0.197").unwrap();
        for st in ["workspace", "path", "git"] {
            let refs = external_refs_from_purl(&bare, Some(st), &no_annotations());
            assert!(find(&refs, "website").is_none() && find(&refs, "distribution").is_none(), "{st}: {refs:?}");
            assert_eq!(crate::scan_fs::supplier_from_purl(&bare, Some(st)), None, "{st}");
        }
        let git = Purl::new("pkg:cargo/serde@1.0.197?vcs_url=git+https://example.invalid/serde.git%40abc").unwrap();
        let refs = external_refs_from_purl(&git, Some("git"), &no_annotations());
        assert_eq!(
            refs.iter().map(|r| (r.ref_type.as_str(), r.url.as_str())).collect::<Vec<_>>(),
            vec![("vcs", "git+https://example.invalid/serde.git@abc")]
        );
        let local = Purl::new("pkg:cargo/serde@1.0.197?source=local").unwrap();
        assert!(external_refs_from_purl(&local, None, &no_annotations()).is_empty());
        assert_eq!(crate::scan_fs::supplier_from_purl(&local, None), None);
        let refs = external_refs_from_purl(&bare, None, &no_annotations());
        assert!(find(&refs, "website").is_some() && find(&refs, "distribution").is_some(), "control: {refs:?}");
        assert_eq!(crate::scan_fs::supplier_from_purl(&bare, None).as_deref(), Some("crates.io"));
    }

    #[test]
    fn cargo_purl_emits_crates_io_website() {
        let p = Purl::new("pkg:cargo/serde@1.0.197").unwrap();
        let refs = external_refs_from_purl(&p, None, &no_annotations());
        let website = find(&refs, "website").expect("crates.io landing page must remain");
        assert_eq!(website.url, "https://crates.io/crates/serde/1.0.197");
        // m776 (FR-011): the distribution URL is ADDED alongside, not
        // swapped in. This test is about the landing page surviving.
        assert!(find(&refs, "distribution").is_some(), "m776 adds a distribution URL");
    }

    #[test]
    fn nuget_purl_emits_nuget_org_website() {
        let p = Purl::new("pkg:nuget/Microsoft.AspNetCore@8.0.27").unwrap();
        let refs = external_refs_from_purl(&p, None, &no_annotations());
        let website = find(&refs, "website").expect("nuget.org landing page must remain");
        assert_eq!(website.url, "https://www.nuget.org/packages/Microsoft.AspNetCore/8.0.27");
        assert!(find(&refs, "distribution").is_some(), "m776 adds a distribution URL");
    }

    #[test]
    fn maven_nested_emits_search_maven_website_when_gated() {
        let p = Purl::new("pkg:maven/com.example/foo@1.0.0").unwrap();
        let mut annotations = BTreeMap::new();
        waybill_common::types::vocab::set_source_mechanism(&mut annotations, waybill_common::types::vocab::SourceMechanism::MavenJarNested);
        let refs = external_refs_from_purl(&p, None, &annotations);
        let website = find(&refs, "website").expect("search.maven.org URL must remain");
        assert_eq!(
            website.url,
            "https://search.maven.org/artifact/com.example/foo/1.0.0/jar"
        );
        assert!(find(&refs, "distribution").is_some(), "m776 adds a distribution URL");
    }

    #[test]
    fn maven_top_level_does_not_emit_website() {
        // Top-level maven JARs (no source-mechanism annotation) get
        // their URLs from sidecar paths elsewhere; we don't synthesize
        // here to avoid clobbering.
        let p = Purl::new("pkg:maven/com.example/foo@1.0.0").unwrap();
        let refs = external_refs_from_purl(&p, None, &no_annotations());
        assert!(refs.is_empty());
    }

    #[test]
    fn cargo_with_vcs_annotation_emits_both_website_and_vcs() {
        let p = Purl::new("pkg:cargo/serde@1.0.197").unwrap();
        let mut annotations = BTreeMap::new();
        annotations.insert(
            "waybill:cargo-vcs-source-url".to_string(),
            serde_json::Value::String("https://github.com/serde-rs/serde".to_string()),
        );
        let refs = external_refs_from_purl(&p, None, &annotations);
        // m776: output is now sorted on (kind, url) for determinism
        // (FR-013), so positional assertions no longer hold. Assert on
        // content, which is what this test is actually about.
        assert!(find(&refs, "website").is_some());
        let vcs = find(&refs, "vcs").expect("cargo-auditable vcs URL must be emitted");
        assert_eq!(vcs.url, "https://github.com/serde-rs/serde");
        assert!(find(&refs, "distribution").is_some(), "m776 adds a distribution URL");
    }

    #[test]
    fn golang_heuristic_preserved() {
        let p = Purl::new("pkg:golang/github.com/sirupsen/logrus@v1.9.3").unwrap();
        let refs = external_refs_from_purl(&p, None, &no_annotations());
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].ref_type, "vcs");
        assert_eq!(refs[0].url, "https://github.com/sirupsen/logrus");
    }
}

/// Fail-closed errors from `scan_path`. Only raised when a downstream
/// reader reports a hard failure that must abort the scan rather than
/// degrade silently (e.g. npm v1 lockfile refusal per FR-006). Wraps
/// `PackageDbError` so the CLI can print the specific stderr message
/// documented in `contracts/cli-interface.md`.
#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    // `transparent`, not `"{0}"`: `#[from]` also makes the field the
    // error's `source`, so `"{0}"` printed the inner message once per
    // wrapping layer in anyhow's `Caused by:` chain (#748).
    #[error(transparent)]
    PackageDb(#[from] package_db::PackageDbError),
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod scan_error_tests {
    use super::*;

    /// #748: the reader's refusal must appear once in the rendered
    /// chain, not once per wrapping layer.
    #[test]
    fn refusal_message_appears_once_in_the_error_chain() {
        let inner = package_db::cargo::CargoError::LockfileUnsupportedVersion {
            path: std::path::PathBuf::from("/tmp/Cargo.lock"),
            version: 5,
        };
        let message = inner.to_string();
        let err = anyhow::Error::from(ScanError::from(package_db::PackageDbError::from(inner)))
            .context("scan failed for /tmp");
        let chain: Vec<String> = err.chain().map(|e| e.to_string()).collect();
        assert_eq!(chain, vec!["scan failed for /tmp".to_string(), message]);
    }

    /// Spec 1692: the same refusal carried as a cataloger's fatal error
    /// renders the same two links.
    #[test]
    fn a_fatal_cataloger_error_appears_once_in_the_error_chain() {
        let inner = package_db::cargo::CargoError::LockfileUnsupportedVersion {
            path: std::path::PathBuf::from("/tmp/Cargo.lock"),
            version: 5,
        };
        let message = inner.to_string();
        let fatal = crate::scan_fs::catalog::CatalogError::fatal(
            crate::scan_fs::catalog::Reason::UnsupportedLockfileVersion,
            &inner,
        );
        let err = anyhow::Error::from(ScanError::from(package_db::PackageDbError::from(fatal)))
            .context("scan failed for /tmp");
        let chain: Vec<String> = err.chain().map(|e| e.to_string()).collect();
        assert_eq!(chain, vec!["scan failed for /tmp".to_string(), message]);
    }
}

/// Milestone 179 dispatch-table tests for
/// [`apply_lifecycle_scope_to_edges`] — the classifier extended to
/// (a) rewrite `DependsOn` → `OptionalDependsOn` for the new
/// `LifecycleScope::Optional` variant (US3 dispatch) and (b) rewrite
/// `DependsOn` → `TestDependsOn` for m112 `NotNeeded` transitives
/// when `lifecycle_scope = None` (US1 flagship semantic). Three
/// dispatch outcomes exercised: pure Optional, pure NotNeeded
/// fallthrough, and the FR-14 precedence path where both signals are
/// set on the same target.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m179_dispatch_tests {
    use super::apply_lifecycle_scope_to_edges;
    use waybill_common::resolution::{
        BuildInclusion, LifecycleScope, Relationship, RelationshipType, ResolutionEvidence,
        ResolutionTechnique, ResolvedComponent,
    };
    use waybill_common::types::purl::Purl;

    fn mk_component(purl_str: &str, name: &str, version: &str) -> ResolvedComponent {
        ResolvedComponent {
            purl: Purl::new(purl_str).unwrap(),
            name: name.to_string(),
            version: version.to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::UrlPattern,
                confidence: 0.9,
                source_connection_ids: Vec::new(),
                source_file_paths: Vec::new(),
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: Vec::new(),
            concluded_licenses: Vec::new(),
            hashes: Vec::new(),
            supplier: None,
            cpes: Vec::new(),
            advisories: Vec::new(),
            occurrences: Vec::new(),
            lifecycle_scope: None,
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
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

    fn mk_rel(from: &str, to: &str) -> Relationship {
        Relationship {
            from: from.to_string(),
            to: to.to_string(),
            relationship_type: RelationshipType::DependsOn,
            provenance: waybill_common::resolution::EnrichmentProvenance {
                source: "test".to_string(),
                data_type: "relationship".to_string(),
            },
        }
    }

    /// Spec 1654 (#1695, R4b) — pass 3: an edge into a member the closure
    /// marked absent from the artifact is a build dependency in SPDX, as
    /// CycloneDX marks that member `scope: excluded`.
    #[test]
    fn s1654_edge_into_artifact_absent_member_is_build() {
        let a = mk_component("pkg:generic/waybill-fixture-app@1", "waybill-fixture-app", "1");
        let mut b = mk_component("pkg:generic/waybill-fixture-tool@1", "waybill-fixture-tool", "1");
        b.artifact_presence = Some(waybill_common::resolution::ArtifactPresence::NotInArtifact);
        let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
        assert_eq!(super::type_artifact_absent_edges(&[a, b], &mut rels), 1);
        assert!(matches!(rels[0].relationship_type, RelationshipType::BuildDependsOn));
    }

    /// Spec 1654: the document root's synthesized edges, built after the
    /// typing passes, take the same answer as pass 3 for their target.
    #[test]
    fn s1654_synthesized_root_edge_scope_follows_pass_3() {
        use waybill_common::resolution::ArtifactPresence;
        let mut c = mk_component("pkg:generic/waybill-fixture-tool@1", "waybill-fixture-tool", "1");
        assert_eq!(super::synthesized_edge_scope(&c), None);
        c.artifact_presence = Some(ArtifactPresence::NotInArtifact);
        assert_eq!(super::synthesized_edge_scope(&c), Some(LifecycleScope::Build));
        c.lifecycle_scope = Some(LifecycleScope::Test);
        assert_eq!(super::synthesized_edge_scope(&c), Some(LifecycleScope::Test), "pass 1 wins");
        c.lifecycle_scope = Some(LifecycleScope::Runtime);
        assert_eq!(super::synthesized_edge_scope(&c), Some(LifecycleScope::Build), "as pass 3 types it");
        c.lifecycle_scope = Some(LifecycleScope::Optional);
        assert_eq!(super::synthesized_edge_scope(&c), Some(LifecycleScope::Build), "absence wins over optional");
        c.artifact_presence = Some(ArtifactPresence::ExemptCompilerSupplied);
        assert_eq!(super::synthesized_edge_scope(&c), Some(LifecycleScope::Optional));
    }

    /// Spec 1654: absence wins over `optional`, the one typed kind that is
    /// in neither SPDX bucket (measured: 14 edges on nix-closure-slack-web
    /// were dev in CycloneDX, absent from SPDX 2.3's B1/B2, runtime in SPDX 3).
    #[test]
    fn s1654_pass_3_retypes_an_optional_edge_into_an_absent_member() {
        let a = mk_component("pkg:generic/waybill-fixture-app@1", "waybill-fixture-app", "1");
        let mut b = mk_component("pkg:generic/waybill-fixture-opt@1", "waybill-fixture-opt", "1");
        b.lifecycle_scope = Some(LifecycleScope::Optional);
        b.artifact_presence = Some(waybill_common::resolution::ArtifactPresence::NotInArtifact);
        let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
        apply_lifecycle_scope_to_edges(std::slice::from_ref(&a), &mut rels);
        assert!(matches!(rels[0].relationship_type, RelationshipType::DependsOn));
        apply_lifecycle_scope_to_edges(&[a.clone(), b.clone()], &mut rels);
        assert!(matches!(rels[0].relationship_type, RelationshipType::BuildDependsOn), "{:?}", rels[0].relationship_type);
    }

    /// Passes 1 and 2 keep precedence: an edge they typed is not re-typed.
    #[test]
    fn s1654_pass_3_never_retypes_a_typed_edge() {
        let a = mk_component("pkg:generic/waybill-fixture-app@1", "waybill-fixture-app", "1");
        let mut b = mk_component("pkg:generic/waybill-fixture-tool@1", "waybill-fixture-tool", "1");
        b.lifecycle_scope = Some(LifecycleScope::Test);
        b.artifact_presence = Some(waybill_common::resolution::ArtifactPresence::NotInArtifact);
        let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
        apply_lifecycle_scope_to_edges(&[a, b], &mut rels);
        assert!(matches!(rels[0].relationship_type, RelationshipType::TestDependsOn));
    }

    /// No presence, or an exempt one, leaves the edge a runtime `DependsOn`.
    #[test]
    fn s1654_pass_3_ignores_present_and_exempt_members() {
        use waybill_common::resolution::ArtifactPresence;
        for presence in [
            None,
            Some(ArtifactPresence::ExemptCompilerSupplied),
            Some(ArtifactPresence::ExemptEvaluatedPackage),
        ] {
            let a = mk_component("pkg:generic/waybill-fixture-app@1", "waybill-fixture-app", "1");
            let mut b = mk_component("pkg:generic/waybill-fixture-lib@1", "waybill-fixture-lib", "1");
            b.artifact_presence = presence;
            let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
            apply_lifecycle_scope_to_edges(&[a, b], &mut rels);
            assert!(matches!(rels[0].relationship_type, RelationshipType::DependsOn), "{presence:?}");
        }
    }

    #[test]
    fn optional_dispatch_rewrites_depends_on_to_optional_depends_on() {
        // Milestone 179 US3 dispatch — target with `lifecycle_scope =
        // Some(Optional)` rewrites the incoming `DependsOn` edge to
        // `OptionalDependsOn`.
        let a = mk_component("pkg:cargo/my-app@1", "my-app", "1");
        let mut b = mk_component("pkg:cargo/foo@1", "foo", "1");
        b.lifecycle_scope = Some(LifecycleScope::Optional);
        let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
        apply_lifecycle_scope_to_edges(&[a, b], &mut rels);
        assert_eq!(rels.len(), 1);
        assert!(matches!(
            rels[0].relationship_type,
            RelationshipType::OptionalDependsOn
        ));
    }

    #[test]
    fn not_needed_fallthrough_rewrites_depends_on_to_test_depends_on() {
        // Milestone 179 US1 flagship — target with `build_inclusion =
        // Some(NotNeeded)` and `lifecycle_scope = None` gets the
        // incoming `DependsOn` edge rewritten to `TestDependsOn`,
        // which then emits SPDX 2.3 `TEST_DEPENDENCY_OF` per T007.
        // This is the pico yaml.v3 → check.v1 case.
        let a = mk_component("pkg:golang/yaml.v3@3.0.1", "yaml.v3", "3.0.1");
        let mut b = mk_component("pkg:golang/check.v1@0.0.0-20200902074654", "check.v1", "1.0");
        b.build_inclusion = Some(BuildInclusion::NotNeeded);
        // b.lifecycle_scope stays None (m112 invariant).
        let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
        apply_lifecycle_scope_to_edges(&[a, b], &mut rels);
        assert_eq!(rels.len(), 1);
        assert!(matches!(
            rels[0].relationship_type,
            RelationshipType::TestDependsOn
        ));
    }

    #[test]
    fn s1976_a_crate_a_cargo_configuration_leaves_out_is_not_a_test_dependency() {
        // Spec 1976 (research R7): `not-needed` from an operator's cargo
        // configuration (C61 `cargo-configuration`) says the configured
        // build does not include the crate, not that a test uses it. With
        // no lifecycle scope (no `[dependencies]` anywhere in its
        // workspace), the edge keeps its type.
        let a = mk_component("pkg:cargo/waybill-fixture-rom@0.1.0", "waybill-fixture-rom", "0.1.0");
        let mut b = mk_component("pkg:cargo/waybill-fixture-winonly@0.1.0", "waybill-fixture-winonly", "0.1.0");
        b.build_inclusion = Some(BuildInclusion::NotNeeded);
        b.extra_annotations.insert(
            crate::resolve::cargo_scope::BUILD_INCLUSION_DERIVATION_KEY.to_string(),
            crate::resolve::cargo_scope::DERIVATION_CARGO_CONFIGURATION.into(),
        );
        let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
        apply_lifecycle_scope_to_edges(&[a, b], &mut rels);
        assert!(matches!(rels[0].relationship_type, RelationshipType::DependsOn));
    }

    #[test]
    fn precedence_optional_wins_over_not_needed() {
        // Milestone 179 FR-14 precedence — when a target has BOTH
        // `lifecycle_scope = Some(Optional)` AND `build_inclusion =
        // Some(NotNeeded)`, the manifest-declared Optional wins over
        // the build-graph-inferred NotNeeded. Pass 1 rewrites to
        // OptionalDependsOn; Pass 2's guard on `RelationshipType::
        // DependsOn` skips this edge (already typed).
        let a = mk_component("pkg:cargo/my-app@1", "my-app", "1");
        let mut b = mk_component("pkg:cargo/foo@1", "foo", "1");
        b.lifecycle_scope = Some(LifecycleScope::Optional);
        b.build_inclusion = Some(BuildInclusion::NotNeeded);
        let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
        apply_lifecycle_scope_to_edges(&[a, b], &mut rels);
        assert_eq!(rels.len(), 1);
        assert!(matches!(
            rels[0].relationship_type,
            RelationshipType::OptionalDependsOn
        ));
    }

    #[test]
    fn runtime_target_with_not_needed_stays_depends_on() {
        // Milestone 179 Pass 2 guard — a target explicitly classified
        // as Runtime by a reader MUST NOT be reclassified even if
        // build_inclusion says NotNeeded. This defends against future
        // m112 changes that might tag components that are actually
        // runtime.
        let a = mk_component("pkg:cargo/my-app@1", "my-app", "1");
        let mut b = mk_component("pkg:cargo/foo@1", "foo", "1");
        b.lifecycle_scope = Some(LifecycleScope::Runtime);
        b.build_inclusion = Some(BuildInclusion::NotNeeded);
        let mut rels = vec![mk_rel(a.purl.as_str(), b.purl.as_str())];
        apply_lifecycle_scope_to_edges(&[a, b], &mut rels);
        assert!(matches!(
            rels[0].relationship_type,
            RelationshipType::DependsOn
        ));
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn scan_picks_up_cargo_crate_filenames() {
        // A path_resolver::resolve_cargo_path-compatible path resolves to
        // the right PURL even when the surrounding dir is synthetic.
        let dir = tempfile::tempdir().expect("tempdir");
        let cache_dir = dir.path().join(".cargo/registry/cache/idx");
        std::fs::create_dir_all(&cache_dir).unwrap();
        std::fs::write(cache_dir.join("serde-1.0.197.crate"), b"bytes").unwrap();

        let result = scan_path(dir.path(), None, 1024, false, true, false, ScanMode::Path, true, None, None, None, &Default::default(), None).unwrap();
        assert_eq!(result.components.len(), 1);
        assert!(result.relationships.is_empty());
        let c = &result.components[0];
        assert_eq!(c.name, "serde");
        assert_eq!(c.version, "1.0.197");
        assert_eq!(c.evidence.technique, ResolutionTechnique::FilePathPattern);
        assert!((c.evidence.confidence - 0.70).abs() < 1e-9);
        // Spec 1712 (research R14): the artifact's SHA-256 and SHA-512.
        let algs: Vec<_> = c.hashes.iter().map(|h| h.algorithm).collect();
        assert_eq!(algs, [waybill_common::types::hash::HashAlgorithm::Sha256, waybill_common::types::hash::HashAlgorithm::Sha512], "scan-sourced component must carry its file hashes");
        assert!(c.extra_annotations.contains_key(crate::generate::bsi::DEPLOYABLE_ARTIFACT_KEY));
        assert_eq!(c.evidence.source_file_paths.len(), 1);
    }

    #[test]
    fn scan_picks_up_deb_filenames_with_codename_hint() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("jq_1.6-2.1+deb12u1_arm64.deb"),
            b"deb bytes",
        )
        .unwrap();

        let result = scan_path(dir.path(), Some("bookworm"), 1024, false, true, false, ScanMode::Path, true, None, None, None, &Default::default(), None).unwrap();
        assert_eq!(result.components.len(), 1);
        let purl = result.components[0].purl.as_str();
        assert!(
            purl.contains("distro=bookworm"),
            "codename hint should land as qualifier: {purl}"
        );
    }

    #[test]
    fn scan_ignores_non_artifact_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("README.md"), b"not a package").unwrap();
        std::fs::write(dir.path().join("build.log"), b"also not").unwrap();

        let result = scan_path(dir.path(), None, 1024, false, true, false, ScanMode::Path, true, None, None, None, &Default::default(), None).unwrap();
        assert!(result.components.is_empty());
    }

    #[test]
    fn package_db_entries_appear_with_high_confidence() {
        let dir = tempfile::tempdir().expect("tempdir");
        // Fake rootfs with a dpkg status file.
        let dpkg = dir.path().join("var/lib/dpkg/status");
        std::fs::create_dir_all(dpkg.parent().unwrap()).unwrap();
        std::fs::write(
            &dpkg,
            "\
Package: jq
Status: install ok installed
Version: 1.6-2.1+deb12u1
Architecture: arm64
Depends: libc6, libjq1

Package: libjq1
Status: install ok installed
Version: 1.6-2.1+deb12u1
Architecture: arm64
",
        )
        .unwrap();

        let result = scan_path(dir.path(), Some("bookworm"), 1024, true, true, false, ScanMode::Path, true, None, None, None, &Default::default(), None).unwrap();
        // Both packages resolve from the db.
        assert_eq!(result.components.len(), 2, "{:#?}", result.components);
        assert!(result
            .components
            .iter()
            .all(|c| c.evidence.technique == ResolutionTechnique::PackageDatabase));
        assert!(result
            .components
            .iter()
            .all(|c| (c.evidence.confidence - 0.85).abs() < 1e-9));
    }

    #[test]
    fn package_db_relationships_reference_observed_components_only() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dpkg = dir.path().join("var/lib/dpkg/status");
        std::fs::create_dir_all(dpkg.parent().unwrap()).unwrap();
        // jq depends on libjq1 (installed) AND libc6 (NOT listed as
        // installed in this tiny db). Expect exactly one edge: jq→libjq1.
        std::fs::write(
            &dpkg,
            "\
Package: jq
Status: install ok installed
Version: 1.6
Architecture: arm64
Depends: libc6, libjq1

Package: libjq1
Status: install ok installed
Version: 1.6
Architecture: arm64
",
        )
        .unwrap();

        let result = scan_path(dir.path(), None, 1024, true, true, false, ScanMode::Path, true, None, None, None, &Default::default(), None).unwrap();
        assert_eq!(result.relationships.len(), 1);
        let rel = &result.relationships[0];
        assert!(rel.from.contains("jq@1.6"));
        assert!(rel.to.contains("libjq1@1.6"));
        assert_eq!(rel.relationship_type, RelationshipType::DependsOn);
    }

    #[test]
    fn filename_resolved_and_dpkg_resolved_dedupe_into_one_component() {
        // Real-world case: the .deb artefact sits in apt's cache AND
        // the package is also recorded in dpkg's status file. Both
        // code paths fire and must merge into a single component.
        let dir = tempfile::tempdir().expect("tempdir");

        // Filename side: drop the .deb where the apt cache normally lives.
        let cache = dir.path().join("var/cache/apt/archives");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(
            cache.join("jq_1.6-2.1+deb12u1_arm64.deb"),
            b"fake deb body",
        )
        .unwrap();

        // dpkg side: status file listing jq + libjq1 with a dependency edge.
        let dpkg = dir.path().join("var/lib/dpkg/status");
        std::fs::create_dir_all(dpkg.parent().unwrap()).unwrap();
        std::fs::write(
            &dpkg,
            "\
Package: jq
Status: install ok installed
Version: 1.6-2.1+deb12u1
Architecture: arm64
Depends: libjq1

Package: libjq1
Status: install ok installed
Version: 1.6-2.1+deb12u1
Architecture: arm64
",
        )
        .unwrap();

        // Deep hash off so we don't depend on .list/.md5sums fixtures.
        let result = scan_path(dir.path(), Some("bookworm"), 1024, true, false, false, ScanMode::Path, true, None, None, None, &Default::default(), None).unwrap();

        // Exactly two components: jq (merged) + libjq1. NOT three.
        assert_eq!(
            result.components.len(),
            2,
            "filename+dpkg duplicates should merge: {:#?}",
            result.components
        );

        let jq = result
            .components
            .iter()
            .find(|c| c.name == "jq")
            .expect("jq component present");
        let libjq1 = result
            .components
            .iter()
            .find(|c| c.name == "libjq1")
            .expect("libjq1 component present");

        // PackageDatabase technique (0.85) beats FilePathPattern (0.70) —
        // the deduplicator should keep the dpkg entry's identity fields.
        assert_eq!(jq.evidence.technique, ResolutionTechnique::PackageDatabase);
        assert!((jq.evidence.confidence - 0.85).abs() < 1e-9);

        // Hashes from the filename side must be preserved through the merge.
        assert!(
            !jq.hashes.is_empty(),
            "merged jq should retain the .deb file's SHA-256"
        );

        // Source file paths from both sides merged.
        let paths = &jq.evidence.source_file_paths;
        assert!(paths.iter().any(|p| p.ends_with(".deb")), "{paths:?}");
        assert!(
            paths.iter().any(|p| p.ends_with("dpkg/status")),
            "{paths:?}"
        );

        // Dependency edge must still reference libjq1 after the merge.
        let libjq1_purl = libjq1.purl.as_str();
        assert!(
            result
                .relationships
                .iter()
                .any(|r| r.from == jq.purl.as_str() && r.to == libjq1_purl),
            "jq -> libjq1 edge survives dedup: {:#?}",
            result.relationships
        );
    }

    #[test]
    fn filename_with_percent_encoded_plus_merges_with_dpkg_plain_plus() {
        // Regression: apt names the cache file with `%2B` but dpkg
        // stores the version with a literal `+`. If the path_resolver
        // doesn't decode %2B back to +, the two PURL keys diverge and
        // dedup produces two components instead of one. This is the
        // exact shape we observed on a real debian:bookworm-slim-style
        // scan (libjq1, fd-find, jq, libonig5, ripgrep — all with +bN
        // binNMU suffixes).
        let dir = tempfile::tempdir().expect("tempdir");

        let cache = dir.path().join("var/cache/apt/archives");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(
            cache.join("libjq1_1.6-2.1%2Bb1_arm64.deb"),
            b"fake deb body",
        )
        .unwrap();

        let dpkg = dir.path().join("var/lib/dpkg/status");
        std::fs::create_dir_all(dpkg.parent().unwrap()).unwrap();
        std::fs::write(
            &dpkg,
            "\
Package: libjq1
Status: install ok installed
Version: 1.6-2.1+b1
Architecture: arm64
Maintainer: Some Maintainer <m@example.org>
",
        )
        .unwrap();

        let result = scan_path(dir.path(), Some("bookworm"), 1024, true, false, false, ScanMode::Path, true, None, None, None, &Default::default(), None).unwrap();

        // One merged component, not two.
        assert_eq!(
            result.components.len(),
            1,
            "%2B filename + plain `+` dpkg must dedup: {:#?}",
            result.components
        );

        let c = &result.components[0];
        assert_eq!(c.name, "libjq1");
        // Human-readable version keeps literal `+` (used in CycloneDX
        // `component.version` and CPE).
        assert_eq!(c.version, "1.6-2.1+b1");
        // dpkg won on confidence.
        assert_eq!(c.evidence.technique, ResolutionTechnique::PackageDatabase);
        // Filename-side SHA-256 survived the merge.
        assert!(!c.hashes.is_empty(), "merged component retains .deb hash");
        // dpkg-side Maintainer propagated.
        assert_eq!(
            c.supplier.as_deref(),
            Some("Some Maintainer <m@example.org>")
        );
        // Canonical PURL encodes `+` as `%2B` per the packageurl-python
        // reference impl. Exactly once, and no stray literal `+` left
        // over from either side of the merge.
        let purl = c.purl.as_str();
        assert!(
            purl.contains("1.6-2.1%2Bb1"),
            "canonical form must carry %2B: {purl}"
        );
        assert!(
            !purl.contains("1.6-2.1+"),
            "no literal + should leak into canonical form: {purl}"
        );
    }

    #[test]
    fn no_package_db_flag_skips_db_read_even_if_db_is_present() {
        let dir = tempfile::tempdir().expect("tempdir");
        let dpkg = dir.path().join("var/lib/dpkg/status");
        std::fs::create_dir_all(dpkg.parent().unwrap()).unwrap();
        std::fs::write(
            &dpkg,
            "\
Package: foo
Status: install ok installed
Version: 1.0
Architecture: amd64
",
        )
        .unwrap();

        let result = scan_path(dir.path(), None, 1024, /*read_package_db=*/ false, true, false, ScanMode::Path, true, None, None, None, &Default::default(), None).unwrap();
        assert!(
            result.components.is_empty(),
            "db should be ignored when flag is off"
        );
    }

    // Milestone 087 (issue #172): the cargo dual-key insert in
    // `scan_path` builds a `(cargo, "<name> <version>")` lookup key
    // by composing the entry's `name` + `version` fields and passing
    // through `normalize_dep_name`. The same composition runs at
    // edge-emit time on the cargo-emitted dep string. For
    // disambiguation to work, the two paths MUST produce identical
    // keys — i.e. `normalize_dep_name("cargo", "clap_builder 4.5.21")`
    // must be idempotent under repeated application and must not
    // mangle the embedded space.
    #[test]
    fn normalize_dep_name_cargo_preserves_name_version_form() {
        let key = normalize_dep_name("cargo", "clap_builder 4.5.21");
        assert_eq!(key, "clap_builder 4.5.21");
        // Idempotent: applying again is a no-op.
        assert_eq!(normalize_dep_name("cargo", &key), key);
    }

    #[test]
    fn m867_absent_recording_falls_back_to_requirer_ecosystem() {
        // Contract D-2. This is the clause the whole per-reader rollout
        // rests on: a reader that has not adopted must resolve exactly as
        // it did before, so SC-004a is structural rather than something
        // every reader has to be tested for.
        assert_eq!(dep_lookup_ecosystem(None, "golang"), "golang");
        assert_eq!(dep_lookup_ecosystem(None, "generic"), "generic");
    }

    #[test]
    fn m867_recorded_ecosystem_overrides_requirer_purl_type() {
        // Contract D-1. The bundler-application case: the component is
        // `pkg:generic/<dir>` but the names it declared are gem names.
        assert_eq!(dep_lookup_ecosystem(Some("gem"), "generic"), "gem");
        assert_eq!(dep_lookup_ecosystem(Some("nuget"), "generic"), "nuget");
    }

    #[test]
    fn m867_recording_matching_the_requirer_is_a_no_op() {
        // A reader may record an ecosystem equal to its own PURL type.
        // That must behave identically to not recording at all, which is
        // what lets an adopting reader's non-fallback paths stay
        // byte-identical (SC-004, task T020).
        assert_eq!(
            dep_lookup_ecosystem(Some("pypi"), "pypi"),
            dep_lookup_ecosystem(None, "pypi"),
        );
    }

    #[test]
    fn m867_normalisation_follows_the_lookup_ecosystem() {
        // Contract D-3. `normalize_dep_name` is ecosystem-keyed — pypi maps
        // `_` to `-`, everything else only lowercases. Normalising under a
        // different ecosystem than the one being searched produces a miss
        // indistinguishable from a genuine absence, which would then be
        // counted as one. This pins the two together.
        let eco = dep_lookup_ecosystem(Some("pypi"), "generic");
        assert_eq!(normalize_dep_name(eco, "Some_Package"), "some-package");
        // The pre-867 path would have normalised under "generic", which
        // lowercases but does not map the underscore:
        assert_eq!(normalize_dep_name("generic", "Some_Package"), "some_package");
        // PEP 503 runs: the written and the locked spelling of one project.
        assert_eq!(normalize_dep_name("pypi", "pantsbuild.pants"), "pantsbuild-pants");
        assert_eq!(normalize_dep_name("pypi", "Zope__.Interface"), "zope-interface");
    }

    #[test]
    fn spec1669_case_rule_per_ecosystem() {
        for eco in ["hackage", "maven", "golang", "npm"] {
            assert_eq!(case_rule(eco), CaseRule::Exact, "{eco}");
        }
        assert_eq!(case_rule("pypi"), CaseRule::Pep503);
        for eco in [
            "cargo", "nuget", "rpm", "swift", "cocoapods", "gem", "generic", "deb", "apk",
            "no-such-type",
        ] {
            assert_eq!(case_rule(eco), CaseRule::Fold, "{eco}");
        }
    }

    #[test]
    fn spec1669_exact_keeps_case_fold_unchanged() {
        assert_eq!(normalize_dep_name("hackage", "QuickCheck"), "QuickCheck");
        assert_eq!(normalize_dep_name("maven", "org.x:Lib"), "org.x:Lib");
        assert_eq!(normalize_dep_name("npm", "JSONStream 1.0.0"), "JSONStream 1.0.0");
        assert_eq!(folded_dep_name("hackage", "QuickCheck").as_deref(), Some("quickcheck"));
        // Fold and PEP 503 ecosystems: the same strings as before spec 1669,
        // and no secondary key.
        assert_eq!(normalize_dep_name("cargo", "Serde"), "serde");
        assert_eq!(normalize_dep_name("generic", "Some_Package"), "some_package");
        assert_eq!(normalize_dep_name("pypi", "Some_Package"), "some-package");
        assert_eq!(normalize_dep_name("gem", "ÄBC"), "äbc");
        assert_eq!(folded_dep_name("cargo", "Serde"), None);
        assert_eq!(folded_dep_name("pypi", "Requests"), None);
    }


    // ============================================================
    // Milestone 133 US2.2 — tag_components_with_layer_digest tests.
    // ============================================================

    fn make_component(source_path: &str) -> waybill_common::resolution::ResolvedComponent {
        use waybill_common::resolution::{
            ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
        };
        let purl = waybill_common::types::purl::Purl::new("pkg:cargo/test@1.0.0").unwrap();
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: purl.name().to_string(),
            version: purl.version().unwrap_or("0.0.0").to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.9,
                source_connection_ids: vec![],
                source_file_paths: vec![source_path.to_string()],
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

    #[test]
    fn tag_layer_digest_stamps_when_source_path_matches() {
        let mut map = std::collections::HashMap::new();
        map.insert(
            "lib/apk/db/installed".to_string(),
            "sha256:abc123".to_string(),
        );
        let mut comps = vec![make_component("lib/apk/db/installed")];
        tag_components_with_layer_digest(&mut comps, Some(&map));
        assert_eq!(
            comps[0]
                .extra_annotations
                .get("waybill:layer-digest")
                .and_then(|v| v.as_str()),
            Some("sha256:abc123"),
        );
    }

    #[test]
    fn tag_layer_digest_skips_when_path_not_in_map() {
        let map = std::collections::HashMap::new();
        let mut comps = vec![make_component("unattributed/path")];
        tag_components_with_layer_digest(&mut comps, Some(&map));
        assert!(!comps[0].extra_annotations.contains_key("waybill:layer-digest"));
    }

    #[test]
    fn tag_layer_digest_no_op_when_map_is_none() {
        // Non-image scans pass `None` — function should be a no-op.
        let mut comps = vec![make_component("any/path")];
        tag_components_with_layer_digest(&mut comps, None);
        assert!(!comps[0].extra_annotations.contains_key("waybill:layer-digest"));
    }

    #[test]
    fn tag_layer_digest_skips_components_with_no_source_path() {
        let mut map = std::collections::HashMap::new();
        map.insert("foo".to_string(), "sha256:abc".to_string());
        let mut comp = make_component("foo");
        comp.evidence.source_file_paths.clear();
        let mut comps = vec![comp];
        tag_components_with_layer_digest(&mut comps, Some(&map));
        assert!(!comps[0].extra_annotations.contains_key("waybill:layer-digest"));
    }

    // ---- Milestone 201 (issue #587) — is_workspace_root disambiguation ----

    /// FR-003: non-cargo main-modules retain the existing filesystem-based
    /// is_workspace_root stamping. The m201 positive-identifier short-
    /// circuit fires ONLY for cargo mainmods with the toplevel annotation;
    /// non-cargo mainmods (npm, python, etc.) fall through unchanged.
    /// This test constructs a synthetic npm main-module with manifest_path
    /// pointing at rootfs (no is-cargo-workspace-toplevel annotation),
    /// invokes tag_main_modules_with_workspace_root, and asserts the
    /// resulting is_workspace_root == true — proving the filesystem-based
    /// fallback path continues to fire correctly for non-cargo cases.
    #[test]
    fn tag_main_modules_with_workspace_root_falls_back_to_filesystem_for_non_cargo_m201() {
        use waybill_common::resolution::{
            EnrichmentProvenance, ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
        };
        use waybill_common::types::purl::Purl;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // Create a package.json at rootfs so canonicalize resolves.
        std::fs::write(root.join("package.json"), b"{}").unwrap();

        let mut extra: BTreeMap<String, serde_json::Value> = BTreeMap::new();
        extra.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        // No waybill:is-cargo-workspace-toplevel annotation (npm case).
        let component = ResolvedComponent {
            purl: Purl::new("pkg:npm/foo@1.0.0").unwrap(),
            name: "foo".to_string(),
            version: "1.0.0".to_string(),
            supplier: None,
            licenses: Vec::new(),
            concluded_licenses: Vec::new(),
            cpes: Vec::new(),
            advisories: Vec::new(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                deps_dev_match: None,
                source_connection_ids: Vec::new(),
                source_file_paths: vec!["package.json".to_string()],
                also: Vec::new(),
            },
            hashes: Vec::new(),
            occurrences: Vec::new(),
            lifecycle_scope: None,
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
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
            extra_annotations: extra,
            binary_role: None,
        };
        let mut components = vec![component];
        tag_main_modules_with_workspace_root(&mut components, root);
        let stamped = components[0]
            .extra_annotations
            .get("waybill:is-workspace-root")
            .and_then(|v| v.as_bool());
        assert_eq!(
            stamped,
            Some(true),
            "non-cargo main-module at rootfs MUST still get is_workspace_root=true via filesystem fallback (FR-003)"
        );
        let _ = EnrichmentProvenance { source: String::new(), data_type: String::new() };
    }
}

/// Milestone 776 — PURL-derived distribution reference tests.
///
/// Every URL asserted here was verified against a live request during
/// implementation (T026). These tests pin the shape so a future edit
/// cannot silently drift from a verified scheme.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m776_distribution_tests {
    use super::external_refs_from_purl;
    use waybill_common::types::purl::Purl;

    fn dist_urls(purl: &str) -> Vec<String> {
        let p = Purl::new(purl).unwrap();
        external_refs_from_purl(&p, None, &Default::default())
            .into_iter()
            .filter(|r| r.ref_type == "distribution")
            .map(|r| r.url)
            .collect()
    }

    fn all_types(purl: &str) -> Vec<String> {
        let p = Purl::new(purl).unwrap();
        external_refs_from_purl(&p, None, &Default::default())
            .into_iter()
            .map(|r| r.ref_type)
            .collect()
    }

    #[test]
    fn m776_cargo_distribution_url() {
        assert_eq!(
            dist_urls("pkg:cargo/serde@1.0.197"),
            vec!["https://crates.io/api/v1/crates/serde/1.0.197/download"],
        );
    }

    #[test]
    fn m776_npm_plain_distribution_url() {
        assert_eq!(
            dist_urls("pkg:npm/lodash@4.17.21"),
            vec!["https://registry.npmjs.org/lodash/-/lodash-4.17.21.tgz"],
        );
    }

    /// Scoped npm: the tarball basename is the segment AFTER the
    /// scope, while the path keeps the full `@scope/name`.
    #[test]
    fn m776_npm_scoped_distribution_url() {
        assert_eq!(
            dist_urls("pkg:npm/%40babel/code-frame@7.29.7"),
            vec!["https://registry.npmjs.org/@babel/code-frame/-/code-frame-7.29.7.tgz"],
        );
    }

    /// NuGet's flat container is case-sensitive: a mixed-case path
    /// 404s, so both id and version must be lowercased.
    #[test]
    fn m776_nuget_distribution_url_is_lowercased() {
        assert_eq!(
            dist_urls("pkg:nuget/Newtonsoft.Json@13.0.3"),
            vec!["https://api.nuget.org/v3-flatcontainer/newtonsoft.json/13.0.3/newtonsoft.json.13.0.3.nupkg"],
        );
    }

    /// Maven groupId dots become path separators.
    ///
    /// Gated on `maven-jar-nested`, matching the website arm: a
    /// top-level JAR found on disk has unknown provenance, so we
    /// cannot claim it is on Central (see the guard's comment).
    #[test]
    fn m776_maven_distribution_url_group_path() {
        let p = Purl::new("pkg:maven/org.slf4j/slf4j-api@2.0.13").unwrap();
        let mut ann = std::collections::BTreeMap::new();
        waybill_common::types::vocab::set_source_mechanism(&mut ann, waybill_common::types::vocab::SourceMechanism::MavenJarNested);
        let urls: Vec<String> = external_refs_from_purl(&p, None, &ann)
            .into_iter()
            .filter(|r| r.ref_type == "distribution")
            .map(|r| r.url)
            .collect();
        assert_eq!(
            urls,
            vec!["https://repo1.maven.org/maven2/org/slf4j/slf4j-api/2.0.13/slf4j-api-2.0.13.jar"],
        );
    }

    /// FR-010: a top-level maven JAR (no nested discriminator) has
    /// unknown provenance — no Central URL is claimed for it. This
    /// preserves the m009-era decision the website arm already
    /// encodes.
    #[test]
    fn m776_maven_top_level_emits_no_distribution_url() {
        assert!(
            dist_urls("pkg:maven/org.slf4j/slf4j-api@2.0.13").is_empty(),
            "a top-level JAR is not known to come from Maven Central",
        );
    }

    /// FR-010: pypi is deliberately NOT derived. The sdist filename
    /// uses the project's own spelling, which the PURL does not carry
    /// (`typing-extensions` 404s where `typing_extensions` succeeds),
    /// and wheel-only projects publish no sdist at all.
    #[test]
    fn m800_recorded_pypi_url_becomes_a_distribution_ref() {
        // #800. The URL is not derived from the PURL -- it is the value
        // uv.lock recorded, carried on an internal annotation. So the
        // PURL here is deliberately the hyphen-normalized spelling that
        // m776 found 404s when derived, while the URL carries the
        // project's own underscore spelling. That mismatch is the whole
        // point: a derivation cannot produce this, and a lockfile can.
        let p = Purl::new("pkg:pypi/waybill-fixture-pkg@1.2.3").unwrap();
        let mut anns = std::collections::BTreeMap::new();
        anns.insert(
            crate::scan_fs::package_db::pip::uv_lock::ARTIFACT_URL_KEY.to_string(),
            serde_json::Value::String(
                "https://files.pythonhosted.org/packages/ab/cd/waybill_fixture_pkg-1.2.3.tar.gz"
                    .to_string(),
            ),
        );
        let urls: Vec<String> = external_refs_from_purl(&p, None, &anns)
            .into_iter()
            .filter(|r| r.ref_type == "distribution")
            .map(|r| r.url)
            .collect();
        assert_eq!(
            urls,
            vec![
                "https://files.pythonhosted.org/packages/ab/cd/waybill_fixture_pkg-1.2.3.tar.gz"
            ]
        );
    }

    #[test]
    fn m800_carrier_annotation_is_never_serialized() {
        // Principle V: the standards-native `externalReference` is the
        // field that ships. If the carrier also serialized, one URL
        // would appear twice under two names -- and it would need a
        // catalog row plus three parity extractors to be legal, which
        // is the cost this design exists to avoid.
        assert!(
            crate::generate::root_selector::is_internal_emission_key(
                crate::scan_fs::package_db::pip::uv_lock::ARTIFACT_URL_KEY
            ),
            "the artifact-URL carrier must be stripped before emission"
        );
    }

    #[test]
    fn m776_pypi_emits_no_distribution_url() {
        assert!(
            dist_urls("pkg:pypi/typing-extensions@4.12.2").is_empty(),
            "pypi sdist URLs are not PURL-derivable — emitting one would fabricate a dead link",
        );
    }

    /// FR-010: no version means the URL cannot be formed correctly.
    #[test]
    fn m776_versionless_purl_emits_no_distribution_url() {
        assert!(dist_urls("pkg:cargo/serde").is_empty());
        assert!(dist_urls("pkg:npm/lodash").is_empty());
        assert!(dist_urls("pkg:maven/org.slf4j/slf4j-api").is_empty());
    }

    /// FR-010 regression: a PLACEHOLDER version is semantically "no
    /// version". Caught live during T032 — the maven arm emitted
    /// `.../aopalliance/unknown/aopalliance-unknown.jar`, an HTTP 404.
    /// A confidently-wrong URL is worse than an absent one.
    #[test]
    fn m776_placeholder_version_emits_no_distribution_url() {
        for purl in [
            "pkg:maven/aopalliance/aopalliance@unknown",
            "pkg:cargo/serde@unknown",
            "pkg:npm/lodash@NOASSERTION",
            "pkg:nuget/Newtonsoft.Json@latest",
            // #1119: the form twelve readers synthesise.
            "pkg:cargo/serde@0.0.0-unknown",
            "pkg:npm/lodash@0.0.0-unknown",
            "pkg:nuget/Newtonsoft.Json@0.0.0-unknown",
        ] {
            assert!(
                dist_urls(purl).is_empty(),
                "placeholder version in {purl} must not yield a distribution URL",
            );
        }
    }

    /// FR-010 regression: SNAPSHOT versions are never published to
    /// Maven Central. Caught live during T032 —
    /// `com/example/guice-demo/1.0-SNAPSHOT/...` returned HTTP 404.
    #[test]
    fn m776_snapshot_version_emits_no_distribution_url() {
        assert!(
            dist_urls("pkg:maven/com.example/guice-demo@1.0-SNAPSHOT").is_empty(),
            "SNAPSHOT artifacts do not exist on Maven Central",
        );
    }

    /// FR-010 regression: the main module is the project being
    /// scanned, not a registry-fetched dependency. Deriving a public
    /// registry URL for it asserts a publication that did not happen.
    #[test]
    fn m776_main_module_emits_no_distribution_url() {
        let p = Purl::new("pkg:maven/com.example/my-app@1.0.0").unwrap();
        let mut ann = std::collections::BTreeMap::new();
        ann.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        let urls: Vec<_> = external_refs_from_purl(&p, None, &ann)
            .into_iter()
            .filter(|r| r.ref_type == "distribution")
            .collect();
        assert!(urls.is_empty(), "the scanned project is not a registry artifact");
    }

    /// FR-011: the pre-existing registry landing pages survive; the
    /// distribution reference is ADDED alongside, not swapped in.
    #[test]
    fn m776_existing_website_reference_is_preserved() {
        let types = all_types("pkg:cargo/serde@1.0.197");
        assert!(types.contains(&"website".to_string()), "the crates.io landing page must remain");
        assert!(types.contains(&"distribution".to_string()), "the distribution URL is additive");
    }

    /// FR-006 + FR-013: output is deduped and deterministically
    /// ordered before it leaves the function.
    #[test]
    fn m776_output_is_ordered_and_deduped() {
        let a = all_types("pkg:cargo/serde@1.0.197");
        let mut sorted = a.clone();
        sorted.sort();
        assert_eq!(a, sorted, "references must leave the function in sorted order");
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod workspace_member_tagging_759 {
    use super::*;
    use waybill_common::resolution::{
        ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
    };
    use waybill_common::types::purl::Purl;

    /// Tag one synthetic component and return its `waybill:workspace-member`.
    ///
    /// The whole-scan test `t759_binary_tier_components_are_not_workspace_members`
    /// only catches this on a host whose `/bin/ls` is a Rust binary carrying an
    /// ELF `.note.package` section — which Ubuntu's runner image became on
    /// 2026-11-05 and macOS is not. Building the component shape directly
    /// checks the property on every platform.
    fn tag_one(
        tier: Option<&str>,
        evidence_kind: Option<waybill_common::types::vocab::EvidenceKind>,
        source_file: &str,
    ) -> Option<String> {
        let purl = Purl::new("pkg:generic/stub@0.1.0").unwrap();
        let mut c = ResolvedComponent {
            name: purl.name().to_string(),
            version: purl.version().unwrap_or("0.0.0").to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 1.0,
                source_connection_ids: Vec::new(),
                source_file_paths: Vec::new(),
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: Vec::new(),
            concluded_licenses: Vec::new(),
            hashes: Vec::new(),
            supplier: None,
            cpes: Vec::new(),
            advisories: Vec::new(),
            occurrences: Vec::new(),
            lifecycle_scope: None,
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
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
        };
        c.sbom_tier = tier.map(|t| t.parse().unwrap());
        c.evidence_kind = evidence_kind;
        c.evidence.source_file_paths = vec![source_file.to_string()];
        let mut components = vec![c];
        tag_components_with_workspace_member(
            &mut components,
            std::path::Path::new("/scan/root"),
            None,
            ScanMode::Path,
        );
        components[0]
            .extra_annotations
            .get("waybill:workspace-member")
            .and_then(|v| v.as_str())
            .map(str::to_string)
    }

    /// A component read out of a binary is not a workspace member, whatever
    /// its tier.
    ///
    /// `sbom_tier == "analyzed"` was the whole test before, and it is not
    /// enough: an ELF `.note.package` section names a real distro package, so
    /// milestone 129 emits it at `source` tier — correctly, it is not an
    /// inference. But it was still obtained by reading an executable found by
    /// walking, so no workspace manifest declared it and #759's rationale
    /// applies verbatim.
    #[test]
    fn a_component_read_from_a_binary_is_never_a_workspace_member() {
        for &kind in waybill_common::types::vocab::EvidenceKind::ALL.iter().filter(|k| k.is_binary()) {
            for tier in [Some("source"), Some("analyzed"), None] {
                let tagged = tag_one(tier, Some(kind), ".venv/bin/python3");
                assert!(
                    tagged.is_none(),
                    "evidence_kind={kind:?} tier={tier:?} must not be tagged a \
                     workspace member; got {tagged:?}"
                );
            }
        }
    }

    /// The control. Without it the assertion above would pass for a tagger
    /// that tags nothing at all, which is a larger defect than the one fixed.
    #[test]
    fn a_manifest_declared_component_is_still_tagged() {
        assert_eq!(
            tag_one(Some("source"), None, "subproj/requirements.txt").as_deref(),
            Some("[\"subproj\"]"),
            "a component read from a manifest must still carry its workspace"
        );
    }

    /// And the pre-fix behaviour, pinned so the regression is detectable:
    /// tier alone does not distinguish these, so a rule keyed only on
    /// `analyzed` would tag the `source`-tier one.
    #[test]
    fn tier_alone_cannot_distinguish_them() {
        assert_ne!(
            Some("analyzed"),
            Some("source"),
            "the two tiers differ, which is why a rule keyed on `analyzed` \
             alone let the `source`-tier binary component through"
        );
        assert!(super::binary::is_binary_derived(Some(waybill_common::types::vocab::EvidenceKind::ElfNotePackage)));
        assert!(!super::binary::is_binary_derived(None));
        assert!(!super::binary::is_binary_derived(Some(waybill_common::types::vocab::EvidenceKind::PubspecLock)));
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1530_exact_purl_depends_tests {
    use super::resolve_exact_purl_dep;

    #[test]
    fn a_pkg_entry_resolves_exactly_across_purl_types() {
        let emitted: std::collections::HashSet<&str> =
            ["pkg:github/o/r@abc", "pkg:generic/x@1?vcs_url=git%2Bhttps://h/x"].into_iter().collect();
        assert_eq!(resolve_exact_purl_dep("pkg:github/o/r@abc", &emitted), Some("pkg:github/o/r@abc"));
        assert_eq!(
            resolve_exact_purl_dep("pkg:generic/x@1?vcs_url=git%2Bhttps://h/x", &emitted),
            Some("pkg:generic/x@1?vcs_url=git%2Bhttps://h/x"),
        );
    }

    #[test]
    fn a_pkg_entry_matching_nothing_and_a_bare_name_fall_through() {
        let emitted: std::collections::HashSet<&str> = ["pkg:github/o/r@abc"].into_iter().collect();
        assert_eq!(resolve_exact_purl_dep("pkg:github/o/r@other", &emitted), None);
        assert_eq!(resolve_exact_purl_dep("r", &emitted), None, "bare names keep the name lookup");
        assert_eq!(resolve_exact_purl_dep("pkg:github/o/r", &emitted), None, "no prefix or version matching");
    }
}

// Spec 1964 (#2000): a file-level entry is identified by its own hash.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1964_entry_evidence_tests {
    use super::{entry_evidence, entry_technique, package_db::PackageDbEntry, PACKAGE_DB_CONFIDENCE, SYMBOL_EVIDENCE_CONFIDENCE};
    use waybill_common::resolution::ResolutionTechnique::{BinaryAnalysis, HashMatch, PackageDatabase};
    use waybill_common::types::purl::Purl;
    use waybill_common::types::vocab::EvidenceKind;

    const FILE: &str = "pkg:generic/libwaybill-fixture.so?file-sha256=\
        630a5c6c7fefc0f71f2b3d16a24d59a2c5e3dfde475f2ddcedae4bc67d79a682";

    fn entry(purl: &str, kind: Option<EvidenceKind>) -> PackageDbEntry {
        PackageDbEntry {
            purl: Purl::new(purl).unwrap(),
            name: "waybill-fixture".to_string(),
            version: String::new(),
            arch: None,
            source_path: String::new(),
            extra_source_paths: Vec::new(),
            depends: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: kind,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            raw_version: None,
            parent_purl: None,
            npm_role: None,
            co_owned_by: None,
            hashes: Vec::new(),
            sbom_tier: None,
            shade_relocation: None,
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    #[test]
    fn a_file_level_entry_is_hash_match_at_one() {
        assert_eq!(entry_evidence(&entry(FILE, None)), (HashMatch, 1.0));
    }

    #[test]
    fn the_file_hash_decides_before_the_evidence_kind() {
        let e = entry(FILE, Some(EvidenceKind::EmbeddedVersionString));
        assert_eq!(entry_evidence(&e), (HashMatch, 1.0));
    }

    #[test]
    fn other_entries_keep_their_technique_and_confidence() {
        let banner = entry("pkg:generic/waybill-fixture@1.0", Some(EvidenceKind::EmbeddedVersionString));
        assert_eq!(entry_evidence(&banner), (BinaryAnalysis, PACKAGE_DB_CONFIDENCE));
        let record = entry("pkg:cargo/waybill-fixture@1.0", None);
        assert_eq!(entry_evidence(&record), (PackageDatabase, PACKAGE_DB_CONFIDENCE));
        // A hash elsewhere in the package URL is not the file-level marker.
        let other = entry("pkg:generic/waybill-fixture@1.0?checksum=sha256:abc", None);
        assert_eq!(entry_evidence(&other), (PackageDatabase, PACKAGE_DB_CONFIDENCE));
    }

    /// Spec 1966 (FR-002): symbol evidence is `BinaryAnalysis` at 0.8; a
    /// banner stays at 0.85.
    #[test]
    fn s1966_symbol_evidence_is_at_its_own_confidence() {
        let symbols = entry("pkg:generic/waybill-fixture", Some(EvidenceKind::SymbolFingerprint));
        assert_eq!(entry_evidence(&symbols), (BinaryAnalysis, SYMBOL_EVIDENCE_CONFIDENCE));
        assert_eq!(SYMBOL_EVIDENCE_CONFIDENCE, 0.8);
        let banner = entry("pkg:generic/waybill-fixture@1.0", Some(EvidenceKind::EmbeddedVersionString));
        assert_eq!(entry_evidence(&banner), (BinaryAnalysis, PACKAGE_DB_CONFIDENCE));
    }

    #[test]
    fn the_census_reports_the_technique_the_component_gets() {
        for e in [
            entry(FILE, None),
            entry(FILE, Some(EvidenceKind::EmbeddedVersionString)),
            entry("pkg:generic/waybill-fixture@1.0", Some(EvidenceKind::EmbeddedVersionString)),
            entry("pkg:cargo/waybill-fixture@1.0", None),
        ] {
            assert_eq!(entry_technique(&e), entry_evidence(&e).0, "{}", e.purl.as_str());
        }
    }
}

// Spec 1954: the source mechanism is written only through its setter.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod source_mechanism_guard;

// Spec 1955: every `waybill:` key is listed or catalogued, where it sits.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod annotation_key_audit;
