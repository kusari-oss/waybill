//! Generic (non-Go) binary SBOM reader — ELF in v1; Mach-O / PE
//! follow in later milestone-004 turns. Milestone 004 US2.
//!
//! Per-binary outputs (one file scanned → multiple `PackageDbEntry`
//! rows):
//! - One **file-level** binary component (`type=file`, carries
//!   `binary-class`, `binary-stripped`, `linkage-kind`).
//! - One **linkage-evidence** component per unique soname (deduped
//!   globally by PURL across the scan — see `linkage.rs`).
//! - One **ELF-note-package** component per binary that carries a
//!   `.note.package` section (source-tier, authoritative).
//!
//! Not yet emitted in this turn: embedded-version-string components
//! (T030), UPX packer detection (T031), Mach-O (T028/T034), PE
//! (T029/T035/T036). The `linkage::dedup_globally` pass runs at the
//! end of `read()` so cross-binary dedup happens before results leave
//! this module.

pub mod cargo_auditable;
pub(crate) mod device_code;
pub mod elf;
pub(crate) mod fingerprints;
pub(crate) mod source_binding;
pub mod jdk_collapse;
pub mod linkage;
pub mod macho;
pub mod packer; // stub
pub mod pe;
pub mod python_collapse;
pub mod role;
pub mod symbol_fingerprint;
pub(crate) mod bundled_fingerprints;
pub(crate) mod owned;
pub mod version_strings;

use std::path::Path;


use super::package_db::PackageDbEntry;

mod discover;
pub use discover::TestInputs;
/// Spec 1534 (#1532): absolute source paths embedded in a binary.
pub(crate) mod embedded_paths;
pub(crate) mod file_names;
pub(crate) mod test_runner;
pub(crate) mod static_lib;
/// Spec 1533 FR-012: the directory names #1524 skips in a directory scan.
pub(crate) use discover::TEST_INPUT_DIRS;
/// Milestone 1378 (#1396) — the two embedded-build-information readers, for a
/// caller that wants a binary's contents and not a scan of its directory.
pub(crate) mod embedded;
mod entry;
/// Spec 1712: one read, both digests, for every site that hashes a file
/// component (file tier, artifact walker, pants shell scripts too).
pub(crate) use entry::digest_file;
mod predicates;
mod scan;
/// Spec 1714 (FR-015): the reader probe, a measurement aid run by hand.
#[cfg(test)]
mod probe_1714;
#[cfg(test)]
mod probe_1715;

/// Every `evidence_kind` a binary reader attaches to a component.
///
/// A component carrying one of these was produced by **reading an executable
/// found by walking the tree**, not by reading a manifest a workspace
/// declares. Milestone 176's workspace tagger (#759) needs that distinction
/// and cannot get it from `sbom_tier`: most of these entries are `analyzed`,
/// but `elf-note-package` is `source`, because a distro package identified
/// from an ELF `.note.package` section is a real package rather than an
/// inferred one.
///
/// That gap was live, and it reached CI. Ubuntu's runner image replaced
/// `/bin/ls` with rust-coreutils, whose binary carries a `.note.package`
/// section, so a `source`-tier component appeared for an executable sitting
/// in a scanned directory — and the tagger, skipping only `analyzed`, took
/// that executable's directory as a declared workspace. A virtualenv's `bin/`
/// reported itself as a workspace, which is exactly the output #759 fixed.
pub(crate) const BINARY_EVIDENCE_KINDS: &[&str] = &[
    "cargo-auditable",
    "dynamic-linkage",
    "elf-note-package",
    // Spec 1534 (#1532): a bundled tree named by embedded source paths.
    "embedded-source-path",
    "embedded-version-string",
    "jdk-runtime-collapsed",
    "python-stdlib-collapsed",
    "symbol-fingerprint",
];

/// Every `confidence` a binary reader attaches to a component.
///
/// `heuristic` for components inferred from a binary's contents; `high` for
/// cargo-auditable's embedded dependency list, which the toolchain wrote
/// rather than waybill inferring it. The CycloneDX builder asserts against
/// this list, so it must track what the readers produce (#1399).
pub(crate) const BINARY_CONFIDENCE_VALUES: &[&str] = &["heuristic", "high"];

/// Spec 1648 (#1668, FR-006): the identity technique of each kind in
/// [`BINARY_EVIDENCE_KINDS`], decided by CycloneDX 1.6's definitions
/// (`bom-1.6.xsd`, `evidenceTechnique`):
///
/// - `binary-analysis`, "examines a compiled binary through reverse
///   engineering": a banner, exported symbols, a library the binary imports,
///   source paths compiled into it.
/// - `manifest-analysis` (`PackageDatabase`), "examines a package management
///   system": the manifests a toolchain writes into the binary
///   (cargo-auditable, an ELF package note). The two collapse kinds identify
///   a runtime by its files' paths and keep this technique too; whether
///   CycloneDX's `filename` fits them better is a follow-up.
///
/// `None` for a kind no binary reader emits. Every listed kind has a
/// decision (`s1648_every_binary_kind_has_a_technique`), and the drift test
/// below keeps the list complete, so a new kind cannot be added without one.
pub(crate) fn binary_kind_technique(kind: &str) -> Option<waybill_common::resolution::ResolutionTechnique> {
    use waybill_common::resolution::ResolutionTechnique::{BinaryAnalysis, PackageDatabase};
    match kind {
        "embedded-version-string" | "symbol-fingerprint" | "dynamic-linkage" | "embedded-source-path" => {
            Some(BinaryAnalysis)
        }
        "cargo-auditable" | "elf-note-package" | "jdk-runtime-collapsed" | "python-stdlib-collapsed" => {
            Some(PackageDatabase)
        }
        _ => None,
    }
}

/// Whether a component was produced by reading a binary found by walking.
pub(crate) fn is_binary_derived(evidence_kind: Option<&str>) -> bool {
    evidence_kind.is_some_and(|k| BINARY_EVIDENCE_KINDS.contains(&k))
}

#[cfg(test)]
mod binary_evidence_kind_drift {
    use super::{BINARY_CONFIDENCE_VALUES, BINARY_EVIDENCE_KINDS};

    const SOURCES: &[(&str, &str)] = &[
        ("entry.rs", include_str!("entry.rs")),
        ("linkage.rs", include_str!("linkage.rs")),
        ("jdk_collapse.rs", include_str!("jdk_collapse.rs")),
        ("python_collapse.rs", include_str!("python_collapse.rs")),
    ];

    /// `<file>: <value>` for each `<field>: Some("<value>")` literal in
    /// `SOURCES` whose value is not in `listed`.
    fn unlisted(field: &str, listed: &[&str]) -> Vec<String> {
        let needle = format!("{field}: Some(\"");
        let mut missing = Vec::new();
        for (name, src) in SOURCES {
            for (i, _) in src.match_indices(needle.as_str()) {
                let rest = &src[i + needle.len()..];
                let Some(end) = rest.find('"') else { continue };
                let value = &rest[..end];
                if !listed.contains(&value) {
                    missing.push(format!("{name}: {value}"));
                }
            }
        }
        missing
    }

    /// Every `evidence_kind` literal in this module must be listed above.
    ///
    /// A hand-maintained list of strings that other files produce is exactly
    /// the shape that falls out of date — and when it does the symptom is a
    /// workspace appearing where none exists, which is hard to trace back to
    /// a missing array entry. So the list is checked against the source that
    /// produces the values rather than trusted.
    #[test]
    fn every_evidence_kind_in_this_module_is_listed() {
        let missing = unlisted("evidence_kind", BINARY_EVIDENCE_KINDS);
        assert!(
            missing.is_empty(),
            "evidence kinds produced but not listed in BINARY_EVIDENCE_KINDS, so \
             the #759 workspace tagger would treat their components as \
             manifest-declared: {missing:?}"
        );
    }

    /// Every `confidence` literal in this module must be listed above. The
    /// CycloneDX builder asserts against that list, so an unlisted value
    /// panics debug builds — the second half of #1399.
    #[test]
    fn every_confidence_in_this_module_is_listed() {
        let missing = unlisted("confidence", BINARY_CONFIDENCE_VALUES);
        assert!(
            missing.is_empty(),
            "confidence values produced but not listed in \
             BINARY_CONFIDENCE_VALUES, so CycloneDX emission rejects them: \
             {missing:?}"
        );
    }

    /// Spec 1648 FR-006: every listed kind has a technique decision.
    #[test]
    fn s1648_every_binary_kind_has_a_technique() {
        let missing: Vec<&str> =
            BINARY_EVIDENCE_KINDS.iter().copied().filter(|k| super::binary_kind_technique(k).is_none()).collect();
        assert!(missing.is_empty(), "binary evidence kinds with no technique decision: {missing:?}");
    }

    /// Spec 1648 FR-002, FR-003: each kind's decision.
    #[test]
    fn s1648_each_kind_has_its_decided_technique() {
        use waybill_common::resolution::ResolutionTechnique::{BinaryAnalysis, PackageDatabase};
        for k in ["embedded-version-string", "symbol-fingerprint", "dynamic-linkage", "embedded-source-path"] {
            assert_eq!(super::binary_kind_technique(k), Some(BinaryAnalysis), "{k}");
        }
        for k in ["cargo-auditable", "elf-note-package", "jdk-runtime-collapsed", "python-stdlib-collapsed"] {
            assert_eq!(super::binary_kind_technique(k), Some(PackageDatabase), "{k}");
        }
        assert_eq!(super::binary_kind_technique("requirements-txt"), None);
        assert_eq!(super::binary_kind_technique(""), None);
    }

    /// The control: the scan really does find literals, so an empty result
    /// cannot pass for agreement.
    #[test]
    fn the_drift_scan_actually_finds_something() {
        let src = include_str!("entry.rs");
        let kinds = src.matches("evidence_kind: Some(\"").count();
        let confidences = src.matches("confidence: Some(\"").count();
        assert!(kinds >= 3, "expected several evidence_kind literals in entry.rs, found {kinds}");
        assert!(
            confidences >= 3,
            "expected several confidence literals in entry.rs, found {confidences}"
        );
    }
}

// ---------------------------------------------------------------------
// Spec 1699 (#1483 slice 3c-2): the binary tier as a cataloger
// ---------------------------------------------------------------------

use crate::scan_fs::catalog::facts::{FactDecl, Rule};

/// The binaries a Python package's `RECORD` owns, for [`owned::attach`].
pub(crate) static OWNED: FactDecl<Vec<owned::OwnedBinary>> =
    FactDecl { id: "binary-owned", rule: Rule::KeepFirst, to_json: None };
/// The archives the tier's walk found, for the archive descent.
pub(crate) static ARCHIVES: FactDecl<crate::scan_fs::archive::ArchiveFindings> =
    FactDecl { id: "binary-archives", rule: Rule::KeepFirst, to_json: None };
/// What binaries' embedded source paths showed, by binary.
pub(crate) static EMBEDDED_FINDINGS: FactDecl<std::collections::BTreeMap<String, embedded_paths::EmbeddedPathFinding>> =
    FactDecl { id: "binary-embedded-findings", rule: Rule::KeepFirst, to_json: None };
/// The test-input binaries not reported, and what the tier decided the
/// tree is.
pub(crate) static TEST_INPUTS: FactDecl<TestInputsOutcome> =
    FactDecl { id: "binary-test-inputs", rule: Rule::KeepFirst, to_json: None };

/// What the tier decided about test inputs.
#[derive(Debug, Clone)]
pub(crate) struct TestInputsOutcome {
    /// Root-relative paths of the binaries under test-input directories
    /// that were not reported (#1524).
    pub(crate) skipped: Vec<std::path::PathBuf>,
    /// Spec 1533 FR-015: whether the tree is an installed system. The
    /// test-scope pass needs it after the tier has run.
    pub(crate) installed_tree: crate::scan_fs::test_scope::InstalledTree,
}

/// Everything the binary tier produced, as `read_all` hands it back: its
/// entries apart from the package readers' entries, and its four facts.
/// All empty when the cataloger list has no binary tier, or the tier did
/// not run (`--no-binary-scan=all`).
#[derive(Debug, Default)]
pub struct TierResult {
    pub(crate) entries: Vec<PackageDbEntry>,
    pub(crate) owned: Vec<owned::OwnedBinary>,
    pub(crate) archives: crate::scan_fs::archive::ArchiveFindings,
    pub(crate) embedded_findings: std::collections::BTreeMap<String, embedded_paths::EmbeddedPathFinding>,
    /// `None` when the tier did not run.
    pub(crate) test_inputs: Option<TestInputsOutcome>,
}

/// Whether the tree is an installed system (spec 1533 FR-015): an image,
/// or a directory holding an installed library no OS package owns, or one
/// in which an OS package database claimed files.
pub(crate) fn installed_tree(
    scan_mode: crate::scan_fs::ScanMode,
    records: &crate::scan_fs::package_db::installed_lib::Phase1,
    root: &Path,
    os_claims: &crate::scan_fs::package_db::installed_lib::resolve::OsClaims<'_>,
) -> crate::scan_fs::test_scope::InstalledTree {
    use crate::scan_fs::package_db::installed_lib::resolve;
    use crate::scan_fs::test_scope::InstalledTree;
    if scan_mode == crate::scan_fs::ScanMode::Image {
        return InstalledTree::Image;
    }
    if !os_claims.paths.is_empty() || resolve::has_installed_record(records, root, os_claims) {
        InstalledTree::Recognised
    } else {
        InstalledTree::NotRecognised
    }
}

/// The binary tier: what compiled files in the tree say about themselves.
///
/// It runs after every package reader, because what it reports depends on
/// what they found: which files an installed package owns, which files a
/// Python `RECORD` lists, and which C libraries are installed in the tree.
/// It walks the tree itself. Under `--no-binary-scan=all` it is not
/// registered and does not run (`package_db::build_pilot_registry`).
pub(crate) struct BinaryTierCataloger;

impl crate::scan_fs::catalog::Cataloger for BinaryTierCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("generic"), Tier("analyzed"), Evidence("binary")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        crate::scan_fs::walk_registry::ReaderId::BINARY_TIER
    }

    // `covers()` is the default, empty: the tier is recorded only as
    // having run without a claiming reader's claims, and the ecosystems
    // that loses are the lost reader's.

    fn reads_claims(&self) -> bool {
        true
    }

    fn inputs(&self) -> &'static [crate::scan_fs::catalog::inputs::InputDecl] {
        use crate::scan_fs::catalog::inputs::InputDecl;
        use crate::scan_fs::walk_registry::ReaderId;
        &[
            InputDecl { producer: ReaderId::PIP, fact: "pip-record-owners" },
            InputDecl { producer: ReaderId::INSTALLED_LIB, fact: "installed-lib-records" },
            InputDecl { producer: ReaderId::THEROCK, fact: "therock-submodule-paths" },
        ]
    }

    fn registration(
        &self,
        _ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<crate::scan_fs::walk_registry::ReaderRegistration> {
        Ok(crate::scan_fs::walk_registry::ReaderRegistration::no_walk(self.id()))
    }

    fn finalize(
        &self,
        ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
        _registration: &crate::scan_fs::walk_registry::ReaderRegistration,
    ) -> Result<crate::scan_fs::catalog::CatalogOutput, crate::scan_fs::catalog::CatalogError> {
        use crate::scan_fs::catalog::inputs::Input;
        use crate::scan_fs::package_db::{installed_lib, pip};
        // A producer that contributed nothing, or was lost, is the empty
        // value: what the tier was given before in the same case.
        let no_owners = pip::RecordOwners::default();
        let record_owners = match ctx.inputs.get(&pip::RECORD_OWNERS) {
            Input::Present(owners) => owners,
            Input::NotProduced | Input::Unavailable => &no_owners,
        };
        let no_records = installed_lib::Phase1::default();
        let records = match ctx.inputs.get(&installed_lib::RECORDS) {
            Input::Present(records) => records,
            Input::NotProduced | Input::Unavailable => &no_records,
        };
        let os = installed_lib::resolve::OsClaims {
            paths: &ctx.os_claims.paths,
            #[cfg(unix)]
            inodes: &ctx.os_claims.inodes,
        };
        let installed_tree = installed_tree(ctx.scan_mode, records, ctx.root, &os);
        // Spec 1541 (#1593): #1524's skip is decided per binary. An image
        // or a tree an OS package database claims files in is an installed
        // system, and keeps every binary. Otherwise a test-input binary is
        // kept only under an installed library's own prefix.
        let skip_test_inputs = installed_tree != crate::scan_fs::test_scope::InstalledTree::Image
            && ctx.os_claims.paths.is_empty()
            && !ctx.include_test_binaries;
        let installed_prefixes = installed_lib::resolve::installed_prefixes(records, ctx.root, &os);
        // Spec 1534 (#1532, research R5): the versioned package names the
        // binary scan matches embedded source paths against.
        let embedded_names = installed_lib::resolve::versioned_names(records, ctx.root, &os);
        // Spec 1705 FR-008: TheRock's submodule paths, matched too.
        let no_submodules = std::collections::BTreeSet::new();
        let submodule_paths = match ctx.inputs.get(&crate::scan_fs::package_db::therock::SUBMODULE_PATHS) {
            Input::Present(paths) => paths,
            Input::NotProduced | Input::Unavailable => &no_submodules,
        };
        let mut skipped: Vec<std::path::PathBuf> = Vec::new();
        let mut findings = std::collections::BTreeMap::new();
        let (entries, owned_binaries, archives) = read(
            ctx.root,
            &ctx.claims.paths,
            #[cfg(unix)]
            &ctx.claims.inodes,
            record_owners,
            ctx.exclude_set,
            ctx.no_binary_scan,
            skip_test_inputs.then_some(TestInputs { skipped: &mut skipped, installed_prefixes: &installed_prefixes }),
            Some(embedded_paths::EmbeddedPathsCtx {
                lookup: embedded_paths::Lookup { names: &embedded_names, submodules: submodule_paths },
                findings: &mut findings,
            }),
        );
        Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(entries)
            .with_fact(&OWNED, owned_binaries)
            .with_fact(&ARCHIVES, archives)
            .with_fact(&EMBEDDED_FINDINGS, findings)
            .with_fact(&TEST_INPUTS, TestInputsOutcome { skipped, installed_tree }))
    }
}

use discover::discover_binaries;

/// #1524 (C223): how many binaries a directory scan did not read because
/// they sit under a test-input directory. Document scope; absent at zero.
pub(crate) const ANN_BINARY_SCAN_SKIPPED_TEST_INPUTS: &str =
    "waybill:binary-scan-skipped-test-inputs";
use entry::{
    cargo_auditable_packages_to_entries, make_file_level_component_hashed, note_package_to_entry,
    symbol_match_to_entry, v2_match_to_entry, version_match_to_entry,
};
use predicates::{
    detect_rootfs_kind, has_rpmdb_at, is_host_system_path, is_os_managed_directory, RootfsKind,
};
use scan::{is_go_binary, scan_binary};

/// Check whether the walker's discovered path is covered by a claim
/// recorded by any installed-package-db reader.
///
/// Three independent matching layers, checked in order of cheapness:
/// 1. **Raw path match** — works on plain (non-usrmerge) rootfs
/// 2. **Canonical path match** — handles directory-level symlinks
///    (`/bin → usr/bin` in Debian usrmerge)
/// 3. **(device, inode) match** — handles hard links, final-component
///    symlinks, and canonicalize output-form differences
///
/// Layer 3 is the robust invariant: if walker path and any claim
/// point to the same physical file, their `(dev, ino)` match
/// regardless of how the path was constructed.
///
/// All three layers degrade to "not claimed" on `stat`/canonicalize
/// failure. Safe default: worst case a redundant `pkg:generic/`
/// component emits, matching pre-fix behaviour.
pub(crate) fn is_path_claimed(
    walker_path: &std::path::Path,
    claimed: &std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
) -> bool {
    // Layer 1: raw form — matches plain directory layouts.
    if claimed.contains(walker_path) {
        return true;
    }
    // Layer 2: canonical form — resolves symlinks on usrmerged rootfs.
    if let Ok(canonical) = std::fs::canonicalize(walker_path) {
        if claimed.contains(&canonical) {
            return true;
        }
    }
    // Layer 3: (device, inode) — handles hard links + any path-form
    // quirk canonicalize didn't normalise to the stored form.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(meta) = std::fs::metadata(walker_path) {
            if claimed_inodes.contains(&(meta.dev(), meta.ino())) {
                return true;
            }
        }
    }
    false
}

/// Recursively scan `rootfs` for ELF / Mach-O / PE binaries, emit
/// file-level + linkage-evidence + ELF-note-package components, and
/// dedupe linkage evidence globally by PURL.
///
/// `claimed_paths` — files owned by an installed-package reader
/// (dpkg `.list`, apk `R:` lines, pip `RECORD`). Binaries whose paths
/// appear in this set skip their file-level + linkage emissions (the
/// owning package already accounts for them). `.note.package` +
/// embedded-version-string emissions remain unconditional — those
/// surface signals the package db can't produce (distro self-ID,
/// static TLS-library versions).
///
/// `test_inputs` — #1524. `Some` skips binaries under test-input
/// directories and records their root-relative paths there; see
/// `discover::discover_binaries`.
///
/// `record_owners` — spec 1536 (#1567): files a Python package's `RECORD`
/// lists. A binary only a `RECORD` claims is analysed like an unclaimed one,
/// its identifications nest under it, and it is returned as an
/// [`owned::OwnedBinary`] for [`owned::attach`] to place under its package.
#[allow(clippy::too_many_arguments)]
pub fn read(
    rootfs: &Path,
    claimed_paths: &std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
    record_owners: &crate::scan_fs::package_db::pip::RecordOwners,
    exclude_set: &crate::scan_fs::package_db::exclude_path::ExclusionSet,
    no_binary_scan_mode: Option<crate::cli::scan_cmd::BinaryScanMode>,
    test_inputs: Option<discover::TestInputs<'_>>,
    mut embedded: Option<embedded_paths::EmbeddedPathsCtx<'_>>,
) -> (Vec<PackageDbEntry>, Vec<owned::OwnedBinary>, crate::scan_fs::archive::ArchiveFindings) {
    // Issue #775 — `--no-binary-scan=all` skips the entire binary-scanning
    // tier. On a large source tree (mongo: 886 MB, 55k files), the
    // per-file magic-byte probe + `object::read::File::parse` cost adds
    // up to 5-10 seconds even when only a handful of files are actually
    // binaries. Operators who don't need `pkg:golang/*` BuildInfo
    // attribution, ELF/Mach-O/PE role tagging, or embedded-linkage
    // provenance opt out via this mode. The document-scope
    // `waybill:binary-scan-suppressed=all` annotation (emitted by the
    // caller in scan_cmd) tells downstream consumers the tier was
    // suppressed. `--no-binary-scan=go` continues to skip only the
    // go_binary BuildInfo probing branch (unchanged m665 semantics).
    if matches!(
        no_binary_scan_mode,
        Some(crate::cli::scan_cmd::BinaryScanMode::All)
    ) {
        tracing::info!(
            rootfs = %rootfs.display(),
            "binary-scan tier skipped via --no-binary-scan=all (issue #775)"
        );
        return (Vec::new(), Vec::new(), Default::default());
    }

    let mut out = Vec::new();
    let mut owned_out: Vec<owned::OwnedBinary> = Vec::new();
    let mut linkage_agg = linkage::LinkageAggregator::new();
    // Spec 1681: (needing binary, soname) pairs that resolved to a binary in
    // the tree, applied after the loop once every target's PURL is known.
    let mut resolved_links: Vec<ResolvedLink> = Vec::new();
    // Spec 1709 (#1915): pairs the standard directories and RUNPATH
    // missed, resolved after the walk by `DT_SONAME`.
    let mut by_soname: Vec<ResolvedLink> = Vec::new();
    let mut soname_index = linkage::SonameIndex::default();
    let mut python_collapser = python_collapse::PythonStdlibCollapser::default();
    let mut jdk_collapser = jdk_collapse::JdkCollapser::default();
    let rootfs_kind = detect_rootfs_kind(rootfs);
    let has_rpmdb = has_rpmdb_at(rootfs);
    // Conformance bug 1 fix: the ELF-note-package PURL builder needs
    // the scan's OS context to fall back on when the note itself
    // doesn't carry a `distro` string. Read once per scan.
    let os_release_id = crate::scan_fs::os_release::read_id_from_rootfs(rootfs);
    let os_release_version_id =
        crate::scan_fs::os_release::read_version_id_from_rootfs(rootfs);
    // v5 Phase A diagnostic: when WAYBILL_WALKER_DEBUG=1 is set, every
    // filter decision emits a single line to stderr. Used to identify
    // which binaries get dropped by which rule (regression-diagnosis
    // workflow on real fixtures). Gated to zero cost when unset.
    let walker_debug = std::env::var_os("WAYBILL_WALKER_DEBUG").is_some();

    // Milestone 108 — load the external fingerprint corpus exactly
    // once per scan when the operator opted in via `--fingerprints-corpus`
    // (the clap derive sets `WAYBILL_FINGERPRINTS_CORPUS=1`; the offline
    // signal rides the existing `WAYBILL_OFFLINE` env var set in
    // main.rs). The bundled fallback path is the no-op default and
    // costs nothing — the per-binary loop calls the legacy `scan()`
    // wrapper which preserves SC-003 byte-identity. Hoisted out of the
    // loop so cache I/O (or the one-shot fetch) doesn't repeat per
    // binary.
    let fingerprints_opts = fingerprints::LoadOptions::from_env();
    let external_corpus = if fingerprints_opts.external_enabled {
        Some(fingerprints::load_corpus(fingerprints_opts.clone()))
    } else {
        None
    };

    // Milestone 110 Phase 5-Slim PR 3 — dispatch v2 record loading
    // through the multi-source orchestrator. Behavior matrix:
    //
    //   - No `--fingerprints-source` configured: orchestrator runs
    //     with `[milestone_108_default]` as the only source. This is
    //     functionally identical to the milestone-108 single-source
    //     path (cache-hit short-circuits the re-fetch); byte-identity
    //     goldens are preserved.
    //   - One or more `--fingerprints-source` configured: orchestrator
    //     fetches each source in turn (default + extras, minus the
    //     default if `--fingerprints-source-no-default` is set),
    //     keeps records grouped per source so the matcher stamps the
    //     right `source_id` on each `MatchResult`.
    //
    // FR-007 / FR-008 / FR-012a remain deferred per the slim slice.
    let v2_records_by_source: Vec<(fingerprints::source_config::CorpusSourceId, Vec<fingerprints::record::CorpusRecordV2>)> =
        if external_corpus.is_some() {
            let sources = fingerprints_opts.sources.materialize();
            let result = fingerprints::multi_source::fetch_and_load_multi_source(
                &sources,
                fingerprints_opts.offline,
                fingerprints_opts.sha_override,
            );
            result
                .per_source
                .into_iter()
                .filter(|s| !s.records.is_empty())
                .map(|s| (s.source_id, s.records))
                .collect()
        } else {
            Vec::new()
        };

    // Milestone 109 — build the source-tier attribution registry exactly
    // once per scan when the operator opted in via `--fingerprints-corpus`.
    // The registry maps (library_name_lc, scope_path) → cmake build-dir
    // observation; the per-binary matcher loop rewrites fingerprint-
    // match PURLs from `pkg:generic/<library>` to the source-tier PURL
    // when the binary lives under a cmake project that declared the
    // library via `FetchContent_Declare`. Empty registry (no cmake
    // projects in the scan root) is the no-op fallback — matcher
    // behavior is byte-identical to milestone 108 in that case.
    //
    // The cmake reader is re-invoked here because `binary::read()`
    // doesn't otherwise see the source-tier declarations from the
    // package_db layer. Cost: microseconds (regex + line iteration on
    // CMakeLists.txt files at depth 1 + Modules/ + third_party/).
    let attribution_registry = if external_corpus.is_some() {
        let cmake_decls = crate::scan_fs::package_db::cmake::read(rootfs, false, exclude_set);
        source_binding::build_attribution_registry(rootfs, &cmake_decls)
    } else {
        source_binding::BuildAttributionRegistry::from_observations(Vec::new())
    };

    // #1611 follow-up: where the binary tier's time goes, one INFO line per
    // scan. Wall time per stage, summed over binaries.
    let mut timing = TierTiming::default();
    let t_discover = std::time::Instant::now();
    let mut discovered = discover_binaries(rootfs, claimed_paths, exclude_set, test_inputs);
    // Spec 1681: links to a binary under the root, by the target's path.
    let aliases = discovered.aliases;
    let candidates = discovered.paths;
    // Spec 1715: a binary's strings count as file names only when a file of
    // that name is in the tree.
    let tree_names = std::mem::take(&mut discovered.tree_names);
    // Spec 1683: every archive the walk found that no package owns is a
    // file component with its hash; the candidates go to the archive pass.
    let mut archive_findings = crate::scan_fs::archive::ArchiveFindings::default();
    archive_findings.counters.test_input_skipped = discovered.archives_test_input_skipped;
    for candidate in discovered.archives {
        let claimed = is_path_claimed(
            &candidate.path,
            claimed_paths,
            #[cfg(unix)]
            claimed_inodes,
        ) || (rootfs_kind == RootfsKind::Linux && has_rpmdb && is_os_managed_directory(rootfs, &candidate.path));
        if claimed {
            continue;
        }
        match entry::digest_file(&candidate.path) {
            Ok(digests) => {
                archive_findings.components.push(entry::make_archive_component(&candidate.path, &digests));
                archive_findings.candidates.push(candidate);
            }
            Err(e) => tracing::warn!(path = %candidate.path.display(), error = %e, "archive unreadable; not reported"),
        }
    }
    archive_findings.counters.seen = archive_findings.candidates.len();
    // Spec 1709 (#1916): every static library no package owns is a file
    // component with its hash. It is not opened (#1534); links to it are
    // its other paths, as for a binary.
    // Spec 1709 (#1917): (directory, SHA-256) -> the index in `out` of the
    // file-level component its first copy emitted. Every path list below is
    // in path order, so the first copy is the lexically smallest.
    let mut first_copy = CopyFold::default();
    timing.static_libraries_test_input_skipped = discovered.static_libraries_test_input_skipped;
    let unclaimed: Vec<std::path::PathBuf> = discovered
        .static_libraries
        .iter()
        .filter(|path| {
            !(is_path_claimed(
                path,
                claimed_paths,
                #[cfg(unix)]
                claimed_inodes,
            ) || (rootfs_kind == RootfsKind::Linux && has_rpmdb && is_os_managed_directory(rootfs, path)))
        })
        .cloned()
        .collect();
    // Hashed in parallel: the ROCm SDK's 822 static libraries are 4.26 GiB,
    // 9.5 s hashed serially (measured, T016).
    // Spec 1710 (research R3, R4): the same worker reads each library's
    // members' read-only string sections for source paths, when the
    // embedded-paths context exists.
    let hashes = hash_files(&unclaimed, embedded.as_ref().map(|ctx| ctx.lookup));
    for (path, (hashed, finding)) in unclaimed.iter().zip(hashes) {
        match hashed {
            Ok(digests) => {
                let sha256 = &digests.sha256;
                // A folded copy's bytes are the first copy's, and so is its
                // finding: it adds nothing.
                if first_copy.fold(&mut out, path, sha256, &aliases) {
                    timing.copies_folded += 1;
                    continue;
                }
                let mut c = entry::make_static_library_component(path, &digests);
                c.extra_source_paths =
                    aliases.get(path).into_iter().flatten().map(|p| p.to_string_lossy().into_owned()).collect();
                let parent_bom_ref = c.purl.as_str().to_string();
                out.push(c);
                first_copy.remember(path, sha256, out.len() - 1);
                timing.static_libraries += 1;
                // Spec 1710 (clarification Q2): spec 1534's rules, as for a
                // binary: bundled trees nested under the library, and the
                // finding for record and submodule attribution.
                if let (Some(ctx), Some(finding)) = (embedded.as_mut(), finding) {
                    for (name, dirs) in &finding.bundled_components() {
                        if let Some(entry) = entry::bundled_tree_to_entry(name, dirs, path, &parent_bom_ref) {
                            out.push(entry);
                        }
                    }
                    if finding.has_paths || !finding.bundled_excluded.is_empty() {
                        ctx.findings.insert(path.to_string_lossy().into_owned(), finding);
                    }
                }
            }
            Err(e) => tracing::warn!(path = %path.display(), error = %e, "static library unreadable; not reported"),
        }
    }
    timing.aliases_folded = aliases.values().map(|s| s.len()).sum();
    // Spec 1681: every discovered binary and every link to one, by its
    // reported path, to the path of the file it is.
    let in_tree: std::collections::BTreeMap<std::path::PathBuf, std::path::PathBuf> = candidates
        .iter()
        .map(|p| (p.clone(), p.clone()))
        .chain(aliases.iter().flat_map(|(t, links)| links.iter().map(move |l| (l.clone(), t.clone()))))
        .collect();
    timing.discover = t_discover.elapsed();
    timing.candidates = candidates.len();
    let t_loop = std::time::Instant::now();
    let mut eligible: Vec<std::path::PathBuf> = candidates
        .into_iter()
        .filter(|path| {
            // Size bounds via metadata BEFORE the full-file read. A
            // multi-GB file that exceeds MAX_BINARY_SIZE_BYTES used to be
            // slurped into memory in its entirety just to be rejected by
            // the bounds check below.
            let file_len = match std::fs::metadata(path) {
                Ok(m) => m.len(),
                Err(_) => {
                    if walker_debug {
                        eprintln!("WALKER {}: DROPPED reason=read-error", path.display());
                    }
                    return false;
                }
            };
            if !(elf::MIN_BINARY_SIZE_BYTES..=elf::MAX_BINARY_SIZE_BYTES).contains(&file_len) {
                if walker_debug {
                    eprintln!(
                        "WALKER {}: DROPPED reason=size-out-of-bounds bytes={}",
                        path.display(),
                        file_len
                    );
                }
                return false;
            }

            // Early build-intermediate gate. `.o` / `.a` files used to be
            // fully read AND fully introspected by `scan_binary` before
            // the post-scan build-intermediate check threw the result
            // away — on a Rust `target/` directory that meant reading +
            // parsing hundreds of thousands of Mach-O objects (tens of
            // GB) for nothing.
            //
            // Drop them here, BEFORE the read, with one carve-out: paths
            // that could route into a cpython/openjdk umbrella fall
            // through to the unchanged full pipeline, so collapse side
            // effects keep firing only after a successful binary parse
            // (exactly the pre-gate ordering). Every other `.o`/`.a`
            // outcome in the old pipeline — parse failure, format
            // mismatch, claimed path, rpm-dir heuristic, the
            // build-intermediate drop itself — ended in a side-effect-free
            // skip, so dropping unconditionally is observably identical.
            // Spec 1709: a real `ar` file never reaches here; it is a static
            // library (`discover.rs`). Only a binary named `.o` or `.a` does.
            let is_o_or_a_extension = matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("o") | Some("a")
            );
            if is_o_or_a_extension
                && !python_collapser.would_collapse(path, rootfs)
                && !jdk_collapser.would_collapse(path, rootfs)
            {
                if walker_debug {
                    eprintln!(
                        "WALKER {}: DROPPED reason=build-intermediate ext={:?}",
                        path.display(),
                        path.extension().and_then(|e| e.to_str())
                    );
                }
                return false;
            }

            true
        })
        .collect();
    // Spec 1709 (#1917): the walk's order is unspecified; in path order,
    // the first of a set of identical copies is the lexically smallest,
    // which keeps the copy fold below deterministic.
    eligible.sort();
    let names = embedded.as_ref().map(|ctx| ctx.lookup);
    for chunk in eligible.chunks(PREPARE_CHUNK) {
        let t = std::time::Instant::now();
        let prepared = prepare_chunk(chunk, names);
        timing.prepare_wall += t.elapsed();
        for (path, prep) in chunk.iter().zip(prepared) {
        let path = path.clone();
        let Some(mut prep) = prep else {
            if walker_debug {
                eprintln!("WALKER {}: DROPPED reason=read-error", path.display());
            }
            continue;
        };
        timing.add(&prep);
        // Spec 1682: a bitcode file or an offload bundle. It has no host
        // linkage and no secondary evidence; claimed paths are skipped as
        // for any binary.
        if let Some(found) = prep.device_file.take() {
            let claimed = is_path_claimed(
                &path,
                claimed_paths,
                #[cfg(unix)]
                claimed_inodes,
            ) || (rootfs_kind == RootfsKind::Linux && has_rpmdb && is_os_managed_directory(rootfs, &path));
            match found {
                _ if claimed => {}
                Ok(_) if first_copy.fold(&mut out, &path, &prep.digests.sha256, &aliases) => timing.copies_folded += 1,
                Ok((code, stats)) => {
                    timing.count_device(&code);
                    if let Some(stats) = &stats {
                        timing.count_bundles(stats);
                    }
                    let mut c = entry::make_device_code_component(&path, &prep.digests, &code);
                    // Spec 1681: the links that lead to this file are its other paths.
                    c.extra_source_paths = aliases
                        .get(&path)
                        .into_iter()
                        .flatten()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect();
                    out.push(c);
                    first_copy.remember(&path, &prep.digests.sha256, out.len() - 1);
                }
                Err(DeviceSkip::HostBitcode) => timing.device_skipped_host_bitcode += 1,
                Err(DeviceSkip::Unreadable) => timing.device_skipped_unreadable += 1,
            }
            continue;
        }
        let Some(scan) = prep.scan.take() else {
            if walker_debug {
                eprintln!(
                    "WALKER {}: DROPPED reason=scan-failed",
                    path.display()
                );
            }
            continue;
        };

        // OS-aware binary-format filter. Mach-O / PE binaries inside
        // a Linux container are nearly always contamination (test
        // fixtures, developer-host builds) whose linkage entries
        // point at host-OS paths. Skip them entirely to prevent the
        // SBOM from attributing `/System/Library/Frameworks/...`
        // dylibs to the container.
        if rootfs_kind == RootfsKind::Linux && scan.binary_class != "elf" {
            if walker_debug {
                eprintln!(
                    "WALKER {}: DROPPED reason=format-mismatch class={} rootfs=linux",
                    path.display(),
                    scan.binary_class
                );
            }
            continue;
        }
        if rootfs_kind == RootfsKind::Macos && scan.binary_class != "macho" {
            if walker_debug {
                eprintln!(
                    "WALKER {}: DROPPED reason=format-mismatch class={} rootfs=macos",
                    path.display(),
                    scan.binary_class
                );
            }
            continue;
        }
        if rootfs_kind == RootfsKind::Windows && scan.binary_class != "pe" {
            if walker_debug {
                eprintln!(
                    "WALKER {}: DROPPED reason=format-mismatch class={} rootfs=windows",
                    path.display(),
                    scan.binary_class
                );
            }
            continue;
        }

        // Milestone 004 post-ship double-counting fix. Suppress the
        // file-level + linkage-evidence emissions when the binary is
        // already owned by a package-db reader. `.note.package` remains
        // unconditional — it's authoritative distro self-identification.
        //
        // v2 fix: path_claimed now canonicalizes via `is_path_claimed`
        // so walker discoveries via /bin → usr/bin symlink traversal
        // (Debian usrmerge) correctly match claims recorded with the
        // canonical /usr/bin/... form. Pre-v2, the character-equality
        // lookup missed and 917/954 pkg:generic/ FPs leaked through.
        //
        // v6 fix (conformance bug 6a): embedded-version-string scans
        // were previously unconditional, which caused dpkg-owned
        // /usr/bin/curl to double-emit as `pkg:generic/curl@7.88.1`
        // alongside the dpkg `pkg:deb/.../curl@...` entry. The
        // deduplicator groups by (ecosystem, name, version) so the two
        // don't merge. Now gated on `skip_file_level_and_linkage` —
        // matches the same claim-aware skip that the file-level
        // emission uses. Trade-off: we lose static-library version
        // detection inside claimed binaries (e.g. statically-linked
        // OpenSSL in a dpkg-owned binary). Accepted because the FP
        // flood from self-identifying claimed binaries is the larger
        // correctness problem in practice.
        let path_claimed = is_path_claimed(
            &path,
            claimed_paths,
            #[cfg(unix)]
            claimed_inodes,
        );
        // Spec 1536 (#1567, research R1/R3): claimed by a Python package's
        // `RECORD` and by nothing else. Analysed as unclaimed, never
        // collapsed into a CPython or JDK umbrella: it has an owner.
        let owner: Option<std::path::PathBuf> = if path_claimed {
            None
        } else {
            record_owners.owner_of(&path).map(Path::to_path_buf)
        };
        let rpm_dir_heuristic = rootfs_kind == RootfsKind::Linux
            && has_rpmdb
            && is_os_managed_directory(rootfs, &path);
        let go_in_linux =
            rootfs_kind == RootfsKind::Linux && prep.is_go;

        // Python-stdlib collapse (v3 fix): when this binary matches
        // a CPython stdlib layout AND isn't already claimed by a
        // package-db reader, route it to the collapser instead of
        // emitting a file-level component. The collapser emits ONE
        // `pkg:generic/cpython@<X.Y>` umbrella per unique version at
        // scan end.
        let collapsed_by_python = !path_claimed
            && owner.is_none()
            && !rpm_dir_heuristic
            && !go_in_linux
            && python_collapser.try_collapse(&path, rootfs);
        // Spec 1681: a link's path goes wherever its target's goes.
        if collapsed_by_python {
            for alias in aliases.get(&path).into_iter().flatten() {
                python_collapser.try_collapse(alias, rootfs);
            }
        }

        // v5 Phase C: JDK umbrella collapse. Same pattern as Python —
        // one `pkg:generic/openjdk@<major>` umbrella per unique Java
        // version. Python gets first refusal (cheap, unlikely to match
        // JDK paths but belt-and-suspenders).
        let collapsed_by_jdk = !path_claimed
            && owner.is_none()
            && !rpm_dir_heuristic
            && !go_in_linux
            && !collapsed_by_python
            && jdk_collapser.try_collapse(&path, rootfs);
        if collapsed_by_jdk {
            for alias in aliases.get(&path).into_iter().flatten() {
                jdk_collapser.try_collapse(alias, rootfs);
            }
        }

        // v4 Fix 3 — a binary named `.o` or `.a` is a compilation
        // intermediate, not a runtime component. After the Python collapser
        // has had a chance to route it into the cpython umbrella (for
        // Python-<ver>/ source trees), it is silently dropped. Spec 1709:
        // a real static archive (`!<arch>`) never reaches here; it is a
        // static-library component, recorded by `discover.rs`'s content test.
        let is_build_intermediate = !collapsed_by_python
            && matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("o") | Some("a")
            );
        if is_build_intermediate {
            if walker_debug {
                eprintln!(
                    "WALKER {}: DROPPED reason=build-intermediate ext={:?}",
                    path.display(),
                    path.extension().and_then(|e| e.to_str())
                );
            }
            continue;
        }

        if walker_debug {
            if path_claimed {
                eprintln!(
                    "WALKER {}: SKIPPED reason=path-claimed",
                    path.display()
                );
            } else if rpm_dir_heuristic {
                eprintln!(
                    "WALKER {}: SKIPPED reason=rpm-dir-heuristic",
                    path.display()
                );
            } else if go_in_linux {
                // G1: Go binaries now emit file-level (with
                // detected_go = Some(true)) but still skip
                // secondary evidence (linkage, ELF-note,
                // version-strings).
                eprintln!(
                    "WALKER {}: EMITTED file-level class={} detected_go=true (secondary-evidence suppressed)",
                    path.display(),
                    scan.binary_class
                );
            } else if collapsed_by_python {
                eprintln!(
                    "WALKER {}: COLLAPSED-PYTHON",
                    path.display()
                );
            } else if collapsed_by_jdk {
                eprintln!(
                    "WALKER {}: COLLAPSED-JDK",
                    path.display()
                );
            } else {
                eprintln!(
                    "WALKER {}: EMITTED file-level class={}",
                    path.display(),
                    scan.binary_class
                );
            }
        }

        // G1: split the skip gate. Go binaries on Linux still skip
        // secondary evidence emission (DT_NEEDED linkage, ELF-note
        // package, embedded-version-string scanner), but they
        // SHOULD emit the file-level `pkg:generic/<name>?file-sha256=...`
        // component. The ground truth counts the binary artifact
        // itself as a component alongside its embedded
        // `pkg:golang/<module>@<ver>` identities (emitted separately
        // by go_binary.rs) — same dual-identity pattern as the
        // Maven JAR ↔ RPM case.
        //
        // `skip_file_level`: claimed / rpm-dir / python / jdk
        // collapse cases ONLY. Go binaries no longer skip here.
        //
        // `skip_secondary_evidence`: `skip_file_level` ∪ `go_in_linux`.
        // Statically-linked Go binaries produce minimal DT_NEEDED
        // (just libc); emitting per-library linkage components
        // would inflate the SBOM with noise. ELF-note and
        // version-string scanners are also suppressed for Go —
        // their output is redundant with the golang module
        // emission from `go_binary.rs`.
        let skip_file_level = path_claimed
            || rpm_dir_heuristic
            || collapsed_by_python
            || collapsed_by_jdk;
        let skip_secondary_evidence = skip_file_level || go_in_linux;

        // The file-level component's PURL is needed both for the
        // skip_file_level==false push below AND for the milestone-029
        // cargo-auditable per-crate components' parent_purl
        // cross-link (which emits regardless of skip_file_level —
        // those crates are real, even when the file-level component
        // is shadowed by an authoritative package-db entry). Build
        // it once outside the skip branch.
        // Spec 1709 (#1917): a copy of a binary already emitted in the same
        // directory is that component's other path, as a link is (spec
        // 1681). Its bytes are identical, so it adds no evidence. Owned
        // binaries (spec 1536) are left out, since each is attached by path.
        if !skip_file_level && owner.is_none() && first_copy.fold(&mut out, &path, &prep.digests.sha256, &aliases) {
            timing.copies_folded += 1;
            if walker_debug {
                eprintln!("WALKER {}: FOLDED reason=identical-copy", path.display());
            }
            continue;
        }
        let mut file_level = make_file_level_component_hashed(&path, &prep.digests, &scan, go_in_linux);
        // Spec 1536 FR-008: an owned library auditwheel renamed is named
        // without the hash. Only owned binaries: elsewhere the name is left
        // as the file has it.
        if owner.is_some() {
            if let Some(name) = entry::auditwheel_unhashed_name(&path) {
                entry::rename_file_level(&mut file_level, &name);
            }
        }
        // Spec 1681: the links that lead to this file are its other paths.
        file_level.extra_source_paths = aliases
            .get(&path)
            .into_iter()
            .flatten()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let file_level_purl = file_level.purl.clone();
        // Spec 1536: what an owned binary links and identifies, for
        // `owned::attach`. Unused for every other binary.
        let mut owned_links: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut owned_internal: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut owned_children: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

        if !skip_file_level {
            // File-level binary component. When `go_in_linux` is
            // true, the emitted entry carries `detected_go = Some(true)`
            // to cross-link it with the golang module component(s)
            // that `go_binary.rs` emits for the same bytes
            // (milestone 004 US2 R8 flat cross-link).
            let parent_bom_ref = file_level.purl.as_str().to_string();
            // Spec 1682 counters.
            if let Some((d, source)) = &scan.device {
                timing.count_device(d);
                match source {
                    device_code::TargetSource::Note => timing.targets_from_note += 1,
                    device_code::TargetSource::Flags => timing.targets_from_flags += 1,
                }
            }
            match &scan.embedded_device {
                Some(Ok((_, _, stats))) => {
                    timing.hosts_embedding += 1;
                    timing.count_bundles(stats);
                }
                Some(Err(_)) => timing.hosts_embedding_unreadable += 1,
                None => {}
            }
            // Spec 1706 (#1896): a test or benchmark framework's runner, for
            // the test-scope pass, which decides from it (programs only).
            let mut file_level = file_level;
            if let Some(e) = test_runner::Evidence::of(&scan.runner_imports, &scan.runner_defined, &scan.string_region) {
                file_level.extra_annotations.insert(test_runner::EVIDENCE_KEY.to_string(), e.wire());
            }
            // Spec 1715 (#1913): the tree files this binary names, and its
            // compiled-source directories, for the test-scope pass. Internal:
            // never emitted.
            let own_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let names = file_names::named(&scan.string_region, &tree_names, own_name);
            if !names.is_empty() {
                let dirs = match prep.embedded.as_ref() {
                    Some(f) => f.compiled_source_dirs.clone(),
                    None => {
                        let none = std::collections::BTreeSet::new();
                        embedded_paths::extract_with(&scan.string_region, embedded_paths::Lookup { names: &none, submodules: &none })
                            .compiled_source_dirs
                    }
                };
                file_level.extra_annotations.insert(file_names::NAMES_FILES_KEY.to_string(), file_names::wire(&names));
                file_level.extra_annotations.insert(
                    file_names::COMPILED_SOURCE_DIRS_KEY.to_string(),
                    serde_json::Value::Array(dirs.into_iter().map(serde_json::Value::String).collect()),
                );
                timing.binaries_naming_files += 1;
            }
            out.push(file_level);
            if let Some(soname) = &scan.soname {
                soname_index.insert(soname, &prep.digests.sha256, &path);
            }
            if owner.is_none() {
                first_copy.remember(&path, &prep.digests.sha256, out.len() - 1);
            }

            // Spec 1534 (#1532): the source paths embedded in this binary.
            // Only where secondary evidence runs: claimed, collapsed and Go
            // binaries are never attributed through their strings.
            if !skip_secondary_evidence {
                if let Some(ctx) = embedded.as_mut() {
                    let finding = prep
                        .embedded
                        .take()
                        .unwrap_or_else(|| embedded_paths::extract_with(&scan.string_region, ctx.lookup));
                    // US2: each bundled tree, nested under this binary.
                    // Spec 1687: one per component name, after BUNDLED_ALIASES.
                    for (name, dirs) in &finding.bundled_components() {
                        if let Some(entry) = entry::bundled_tree_to_entry(name, dirs, &path, &parent_bom_ref) {
                            if owner.is_some() {
                                owned_children.insert(entry.purl.as_str().to_string());
                            }
                            out.push(entry);
                        }
                    }
                    if finding.has_paths || !finding.bundled_excluded.is_empty() {
                        ctx.findings.insert(path.to_string_lossy().into_owned(), finding);
                    }
                }
            }

            // Linkage-evidence components — accumulated into the global
            // dedup aggregator; emitted after the walk completes.
            // Host-system-path install-names filtered out to prevent
            // `/System/Library/Frameworks/...` leakage.
            //
            // v6 (conformance bug 6b): `add_with_claim_check` probes
            // standard library search paths and skips sonames that
            // resolve to a path claimed by a package-db reader.
            // Fixes `libc.so.6` double-emission alongside the libc6
            // deb.
            //
            // G1: `skip_secondary_evidence` adds `go_in_linux` on top of the
            // file-level gates. Go binaries are statically linked by
            // default so their DT_NEEDED set is tiny (libc only) —
            // not worth inflating the SBOM with per-library linkage
            // components. The file-level `pkg:generic/...` component
            // plus the `pkg:golang/.../module@version` components
            // from `go_binary.rs` give the right granularity.
            if !skip_secondary_evidence {
                for soname in &scan.imports {
                    if is_host_system_path(soname) {
                        continue;
                    }
                    // Spec 1536 FR-004: a library the same package ships is
                    // an edge to that binary, not an external dependency.
                    // auditwheel and delocate reach it through an rpath the
                    // probe below does not follow, so match on the file name.
                    if let Some(owner) = owner.as_deref() {
                        let base = soname.rsplit('/').next().unwrap_or(soname);
                        if record_owners.owner_lists_file_named(owner, base) {
                            owned_internal.insert(base.to_string());
                            continue;
                        }
                    }
                    // Spec 1681 (#1805): a library the tree ships is an edge
                    // to its file, not a soname component. A claimed path
                    // keeps its pre-1681 handling (FR-008).
                    let claimed = linkage::soname_resolves_to_claimed(
                        soname,
                        rootfs,
                        claimed_paths,
                        #[cfg(unix)]
                        claimed_inodes,
                    );
                    if !claimed {
                        if let Some((target, route)) =
                            linkage::resolve_in_tree(soname, &path, &scan.runpath, rootfs, &in_tree)
                        {
                            match route {
                                linkage::Route::Standard => timing.sonames_resolved_standard += 1,
                                linkage::Route::Runpath => timing.sonames_resolved_runpath += 1,
                            }
                            resolved_links.push(ResolvedLink {
                                binary: path.clone(),
                                target,
                                soname: soname.clone(),
                                parent_bom_ref: parent_bom_ref.clone(),
                            });
                            continue;
                        }
                        // Spec 1709: tried once every shipped DT_SONAME is known.
                        by_soname.push(ResolvedLink {
                            binary: path.clone(),
                            target: std::path::PathBuf::new(),
                            soname: soname.clone(),
                            parent_bom_ref: parent_bom_ref.clone(),
                        });
                        continue;
                    }
                    let linked = linkage_agg.add_with_claim_check(
                        soname,
                        &path,
                        &parent_bom_ref,
                        rootfs,
                        claimed_paths,
                        #[cfg(unix)]
                        claimed_inodes,
                    );
                    if linked.is_some() {
                        timing.sonames_unresolved += 1;
                    }
                    if let (Some(_), Some(purl)) = (owner.as_ref(), linked) {
                        owned_links.insert(purl);
                    }
                }
            }
        }

        // ELF-note-package component (authoritative, source-tier;
        // ELF-only — Mach-O / PE don't carry this section).
        //
        // v6 fix (conformance bug 1): gated on `skip_file_level_and_linkage`
        // so claimed binaries (dpkg/rpm/apk-owned) don't double-emit
        // `pkg:rpm/rpm/<source-package>@<ver>` ghosts alongside the
        // authoritative `pkg:rpm/<vendor>/<deployed-subpackage>@<ver>`
        // entry from the package-db reader. Fedora images previously
        // produced 50 such ghosts. Unclaimed binaries still emit —
        // this is the only identity source for them.
        if !skip_secondary_evidence {
            if let Some(note) = &scan.note_package {
                if let Some(mut note_entry) = note_package_to_entry(
                    note,
                    &path,
                    os_release_id.as_deref(),
                    os_release_version_id.as_deref(),
                ) {
                    if owner.is_some() {
                        note_entry.parent_purl = Some(file_level_purl.as_str().to_string());
                        owned_children.insert(note_entry.purl.as_str().to_string());
                    }
                    out.push(note_entry);
                }
            }
        }

        // Curated embedded-version-string scanner per FR-025 / R6
        // PLUS milestone-096 FR-004 symbol-fingerprint scanner.
        // Confined to read-only string sections (versions) and ELF
        // `.dynsym` (symbols) — both attempt to identify libraries
        // statically linked into unknown binaries.
        //
        // Per milestone-096 Clarification Q1: when BOTH techniques fire
        // for the same library on the same binary, merge into ONE
        // `PackageDbEntry` with both evidence trails. The version-string
        // entry's PURL (with `@<version>`) wins because it carries
        // higher-confidence identity; the symbol-fingerprint signal is
        // recorded as a corroborating annotation
        // (`waybill:fingerprint-symbols-matched`) on the same component.
        //
        // v6: gated on `skip_file_level_and_linkage` so claimed
        // binaries (dpkg/rpm-owned, collapsed-by-python/jdk, go
        // binaries on Linux) don't double-emit `pkg:generic/curl`
        // alongside the package-db scanner's authoritative entry.
        if !skip_secondary_evidence {
            // Per-binary, per-library composite-evidence collector.
            // Key: lowercase library name (matches both `version_strings`
            // `CuratedLibrary::slug()` and `symbol_fingerprint`'s
            // `library` field — both already lowercase).
            let mut by_library: std::collections::HashMap<
                String,
                PackageDbEntry,
            > = std::collections::HashMap::new();

            let version_matches = std::mem::take(&mut prep.version_matches);
            for m in version_matches {
                if let Some(entry) = version_match_to_entry(&m, &path) {
                    by_library.insert(m.library.slug().to_string(), entry);
                }
            }
            // Milestone 108 — when the operator opted in to the
            // external corpus, run the matcher against it (stamping
            // `waybill:fingerprint-corpus-sha` on every emitted match
            // per FR-005). Otherwise stick with the bundled path
            // through the legacy `scan()` wrapper — preserves the
            // SC-003 byte-identity contract for the 33 byte-identity
            // goldens.
            let t = std::time::Instant::now();
            let symbol_matches = match &external_corpus {
                Some(corpus) => symbol_fingerprint::scan_with_corpus(
                    &scan.symbol_names,
                    corpus,
                    true,
                    // Milestone 109 — feed the attribution registry +
                    // this binary's path so the matcher can rewrite
                    // generic PURLs to source-tier PURLs when the
                    // cmake build-dir observation matches.
                    Some(&attribution_registry),
                    Some(&path),
                ),
                None => symbol_fingerprint::scan(&scan.symbol_names),
            };
            timing.symbols += t.elapsed();
            for m in symbol_matches {
                // Q1: if the version-string scanner already produced an
                // entry for this library on this binary, just record the
                // symbol-fingerprint corroboration on that entry. The
                // higher-confidence version-string PURL pins identity.
                if let Some(existing) = by_library.get_mut(&m.library) {
                    existing.extra_annotations.insert(
                        "waybill:fingerprint-symbols-matched".to_string(),
                        serde_json::Value::String(format!(
                            "{}/{}",
                            m.matched_count, m.total_count
                        )),
                    );
                    // Milestone 108: the corpus-sha annotation rides
                    // along on the corroboration path so the SBOM still
                    // attributes the symbol-fingerprint signal to a
                    // specific corpus when the operator is opted in.
                    //
                    // Milestone 110 FR-017 (US3): when corpus-sha is
                    // emitted, ALSO emit the numeric fused-confidence
                    // value as `waybill:fingerprint-confidence`. Distinct
                    // from the existing C16 `waybill:confidence` enum
                    // (value=`"heuristic"`) so no carrier collision.
                    if let Some(ref sha) = m.corpus_sha_annotation {
                        existing.extra_annotations.insert(
                            "waybill:fingerprint-corpus-sha".to_string(),
                            serde_json::Value::String(sha.clone()),
                        );
                        existing.extra_annotations.insert(
                            "waybill:fingerprint-confidence".to_string(),
                            serde_json::Value::String("0.70".to_string()),
                        );
                    }
                    continue;
                }
                let library_key = m.library.clone();
                if let Some(entry) = symbol_match_to_entry(&m, &path) {
                    by_library.insert(library_key, entry);
                }
            }

            // Spec 1685 (#1527): the bundled-library fingerprints, matched on
            // the symbols this file DEFINES (FR-012), on every scan whether
            // or not the external corpus is in use (FR-005, research R4). A
            // library already on this file (a curated version string, or the
            // table above) takes the match as corroboration (research R6).
            let t = std::time::Instant::now();
            let bundled_matches = bundled_fingerprints::match_defined(&scan.defined_symbols);
            timing.symbols += t.elapsed();
            for m in bundled_matches {
                timing.bundled_matched += 1;
                *timing.bundled_per_library.entry(m.library.clone()).or_default() += 1;
                if let Some(existing) = by_library.get_mut(&m.library) {
                    existing.extra_annotations.insert(
                        "waybill:fingerprint-symbols-matched".to_string(),
                        serde_json::Value::String(format!("{}/{}", m.matched_count, m.total_count)),
                    );
                    timing.bundled_corroborated += 1;
                    continue;
                }
                let library_key = m.library.clone();
                if let Some(entry) = symbol_match_to_entry(&m, &path) {
                    by_library.insert(library_key, entry);
                }
            }

            // Milestone 110 Phase 4 Slice B-2 — v2 matcher pass.
            //
            // After the v1 path has settled, run the v2 matcher against
            // any v2 records the cache loaded. v2 records carry typed
            // multi-indicator specs + canonical (often versioned) PURLs;
            // each non-suppressed match becomes a PackageDbEntry via
            // entry::v2_match_to_entry.
            //
            // CRITICAL ordering: v2 results are merged AFTER v1 + only
            // for libraries the v1 path didn't already cover (the
            // `entry()`-vacant gate below). This preserves
            // milestone-108 byte-identity for the 33 existing
            // byte-identity goldens — a v2 record that happens to
            // share a library name with a v1 record does NOT override
            // the v1 emission. Cross-tier collision handling +
            // waybill:fingerprint-also-matched (C242) cross-references ship in a
            // follow-on slice (Phase 6 / US4).
            // Milestone 110 Phase 5-Slim PR 3 — dispatch the matcher
            // per source so each `MatchResult` carries the correct
            // `source_id` for downstream annotation emission. When
            // no extras are configured this loop runs once with the
            // milestone-108 default's records, preserving the existing
            // single-source behavior.
            if !v2_records_by_source.is_empty() {
                let artifact = fingerprints::v2_bridge::binary_artifact_from_scan(
                    &scan.symbol_names,
                    &scan.string_region,
                    scan.build_id.as_deref(),
                    scan.macho_uuid.as_deref(),
                    scan.pe_pdb_id.as_deref(),
                );
                for (source_id, records) in &v2_records_by_source {
                    let v2_results = fingerprints::matcher::match_binary(
                        &artifact,
                        records,
                        None, // self-identity ladder lands Phase 6.
                        source_id,
                    );
                    for r in v2_results {
                        let key = r.purl.name().to_lowercase();
                        by_library
                            .entry(key)
                            .or_insert_with(|| v2_match_to_entry(&r, &path));
                    }
                }
            }

            // Deterministic order: sort by PURL string so cross-run
            // golden bytes stay stable.
            let mut new_entries: Vec<PackageDbEntry> =
                by_library.into_values().collect();
            new_entries.sort_by(|a, b| a.purl.as_str().cmp(b.purl.as_str()));
            if owner.is_some() {
                for e in &mut new_entries {
                    e.parent_purl = Some(file_level_purl.as_str().to_string());
                    owned_children.insert(e.purl.as_str().to_string());
                }
            }
            out.extend(new_entries);
        }

        // Milestone 029 — cargo-auditable per-crate components.
        // Milestone 130 US1 fix: the `skip_secondary_evidence` gate
        // was REMOVED from this block. Cargo-auditable per-crate
        // emissions are NOT shadows of the file-level binary identity
        // — they're the transitive build closure of crates statically
        // linked into the binary, which is a separate tier of truth
        // from the package-db claim (apk/dpkg/rpm). The gate was
        // suppressing the emission on every claimed Rust binary
        // (Wolfi /usr/bin/uv, Debian /usr/bin/rustup, etc.) pre-130,
        // leaving 928 cargo packages off the audit-image SBOM. See
        // specs/130-binary-tier-completion/research.md §R1 for the
        // diagnosis. All OTHER `skip_secondary_evidence`-gated blocks
        // in this loop (version-string scan, linkage aggregation,
        // ELF-note packages) STAY gated — those genuinely do produce
        // shadows of package-db claims.
        //
        // Each emitted crate carries `parent_purl = file_level_purl`
        // cross-linking back to the file-level binary's identity per
        // the existing milestone-029 convention.
        if let Some(ref manifest) = scan.cargo_auditable {
            let entries = cargo_auditable_packages_to_entries(
                manifest,
                &file_level_purl,
                &path,
            );
            if owner.is_some() {
                owned_children.extend(entries.iter().map(|e| e.purl.as_str().to_string()));
            }
            out.extend(entries);
        }

        if let (Some(owner), false) = (owner, skip_file_level) {
            owned_out.push(owned::OwnedBinary {
                path: path.clone(),
                owner,
                file_purl: file_level_purl.as_str().to_string(),
                links: owned_links,
                internal_links: owned_internal,
                children: owned_children,
            });
        }
        }
    }

    resolve_by_soname(
        by_soname,
        &soname_index,
        rootfs,
        &mut resolved_links,
        &mut owned_out,
        &mut linkage_agg,
        &mut timing,
    );
    apply_resolved_links(resolved_links, &mut out, &mut owned_out, &mut linkage_agg, &mut timing);
    timing.loop_total = t_loop.elapsed();
    timing.log();
    out.extend(linkage_agg.into_entries());
    out.extend(python_collapser.into_entries());
    out.extend(jdk_collapser.into_entries());
    (out, owned_out, archive_findings)
}





/// Binaries prepared per parallel batch: bounds the parsed scans held at once.
const PREPARE_CHUNK: usize = 64;

/// File bytes the workers may hold at once. Without it, the SDK's four
/// largest libraries (454, 389, 337 and 186 MB, all in `lib/`) were read at
/// the same time, and peak RSS rose from 571 MB (one thread) to 1,900 MB.
/// A file larger than the budget is still read, alone.
const READ_BUDGET_BYTES: u64 = 512 * 1024 * 1024;

/// Bytes reserved by workers that are reading or hashing a file.
struct ReadBudget {
    in_flight: std::sync::Mutex<u64>,
    freed: std::sync::Condvar,
    limit: u64,
}

impl ReadBudget {
    fn new(limit: u64) -> Self {
        Self { in_flight: std::sync::Mutex::new(0), freed: std::sync::Condvar::new(), limit }
    }

    /// Wait until `n` bytes fit, or nothing else is in flight.
    fn acquire(&self, n: u64) {
        let mut held = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        while *held > 0 && *held + n > self.limit {
            held = self.freed.wait(held).unwrap_or_else(|e| e.into_inner());
        }
        *held += n;
    }

    fn release(&self, n: u64) {
        let mut held = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        *held = held.saturating_sub(n);
        self.freed.notify_all();
    }
}

/// What a worker computes for one binary: everything that needs the file's
/// bytes or is a pure function of its parse. The bytes are dropped before
/// it returns. Stateful steps (collapsers, linkage, claims, output order)
/// stay in [`read`]'s serial loop, which consumes these in walk order, so
/// the output does not depend on scheduling.
struct Prepared {
    len: u64,
    scan: Option<entry::BinaryScan>,
    is_go: bool,
    /// Spec 1712: SHA-256 (the identity) and SHA-512, from one in-memory read.
    digests: entry::FileDigests,
    version_matches: Vec<version_strings::EmbeddedVersionMatch>,
    embedded: Option<embedded_paths::EmbeddedPathFinding>,
    /// Spec 1682: a bitcode file or an offload bundle, which `object` does
    /// not parse. `Err` says why a file with such a magic is not recorded.
    device_file: Option<Result<(device_code::DeviceCode, Option<device_code::BundleStats>), DeviceSkip>>,
    read: std::time::Duration,
    parse: std::time::Duration,
    hash: std::time::Duration,
    strings: std::time::Duration,
}

fn prepare(
    path: &std::path::Path,
    names: Option<embedded_paths::Lookup<'_>>,
    budget: &ReadBudget,
) -> Option<Prepared> {
    let size = std::fs::metadata(path).map_or(0, |m| m.len());
    budget.acquire(size);
    let p = prepare_held(path, names);
    budget.release(size);
    p
}

/// [`prepare`] once the file's bytes are budgeted. The bytes are dropped
/// before it returns.
fn prepare_held(path: &std::path::Path, names: Option<embedded_paths::Lookup<'_>>) -> Option<Prepared> {
    let t = std::time::Instant::now();
    let bytes = std::fs::read(path).ok()?;
    let read = t.elapsed();
    let t = std::time::Instant::now();
    let scan = scan_binary(path, &bytes);
    let parse = t.elapsed();
    let mut p = Prepared {
        len: bytes.len() as u64,
        scan: None,
        is_go: false,
        digests: entry::FileDigests::default(),
        version_matches: Vec::new(),
        embedded: None,
        read,
        parse,
        hash: std::time::Duration::ZERO,
        strings: std::time::Duration::ZERO,
        device_file: None,
    };
    let Some(scan) = scan else {
        // Spec 1682: bitcode and offload bundles are read here, whole.
        if device_code::has_device_magic(&bytes) {
            p.device_file = Some(device_file(&bytes));
            if matches!(p.device_file, Some(Ok(_))) {
                p.digests = entry::digests(&bytes);
            }
        }
        return Some(p);
    };
    p.is_go = is_go_binary(&bytes);
    let t = std::time::Instant::now();
    p.digests = entry::digests(&bytes);
    p.hash = t.elapsed();
    drop(bytes);
    let t = std::time::Instant::now();
    p.version_matches = version_strings::scan(&scan.string_region);
    // Spec 1644: a whole-string library is versioned only when its anchor is
    // in this binary and exactly one candidate is left (FR-005, FR-005a).
    let anchored = version_strings::anchored_verdicts(&scan.string_region, &scan.anchor_symbols);
    p.version_matches.extend(anchored.iter().filter_map(|v| v.version_match()));
    // Spec 1643 census: every curated pattern occurrence with the byte
    // before it. Off unless `waybill::version_census=debug` is enabled.
    if tracing::enabled!(target: "waybill::version_census", tracing::Level::DEBUG) {
        for hit in version_strings::census(&scan.string_region) {
            tracing::debug!(target: "waybill::version_census", path = %path.display(), hit = %hit.to_json());
        }
        // Spec 1644 FR-010: each anchored library's evidence and verdict.
        for v in &anchored {
            tracing::debug!(target: "waybill::version_census", path = %path.display(), anchored = %v.to_json());
        }
        // Spec 1647: a binary anchored by `.symtab` alone, and every
        // anchored library's verdict there.
        if let Some(j) = version_strings::liblzma_static_event(&scan.anchor_symbols, scan.elf_type, &anchored) {
            tracing::debug!(target: "waybill::version_census", path = %path.display(), liblzma_static = %j);
        }
        let bare = version_strings::bzip2_form_without_anchor(&scan.string_region);
        if !bare.is_empty() {
            let j = serde_json::json!({
                "library": "bzip2",
                "candidates": bare.iter().map(|c| serde_json::json!({"value": c.string, "offset": c.offset, "preceding": c.preceding})).collect::<Vec<_>>(),
            });
            tracing::debug!(target: "waybill::version_census", path = %path.display(), unanchored = %j);
        }
    }
    p.embedded = names.map(|n| embedded_paths::extract_with(&scan.string_region, n));
    p.strings = t.elapsed();
    p.scan = Some(scan);
    Some(p)
}

/// Spec 1682: why a file with a device-code magic is not recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeviceSkip {
    /// Bitcode whose module triple names a host architecture.
    HostBitcode,
    /// A header or bitstream that could not be read.
    Unreadable,
}

/// Spec 1682: the device code a bitcode file or an offload bundle holds.
fn device_file(bytes: &[u8]) -> Result<(device_code::DeviceCode, Option<device_code::BundleStats>), DeviceSkip> {
    if bytes.starts_with(b"BC") || bytes.starts_with(b"\xDE\xC0\x17\x0B") {
        return device_code::bitcode(bytes).map(|d| (d, None)).map_err(|e| match e {
            device_code::BitcodeSkip::HostTriple => DeviceSkip::HostBitcode,
            device_code::BitcodeSkip::Unreadable => DeviceSkip::Unreadable,
        });
    }
    // Spec 1684: every bundle in the file, compressed payloads read as far
    // as their entry table.
    device_code::bundle_read(bytes).map(|(d, stats)| (d, Some(stats))).ok_or(DeviceSkip::Unreadable)
}

/// [`prepare`] over `paths` on up to 8 threads; results in `paths` order.
fn prepare_chunk(
    paths: &[std::path::PathBuf],
    names: Option<embedded_paths::Lookup<'_>>,
) -> Vec<Option<Prepared>> {
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8).min(paths.len().max(1));
    let budget = ReadBudget::new(READ_BUDGET_BYTES);
    if workers == 1 {
        return paths.iter().map(|p| prepare(p, names, &budget)).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, Option<Prepared>)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(path) = paths.get(i) else { break };
                        mine.push((i, prepare(path, names, &budget)));
                    }
                    mine
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    done.sort_unstable_by_key(|(i, _)| *i);
    debug_assert!(done.iter().enumerate().all(|(k, (i, _))| k == *i));
    done.into_iter().map(|(_, p)| p).collect()
}

/// Spec 1681: a soname one binary needs, resolved to a binary in the tree.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ResolvedLink {
    binary: std::path::PathBuf,
    target: std::path::PathBuf,
    soname: String,
    parent_bom_ref: String,
}

/// Spec 1681 (#1805): each resolved pair becomes a runtime dependency edge
/// from the needing binary's file component to the target's, through the
/// exact-PURL `depends` path (`resolve_exact_purl_dep`). An owned binary
/// (spec 1536) also lists the target among its links. A target that got no
/// file component (dropped by `read` after discovery) falls back to the
/// pre-1681 soname component, so nothing is lost (FR-007). Sorted first, so
/// the order the parallel stage finished in cannot show.
/// What one worker of [`hash_files`] gives: the file's SHA-256 and SHA-512
/// (spec 1712, one read), and spec 1710's path finding (with a lookup).
type HashedLibrary = (std::io::Result<entry::FileDigests>, Option<embedded_paths::EmbeddedPathFinding>);

/// Spec 1709 (#1916): the SHA-256 of each file (spec 1712: and its SHA-512,
/// from the same read), streamed, on up to eight
/// threads, in `paths`' order. Spec 1710 (research R4): with `lookup`, the
/// same worker also reads the file's member string region and extracts its
/// paths, so each file is opened once.
fn hash_files(paths: &[std::path::PathBuf], lookup: Option<embedded_paths::Lookup<'_>>) -> Vec<HashedLibrary> {
    let one = |p: &std::path::PathBuf| -> HashedLibrary {
        let hash = entry::digest_file(p);
        let finding = match (&hash, lookup) {
            (Ok(_), Some(l)) => Some(embedded_paths::extract_with(&static_lib::string_region(p), l)),
            _ => None,
        };
        (hash, finding)
    };
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8).min(paths.len().max(1));
    if workers == 1 {
        return paths.iter().map(one).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, HashedLibrary)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(path) = paths.get(i) else { break };
                        mine.push((i, one(path)));
                    }
                    mine
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, h)| h).collect()
}

/// Spec 1709 (#1917): identical copies in one directory are one component,
/// as links are (spec 1681). Keyed by (directory, SHA-256); the value is the
/// index in the tier's output of the first copy's component.
#[derive(Default)]
struct CopyFold(std::collections::HashMap<(std::path::PathBuf, String), usize>);

impl CopyFold {
    /// When an earlier copy of `path` was emitted, adds `path` and the links
    /// to it to that component's paths and returns true.
    fn fold(
        &self,
        out: &mut [PackageDbEntry],
        path: &std::path::Path,
        sha256: &str,
        aliases: &std::collections::BTreeMap<std::path::PathBuf, std::collections::BTreeSet<std::path::PathBuf>>,
    ) -> bool {
        let Some(&i) = path.parent().and_then(|d| self.0.get(&(d.to_path_buf(), sha256.to_string()))) else {
            return false;
        };
        let extra = &mut out[i].extra_source_paths;
        for p in std::iter::once(path).chain(aliases.get(path).into_iter().flatten().map(|p| p.as_path())) {
            extra.push(p.to_string_lossy().into_owned());
        }
        extra.sort();
        true
    }

    /// Records the component at `index` as the first copy of `path`'s bytes.
    fn remember(&mut self, path: &std::path::Path, sha256: &str, index: usize) {
        if let Some(d) = path.parent() {
            self.0.entry((d.to_path_buf(), sha256.to_string())).or_insert(index);
        }
    }
}

/// Spec 1709 (#1915): each pair the standard directories and RUNPATH
/// missed. One shipped content declaring the soname resolves it (an edge,
/// through [`apply_resolved_links`]); none keeps the soname component, as
/// before; several keep it and record why on it.
fn resolve_by_soname(
    pending: Vec<ResolvedLink>,
    index: &linkage::SonameIndex,
    rootfs: &std::path::Path,
    resolved: &mut Vec<ResolvedLink>,
    owned_out: &mut [owned::OwnedBinary],
    linkage_agg: &mut linkage::LinkageAggregator,
    timing: &mut TierTiming,
) {
    for mut link in pending {
        let ambiguous = match index.resolve(&link.soname) {
            linkage::SonameResolution::Shipped(target) => {
                timing.sonames_resolved_soname += 1;
                link.target = target.to_path_buf();
                resolved.push(link);
                continue;
            }
            linkage::SonameResolution::NotShipped => None,
            linkage::SonameResolution::Ambiguous(paths) => {
                timing.sonames_ambiguous += 1;
                Some(
                    paths
                        .iter()
                        .map(|p| {
                            let rel = p.strip_prefix(rootfs).unwrap_or(p);
                            rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
                        })
                        .collect::<Vec<_>>(),
                )
            }
        };
        let purl = linkage_agg.add(&link.soname, &link.binary, &link.parent_bom_ref);
        if let Some(candidates) = ambiguous {
            linkage_agg.mark_ambiguous(&link.soname, candidates);
        }
        timing.sonames_unresolved += 1;
        if let Some(o) = owned_out.iter_mut().find(|o| o.path == link.binary) {
            o.links.insert(purl);
        }
    }
}

fn apply_resolved_links(
    mut links: Vec<ResolvedLink>,
    out: &mut [PackageDbEntry],
    owned_out: &mut [owned::OwnedBinary],
    linkage_agg: &mut linkage::LinkageAggregator,
    timing: &mut TierTiming,
) {
    links.sort();
    let file_level = |e: &PackageDbEntry| e.purl.as_str().contains("?file-sha256=") && e.parent_purl.is_none();
    // Spec 1709 (#1917): a folded copy's path names its component too.
    let by_path: std::collections::HashMap<String, usize> = out
        .iter()
        .enumerate()
        .filter(|(_, e)| file_level(e))
        .flat_map(|(i, e)| std::iter::once(e.source_path.clone()).chain(e.extra_source_paths.iter().cloned()).map(move |p| (p, i)))
        .collect();
    for link in links {
        let binary = link.binary.to_string_lossy().into_owned();
        let target = by_path.get(link.target.to_string_lossy().as_ref()).map(|&i| out[i].purl.as_str().to_string());
        let owned = owned_out.iter_mut().find(|o| o.path == link.binary);
        match (target, by_path.get(&binary)) {
            (Some(target), Some(&i)) => {
                if out[i].purl.as_str() != target && !out[i].depends.contains(&target) {
                    out[i].depends.push(target.clone());
                }
                if let Some(o) = owned {
                    o.links.insert(target);
                }
            }
            _ => {
                let purl = linkage_agg.add(&link.soname, &link.binary, &link.parent_bom_ref);
                timing.sonames_unresolved += 1;
                if let Some(o) = owned {
                    o.links.insert(purl);
                }
            }
        }
    }
}

/// Where the binary tier's time goes, one INFO line per scan. Worker stages
/// are summed over binaries (CPU-like, across threads); `prepare_wall` is
/// the parallel stage's elapsed time and `serial_ms` the rest of the loop.
#[derive(Default)]
struct TierTiming {
    candidates: usize,
    /// Spec 1681: file links folded into their target's component.
    aliases_folded: usize,
    /// Spec 1681: (binary, soname) pairs resolved in the tree, by route,
    /// and pairs left to a soname component.
    sonames_resolved_standard: usize,
    sonames_resolved_runpath: usize,
    sonames_unresolved: usize,
    /// Spec 1709 (#1915): pairs resolved by the shipped file's own
    /// `DT_SONAME`, and sonames left ambiguous (several contents).
    sonames_resolved_soname: usize,
    sonames_ambiguous: usize,
    /// Spec 1709 (#1916): static libraries recorded, and those skipped
    /// under a test-input directory.
    static_libraries: usize,
    static_libraries_test_input_skipped: usize,
    /// Spec 1709 (#1917): identical copies folded into another copy.
    copies_folded: usize,
    /// Spec 1715: binaries whose strings name a file in the tree.
    binaries_naming_files: usize,
    /// Spec 1682: device code recorded, and files with a device-code
    /// magic that were not (FR-008).
    device_code_objects: usize,
    /// Spec 1682: where each code object's target came from.
    targets_from_note: usize,
    targets_from_flags: usize,
    device_bitcode: usize,
    device_bundles: usize,
    device_bundles_compressed: usize,
    hosts_embedding: usize,
    hosts_embedding_unreadable: usize,
    /// Spec 1684 (research R8, R9): compressed bundles whose entry table was
    /// read, those that were not (by reason), files and sections holding more
    /// than one bundle, ranges with bytes the walk could not parse, and the
    /// time spent reading compressed payloads' heads (SC-005).
    compressed_bundles_read: usize,
    compressed_bundles_unread: std::collections::BTreeMap<device_code::UnreadReason, usize>,
    multi_bundle_sections: usize,
    bundle_trailing_bytes: usize,
    head_read: std::time::Duration,
    device_skipped_host_bitcode: usize,
    device_skipped_unreadable: usize,
    /// Spec 1685: bundled-library fingerprint matches, those taken as
    /// corroboration of an entry already on the file, and matches per
    /// library.
    bundled_matched: usize,
    bundled_corroborated: usize,
    bundled_per_library: std::collections::BTreeMap<String, usize>,
    bytes: u64,
    discover: std::time::Duration,
    read: std::time::Duration,
    parse: std::time::Duration,
    hash: std::time::Duration,
    strings: std::time::Duration,
    symbols: std::time::Duration,
    prepare_wall: std::time::Duration,
    loop_total: std::time::Duration,
}

impl TierTiming {
    fn add(&mut self, p: &Prepared) {
        self.bytes += p.len;
        self.read += p.read;
        self.parse += p.parse;
        self.hash += p.hash;
        self.strings += p.strings;
    }

    /// Spec 1682: counts one recorded device-code file.
    fn count_device(&mut self, code: &device_code::DeviceCode) {
        match code.kind {
            device_code::DeviceCodeKind::CodeObject => self.device_code_objects += 1,
            device_code::DeviceCodeKind::LlvmBitcode => self.device_bitcode += 1,
            device_code::DeviceCodeKind::OffloadBundle if code.compressed.is_some() => {
                self.device_bundles_compressed += 1
            }
            device_code::DeviceCodeKind::OffloadBundle => self.device_bundles += 1,
        }
    }

    /// Spec 1684: counts one file's or section's bundles.
    fn count_bundles(&mut self, stats: &device_code::BundleStats) {
        self.compressed_bundles_read += stats.compressed_read;
        for (reason, n) in &stats.unread {
            *self.compressed_bundles_unread.entry(*reason).or_default() += n;
        }
        self.multi_bundle_sections += usize::from(stats.multi_bundle);
        self.bundle_trailing_bytes += usize::from(stats.trailing);
        self.head_read += stats.head_read;
    }

    fn log(&self) {
        let ms = |d: std::time::Duration| d.as_millis() as u64;
        // Spec 1684 (research R8): every reason named, zero included.
        let unread = device_code::UnreadReason::ALL
            .iter()
            .map(|r| format!("{}={}", r.as_str(), self.compressed_bundles_unread.get(r).copied().unwrap_or(0)))
            .collect::<Vec<_>>()
            .join(",");
        tracing::info!(
            compressed_bundles_read = self.compressed_bundles_read,
            compressed_bundles_unread = %unread,
            multi_bundle_sections = self.multi_bundle_sections,
            bundle_trailing_bytes = self.bundle_trailing_bytes,
            head_read_seconds = self.head_read.as_secs_f64(),
            "binary tier compressed offload bundles (spec 1684)"
        );
        let per_library = self
            .bundled_per_library
            .iter()
            .map(|(l, n)| format!("{l}={n}"))
            .collect::<Vec<_>>()
            .join(",");
        tracing::info!(
            matched = self.bundled_matched,
            corroborated = self.bundled_corroborated,
            per_library = %per_library,
            "binary tier bundled-library fingerprints (spec 1685)"
        );
        tracing::info!(
            device_code_objects = self.device_code_objects,
            targets_from_note = self.targets_from_note,
            targets_from_flags = self.targets_from_flags,
            device_bitcode = self.device_bitcode,
            device_bundles = self.device_bundles,
            device_bundles_compressed = self.device_bundles_compressed,
            hosts_embedding = self.hosts_embedding,
            hosts_embedding_unreadable = self.hosts_embedding_unreadable,
            device_skipped_host_bitcode = self.device_skipped_host_bitcode,
            device_skipped_unreadable = self.device_skipped_unreadable,
            "binary tier device code (spec 1682)"
        );
        tracing::info!(
            candidates = self.candidates,
            aliases_folded = self.aliases_folded,
            sonames_resolved_standard = self.sonames_resolved_standard,
            sonames_resolved_runpath = self.sonames_resolved_runpath,
            sonames_unresolved = self.sonames_unresolved,
            sonames_resolved_soname = self.sonames_resolved_soname,
            sonames_ambiguous = self.sonames_ambiguous,
            static_libraries = self.static_libraries,
            static_libraries_test_input_skipped = self.static_libraries_test_input_skipped,
            copies_folded = self.copies_folded,
            binaries_naming_files = self.binaries_naming_files,
            mib_read = self.bytes / (1024 * 1024),
            discover_ms = ms(self.discover),
            prepare_wall_ms = ms(self.prepare_wall),
            worker_read_ms = ms(self.read),
            worker_parse_ms = ms(self.parse),
            worker_hash_ms = ms(self.hash),
            worker_strings_ms = ms(self.strings),
            symbols_ms = ms(self.symbols),
            serial_ms = ms(self.loop_total.saturating_sub(self.prepare_wall)),
            "binary tier timing"
        );
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// The parallel stage hands results back in path order whatever the
    /// scheduling, including missing files, so the serial loop sees the
    /// walk order a single-threaded read would.
    /// The budget never admits more than its limit at once, except one
    /// oversized reservation on its own, and every waiter is eventually let in.
    #[test]
    fn read_budget_caps_bytes_in_flight() {
        let budget = ReadBudget::new(100);
        let peak = std::sync::atomic::AtomicU64::new(0);
        let now = std::sync::atomic::AtomicU64::new(0);
        let sizes: Vec<u64> = (0..64).map(|i| [10, 40, 70, 250][i % 4]).collect();
        std::thread::scope(|s| {
            for chunk in sizes.chunks(16) {
                let (budget, peak, now) = (&budget, &peak, &now);
                s.spawn(move || {
                    for &n in chunk {
                        budget.acquire(n);
                        let cur = now.fetch_add(n, std::sync::atomic::Ordering::SeqCst) + n;
                        assert!(cur <= 100 || cur == n, "{cur} bytes in flight with a 100-byte budget");
                        peak.fetch_max(cur, std::sync::atomic::Ordering::SeqCst);
                        std::thread::yield_now();
                        now.fetch_sub(n, std::sync::atomic::Ordering::SeqCst);
                        budget.release(n);
                    }
                });
            }
        });
        assert_eq!(*budget.in_flight.lock().unwrap(), 0);
        assert!(peak.load(std::sync::atomic::Ordering::SeqCst) >= 250, "the oversized reservation never ran");
    }

    #[test]
    fn prepare_chunk_keeps_path_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut paths = Vec::new();
        for i in 0..PREPARE_CHUNK {
            let p = dir.path().join(format!("f{i:03}"));
            if i % 7 != 3 {
                // Distinct sizes, so a misplaced result shows in `len`.
                std::fs::write(&p, vec![b'x'; 2048 + i * 37]).unwrap();
            }
            paths.push(p);
        }
        // Repeated: one schedule can come back in order by luck.
        for _ in 0..20 {
            let got = prepare_chunk(&paths, None);
            assert_eq!(got.len(), paths.len());
            for (i, r) in got.iter().enumerate() {
                match r {
                    None => assert_eq!(i % 7, 3, "file {i} exists but was not read"),
                    Some(p) => assert_eq!(p.len, (2048 + i * 37) as u64, "result {i} is another file's"),
                }
            }
        }
    }




    /// purl-spec § Character encoding: `+` in the ELF-note name must
    /// percent-encode to `%2B` just like the rpmdb path. Mirror of the
    /// regression tests in `scan_fs::package_db::rpm::tests`.







    #[test]
    fn empty_rootfs_yields_zero_binary_components() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read(
            dir.path(),
            &Default::default(),
            #[cfg(unix)]
            &Default::default(),
            &Default::default(), // record owners (spec 1536)
            &crate::scan_fs::package_db::exclude_path::ExclusionSet::default(),
            None, // no_binary_scan_mode
            None, // test_inputs
            None, // embedded paths (spec 1534)
        )
        .0
        .is_empty());
    }

    #[test]
    fn non_elf_files_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("script.sh"), b"#!/bin/sh\necho hi").unwrap();
        std::fs::write(dir.path().join("data.txt"), b"hello world").unwrap();
        assert!(read(
            dir.path(),
            &Default::default(),
            #[cfg(unix)]
            &Default::default(),
            &Default::default(), // record owners (spec 1536)
            &crate::scan_fs::package_db::exclude_path::ExclusionSet::default(),
            None, // no_binary_scan_mode
            None, // test_inputs
            None, // embedded paths (spec 1534)
        )
        .0
        .is_empty());
    }

    /// Minimal parseable ELF64 little-endian header (no program/
    /// section headers), padded past MIN_BINARY_SIZE_BYTES.
    fn minimal_elf64_bytes(total_len: usize) -> Vec<u8> {
        let mut b = vec![0u8; total_len.max(64)];
        b[..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
        b[4] = 2; // ELFCLASS64
        b[5] = 1; // little-endian
        b[6] = 1; // EV_CURRENT
        b[16] = 2; // e_type = ET_EXEC
        b[18] = 0x3E; // e_machine = EM_X86_64
        b[20] = 1; // e_version
        b[52] = 64; // e_ehsize
        b
    }

    /// Build intermediates (`.o` / `.a`) are dropped by the early gate
    /// before the full-file read — they must never surface as
    /// components, regardless of carrying a valid binary magic.
    #[test]
    fn object_files_are_dropped_as_build_intermediates() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("foo.o"), minimal_elf64_bytes(2048)).unwrap();
        std::fs::write(dir.path().join("libbar.a"), minimal_elf64_bytes(2048)).unwrap();
        assert!(read(
            dir.path(),
            &Default::default(),
            #[cfg(unix)]
            &Default::default(),
            &Default::default(), // record owners (spec 1536)
            &crate::scan_fs::package_db::exclude_path::ExclusionSet::default(),
            None, // no_binary_scan_mode
            None, // test_inputs
            None, // embedded paths (spec 1534)
        )
        .0
        .is_empty());
    }

    /// A `.o` under a `Python-<X.Y.Z>/` source tree still routes into
    /// the cpython umbrella — the early build-intermediate gate must
    /// not starve the python collapser (regression guard for the
    /// fall-through carve-out).
    #[test]
    fn python_source_tree_object_file_still_collapses() {
        let dir = tempfile::tempdir().unwrap();
        let tree = dir.path().join("Python-3.11.4/Modules");
        std::fs::create_dir_all(&tree).unwrap();
        std::fs::write(tree.join("foo.o"), minimal_elf64_bytes(2048)).unwrap();
        let entries = read(
            dir.path(),
            &Default::default(),
            #[cfg(unix)]
            &Default::default(),
            &Default::default(), // record owners (spec 1536)
            &crate::scan_fs::package_db::exclude_path::ExclusionSet::default(),
            None, // no_binary_scan_mode
            None, // test_inputs
            None, // embedded paths (spec 1534)
        )
        .0;
        assert_eq!(entries.len(), 1, "expected exactly the cpython umbrella");
        assert!(
            entries[0].purl.as_str().contains("cpython@3.11"),
            "got {}",
            entries[0].purl.as_str()
        );
    }

    /// Files beyond MAX_BINARY_SIZE_BYTES are rejected via metadata
    /// before any read (the sparse file here would be 500MB+ of
    /// zeroes if it were slurped).
    #[test]
    fn oversized_file_is_skipped_via_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("huge");
        let f = std::fs::File::create(&path).unwrap();
        f.set_len(elf::MAX_BINARY_SIZE_BYTES + 1).unwrap();
        assert!(read(
            dir.path(),
            &Default::default(),
            #[cfg(unix)]
            &Default::default(),
            &Default::default(), // record owners (spec 1536)
            &crate::scan_fs::package_db::exclude_path::ExclusionSet::default(),
            None, // no_binary_scan_mode
            None, // test_inputs
            None, // embedded paths (spec 1534)
        )
        .0
        .is_empty());
    }


    /// Regression test for the Docker-image usrmerge failure mode
    /// (reported: 917 of 954 `pkg:generic/` FPs had basename matches in
    /// dpkg `.list` but missed the path-containment check).
    ///
    /// Reproduces the exact mismatch: walker discovers the binary via
    /// a symlinked path (`/rootfs/bin/base64`), claim was recorded as
    /// the canonical path (`/rootfs/usr/bin/base64`) via the
    /// `insert_claim_with_canonical` helper (matching how the real
    /// dpkg / apk / pip readers populate the claim set). The
    /// `is_path_claimed` lookup at walker time MUST recognise the
    /// two paths refer to the same inode via canonicalization.
    #[cfg(unix)]
    #[test]
    fn claim_skip_recognizes_usrmerge_symlink_path() {
        use std::collections::HashSet;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();

        // Real /usr/bin directory with a dummy binary.
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::fs::write(root.join("usr/bin/base64"), b"not a real binary").unwrap();
        // /bin → usr/bin symlink (Debian usrmerge).
        std::os::unix::fs::symlink("usr/bin", root.join("bin")).unwrap();

        // Claim inserted via the production helper — dual-inserts raw
        // (rootfs.join("usr/bin/base64")) + parent-canonical forms so
        // the HashSet contains both representations the walker might
        // produce. Also records (dev, inode) for symlink-robust match.
        let mut claimed: HashSet<std::path::PathBuf> = HashSet::new();
        let mut inodes: HashSet<(u64, u64)> = HashSet::new();
        crate::scan_fs::package_db::insert_claim_with_canonical(
            &mut claimed,
            &mut inodes,
            root.join("usr/bin/base64"),
        );

        // Walker discovers the binary via the symlinked path.
        let walker_path = root.join("bin/base64");
        assert!(
            walker_path.exists(),
            "walker path must resolve via symlink"
        );
        assert_ne!(
            walker_path,
            root.join("usr/bin/base64"),
            "pre-canonicalization, walker path must differ from claim path"
        );

        // The claim-skip mechanism must recognise these as the same
        // via canonicalization on the walker side + the dual-insert
        // on the claim side.
        assert!(
            is_path_claimed(
                &walker_path,
                &claimed,
                #[cfg(unix)]
                &inodes
            ),
            "usrmerge: walker path via symlink MUST be recognised as claimed. \
             walker={walker_path:?}, claimed={claimed:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn claim_skip_without_symlink_still_works() {
        use std::collections::HashSet;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::fs::write(root.join("usr/bin/cat"), b"not a real binary").unwrap();

        let mut claimed: HashSet<std::path::PathBuf> = HashSet::new();
        let inodes: HashSet<(u64, u64)> = HashSet::new();
        claimed.insert(root.join("usr/bin/cat"));

        let walker_path = root.join("usr/bin/cat");
        assert!(
            is_path_claimed(&walker_path, &claimed, &inodes),
            "plain (non-usrmerge) claim match must still work"
        );
    }

    #[cfg(unix)]
    #[test]
    fn claim_skip_broken_symlink_does_not_panic() {
        use std::collections::HashSet;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // Symlink pointing at a nonexistent target — canonicalize fails.
        std::os::unix::fs::symlink("does-not-exist", root.join("dangling")).unwrap();

        let claimed: HashSet<std::path::PathBuf> = HashSet::new();
        let inodes: HashSet<(u64, u64)> = HashSet::new();
        let walker_path = root.join("dangling");
        // Must not panic; returns false (not claimed → file would
        // be processed if it were a valid binary, which it isn't).
        assert!(!is_path_claimed(&walker_path, &claimed, &inodes));
    }

    /// Test A1 from v3 plan — inode match catches a final-component
    /// symlink even when canonicalize's output form differs from the
    /// stored claim.
    #[cfg(unix)]
    #[test]
    fn claim_skip_via_inode_on_symlinked_library() {
        use std::collections::HashSet;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("usr/lib")).unwrap();
        std::fs::write(root.join("usr/lib/libfoo.so.1"), b"dummy").unwrap();
        // Symlink libfoo.so → libfoo.so.1 in the same directory.
        std::os::unix::fs::symlink("libfoo.so.1", root.join("usr/lib/libfoo.so")).unwrap();

        // Claim only the real file.
        let mut claimed: HashSet<std::path::PathBuf> = HashSet::new();
        let mut inodes: HashSet<(u64, u64)> = HashSet::new();
        crate::scan_fs::package_db::insert_claim_with_canonical(
            &mut claimed,
            &mut inodes,
            root.join("usr/lib/libfoo.so.1"),
        );

        // Walker discovers the symlink path.
        let walker_path = root.join("usr/lib/libfoo.so");
        assert!(walker_path.exists());

        // Must recognize the symlink as claimed (via inode — canonicalize
        // also works here, but inode is the robust fallback that
        // closes the class of bug for more exotic symlink situations).
        assert!(
            is_path_claimed(&walker_path, &claimed, &inodes),
            "symlink library MUST be recognized as claimed. \
             walker={walker_path:?}, claimed={claimed:?}, inodes={inodes:?}"
        );
    }

    /// Test A2 from v3 plan — hard link. Canonicalize CANNOT collapse
    /// hard links (different directory entries for the same inode).
    /// Inode match is the only robust path.
    #[cfg(unix)]
    #[test]
    fn inode_match_survives_hard_link() {
        use std::collections::HashSet;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::fs::write(root.join("usr/bin/a"), b"dummy").unwrap();
        // Hard link a → b in the same directory.
        std::fs::hard_link(root.join("usr/bin/a"), root.join("usr/bin/b")).unwrap();

        // Claim only `a`.
        let mut claimed: HashSet<std::path::PathBuf> = HashSet::new();
        let mut inodes: HashSet<(u64, u64)> = HashSet::new();
        crate::scan_fs::package_db::insert_claim_with_canonical(
            &mut claimed,
            &mut inodes,
            root.join("usr/bin/a"),
        );

        // Walker discovers `b` — different path, same inode.
        let walker_path = root.join("usr/bin/b");
        assert!(walker_path.exists());
        assert!(
            !claimed.contains(&walker_path),
            "raw path lookup must miss (hard link not path-equal)"
        );

        // Inode match is the only path that works here.
        assert!(
            is_path_claimed(&walker_path, &claimed, &inodes),
            "hard link MUST be recognized as claimed via inode match. \
             walker={walker_path:?}, inodes={inodes:?}"
        );
    }
}
