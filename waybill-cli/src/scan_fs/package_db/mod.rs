//! Read installed-package databases from a filesystem root.
//!
//! Two formats supported this round:
//! - **dpkg**: `<root>/var/lib/dpkg/status` (Debian, Ubuntu, derivatives)
//! - **apk**: `<root>/lib/apk/db/installed` (Alpine, Wolfi)
//!
//! The dispatcher tries both and returns whichever parses cleanly. In
//! the rare case a rootfs has *both* (it shouldn't; no real distro
//! does), entries are returned in the order the readers were tried —
//! dpkg first, then apk. The scan pipeline de-duplicates by PURL so
//! that scenario's output is still well-formed.

pub mod alpm;
pub mod apk;
pub mod bazel;
pub mod brew;
pub mod cargo;
pub mod cmake;
/// Spec 1535 (#1565): declared downloads and the datasets among them.
pub(crate) mod cmake_download;
pub mod cocoapods;
pub mod composer;
pub mod conan;
pub(crate) mod forge;
pub mod git_submodule;
pub(crate) mod installed_lib;
pub mod dart;
pub mod declared_license;
pub mod nix;
mod control_file;
pub mod copyright;
pub mod dpkg;
pub mod elixir;
pub mod erlang;
pub mod exclude_path;
pub mod file_hashes;
pub mod gem;
pub mod go_binary;
pub mod golang;
pub mod gradle;
pub mod haskell;
// Milestone 188 (#455) — Helm chart reader. Auto-detects Chart.yaml
// at scan root; composes with other package-DB readers.
pub mod helm;
pub mod ipk_file;
pub mod kotlin_dsl;
pub mod maven;
pub mod maven_sidecar;
pub(crate) mod name_validation;
pub mod npm;
pub mod nuget;
pub mod opkg;
pub mod pants;
pub mod pants_resolve;
pub mod pants_common;
pub mod pants_go;
pub mod pants_jvm;
pub mod pants_shell;
pub mod pip;
// Milestone 664: promoted to pub(crate) so the shared walker in
// scan_fs/walk_registry/ can reuse should_skip_default_descent for its
// FR-002 base-name skip predicate (matches every reader's existing skip
// behavior — no operator-visible change).
pub(crate) mod project_roots;
pub mod rpm;
pub mod rpm_file;
pub mod rpmdb_sqlite;
pub mod scala;
pub mod swift;
pub mod vcpkg;
mod workspace;
pub mod yocto;

use std::path::{Path, PathBuf};

use waybill_common::types::hash::ContentHash;
use waybill_common::types::license::SpdxExpression;
use waybill_common::types::purl::Purl;

/// A parsed row from an OS package database, normalised to the shape
/// the scan pipeline consumes. `source_path` is the db file we read —
/// it goes straight into the resulting `ResolutionEvidence.source_file_paths`.
#[derive(Clone, Debug)]
pub struct PackageDbEntry {
    pub purl: Purl,
    pub name: String,
    pub version: String,
    pub arch: Option<String>,
    pub source_path: String,
    /// #1060 — further files the same component was discovered from,
    /// beyond `source_path`: every binary that dynamically links one
    /// soname, every interpreter of one collapsed CPython / OpenJDK
    /// version. Each is normalised and emitted like `source_path`.
    /// They were previously `"; "`-joined into `source_path`, where only
    /// the first was made rootfs-relative and the rest leaked the
    /// scanning host's absolute paths.
    pub extra_source_paths: Vec<String>,
    /// Raw dependency package names declared by this entry (dpkg's
    /// `Depends:` field, apk's `D:` field). Version constraints and
    /// alternative (`|`) separators are already tokenised into
    /// individual names here; the scan orchestrator looks each name
    /// up against the set of entries found in the same scan and drops
    /// any that don't resolve.
    pub depends: Vec<String>,
    /// Milestone 867 (#886) — the ecosystem the names in `depends` belong
    /// to, as asserted by the reader that read them.
    ///
    /// `None` means **this reader has not adopted**, and resolution falls
    /// back to deriving the ecosystem from this entry's own PURL type
    /// exactly as it did before. It is never an invitation to infer: an
    /// absent value means "unchanged", not "work it out" (FR-001a).
    ///
    /// This exists because a reader can legitimately emit a component whose
    /// PURL type differs from the ecosystem its dependency names live in —
    /// a bundler application emitted as `pkg:generic/<dir>` whose `depends`
    /// are gem names, for instance. Keying the lookup on the requirer's own
    /// type then misses every one of them, silently.
    pub depends_ecosystem: Option<String>,

    /// Free-form package supplier — for dpkg, the `Maintainer:` field
    /// (e.g. `"Matthias Klose <doko@debian.org>"`). Maps directly to
    /// CycloneDX `component.supplier.name`. `None` when the source db
    /// doesn't carry a supplier (apk's installed db has no equivalent
    /// per-package field).
    pub maintainer: Option<String>,
    /// Lifecycle scope (milestone 052) — replaces the prior
    /// `is_dev: Option<bool>` flag with a 4-variant typed enum
    /// (`Runtime`, `Development`, `Build`, `Test`). Maps directly
    /// to native fields per format: CDX `scope` + new
    /// `waybill:lifecycle-scope` property; SPDX 2.3 native
    /// `DEV/BUILD/TEST_DEPENDENCY_OF` relationship types via the
    /// matching `RelationshipType` variant; SPDX 3 `lifecycleScope`
    /// on `dependsOn`. `None` = source doesn't carry the
    /// distinction (dpkg, apk, venv `.dist-info`,
    /// `requirements.txt`).
    pub lifecycle_scope: Option<waybill_common::resolution::LifecycleScope>,
    /// Original unresolved requirement specifications for fallback-tier
    /// entries (`requirements.txt` lines, root `package.json`
    /// dependencies). Empty `Vec` for authoritative sources.
    /// Milestone 199: always-array shape. Drives the
    /// `waybill:requirement-ranges` property at serialization.
    pub requirement_ranges: Vec<String>,
    /// Source-kind marker for non-registry dependencies: `"local"`
    /// (file:), `"git"` (git+...), `"url"` (http(s)://...). `None`
    /// for normal registry-sourced components. Drives the
    /// `waybill:source-type` property at serialization.
    pub source_type: Option<String>,
    /// Licenses the source embedded directly on the entry.
    ///
    /// Two populations reach this field:
    ///
    /// - **OS package metadata** — apk, alpm, rpm, opkg, yocto and dpkg read a
    ///   license from the package database or control file. dpkg is the
    ///   exception that resolves out-of-band, from
    ///   `/usr/share/doc/<pkg>/copyright` in `scan_fs::mod.rs`.
    /// - **A project's own declared license** (#954) — read from the manifest a
    ///   main-module reader already parses, via
    ///   [`declared_license::resolve`](declared_license::resolve). At most one
    ///   element for that path: a reader combines several declarations into one
    ///   expression itself, because only the reader knows whether its
    ///   ecosystem's list means "and" or "or".
    ///
    /// Empty is ordinary, not a gap — most manifests in some ecosystems declare
    /// nothing, and some formats (`go.mod`, `Package.swift`, `pubspec.yaml`)
    /// have no license field at all.
    ///
    /// A value that would not canonicalise is stored verbatim rather than
    /// dropped; emission mints a non-listed license reference for it. So a
    /// non-empty entry here is not necessarily a valid SPDX expression.
    pub licenses: Vec<SpdxExpression>,
    /// Go-binary BuildInfo extraction status for diagnostic file-level
    /// entries (FR-015, milestone 003 US1). `Some("missing")` means the
    /// magic bytes were absent; `Some("unsupported")` means the format
    /// variant isn't implemented (pre-1.18 pointer-indirection). `None`
    /// for every non-diagnostic entry. Drives the
    /// `waybill:buildinfo-status` property at serialization.
    pub buildinfo_status: Option<String>,
    /// Traceability-ladder tier per research.md R13 (Milestone 002):
    /// `"deployed"` (installed-package-db entries — dpkg, apk, Python
    /// venv, npm `node_modules/`), `"analyzed"` (artefact files on
    /// disk, identified by filename + hash), `"source"` (lockfile
    /// entries without a corresponding install), `"design"` (unlocked
    /// manifest entries — requirements.txt ranges, root package.json
    /// fallback). `None` during transition to preserve compatibility
    /// with any PackageDbEntry construction site that hasn't been
    /// retrofitted yet. Trace-mode components carry `"build"` but
    /// don't flow through PackageDbEntry.
    pub sbom_tier: Option<String>,
    /// Milestone 004: canonical `waybill:evidence-kind` value per
    /// `contracts/schema.md`. One of:
    /// - `rpm-file` — `.rpm` artefact reader
    /// - `rpmdb-sqlite` — milestone-003 sqlite rpmdb reader (retrofit Q7)
    /// - `rpmdb-bdb` — legacy BDB rpmdb reader (US4)
    /// - `dynamic-linkage` — ELF DT_NEEDED / Mach-O LC_LOAD_DYLIB / PE IMPORT
    /// - `elf-note-package` — systemd Packaging Metadata Notes
    /// - `embedded-version-string` — curated heuristic scanner
    ///
    /// `None` on readers not yet retrofitted (milestones 001–003 non-rpm
    /// ecosystems). Drives the `waybill:evidence-kind` property at
    /// serialization; value space is enforced by a `debug_assert!` gate
    /// in `generate/cyclonedx/builder.rs`.
    pub evidence_kind: Option<String>,
    /// Milestone 004 US2 — file-level binary classifier (`"elf"` /
    /// `"macho"` / `"pe"`). Set only on file-level binary components
    /// emitted by the new `scan_fs::binary` reader.
    pub binary_class: Option<String>,
    /// Milestone 004 US2 — true when format-appropriate debug / symbol
    /// / version metadata is absent on a file-level binary component.
    pub binary_stripped: Option<bool>,
    /// Milestone 004 US2 — `"dynamic"` / `"static"` / `"mixed"` on
    /// file-level binary components.
    pub linkage_kind: Option<String>,
    /// Milestone 004 US2 — set to `Some(true)` on a file-level binary
    /// component when the Go BuildInfo extractor also matched on the
    /// same binary (R8 flat cross-link).
    pub detected_go: Option<bool>,
    /// Milestone 004 US2 — `"heuristic"` on components emitted via the
    /// curated embedded-version-string scanner (FR-025).
    pub confidence: Option<String>,
    /// Milestone 004 US2 — `"upx"` when a UPX packer signature was
    /// detected on a file-level binary component. `None` otherwise.
    pub binary_packed: Option<String>,
    /// Feature 005 US4 — the raw `<VERSION>-<RELEASE>` string from the
    /// rpmdb header (or `.rpm` artefact), preserved verbatim before any
    /// PURL encoding. Drives the `waybill:raw-version` property at
    /// serialization. `None` on non-rpm readers.
    pub raw_version: Option<String>,
    /// Parent/container component's PURL, when this entry was extracted
    /// from inside another physical artifact. Set by the Maven scanner
    /// on coords discovered inside a shade-plugin fat-jar's
    /// `META-INF/maven/<g>/<a>/` directories — the enclosing fat-jar's
    /// own PURL is recorded here so the downstream CDX emitter can nest
    /// this component under `component.components[]` on its parent.
    /// `None` on top-level (on-disk-as-their-own-file) components.
    pub parent_purl: Option<String>,
    /// Feature 005 US1 — role marker for packages that are part of a
    /// package-manager's own toolchain rather than an application
    /// dependency. Currently set to `Some("internal")` by the npm
    /// reader on packages under the canonical `**/node_modules/npm/node_modules/**`
    /// glob. Drives the `waybill:npm-role` CycloneDX component property.
    pub npm_role: Option<String>,
    /// Ecosystem that claims the bytes this component's identity was
    /// extracted from, when the same on-disk artifact is also owned
    /// by a package-database reader. Currently set by the Maven JAR
    /// walker to `Some("rpm")`, `Some("deb")`, or `Some("apk")` when
    /// embedded `META-INF/maven/.../pom.properties` identifies a
    /// Maven coord inside a JAR whose path is already claimed by an
    /// OS package-db reader (e.g. `/usr/share/java/guava/guava.jar`
    /// owned by a Fedora RPM). The Maven coord emits alongside the
    /// RPM/deb/apk component — same bytes, two valid identities for
    /// different downstream use cases. Drives the CDX property
    /// `waybill:co-owned-by` so consumers can filter to a single-
    /// identity view if they prefer. `None` on free-standing JARs.
    pub co_owned_by: Option<String>,
    /// Content hashes carried by the source manifest. npm
    /// `package-lock.json::integrity` (sha256 / sha384 / sha512) and
    /// Cargo.lock's `checksum` (sha256 hex) land here; dpkg / rpm /
    /// apk hashes are computed separately via `file_hashes.rs` and
    /// attached to `ResolvedComponent.hashes` in `scan_fs::mod.rs`
    /// after this reader returns. Empty by default; populated by
    /// readers that have manifest-level hashes available.
    pub hashes: Vec<ContentHash>,
    /// Feature 009: `Some(true)` when the entry was derived from a
    /// shaded JAR's `META-INF/DEPENDENCIES` file (ancestor dep with
    /// relocated bytecode inside the enclosing JAR). Consumers can
    /// filter on this to separate "linkable direct deps" from
    /// "bytecode-present shaded ancestors." Surfaced via CDX
    /// property `waybill:shade-relocation = true`.
    pub shade_relocation: Option<bool>,
    /// Milestone 023: generic per-component annotation bag. Each
    /// entry is emitted at SBOM-generation time as `waybill:<key>`:
    /// a CycloneDX `properties[]` entry, a SPDX 2.3 `annotations[]`
    /// envelope, and a SPDX 3 graph-element Annotation. Used by the
    /// binary scanner for fields like `waybill:elf-build-id`,
    /// `waybill:elf-runpath`, `waybill:elf-debuglink`; future
    /// per-binary-metadata milestones (024 Mach-O LC_UUID, 025 Go
    /// VCS, 026 version strings, 027 layer attribution) populate
    /// the same bag without requiring per-field schema migration.
    /// `BTreeMap` chosen over `HashMap` for deterministic emission
    /// order — byte-identity goldens depend on stable output.
    /// Default empty.
    pub extra_annotations: std::collections::BTreeMap<String, serde_json::Value>,
    /// Milestone 104 — role classification for binary-reader-discovered
    /// components (Application / SharedLibrary / Object / Other).
    /// `Some(_)` for components from `scan_fs/binary/`; `None` for
    /// every manifest- and lockfile-driven reader. Propagates verbatim
    /// to `ResolvedComponent.binary_role` and drives the format-native
    /// component-type field at emission time.
    pub binary_role: Option<waybill_common::resolution::BinaryRole>,
    /// Milestone 112 — build-inclusion status for golang source-tier
    /// entries. Set ONLY by the post-filter classification passes in
    /// `read_all()` (`go mod why` → `NotNeeded`; fallback-discovered
    /// with no higher-fidelity signal → `Unknown`); every reader
    /// constructs entries with `None`. Propagates verbatim to
    /// `ResolvedComponent.build_inclusion` (same plumbing as
    /// `lifecycle_scope`) and drives CDX `scope: "excluded"` +
    /// `waybill:build-inclusion` property / SPDX annotations at
    /// emission. `None` = production participation confirmed or
    /// assumed (pre-feature semantics, byte-identical emission).
    pub build_inclusion: Option<waybill_common::resolution::BuildInclusion>,
}

/// Hard failures a database reader can raise that MUST abort the scan
/// rather than degrade silently. Currently the only case is the npm
/// v1 lockfile refusal — per `contracts/cli-interface.md` the CLI must
/// emit a specific stderr message and exit non-zero rather than produce
/// a partial SBOM.
#[derive(Debug, thiserror::Error)]
pub enum PackageDbError {
    #[error(transparent)]
    Cargo(#[from] cargo::CargoError),
    /// Spec 1692: a cataloger's fatal error. It displays as the reader's
    /// own refusal and has no source, so the chain names it once (#748).
    #[error(transparent)]
    Catalog(#[from] crate::scan_fs::catalog::CatalogError),
}

/// Aggregate output of all package-db readers. Milestone-004 post-ship
/// fix for the binary-walker double-counting issue: when a file is
/// claimed by a package-db reader (dpkg `.list`, apk `R:`, pip `RECORD`),
/// the binary walker must skip its file-level + linkage-evidence
/// emissions for that path to avoid reporting the same file as both
/// `pkg:deb/…/coreutils` AND `pkg:generic/base64?file-sha256=…`.
///
/// `.note.package` + embedded-version-string emissions remain unconditional
/// because those surface signals the package-db can't produce (distro
/// self-identification, statically-linked TLS-library versions).
#[derive(Debug, Default)]
pub struct DbScanResult {
    /// Spec 1689: resolved components a cataloger built directly. Empty
    /// for every built-in cataloger; `scan_path` consumes them in #1483
    /// slice 3.
    pub catalog_components: Vec<waybill_common::resolution::ResolvedComponent>,
    /// Spec 1689: relationships among `catalog_components`.
    pub catalog_relationships: Vec<waybill_common::resolution::Relationship>,
    /// Spec 1690: facts no consumer took, as (cataloger, fact, serialised
    /// value). Empty for every built-in cataloger.
    pub catalog_facts: Vec<(&'static str, &'static str, serde_json::Value)>,
    /// Spec 1692: catalogers whose results are not in the document.
    pub cataloger_failures: Vec<crate::scan_fs::catalog::failures::CatalogFailure>,
    pub entries: Vec<PackageDbEntry>,
    /// Absolute rootfs-joined paths claimed by at least one package-db
    /// reader. Each claim is inserted in raw form + parent-canonical
    /// form so the walker's path matches against either representation
    /// on usrmerged rootfs.
    // Spec 1699: the binary tier was this field's one reader outside tests,
    // and now reads the same value through the catalog context. It stays
    // part of `read_all`'s result, which the unit tests check.
    #[cfg_attr(not(test), allow(dead_code))]
    pub claimed_paths: std::collections::HashSet<std::path::PathBuf>,
    /// (device, inode) pairs of every claimed file that exists at
    /// claim-insert time. Provides symlink-robust matching that closes
    /// the gap path-based matching leaves for hard links, canonicalize
    /// output-form differences, and multiarch path quirks. If the
    /// walker's binary and a claim share (dev, ino), they're the same
    /// physical file — no path-level reasoning required.
    // Spec 1699: the binary tier was this field's one reader outside tests,
    // and now reads the same value through the catalog context. It stays
    // part of `read_all`'s result, which the unit tests check.
    #[cfg_attr(not(test), allow(dead_code))]
    #[cfg(unix)]
    pub claimed_inodes: std::collections::HashSet<(u64, u64)>,
    /// #1531 (spec 1531, research R3): the claims made by an OS package
    /// database — dpkg, apk, alpm, opkg and rpm — and by nothing else.
    /// `claimed_paths` also holds `.ipk` archive claims, so it cannot
    /// answer "does an OS package own this file?". Every entry here is also
    /// in `claimed_paths`.
    pub os_claimed_paths: std::collections::HashSet<std::path::PathBuf>,
    /// The (device, inode) pairs of `os_claimed_paths`.
    #[cfg(unix)]
    pub os_claimed_inodes: std::collections::HashSet<(u64, u64)>,
    /// Spec 1536 (#1567): pip `RECORD` claims, held apart from
    /// `claimed_paths`. They name the owning `.dist-info` and do not stop
    /// binary analysis; see `scan_fs::binary::owned`.
    // Spec 1699: the binary tier was this field's one reader outside tests,
    // and now reads the same value through the catalog context. It stays
    // part of `read_all`'s result, which the unit tests check.
    #[cfg_attr(not(test), allow(dead_code))]
    pub record_owners: pip::RecordOwners,
    /// Feature 005 — non-fatal diagnostics collected during `read_all`.
    /// Surfaced into the SBOM's `metadata.properties` so consumers can
    /// detect degraded output without needing the scanner's log stream.
    pub diagnostics: ScanDiagnostics,
    /// M3 — Maven scan-subject coord identified during the JAR walk,
    /// either by `target_name` artifactId match or by the fat-jar
    /// heuristic (≥2 embedded `META-INF/maven/` entries in a
    /// non-OS-claimed JAR). Populated when waybill suppresses the
    /// primary coord from `components[]` because it represents the
    /// SBOM subject, not a dependency. `None` when no Maven scan
    /// subject was identified (non-Java target or plain-JAR layout).
    /// The orchestrator uses this to promote the real Maven PURL
    /// into `metadata.component` instead of the generic placeholder.
    pub scan_target_coord: Option<maven::ScanTargetCoord>,
    /// Milestone 664 US2 T047: BUILD file paths collected during the
    /// shared-walker pilot's single-pass descent. Threaded to
    /// `pants_go::enrich` (called from `scan_fs/mod.rs` outside
    /// `read_all`) to eliminate the previous pilot-plus-enrich double
    /// walk. Empty when the pilot did not run (feature-off / early
    /// return path) — `enrich` falls back to
    /// `pants_common::discover_build_files` in that case.
    pub pants_go_build_files: Vec<std::path::PathBuf>,
    /// Spec 1531 (#1531): parsed `.pc` and CMake version-file records.
    /// Not entries yet: `scan_fs::scan_path` turns them into entries after
    /// the binary scan, when OS ownership and binaries are both known
    /// (`installed_lib::resolve`).
    pub(crate) installed_lib_records: installed_lib::Phase1,
    /// Spec 1699: what the binary tier produced, apart from `entries`.
    /// Empty unless the cataloger list holds the binary tier (a scan's
    /// does; `read_all`'s default list does not) and it ran.
    pub(crate) binary_tier: crate::scan_fs::binary::TierResult,
    /// Milestone 665: the active `--no-binary-scan` mode for this scan,
    /// echoed back from the CLI layer so the emitter can add a
    /// document-scope `waybill:binary-scan-suppressed=<mode>` annotation
    /// in every output format. `None` when the flag was absent — the
    /// annotation is elided per FR-003 (byte-identity default path).
    #[allow(dead_code)] // consumed by T024 (emitter wire-up in scan_fs/mod.rs + generate/*)
    pub no_binary_scan_mode: Option<crate::cli::scan_cmd::BinaryScanMode>,
}

/// Non-fatal scan-time diagnostics accumulated during `read_all`. Drives
/// document-level CycloneDX `metadata.properties` entries so SBOM
/// consumers can detect degraded output (missing `/etc/os-release` fields,
/// etc.) without needing access to the scanner's log stream.
///
/// Intentionally open-ended — future scan-time diagnostics (rpmdb WAL
/// warnings, docker extraction failures) can be added without churning
/// cross-module signatures.
#[derive(Default, Debug, Clone)]
pub struct ScanDiagnostics {
    /// Spec 1535 (C229): the CMake reader's declared-download counts, as
    /// their wire value. `None` when no `file(DOWNLOAD)` was read.
    pub cmake_declared_downloads: Option<String>,
    /// Spec 1538 (C231): the CMake reader's fetch-declaration counts, as
    /// their wire value. `None` when no fetch declaration was read.
    pub cmake_fetch_coverage: Option<String>,
    pub cmake_build_tree_coverage: Option<String>,
    /// Spec 1614 (C237): the CMake reader's package-search counts, finished
    /// in `scan_fs` after the pairing pass. `None` when no search was read.
    pub(crate) cmake_find_coverage: Option<cmake::searches::FindCoverage>,
    /// Spec 1530 FR-011 (C222): the git-submodule reader's coverage.
    /// `None` when no `.gitmodules` file was seen.
    pub git_submodule_coverage: Option<git_submodule::SubmoduleCoverage>,
    /// Spec 1537 (research R3): each emitted submodule's directory and PURL,
    /// for the declared-requirements pass. Empty without `.gitmodules`.
    pub git_submodule_dirs: git_submodule::SubmoduleDirs,
    /// Spec 1543 (#1602): CMake link declarations, for the link pass.
    pub cmake_links: Vec<cmake::links::LinkDeclaration>,
    /// Spec 1653 US3: (a build's `CMakeLists.txt`, PURL it compiled
    /// against). Absolute; not a wire field.
    pub cmake_compile_edges: Vec<(PathBuf, String)>,
    /// #1154: the `go mod why` pass's outcome (C195/C196). `None` when no
    /// Go main module was found.
    pub go_mod_why: Option<GoModWhyStatus>,
    /// Fields from `/etc/os-release` that were absent or empty when the
    /// dpkg/apk/rpm readers tried to read them. Each entry is a string
    /// naming the missing field (e.g. `"ID"`, `"VERSION_ID"`).
    /// Deduplicated; insertion order preserved for determinism.
    pub os_release_missing_fields: Vec<String>,

    /// Milestone 061 (closes #119): document-level graph-completeness
    /// signal for the Go ecosystem. Aggregated from the milestone 058
    /// orphan classification + milestone 055 resolver's `LadderSummary`
    /// — populated by `golang::legacy::read()` on every Go-scan path
    /// and propagated up through `read_all` into format emitters'
    /// `metadata.properties[]` / document-level `annotations[]`.
    ///
    /// `None` ⇒ no Go scan happened, signal not applicable. `Complete`
    /// ⇒ zero orphans across `pkg:golang/...` components. `Partial`
    /// ⇒ one or more orphans (sibling `go_graph_completeness_reason`
    /// names the why).
    pub go_graph_completeness: Option<GraphCompleteness>,

    /// Comma-separated list of `<ecosystem>:<reason-class>` tokens
    /// explaining WHY `go_graph_completeness == Partial`. Empty when
    /// completeness is `Complete` or `None`. Format follows the
    /// milestone 061 FR-005 contract: tokens like
    /// `"go:unresolved-indirect-require"`, `"go:proxy-fetch-failed"`,
    /// joined with `,` when multiple classes contributed.
    pub go_graph_completeness_reason: Option<String>,

    /// Milestone 160 (T009): document-scope Go-transitive coverage
    /// signal produced by the milestone-055/091 ladder resolver via
    /// `compute_coverage()`. Distinct from `go_graph_completeness`
    /// (milestone 061) per research.md R1 — C104 signals whether we
    /// built a top-level component graph at all; C110 signals what
    /// fraction of Go modules had per-module transitive requires
    /// resolved via the ladder. Q1 reason-code-driven: `Unknown` when
    /// we couldn't measure (offline / GOPROXY off / go mod graph
    /// degraded); `Partial` when ≥1 module fell through to unresolved;
    /// `Complete` when every module resolved via steps 1–4. `None`
    /// ⇒ no Go scan happened (C110 annotation absent in output).
    pub go_transitive_coverage:
        Option<golang::graph_resolver::GoTransitiveCoverage>,

    /// Milestone 172: doc-scope count of Go modules whose FINAL
    /// resolution step was the m091 step-5 go.sum flat fallback (steps
    /// 1-3 of the m055/m091 ladder failed and go.sum was consulted for
    /// flat root→transitive edges). Emitted as the
    /// `waybill:go-transitive-fallback-count` annotation across CDX 1.6,
    /// SPDX 2.3, SPDX 3.0.1. `None` iff no Go scan happened (annotation
    /// absent per FR-002). `Some(0)` on healthy Go scans (annotation
    /// emitted with value `"0"` per Q1 clarification). `Some(N > 0)` on
    /// degraded scans. Source:
    /// `GoScanSignals.gosum_fallback_count` (aggregated across every
    /// workspace's `LadderSummary.gosum_fallback_count` in legacy.rs).
    pub gosum_fallback_count: Option<usize>,

    /// Milestone 173: doc-scope Go cache-warming outcome. Mirror of
    /// `GoScanSignals.cache_warming` propagated through the
    /// aggregator. `None` iff no Go workspace was discovered (matches
    /// the FR-011 emission gate — annotation absent for non-Go scans).
    /// `Some(_)` with mode `Off` / `PerWorkspace` / `OfflineInhibited`
    /// on Go-containing scans. Feeds the C118 + C119 doc-scope
    /// annotations.
    pub go_cache_warming: Option<golang::CacheWarmingResult>,

    /// Milestone 161 (T010): workspace-mode detection outcome for the
    /// C112 document-scope annotation. Distinct from
    /// `go_transitive_coverage` (C110) and `go_graph_completeness`
    /// (C104) per research.md R1 — this reports whether the scanned
    /// repo used `go.work` workspace mode and how many `use`d modules
    /// were discovered. `None` ⇒ no `go.work` at scanned root OR
    /// `GOWORK=off` (C112 annotation absent). `Some(Detected)` /
    /// `Some(Malformed)` both emit the C112 annotation at document
    /// scope with the appropriate value.
    pub go_workspace_mode:
        Option<golang::gowork::WorkspaceMode>,

    /// Milestone 217 (waybill#631): Go-toolchain root paths detected
    /// during the walker's scan. Each entry is the parent-of-src path
    /// (i.e., `$GOROOT`) of a skipped `module std` / `module cmd`
    /// `go.mod`. Sorted lex + deduplicated. `None` when no toolchain
    /// was observed (byte-identity for non-Go and Go-project-only
    /// scans — C136 annotation absent). Feeds the
    /// `ScanArtifacts.go_toolchains_detected` field for the C136
    /// `waybill:go-toolchain-detected` document-scope annotation.
    pub go_toolchains_detected: Option<Vec<std::path::PathBuf>>,
    // Milestone 218 (waybill#633): the scan-scoped cross-ecosystem
    // edges report is built inside `scan_fs::scan_path`'s resolver
    // loop (not inside `read_all`), so it does NOT live on this
    // struct. It flows directly onto `ScanResult` instead. See
    // `scan_fs::mod::xeco_report` for the accumulator.

    /// Milestone 107 FR-005a: scan-context ambiguities detected by the
    /// Yocto sysroot-vs-rootfs heuristic. Each entry is a free-form
    /// reason string explaining the conflict (e.g. "env-script present
    /// but filesystem shape suggests rootfs (init.d=true, ...)"). The
    /// downstream format emitters surface this via `waybill:scan-
    /// ambiguity` properties on SBOM metadata when populated.
    /// Deduplicated; insertion order preserved.
    pub scan_ambiguities: Vec<String>,

    /// Milestone 134 (closes #125): divergent-PURL collision records
    /// detected by the per-ecosystem dedup sites. Aggregated by the
    /// orchestrator at the end of `read_all` into a
    /// [`CollisionsSummary`](waybill_common::divergence::CollisionsSummary)
    /// emitted as a document-scope `waybill:purl-collisions-detected`
    /// annotation. Each entry's per-component surface
    /// (`waybill:duplicate-purl-divergent`) is already stamped on the
    /// owning `PackageDbEntry.extra_annotations` at construction time
    /// (cargo today; npm / maven / pip / gem / go-binary follow-ups
    /// converge on the same shape).
    pub divergence_records: Vec<waybill_common::divergence::DivergenceRecord>,

    /// Milestone 188 (#455) — Helm image-extraction mode signal for
    /// document-scope `waybill:image-extraction-completeness`
    /// annotation. `None` when the scan didn't touch a Helm chart
    /// (byte-identity per FR-016 / SC-005). `Some(Unrendered)` when
    /// waybill parsed a chart with default US2 line-based regex
    /// extraction. `Some(Rendered)` when `--helm-render` succeeded and
    /// waybill extracted from `helm template`-rendered output.
    ///
    /// Drives the document-scope `partial`/`full` annotation emitted
    /// at `generate/cyclonedx/metadata.rs`, `generate/spdx/*` (SPDX
    /// 2.3), and `generate/spdx/v3_*` (SPDX 3).
    pub helm_extraction_mode: Option<HelmExtractionMode>,

    /// Milestone 235 (Phase 6 US4): aggregate Gradle-resolution tier
    /// summary for the doc-scope `waybill:gradle-resolution-tier`
    /// annotation. `None` iff no Gradle project was touched
    /// (byte-identity per FR-006 for non-Gradle scans).
    /// `Some(summary)` when at least one Gradle project directory was
    /// discovered by the m235 walker; `aggregate_tier` names the
    /// winning tier (`subprocess` / `cache` / `static` / `lockfile-only`).
    /// `aggregate_mixed == true` when subprojects resolved via
    /// different tiers — the emitter surfaces `"mixed"` in that case.
    pub gradle_scan_summary: Option<gradle::ladder::GradleScanSummary>,

    /// Milestone 868 (#887) — what this scan learned about Pants resolve
    /// OWNERSHIP: how many resolves were classified from something weaker
    /// than a declaration, and how many discovered lockfiles nothing
    /// declares. `None` iff no Pex lockfile was found, which keeps
    /// non-Pants scans byte-identical (contract A-7).
    pub pants_resolve_summary: Option<pants::PantsResolveSummary>,

    /// Milestone 895 (#891) — count of `.cabal` dependency entries that were
    /// not valid package names and were skipped. `None` iff no `.cabal` file
    /// was read, which keeps non-Haskell scans byte-identical.
    pub haskell_parse_summary: Option<haskell::HaskellParseSummary>,
}

/// Milestone 188 (#455) — result-side classification of Helm
/// image-extraction fidelity for the document-scope
/// `waybill:image-extraction-completeness` annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelmExtractionMode {
    /// US2 default — line-based regex over unrendered `templates/*.yaml`.
    /// Templated image refs (`{{ .Values.image.tag }}`) emit with
    /// `waybill:image-ref-unresolved = "true"` markers.
    Unrendered,
    /// US3 opt-in — `helm template` shell-out succeeded. All Values
    /// placeholders resolved to concrete image strings. Wired by
    /// milestone 203 (#553).
    Rendered,
}

impl HelmExtractionMode {
    /// Wire-format string for the `waybill:image-extraction-completeness`
    /// document-scope annotation across CDX 1.6 / SPDX 2.3 / SPDX 3.
    /// Milestone 204 (#554). Determinism-critical — MUST match the
    /// values in the m071 parity catalog row C123 exactly.
    pub fn as_wire_str(&self) -> &'static str {
        match self {
            HelmExtractionMode::Unrendered => "partial",
            HelmExtractionMode::Rendered => "full",
        }
    }
}

/// Document-level completeness classification for the Go ecosystem
/// graph. Per Constitution Principle X (Transparency): when waybill
/// can't supply every transitive edge for `go.sum` components (typical
/// in `--offline` + empty cache + `// indirect` requires), the SBOM
/// MUST signal that limitation so consumers can distinguish "dead dep"
/// from "couldn't resolve."
///
/// Serializes as kebab-case for the document-level annotation values:
/// `complete` / `partial`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GraphCompleteness {
    /// All Go components emitted from `go.sum` have at least one
    /// incoming `dependsOn` edge. The graph is fully connected from
    /// the workspace root through transitive components.
    Complete,
    /// One or more Go components are orphans (no incoming
    /// `dependsOn`). Per-orphan reason carried via the milestone 061
    /// per-component `waybill:orphan-reason` annotation.
    Partial,
}

impl ScanDiagnostics {
    /// Record a missing os-release field. No-op if the same field was
    /// already recorded — preserves idempotency for readers that check
    /// the same field multiple times within a single scan.
    pub fn record_missing_os_release_field(&mut self, field: &str) {
        if !self.os_release_missing_fields.iter().any(|f| f == field) {
            self.os_release_missing_fields.push(field.to_string());
        }
    }

    /// Record a scan-context ambiguity (milestone 107 FR-005a). The
    /// reason string is preserved verbatim for downstream emission as
    /// a `waybill:scan-ambiguity` SBOM-metadata property.
    pub fn record_scan_ambiguity(&mut self, reason: &str) {
        if !self.scan_ambiguities.iter().any(|r| r == reason) {
            self.scan_ambiguities.push(reason.to_string());
        }
    }
}

/// Insert a claimed path into the set in BOTH raw and parent-canonical
/// forms AND (on unix) record the file's (device, inode) tuple.
///
/// The raw path form matches walker paths on plain (non-usrmerge)
/// rootfs. The parent-canonical form handles directory-level symlinks
/// (`/bin → usr/bin`). The (dev, inode) tuple handles final-component
/// symlinks and hard links — any two paths pointing to the same
/// physical file share the same tuple, bypassing path-form quirks
/// entirely.
///
/// Parent canonicalization rather than full-path canonicalization
/// because the file itself might not exist at claim time (some
/// `.list` entries reference files removed post-install), but the
/// parent directory's symlink resolution is stable and cheap.
// Retained for `#[cfg(test)]` regression tests in binary/mod.rs that
// exercise the claim-set / walker-path canonicalization behavior. All
// production callers moved to `insert_claim_with_canonical_cached`
// after the perf-follow-up profiling (measured 91ms → 27ms on
// dpkg::collect_claimed_paths).
//
// `#[allow(dead_code)]` (unconditional) — the test callers in
// binary/mod.rs are `#[cfg(unix)]`-gated too, so under
// `--all-targets` on Windows/CI the function otherwise trips
// `-D dead-code`. Keeping the wrapper documented + available.
#[allow(dead_code)]
pub(crate) fn insert_claim_with_canonical(
    claimed: &mut std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &mut std::collections::HashSet<(u64, u64)>,
    abs_path: std::path::PathBuf,
) {
    let mut ephemeral_cache = std::collections::HashMap::new();
    insert_claim_with_canonical_cached(
        claimed,
        #[cfg(unix)]
        claimed_inodes,
        abs_path,
        &mut ephemeral_cache,
    );
}

/// Cached variant of [`insert_claim_with_canonical`]. Reuses a
/// caller-provided `parent_cache` across successive calls in a tight
/// loop, collapsing redundant `fs::canonicalize()` syscalls for paths
/// that share a parent directory (common: hundreds of `/usr/bin/*` and
/// `/usr/lib/*` entries per package `.list`). Measured on
/// debian:12-slim: dpkg::collect_claimed_paths 91ms → 27ms (-70%).
///
/// The cache entry is `Option<PathBuf>` so both success AND failure
/// canonicalizations are memoized (a missing directory shouldn't get
/// re-canonicalized once per hit inside the same loop).
pub(crate) fn insert_claim_with_canonical_cached(
    claimed: &mut std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &mut std::collections::HashSet<(u64, u64)>,
    abs_path: std::path::PathBuf,
    parent_cache: &mut std::collections::HashMap<
        std::path::PathBuf,
        Option<std::path::PathBuf>,
    >,
) {
    if let (Some(parent), Some(basename)) = (abs_path.parent(), abs_path.file_name()) {
        let canonical_parent = parent_cache
            .entry(parent.to_path_buf())
            .or_insert_with(|| std::fs::canonicalize(parent).ok())
            .clone();
        if let Some(canonical_parent) = canonical_parent {
            let canonical = canonical_parent.join(basename);
            if canonical != abs_path {
                claimed.insert(canonical);
            }
        }
    }
    // Record (dev, inode) of both the symlink itself AND its resolved
    // target. If dpkg lists the symlink, walker walking the target
    // still matches via target's inode. If dpkg lists the target,
    // walker walking the symlink still matches via symlink's inode
    // (which in Unix semantics IS the target's inode — symlinks don't
    // have their own inode in the directory-entry sense; `metadata`
    // follows symlinks and `symlink_metadata` reveals the symlink
    // itself, which has its own inode on the filesystem).
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(meta) = std::fs::symlink_metadata(&abs_path) {
            claimed_inodes.insert((meta.dev(), meta.ino()));
        }
        if let Ok(meta) = std::fs::metadata(&abs_path) {
            claimed_inodes.insert((meta.dev(), meta.ino()));
        }
    }
    claimed.insert(abs_path);
}

/// G3 — filter `pkg:golang` source-tier emissions (from
/// `golang.rs`'s go.sum parsing) against the analyzed-tier set
/// produced by `go_binary.rs`'s BuildInfo extraction. When at least
/// one Go binary was scanned, retain only source-tier entries whose
/// `(name, version)` the BuildInfo confirms as linked. Source-tree-
/// only scans (no Go binary present → empty analyzed set) no-op.
///
/// go.sum lists every module the resolver ever touched, including
/// test-only transitives and indirect deps. BuildInfo lists what
/// the linker actually embedded in the compiled binary. When both
/// are available, BuildInfo is authoritative for "what ships" on
/// image-style scans (polyglot-builder-image was emitting 22
/// source-tier golang entries, only 7 of which were in any
/// scanned binary's BuildInfo — the other 15 were test/tool deps
/// that never linked).
///
/// Runs post-reader, pre-dedup. The existing Go-specific tier-
/// preference in `resolve::deduplicator::deduplicate` (source wins
/// over analyzed on same-coord collision) still applies to
/// surviving entries.
/// G4 (feature 007 US2 → milestone 049): tag `pkg:golang` source-tier
/// entries that are imported only from `_test.go` files with
/// `is_dev = Some(true)`, and drop tagged entries when `--include-dev`
/// is off (mirrors npm/Poetry/Pipfile semantics).
///
/// Pre-milestone-049 behavior was "drop everything not in the project's
/// direct prod imports", which collapsed legitimate transitive prod
/// deps (e.g., aws-sdk-go-v2 internals) into the test-only bucket.
/// Milestone 049 inverts the default: every go.sum entry is emitted
/// (FR-001), then we *only* tag the small subset that source-walking
/// proves is test-only — `test_imports - production_imports` at this
/// project's level. Indirect transitives (in go.sum, not directly
/// imported by either prod or test source here) pass through as prod.
///
/// We deliberately do NOT BFS through deps' go.mod `require` blocks
/// to EXPAND the tag set: a dep can declare a module in its own
/// go.mod purely for its tests (logrus declares testify), but that
/// doesn't mean a downstream consumer loads it in prod. Source-import
/// walking at the project boundary is the trustworthy signal.
///
/// What we DO propagate (kusari-cli scope-annotation gap, 2026-06)
/// is the inverse, conservative direction: a module reachable in the
/// resolved module graph ONLY through test-only roots — never from
/// any production root — provably cannot be linked into a production
/// build, so it inherits `Test` scope (testify's go-spew/go-difflib
/// closure). Any production path at all keeps a module untagged, so
/// the logrus→testify concern above never over-tags: a prod dep
/// declaring testify makes testify (and its closure) prod-reachable.
/// See `compute_go_test_only_closure`.
///
/// The filter no-ops when `production_imports` is empty (pure-binary
/// scans with no .go source to parse) — G3 alone already handles
/// those correctly.
fn apply_go_production_set_filter(
    entries: &mut Vec<PackageDbEntry>,
    production_imports: &std::collections::HashSet<String>,
    test_only_imports: &std::collections::HashSet<String>,
    include_dev: bool,
) {
    if production_imports.is_empty() && test_only_imports.is_empty() {
        return;
    }
    let test_closure =
        compute_go_test_only_closure(entries, production_imports, test_only_imports);
    let mut tagged_test_only = 0usize;
    let mut tagged_test_transitive = 0usize;
    for e in entries.iter_mut() {
        if e.purl.ecosystem() != "golang" {
            continue;
        }
        if e.sbom_tier.as_deref() != Some("source") {
            // Analyzed-tier (BuildInfo) entries pass through; G3 is
            // their authority.
            continue;
        }
        if test_only_imports.contains(&e.name) {
            // Milestone 052/part-2: Go's test-only-import detection
            // (per milestone 049's `_test.go` import-walk) maps to
            // the standards-defined `Test` scope. SPDX 2.3 emits
            // `TEST_DEPENDENCY_OF`; SPDX 3 emits
            // `lifecycleScope: "test"`; CDX emits
            // `scope: "excluded"` + `waybill:lifecycle-scope: "test"`.
            e.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Test);
            tagged_test_only += 1;
        } else if test_closure.contains(&e.name) {
            // Transitive test-only closure: reachable from a test-only
            // root, unreachable from every production root. Carries a
            // provenance discriminator so operators can distinguish
            // graph-derived scope from the direct `_test.go`
            // import-walk signal (Constitution Principle X, mirroring
            // milestone 091's `waybill:resolver-step`).
            e.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Test);
            e.extra_annotations.insert(
                "waybill:lifecycle-scope-derivation".to_string(),
                serde_json::Value::String("test-only-closure".to_string()),
            );
            tagged_test_transitive += 1;
        }
    }

    // Honor --include-dev: when off, drop tagged entries entirely.
    let mut dropped = 0usize;
    if !include_dev {
        let before = entries.len();
        entries.retain(|e| {
            if e.purl.ecosystem() != "golang" {
                return true;
            }
            if e.sbom_tier.as_deref() != Some("source") {
                return true;
            }
            !waybill_common::resolution::lifecycle_scope_is_legacy_dev(&e.lifecycle_scope)
        });
        dropped = before.saturating_sub(entries.len());
    }

    if tagged_test_only + tagged_test_transitive + dropped > 0 {
        tracing::info!(
            tagged_test_only,
            tagged_test_transitive,
            dropped_when_no_include_dev = dropped,
            production_imports = production_imports.len(),
            include_dev,
            "G4 classifier: tagged Go test-only modules; dropped tagged entries when --include-dev=off",
        );
    }
}

/// Compute the set of Go module paths reachable in the resolved
/// module graph ONLY through test-only roots — i.e. modules that
/// provably cannot participate in a production build.
///
/// Roots:
/// - test roots = `test_only_imports` (milestone 049's
///   `_test.go`-imports-minus-prod-imports set);
/// - production roots = every main-module entry's `depends` (the
///   non-`// indirect` go.mod requires, plus milestone 091's go.sum
///   flat-attach and issue #251's orphan backfill) minus the test
///   roots, unioned with `production_imports` as a fallback when no
///   synthetic main-module entry is present.
///
/// Because the go.sum flat-attach edges keep every go.sum-only module
/// production-rooted, this never tags a module whose build inclusion
/// is merely *unknown* — only modules the graph proves are reachable
/// exclusively through test code (e.g. testify's go-spew/go-difflib).
/// A module reachable from BOTH sides stays untagged (conservative;
/// matches milestone-049 R3's logrus→testify rationale).
///
/// Edges are taken from golang source-tier entries' `depends` lists,
/// which hold module paths matching `PackageDbEntry.name`.
fn compute_go_test_only_closure(
    entries: &[PackageDbEntry],
    production_imports: &std::collections::HashSet<String>,
    test_only_imports: &std::collections::HashSet<String>,
) -> std::collections::HashSet<String> {
    use std::collections::{HashMap, HashSet, VecDeque};

    if test_only_imports.is_empty() {
        return HashSet::new();
    }

    let mut edges: HashMap<&str, &[String]> = HashMap::new();
    let mut prod_roots: HashSet<&str> = HashSet::new();
    for e in entries {
        if e.purl.ecosystem() != "golang" || e.sbom_tier.as_deref() != Some("source") {
            continue;
        }
        edges.insert(e.name.as_str(), e.depends.as_slice());
        let is_main_module = e
            .extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module");
        if is_main_module {
            for dep in &e.depends {
                if !test_only_imports.contains(dep) {
                    prod_roots.insert(dep.as_str());
                }
            }
        }
    }
    for p in production_imports {
        prod_roots.insert(p.as_str());
    }

    let bfs = |roots: Vec<&str>| -> HashSet<String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut queue: VecDeque<&str> = VecDeque::new();
        for r in roots {
            if seen.insert(r.to_string()) {
                queue.push_back(r);
            }
        }
        while let Some(node) = queue.pop_front() {
            if let Some(deps) = edges.get(node) {
                for d in deps.iter() {
                    if seen.insert(d.clone()) {
                        queue.push_back(d.as_str());
                    }
                }
            }
        }
        seen
    };

    let prod_reachable = bfs(prod_roots.into_iter().collect());
    let test_reachable = bfs(test_only_imports.iter().map(String::as_str).collect());

    test_reachable
        .into_iter()
        .filter(|m| !prod_reachable.contains(m))
        .collect()
}

/// G5 (feature 007 US3): drop `pkg:golang` entries whose module path
/// matches the project's own go.mod `module` directive or a Go
/// binary's BuildInfo `mod` line. A project is never its own
/// dependency (spec FR-010 through FR-012).
///
/// Applies to ALL tiers (source + analyzed) — unlike G3/G4 which only
/// touch source-tier entries. BuildInfo emits the main module as an
/// analyzed-tier entry; the project-self filter must strip it
/// regardless of tier.
///
/// Milestone 053 FR-009: when an entry carries
/// `waybill:component-role: main-module` in its `extra_annotations`,
/// PRESERVE it — that's the new synthetic main-module component
/// emitted by `golang::build_main_module_entry()` per FR-001a, and
/// the SBOM is supposed to have it. The filter still drops every
/// OTHER entry whose name matches a main module — typically the
/// binary BuildInfo's emission of the same module path, which is
/// now redundant given the source-tree synthetic entry. Dedup
/// precedence: source-tree synthetic wins, binary-derived main-
/// module is dropped silently (FR-009).
fn apply_go_main_module_filter(
    entries: &mut Vec<PackageDbEntry>,
    main_modules: &std::collections::HashSet<String>,
) {
    if main_modules.is_empty() {
        return;
    }
    let before = entries.len();
    entries.retain(|e| {
        if e.purl.ecosystem() != "golang" {
            return true;
        }
        if !main_modules.contains(&e.name) {
            return true;
        }
        // Match for the project's own main module. Preserve only the
        // synthetic main-module entry (carries the C40 role tag);
        // drop binary BuildInfo's redundant emission and any other
        // self-reference per FR-009 dedup.
        e.extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module")
    });
    let dropped = before.saturating_sub(entries.len());
    if dropped > 0 {
        tracing::info!(
            dropped,
            main_modules = main_modules.len(),
            "G5 filter: dropped main-module self-references (preserving synthetic main-module entries per milestone 053 FR-009)",
        );
    }
}

/// G3 (milestone 050 redesign): when a Go binary is present in the
/// scanned rootfs, TAG every `pkg:golang` source-tier entry whose
/// `(name, version)` is NOT in the binary's BuildInfo with a
/// `waybill:not-linked = true` property. The annotation tells SBOM
/// consumers "this module was in go.sum but the linker did not embed
/// it in the compiled binary in this rootfs" — a precise signal for
/// scope-narrowing without throwing the data away.
///
/// Pre-milestone-050 behavior was to DROP non-linked entries (which
/// silently lost data — consumers had no way to recover it). The
/// new design preserves the data, lets consumers filter on the
/// annotation, and aligns with the milestone 049 pattern of
/// "tag-don't-drop" for test-only deps.
///
/// No-ops when no Go binary was scanned (linked set empty).
fn apply_go_linked_filter(entries: &mut [PackageDbEntry]) {
    let linked: std::collections::HashSet<(String, String)> = entries
        .iter()
        .filter(|e| {
            e.purl.ecosystem() == "golang"
                && e.sbom_tier.as_deref() == Some("analyzed")
        })
        .map(|e| (e.name.clone(), e.version.clone()))
        .collect();
    if linked.is_empty() {
        // No Go binary was scanned — pure source-tree path.
        // Nothing to tag against.
        return;
    }
    let mut tagged = 0usize;
    for e in entries.iter_mut() {
        if e.purl.ecosystem() != "golang" {
            continue;
        }
        if e.sbom_tier.as_deref() != Some("source") {
            continue;
        }
        // Milestone 053 FR-010: the synthetic main-module component
        // (carrying `waybill:component-role: main-module`) is the
        // linker root by definition, never a non-linked dep. Skip it
        // unconditionally — the binary's BuildInfo doesn't list the
        // main module among its `Deps[]`, so without this guard the
        // not-linked filter would falsely tag the project itself.
        if e.extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module")
        {
            continue;
        }
        if !linked.contains(&(e.name.clone(), e.version.clone())) {
            e.extra_annotations.insert(
                "waybill:not-linked".to_string(),
                serde_json::Value::Bool(true),
            );
            tagged += 1;
        }
    }
    if tagged > 0 {
        tracing::info!(
            tagged,
            linked_count = linked.len(),
            "G3 filter: tagged go.sum entries not confirmed by Go binary BuildInfo with waybill:not-linked",
        );
    }
}

/// Milestone 112 Part B — mark golang source-tier entries whose
/// production-build participation no signal can confirm with
/// `BuildInclusion::Unknown` (rendered as the consumer-visible
/// `waybill:build-inclusion: unknown` annotation at emission).
///
/// Targets exactly the fallback-discovered entries:
/// - `waybill:resolver-step: go-sum-fallback` (milestone 091's go.sum
///   transitive fallback), or
/// - `waybill:orphan-reason: flat-attached-fallback` (issue #251's
///   orphan backfill).
///
/// Exemptions (data-model.md state transitions, FR-010):
/// - BuildInfo-confirmed entries — a Go binary was scanned (golang
///   analyzed-tier entries exist) and the entry does NOT carry
///   `waybill:not-linked`: the linker proved production inclusion;
///   never marked Unknown.
/// - Main-module entries (`waybill:component-role: main-module`) —
///   exempt from all build-inclusion passes.
/// - Already-classified entries: `build_inclusion` already set by the
///   `go mod why` classification pass, or test-scoped
///   (`LifecycleScope::Test` — Unknown and a test classification are
///   mutually exclusive; a test verdict IS a classification), or named
///   in `classified` — the Part C handoff set of module paths that
///   received a definitive `go mod why` verdict. `ProdNeeded` verdicts
///   leave no per-entry state (FR-011 byte-stability for prod
///   components), so the handoff set is the only way this pass learns
///   a fallback-discovered module was confirmed prod-needed.
///
/// Runs LAST among the Go passes in `read_all()` so it observes final
/// post-filter, post-classification state. Never adds or removes
/// entries (FR-011).
fn apply_go_build_inclusion_unknown_markers(
    entries: &mut [PackageDbEntry],
    classified: &std::collections::HashSet<String>,
) -> usize {
    use waybill_common::resolution::{BuildInclusion, LifecycleScope};

    let buildinfo_present = entries.iter().any(|e| {
        e.purl.ecosystem() == "golang" && e.sbom_tier.as_deref() == Some("analyzed")
    });

    let mut marked = 0usize;
    for e in entries.iter_mut() {
        if e.purl.ecosystem() != "golang" || e.sbom_tier.as_deref() != Some("source") {
            continue;
        }
        if e.extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module")
        {
            continue;
        }
        if e.build_inclusion.is_some() {
            continue;
        }
        if e.lifecycle_scope == Some(LifecycleScope::Test) {
            continue;
        }
        if classified.contains(&e.name) {
            continue;
        }
        let fallback_discovered = e
            .extra_annotations
            .get("waybill:resolver-step")
            .and_then(|v| v.as_str())
            == Some("go-sum-fallback")
            || e.extra_annotations
                .get("waybill:orphan-reason")
                .and_then(|v| v.as_str())
                == Some("flat-attached-fallback");
        if !fallback_discovered {
            continue;
        }
        // FR-010: BuildInfo wins. Binary present + no not-linked tag
        // ⇒ the linker embedded this module; inclusion is confirmed.
        if buildinfo_present && !e.extra_annotations.contains_key("waybill:not-linked") {
            continue;
        }
        e.build_inclusion = Some(BuildInclusion::Unknown);
        marked += 1;
    }

    if marked > 0 {
        tracing::info!(
            marked,
            "build-inclusion pass: marked fallback-discovered Go modules with \
             waybill:build-inclusion: unknown (no higher-fidelity signal confirms \
             production-build participation)",
        );
    }
    marked
}

/// Milestone 112 Part C — `go mod why -m -vendor` build-graph
/// classification. Runs BETWEEN the existing Go filters (G3/G4/G5)
/// and the Part B unknown-marker pass so verdicts can remove modules
/// from Unknown eligibility.
///
/// Orchestration per contracts/go-toolchain-invocation.md:
/// - one invocation series per main module (workspace dir = parent of
///   the synthetic main-module entry's `source_path`, which is always
///   `<workspace>/go.sum`), gated per main module by the `go list all`
///   reliability preflight inside `mod_why::analyze_main_module`;
/// - shared 60s budget across all workspaces
///   (`WAYBILL_GO_MOD_WHY_BUDGET_MS` test override);
/// - multi-module trees: EVERY main module is asked about the UNION
///   of eligible module names (dedup may leave a shared module's
///   `source_path` naming only one go.sum) and verdicts merge with
///   needed-by-ANY precedence (`ProdNeeded` over `TestOnly` over
///   `NotNeeded` over `Unresolved`) — a module needed by ANY main
///   module is never excluded;
/// - skip classes (`disabled` / `no-toolchain` / per-workspace
///   degrades) never error the scan (FR-007).
///
/// Returns a [`GoModWhyOutcome`]: the classified-names handoff set
/// consumed by `apply_go_build_inclusion_unknown_markers`
/// (`ProdNeeded` verdicts set no entry state per FR-011, so the set
/// is the only signal) plus the verdict/skip counters feeding the
/// FR-013 observability summary emitted in `read_all`.
fn apply_go_mod_why_classification(entries: &mut [PackageDbEntry]) -> GoModWhyOutcome {
    use crate::scan_fs::package_db::golang::mod_why::{
        self, BudgetTracker, GoModWhyVerdict, SkipReason,
    };
    use waybill_common::resolution::LifecycleScope;
    use std::collections::{HashMap, HashSet};

    let mut outcome = GoModWhyOutcome::default();

    let is_main_module = |e: &PackageDbEntry| {
        e.extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module")
    };

    // Workspace discovery from synthetic main-module entries.
    let mut workspaces: Vec<std::path::PathBuf> = Vec::new();
    for e in entries.iter() {
        if e.purl.ecosystem() == "golang"
            && e.sbom_tier.as_deref() == Some("source")
            && is_main_module(e)
        {
            if let Some(dir) = std::path::Path::new(&e.source_path).parent() {
                let dir = dir.to_path_buf();
                if !workspaces.contains(&dir) {
                    workspaces.push(dir);
                }
            }
        }
    }
    if workspaces.is_empty() {
        return outcome;
    }
    outcome.go_workspaces_found = true;

    if mod_why::classification_disabled() {
        tracing::info!(
            "go-mod-why analysis skipped (disabled): --no-go-mod-why / \
             WAYBILL_NO_GO_MOD_WHY set; build-inclusion falls back to \
             unknown markers"
        );
        outcome.skipped = Some(SkipReason::Disabled.as_str());
        return outcome;
    }
    if !mod_why::toolchain_available() {
        tracing::warn!(
            "go-mod-why analysis skipped (no-toolchain): 'go' not found on \
             PATH; build-inclusion falls back to unknown markers"
        );
        outcome.skipped = Some(SkipReason::NoToolchain.as_str());
        return outcome;
    }

    let offline = std::env::var("WAYBILL_OFFLINE").is_ok();
    let buildinfo_present = entries.iter().any(|e| {
        e.purl.ecosystem() == "golang" && e.sbom_tier.as_deref() == Some("analyzed")
    });

    // Query set: the UNION of eligible golang source-tier module names
    // across the whole tree, asked of EVERY main module. Deliberately
    // NOT filtered to each workspace's own `source_path`: when two
    // main modules require the same module, cross-reader dedup keeps
    // ONE entry whose `source_path` names only one of the go.sum
    // files — a per-workspace filter would never ask the other main
    // module and the needed-by-ANY merge below would see only one
    // verdict. Asking a main module about a module it doesn't require
    // is harmless: `go mod why` answers `(main module does not need …)`
    // (rank 1), which any real ProdNeeded/TestOnly verdict outranks.
    let mut query: Vec<String> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for e in entries.iter() {
        if e.purl.ecosystem() != "golang"
            || e.sbom_tier.as_deref() != Some("source")
            || is_main_module(e)
            || e.build_inclusion.is_some()
            || e.lifecycle_scope == Some(LifecycleScope::Test)
        {
            continue;
        }
        // Issue #364 — exclude the synthetic stdlib entry from the
        // `go mod why` query input. Without this, `go mod why stdlib`
        // returns Unresolved (stdlib isn't tracked in the user's import
        // graph), which pads the FR-013 `analyzed=` / `unresolved=`
        // counts and trips existing degrade-matrix tests. stdlib's
        // build-inclusion stays None (= confirmed needed by default).
        if e.name == "stdlib" {
            continue;
        }
        // FR-010: BuildInfo-confirmed entries are exempt from all
        // build-inclusion passes — don't spend budget on them.
        if buildinfo_present && !e.extra_annotations.contains_key("waybill:not-linked") {
            continue;
        }
        if seen.insert(e.name.as_str()) {
            query.push(e.name.clone());
        }
    }
    if query.is_empty() {
        return outcome;
    }

    let budget = std::sync::Arc::new(BudgetTracker::from_env());
    let mut merged: HashMap<String, GoModWhyVerdict> = HashMap::new();

    // Milestone 771 US3 — partition workspaces by their governing
    // go.work scope. Members share a single `go list all` preflight
    // (FR-006); loose workspaces run their own (FR-008 fallback).
    let (scopes, loose) = mod_why::detect_go_work_scopes(&workspaces);
    let shared_cache = std::sync::Arc::new(std::sync::Mutex::new(
        mod_why::SharedPreflightCache::default(),
    ));
    // Build workspace → Arc<GoWorkScope> lookup so the parallel-worker
    // path can pass the right shared_scope per pop.
    let mut workspace_scope: HashMap<PathBuf, std::sync::Arc<mod_why::GoWorkScope>> =
        HashMap::new();
    for scope in scopes {
        let arc = std::sync::Arc::new(scope);
        for member in arc.members.iter() {
            workspace_scope.insert(member.clone(), arc.clone());
        }
    }
    let _ = loose; // loose set is implicit: workspaces not in workspace_scope

    // Milestone 771 US2 — bounded thread-pool over independent
    // workspaces. Each worker holds one synchronous `run_bounded`
    // subprocess at a time; concurrency cap = logical-CPU count
    // (research R3). Workers share the `Arc<BudgetTracker>` for
    // FR-004 (single 60s wall-clock budget across all workers).
    //
    // Log-line correlation (FR-005): every `warn!`/`info!` inside
    // `analyze_main_module` already carries `main_module = %..`
    // per m112 shape, so interleaved output remains grep-attributable.
    //
    // When workspace count <= 1 or available_parallelism() unavailable
    // we fall back to the serial path — matches pre-m771 behavior
    // exactly on tiny fixtures + preserves single-thread determinism
    // for any test relying on log ordering.
    let worker_count = mod_why::worker_count(workspaces.len());
    // #1154. `go list all` is memory-hungry enough to be OOM-killed in a
    // constrained container, and the kill takes the whole classification
    // pass with it. Derive a per-child `GOMEMLIMIT` from the cgroup
    // allowance so the Go GC works harder instead of the kernel killing
    // the process. Computed here because it needs `worker_count`: these
    // children share one cgroup, so each may only claim its share (see
    // `go_memory_limit_bytes` for the measurements).
    let go_memory_limit = mod_why::resolve_go_memory_limit(worker_count);
    if let Some(bytes) = go_memory_limit {
        tracing::debug!(
            gomemlimit_bytes = bytes,
            workers = worker_count,
            "go-mod-why: derived GOMEMLIMIT for `go` children from the cgroup memory limit"
        );
    }
    if worker_count == 1 || workspaces.len() <= 1 {
        // Serial fallback — byte-identical to pre-m771 behavior EXCEPT
        // for m771 US3 shared-preflight when a go.work scope is present.
        for workspace in &workspaces {
            let canon = std::fs::canonicalize(workspace).unwrap_or_else(|_| workspace.clone());
            let shared_scope = workspace_scope
                .get(&canon)
                .map(|arc| (&shared_cache, arc));
            let analysis = mod_why::analyze_main_module(
                workspace,
                &query,
                offline,
                &budget,
                shared_scope,
                go_memory_limit,
            );
            if let Some(reason) = analysis.skip_reason {
                outcome.skipped.get_or_insert(reason.as_str());
            }
            if analysis.workspace_active {
                outcome.workspace_modules += 1;
            }
            if analysis.preflight_spawned {
                outcome.preflight_invocations += 1;
            }
            for (module, verdict) in analysis.verdicts {
                merged
                    .entry(module)
                    .and_modify(|existing| {
                        if verdict_rank(verdict) > verdict_rank(*existing) {
                            *existing = verdict;
                        }
                    })
                    .or_insert(verdict);
            }
        }
    } else {
        // Parallel path — bounded thread-pool + mpsc reducer.
        let job_queue = std::sync::Arc::new(std::sync::Mutex::new(workspaces.to_vec()));
        let query_arc = std::sync::Arc::new(query.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let mut handles = Vec::with_capacity(worker_count);
        let workspace_scope_arc = std::sync::Arc::new(workspace_scope);
        for _ in 0..worker_count {
            let job_queue = job_queue.clone();
            let query_arc = query_arc.clone();
            let budget = budget.clone();
            let tx = tx.clone();
            let workspace_scope = workspace_scope_arc.clone();
            let shared_cache = shared_cache.clone();
            handles.push(std::thread::spawn(move || {
                loop {
                    let workspace = {
                        let mut q = job_queue.lock().expect("job queue mutex");
                        q.pop()
                    };
                    let Some(workspace) = workspace else {
                        break;
                    };
                    let canon = std::fs::canonicalize(&workspace)
                        .unwrap_or_else(|_| workspace.clone());
                    let shared_scope = workspace_scope
                        .get(&canon)
                        .map(|arc| (&shared_cache, arc));
                    let analysis = mod_why::analyze_main_module(
                        &workspace,
                        &query_arc,
                        offline,
                        &budget,
                        shared_scope,
                        go_memory_limit,
                    );
                    // Send may fail only if the receiver has been dropped,
                    // which only happens after the main thread finishes the
                    // reduce loop — worker exits cleanly in that case.
                    let _ = tx.send(analysis);
                }
            }));
        }
        // Drop the parent-side sender so `rx.recv()` returns Err(_)
        // once every worker has exited.
        drop(tx);
        // Reduce: pull analyses off the channel as workers produce them.
        while let Ok(analysis) = rx.recv() {
            if let Some(reason) = analysis.skip_reason {
                outcome.skipped.get_or_insert(reason.as_str());
            }
            if analysis.workspace_active {
                outcome.workspace_modules += 1;
            }
            if analysis.preflight_spawned {
                outcome.preflight_invocations += 1;
            }
            for (module, verdict) in analysis.verdicts {
                merged
                    .entry(module)
                    .and_modify(|existing| {
                        if verdict_rank(verdict) > verdict_rank(*existing) {
                            *existing = verdict;
                        }
                    })
                    .or_insert(verdict);
            }
        }
        // Join every worker to surface panics as test failures rather
        // than silent losses.
        for h in handles {
            let _ = h.join();
        }
    }
    outcome.elapsed_ms = budget.elapsed_ms();
    outcome.analyzed = merged.len();
    for verdict in merged.values() {
        match verdict {
            GoModWhyVerdict::ProdNeeded => outcome.prod += 1,
            GoModWhyVerdict::TestOnly => outcome.test += 1,
            GoModWhyVerdict::NotNeeded => outcome.not_needed += 1,
            GoModWhyVerdict::Unresolved => outcome.unresolved += 1,
        }
    }

    outcome.classified = apply_go_mod_why_verdicts(entries, &merged, buildinfo_present);
    outcome
}

/// Aggregated outcome of the milestone-112 `go mod why` pass — the
/// classified-names handoff set plus the FR-013 summary counters.
#[derive(Debug, Default)]
struct GoModWhyOutcome {
    /// Module names with an accepted verdict; consumed by
    /// `apply_go_build_inclusion_unknown_markers`.
    classified: std::collections::HashSet<String>,
    /// At least one Go main-module workspace was discovered — the
    /// FR-013 summary line is only emitted for Go source scans.
    go_workspaces_found: bool,
    /// Modules with a merged verdict (`analyzed=` in the summary).
    analyzed: usize,
    prod: usize,
    test: usize,
    not_needed: usize,
    unresolved: usize,
    /// First skip/degrade reason encountered, as the contract's
    /// kebab-case token (`skipped=<reason|none>` in the summary).
    skipped: Option<&'static str>,
    elapsed_ms: u128,
    /// Milestone 231 (FR-006): number of main-modules whose preflight
    /// ran with Go workspace mode active (a `go.work` was found in the
    /// ancestor chain OR `GOWORK` pointed at an explicit workspace).
    /// Reported as `workspace_modules=` on the summary log line so
    /// operators can correlate workspace scans with classification
    /// coverage.
    workspace_modules: usize,
    /// Milestone 775 (FR-015): count of actual `go list all`
    /// reliability-preflight subprocess spawns this scan. Reported as
    /// `preflight_invocations=` on the summary log line so operators —
    /// and an automated test — can observe the single-flight invariant
    /// without externally instrumenting the `go` binary.
    ///
    /// Counts SPAWNS, not requests: a request counter would report one
    /// per workspace both before and after m775 and would observe
    /// nothing. Expected value is one per distinct `go.work` scope plus
    /// one per loose workspace.
    preflight_invocations: usize,
}

/// What the `go mod why` build-inclusion pass did, for C195
/// `waybill:go-mod-why` and C196 `waybill:go-mod-why-reason` (#1154).
/// Without it a consumer cannot tell "classified, and every module is
/// needed" from "never classified": both leave every unclassified module
/// `build-inclusion: unknown` and none excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoModWhyStatus {
    /// `complete`, `partial` or `skipped`.
    pub status: &'static str,
    /// Why it was not complete; `None` when it was.
    pub reason: Option<&'static str>,
}

impl GoModWhyOutcome {
    /// `None` when the scan found no Go main module (no annotation).
    fn status(&self) -> Option<GoModWhyStatus> {
        if !self.go_workspaces_found {
            return None;
        }
        Some(match self.skipped {
            // Nothing was classified: skipped outright (disabled, no
            // toolchain, every preflight failed, or no budget left).
            Some(reason) if self.classified.is_empty() => GoModWhyStatus { status: "skipped", reason: Some(reason) },
            // Some main modules or chunks were classified, others not.
            Some(reason) => GoModWhyStatus { status: "partial", reason: Some(reason) },
            None if self.unresolved > 0 => GoModWhyStatus { status: "partial", reason: Some("unresolved-modules") },
            None => GoModWhyStatus { status: "complete", reason: None },
        })
    }
}

/// Needed-by-ANY merge precedence (spec edge case: a module needed by
/// only one of several main modules is NOT excluded).
fn verdict_rank(
    v: crate::scan_fs::package_db::golang::mod_why::GoModWhyVerdict,
) -> u8 {
    use crate::scan_fs::package_db::golang::mod_why::GoModWhyVerdict::*;
    match v {
        ProdNeeded => 3,
        TestOnly => 2,
        NotNeeded => 1,
        Unresolved => 0,
    }
}

/// Apply merged `go mod why` verdicts to entries (pure — separable
/// from the subprocess orchestration for unit testing with injected
/// verdict maps).
///
/// Per data-model.md state transitions:
/// - `ProdNeeded` — no entry state (FR-011 byte stability); the
///   returned handoff set is the only signal;
/// - `TestOnly` — `LifecycleScope::Test` +
///   `waybill:lifecycle-scope-derivation: go-mod-why` (no-op when
///   already test-tagged — never overwrite an existing derivation);
/// - `NotNeeded` — `BuildInclusion::NotNeeded` +
///   `waybill:build-inclusion-derivation: go-mod-why`, EXCEPT when the
///   entry already carries a test tag (never downgrade existing test
///   classifications);
/// - `Unresolved` — untouched; eligible for the unknown-marker pass.
///
/// Exemptions mirror the query-set filter: main-module entries,
/// already-classified entries, and BuildInfo-confirmed entries are
/// never modified.
fn apply_go_mod_why_verdicts(
    entries: &mut [PackageDbEntry],
    verdicts: &std::collections::HashMap<
        String,
        crate::scan_fs::package_db::golang::mod_why::GoModWhyVerdict,
    >,
    buildinfo_present: bool,
) -> std::collections::HashSet<String> {
    use crate::scan_fs::package_db::golang::mod_why::GoModWhyVerdict;
    use waybill_common::resolution::{BuildInclusion, LifecycleScope};
    use std::collections::HashSet;

    let mut classified: HashSet<String> = HashSet::new();
    for e in entries.iter_mut() {
        if e.purl.ecosystem() != "golang" || e.sbom_tier.as_deref() != Some("source") {
            continue;
        }
        if e.extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module")
        {
            continue;
        }
        // Issue #364 — the synthetic `pkg:golang/stdlib@v<version>`
        // component is always present in the production build by
        // definition. Skip mod-why classification (which would query
        // `go mod why stdlib` and get back "not-needed" because stdlib
        // isn't tracked in the user's import graph).
        if e.name == "stdlib" {
            continue;
        }
        if e.build_inclusion.is_some() {
            continue;
        }
        if buildinfo_present && !e.extra_annotations.contains_key("waybill:not-linked") {
            continue;
        }
        let Some(verdict) = verdicts.get(&e.name) else {
            continue;
        };
        match verdict {
            GoModWhyVerdict::ProdNeeded => {
                classified.insert(e.name.clone());
            }
            GoModWhyVerdict::TestOnly => {
                classified.insert(e.name.clone());
                if e.lifecycle_scope != Some(LifecycleScope::Test) {
                    e.lifecycle_scope = Some(LifecycleScope::Test);
                    e.extra_annotations.insert(
                        "waybill:lifecycle-scope-derivation".to_string(),
                        serde_json::Value::String("go-mod-why".to_string()),
                    );
                }
            }
            GoModWhyVerdict::NotNeeded => {
                classified.insert(e.name.clone());
                if e.lifecycle_scope == Some(LifecycleScope::Test) {
                    // Never downgrade an existing test tag.
                    continue;
                }
                e.build_inclusion = Some(BuildInclusion::NotNeeded);
                e.extra_annotations.insert(
                    "waybill:build-inclusion-derivation".to_string(),
                    serde_json::Value::String("go-mod-why".to_string()),
                );
            }
            GoModWhyVerdict::Unresolved => {}
        }
    }
    classified
}

/// Try every supported database reader against `rootfs` and return all
/// successful entries. Missing db files are not an error — a rootfs
/// with no apt/apk is just empty output. Only fail-closed errors (npm
/// v1 lockfile per FR-006) propagate as `Err`.
///
/// Spec 1689: every scan-wide input is on the [`CatalogContext`]
/// (`ctx.root` is an absolute path to a rootfs directory: the output of
/// `docker_image::extract` or a user-supplied `--path`).
pub fn read_all(
    ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
) -> Result<DbScanResult, PackageDbError> {
    read_all_with(
        ctx,
        crate::scan_fs::catalog::builtin::BUILTIN_CATALOGERS,
        crate::scan_fs::catalog::facts::DECLARED_FACTS,
    )
}

/// What a scan runs (spec 1699): [`read_all`] over the package readers
/// and then the binary tier, whose results come back in
/// [`DbScanResult::binary_tier`]. `read_all` itself runs the package
/// readers only, which is what `repo report` uses.
pub fn read_all_for_scan(
    ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
) -> Result<DbScanResult, PackageDbError> {
    read_all_with(
        ctx,
        &crate::scan_fs::catalog::builtin::SCAN_CATALOGERS,
        crate::scan_fs::catalog::facts::DECLARED_FACTS,
    )
}

/// [`read_all`] over a given cataloger list. Production passes the
/// built-in list; tests pass it plus a synthetic cataloger.
fn read_all_with(
    ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    catalogers: &[&dyn crate::scan_fs::catalog::Cataloger],
    declared_facts: &[&str],
) -> Result<DbScanResult, PackageDbError> {
    let crate::scan_fs::catalog::CatalogContext {
        root: rootfs,
        include_dev,
        scan_mode,
        include_declared_deps: _,
        scan_target_name: _,
        exclude_set,
        no_binary_scan,
        gradle: _,
        offline: _,
        include_vendored: _,
        inputs: _,
        rpm: _,
        go: _,
        helm: _,
        distro_version: _,
        os_id: _,
        claims: _,
        os_claims: _,
        include_test_binaries: _,
        file_tier: _,
        resolved: _,
        nix_closure: _,
        // Read by `build_pilot_registry` and `finalize_all` through `ctx`.
        deselected: _,
    } = *ctx;
    let mut out = Vec::new();
    let mut claimed: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();
    #[cfg(unix)]
    let mut claimed_inodes: std::collections::HashSet<(u64, u64)> =
        std::collections::HashSet::new();
    // #1531: OS-package claims are collected separately, then folded into
    // `claimed` right after the rpm claims, before anything reads it.
    let mut os_claimed: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();
    #[cfg(unix)]
    let mut os_claimed_inodes: std::collections::HashSet<(u64, u64)> =
        std::collections::HashSet::new();
    let mut diagnostics = ScanDiagnostics::default();

    // Feature 005 US2/US3: read os-release once per scan. `ID`
    // drives the deb/rpm/apk PURL namespace + distro-qualifier prefix
    // (falls back to `debian` when missing, with diagnostic emitted).
    // `VERSION_ID` becomes the version half of the qualifier (omitted
    // when missing). Both are recorded in ScanDiagnostics so the SBOM
    // surfaces whichever were missing in `metadata.properties`.
    //
    // v6 fix (conformance bug 1): use the rootfs-aware reader which
    // tries `/etc/os-release` first and falls back to
    // `/usr/lib/os-release` (per the os-release spec) when the primary
    // is missing. Ubuntu 24.04 ships `/etc/os-release` as a relative
    // symlink to `../usr/lib/os-release`; some layer-reorderings during
    // container-image extraction can leave the symlink dangling, which
    // was causing Ubuntu images to fall back to the `debian` namespace.
    let id_raw = crate::scan_fs::os_release::read_id_from_rootfs(rootfs);
    let distro_version =
        crate::scan_fs::os_release::read_version_id_from_rootfs(rootfs);
    // Spec 1696: the lowercased `ID`. Each OS-package reader turns it
    // into its PURL namespace with its own default (`debian`, `alpine`,
    // `arch`), verbatim and with no allowlist, so a derivative
    // distribution needs no code change (m135 FR-010, #1253).
    let os_id: Option<String> = id_raw.as_deref().filter(|id| !id.is_empty()).map(str::to_ascii_lowercase);
    if os_id.is_none() {
        diagnostics.record_missing_os_release_field("ID");
    }
    if distro_version.is_none() {
        diagnostics.record_missing_os_release_field("VERSION_ID");
    }

    // Spec 1696: the dpkg, apk, pacman, Homebrew and opkg readers ran
    // here, before the walk. They are catalogers now and finalize after
    // it; their entries are taken below, in front of everything else, so
    // the order of entries is what it was.
    // Milestone 107 US4 + milestone 128: BitBake recipe walker
    // with body-parser enrichment. Emits one
    // `pkg:generic/<recipe>@<version>?openembedded=true&layer=<layer>`
    // component per `.bb` file in a `meta-<vendor>/` layer tree.
    // Body-parsed for LICENSE, SRC_URI, SRCREV, HOMEPAGE, SUMMARY,
    // DESCRIPTION, DEPENDS, RDEPENDS, BBCLASSEXTEND per FR-001..FR-005.
    // Lowest tier in the FR-010 precedence ladder: declarations may
    // never have been built. Recipe components are `pkg:generic` and
    // opkg-installed ones `pkg:opkg`, so the two never share a PURL and
    // the deduplicator does not merge them; nothing is recorded in C56
    // for this pair (spec 1639 corrected an earlier claim that it was).
    // Milestone 664 US2 T059: yocto::recipe::read is now called
    // AFTER the shared-walker pilot binding below so it can consume
    // pilot-collected `.bbappend` + `layer.conf` paths. See the
    // yocto splice site right after `run_shared_walker_pilot`.

    // Milestone 664 US1 T033 + US2 T036+: consolidated shared-walker
    // registry for the migrated readers. Runs ONE walker over the
    // scan tree instead of N. Placed before the first migrated
    // reader's splice site so `shared_pilot` is in scope for every
    // splice below.
    //
    // Both rpm + ipk configs must be built up-front here so the shared
    // registry can pack them into their state slots.
    // Spec 1694: the catalogers run with a context that holds the
    // distribution version read above (the rpm-file reader takes it).
    let with_distro = crate::scan_fs::catalog::CatalogContext {
        distro_version: distro_version.as_deref(),
        os_id: os_id.as_deref(),
        ..*ctx
    };
    let mut shared_pilot = run_shared_walker_pilot(
        &with_distro,
        catalogers,
        declared_facts,
        rootfs,
        exclude_set,
        &mut diagnostics,
        no_binary_scan,
    )?;

    // Spec 1696: the entries of the five OS-package readers that ran
    // before the walk, in the order they ran.
    {
        use crate::scan_fs::walk_registry::ReaderId;
        for id in [ReaderId::DPKG, ReaderId::APK, ReaderId::ALPM, ReaderId::BREW, ReaderId::OPKG] {
            out.extend(shared_pilot.catalog.take_entries(id));
        }
    }
    // Milestone 107 US1+US3+US5: the opkg reader's two-signal sysroot
    // heuristic could not tell a root filesystem from an SDK sysroot
    // (FR-005a); recorded at the document level.
    if let Some(reason) = shared_pilot.catalog.resolve(&opkg::SCAN_AMBIGUITY) {
        diagnostics.record_scan_ambiguity(&reason);
    }
    // Milestone 107 US2: Yocto image-manifest reader. Walks
    // `build/tmp/deploy/images/<machine>/<image>.manifest` files and
    // emits one `pkg:opkg/<name>@<version>?arch=<arch>` per line —
    // same PURL ecosystem as opkg-installed, so the general deduplicator
    // merges identical coords. The opkg-installed entry survives (by
    // confidence and reader order, not milestone 105's ranking, which
    // was never wired) and the manifest's mechanism is recorded in C56,
    // `waybill:also-detected-via` (spec 1639).
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::YOCTO_MANIFEST));

    // Milestone 664 US2 T059+T029: yocto::recipe::read moved down
    // from its legacy position so it can consume pilot-collected
    // `.bbappend` + `layer.conf` + `.bb` paths. T029 (2026-08-23)
    // added `.bb` recipe paths — the last remaining scan-tree
    // safe_walk in the yocto reader family. Emission-order preserved
    // relative to downstream splices (pip / pants / etc. all follow this).
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::YOCTO_LAYERS));

    // Python: venv dist-info + lockfiles + requirements.txt per R13 tiers.
    // No fail-closed: an empty Python section is fine if the scan root
    // doesn't contain any Python artefacts.
    // Milestone 664 US2 T036: pip splice from consolidated shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::PIP));

    // Milestone 223: Pants pex-lockfile reader — Python packages from
    // `3rdparty/python/*.lock` (default glob) + `pants.toml`-declared
    // paths. Coexists with the pip reader via the m191 reconciler's
    // PURL-level dedup (lockfile-tier with hashes wins over
    // requirements.txt-tier without). Reader is a no-op (empty return,
    // no log) on repos without any Pex lockfiles per FR-007 / SC-003.
    let pants_components = shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::PANTS);
    // Milestone 868 (#887) / 1064 (#924): one doc-scope resolve-ownership
    // statement for the repository. Left `None` when no Pants lockfile was
    // found in any namespace, so non-Pants scans are unchanged.
    diagnostics.pants_resolve_summary = pants::PantsResolveSummary::merge(
        // Spec 1690, 1697: every producer returns its part as a fact, in
        // list order (the pants reader's first).
        shared_pilot.catalog.take_fact(&pants::RESOLVE_PART).into_iter().map(|(_, part)| part),
    );

    out.extend(pants_components);

    // Milestone 224: Pants coursier JVM lockfile reader — Maven
    // components from `3rdparty/jvm/*.lock` (default glob) +
    // `pants.toml` `[jvm.resolves]`-declared paths. Coexists with the
    // Maven reader (pom.xml, Gradle, ~/.m2/) via the m191 reconciler's
    // PURL-level dedup (lockfile-tier with hashes wins over pom-tier
    // without). No-op (empty return, no log) on repos without any
    // Pants coursier lockfiles per FR-007 / SC-003.
    // Milestone 664 US2 T045: pants_jvm splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::PANTS_JVM));

    // Milestone 225: Pants shell reader — BUILD-file walker for
    // `shell_source` / `shell_sources` / `shunit2_test` /
    // `shunit2_tests` targets, plus `pants.toml` `[shellcheck]` /
    // `[shfmt]` / `[shunit2]` version pins. Emits file-tier
    // `pkg:generic/*` components per resolved .sh file with SHA-256
    // + `waybill:pants-target` annotation, plus design-tier
    // components for pinned tools. No-op (empty return, no log) on
    // repos without any Pants BUILD files AND no pants.toml.
    // Milestone 664 US2 T046: pants_shell splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::PANTS_SHELL));

    // Milestone 226: Pants Go — toolchain-pin emission only. The
    // BUILD-walker enrichment portion (attaching
    // `waybill:pants-target` onto `pkg:golang/*` components) runs
    // as a post-reconciler pass in `scan_fs/mod.rs` at line ~1001
    // (see `pants_go::enrich`). Here we emit only the design-tier
    // `pkg:generic/go@<version>` component from `pants.toml`
    // `[golang] expected_version` (mirrors m225's shellcheck/shfmt
    // pattern). No-op when the pin is absent.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::PANTS_GO));
    // Spec 1694: the BUILD paths for `pants_go::enrich`, taken before the
    // catalog's remainder is closed.
    let pants_go_build_files = shared_pilot.catalog.resolve(&pants_go::BUILD_FILES).unwrap_or_default();

    // Spec 1536 (#1567): `RECORD` claims name an owner rather than joining
    // `claimed`, so the binary scan still analyses what a wheel vendors.
    // Spec 1696: the pip cataloger returns them as a fact; the Go binary
    // reader read it during dispatch.
    let record_owners = shared_pilot.catalog.resolve(&pip::RECORD_OWNERS).unwrap_or_default();
    // Spec 1699: the binary tier's entries are taken out here, before any
    // pass below runs over `out`, and returned apart: no pass over the
    // package readers' entries has ever seen a binary-tier entry.
    let binary_tier = crate::scan_fs::binary::TierResult {
        entries: shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::BINARY_TIER),
        owned: shared_pilot.catalog.resolve(&crate::scan_fs::binary::OWNED).unwrap_or_default(),
        archives: shared_pilot.catalog.resolve(&crate::scan_fs::binary::ARCHIVES).unwrap_or_default(),
        embedded_findings: shared_pilot.catalog.resolve(&crate::scan_fs::binary::EMBEDDED_FINDINGS).unwrap_or_default(),
        test_inputs: shared_pilot.catalog.resolve(&crate::scan_fs::binary::TEST_INPUTS),
    };

    // Node.js: the reader dispatches lockfile > node_modules > root
    // package.json internally.
    //
    // Spec 1692: npm is a cataloger, and its entries are spliced here,
    // where they always were. A v1 `package-lock.json` is a recoverable
    // cataloger error: the reader logs its warning, contributes nothing,
    // and the document records it (C255). It is recoverable for the
    // polyglot case of milestone 105 (FR-014): a stray v1 lockfile under
    // `third_party/` of a C/C++ project must not stop the other readers.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::NPM));

    // Milestone 003 ecosystem readers. Concrete implementations land in
    // the per-story tasks (US1 Go, US2 RPM, US3 Maven, US4 Cargo, US5
    // Gem). The stubs below return empty vectors today so the dispatcher
    // compose-order is settled and future story work only needs to touch
    // the individual reader module — no revisit of `read_all`.
    // Milestone 055 (T010 / T024 / T025): the new Go transitive-edge
    // resolver needs the global `--offline` flag to gate ladder steps 1
    // (`go mod graph`) and 3 (proxy fetch) per spec FR-005. The flag
    // lives at `cli::scan_cmd::offline` (line ~583) but is not yet
    // threaded through `scan_path` → `read_all` → `golang::read`. T024
    // and T025 will plumb it via a new parameter on `read_all` (and on
    // `scan_path` upstream); until then the resolver assumes
    // `offline=false` (network-permitted), which matches the default
    // CLI behavior. Empty `$GOMODCACHE` + missing `go` toolchain still
    // triggers the proxy-fetch path, so the headline US1 behavior works
    // even without the flag being threaded — T010 records this as a
    // known limitation.
    // Milestone 664 US2 T058: thread pilot-collected go.mod paths so
    // `golang::read` can skip its internal `candidate_project_roots`
    // safe_walk. `None` on empty means legacy fallback still runs.
    let golang_entries = shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::GOLANG);
    // Spec 1694: the reader's signals, distributed below as before.
    let go_signals = shared_pilot.catalog.resolve(&golang::SIGNALS).unwrap_or_default();
    out.extend(golang_entries);

    // Milestone 061 (closes #119): propagate the Go ecosystem's
    // graph-completeness aggregate from `golang::read()`'s GoScanSignals
    // into the document-level `ScanDiagnostics` that flows up to the
    // format emitters. Per spec FR-005/FR-006/FR-007, each format's
    // metadata builder reads these fields and emits the doc-level
    // `waybill:graph-completeness` + `*-reason` annotations.
    diagnostics.go_graph_completeness = go_signals.graph_completeness;
    if !go_signals.graph_completeness_reasons.is_empty() {
        // Tokens carry the bare reason class from legacy.rs; prefix
        // with the ecosystem name here so the final annotation value
        // disambiguates across multi-ecosystem scans (`go:<class>`).
        let prefixed: Vec<String> = go_signals
            .graph_completeness_reasons
            .iter()
            .map(|r| format!("go:{r}"))
            .collect();
        diagnostics.go_graph_completeness_reason = Some(prefixed.join(","));
    }
    // Milestone 160 (T010): propagate the ecosystem-wide
    // `GoTransitiveCoverage` signal into the doc-level ScanDiagnostics,
    // which flows through ScanResult into the format emitters for the
    // C110/C111 doc-scope annotations.
    diagnostics.go_transitive_coverage = go_signals.go_transitive_coverage;
    // Milestone 172: propagate the ecosystem-wide step-5 fallback count
    // to the doc-scope `waybill:go-transitive-fallback-count` annotation
    // channel. Gate on coverage-presence: `None` iff no Go workspace was
    // scanned (annotation absent per FR-002); `Some(N)` iff Go was
    // scanned (annotation emitted with value `"N"`, including `"0"` on
    // healthy scans per Q1 clarification).
    if diagnostics.go_transitive_coverage.is_some() {
        diagnostics.gosum_fallback_count = Some(go_signals.gosum_fallback_count);
    }
    // Milestone 173: propagate cache-warming outcome from the Go
    // signals aggregator into the doc-level ScanDiagnostics for the
    // C118/C119 annotations. Clone required because `go_signals` is
    // read-only after the aggregation loop; `CacheWarmingResult` is
    // small (mode enum + Vec<WorkspaceFailure>).
    diagnostics.go_cache_warming = go_signals.cache_warming.clone();
    // Milestone 161 (T011): propagate workspace-mode detection outcome
    // into the doc-level ScanDiagnostics for the C112 annotation.
    diagnostics.go_workspace_mode = go_signals.workspace_mode;
    // Milestone 217 (waybill#631): propagate the Go-toolchain-detected
    // observation into the doc-level ScanDiagnostics for the C136
    // annotation. Empty vec → None (annotation absent); non-empty vec
    // → Some(vec) (annotation emitted).
    if !go_signals.toolchain_roots_detected.is_empty() {
        diagnostics.go_toolchains_detected =
            Some(go_signals.toolchain_roots_detected.clone());
    }
    // Spec 1696: the sqlite rpm database reader's entries, where
    // `rpm::read` was called. Its file claims arrive with every other
    // cataloger's below (v5 Phase B: rpm-owned file claim-skip).
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::RPM));
    // Spec 1696: what the catalogers claimed. OS-package claims join the
    // OS set; every claim joins the shared set below.
    let catalog_claims = shared_pilot.catalog.take_claims();
    os_claimed.extend(catalog_claims.os.paths);
    #[cfg(unix)]
    os_claimed_inodes.extend(catalog_claims.os.inodes);
    // #1531: fold the OS claims into the shared set. Nothing reads
    // `claimed` before this point, so its contents for every consumer
    // below are exactly what they were when OS readers wrote to it
    // directly.
    claimed.extend(os_claimed.iter().cloned());
    #[cfg(unix)]
    claimed_inodes.extend(os_claimed_inodes.iter().copied());
    // Spec 1689: paths claimed by catalogers join the shared set here,
    // before the readers below that consult it.
    claimed.extend(catalog_claims.all.paths);
    #[cfg(unix)]
    claimed_inodes.extend(catalog_claims.all.inodes);
    // v9 Phase O: go_binary runs AFTER rpm's claim-path collection so
    // its diagnostic emissions (Unsupported / Missing BuildInfo) can
    // be suppressed for Go toolchain binaries owned by an rpm/deb/apk
    // package. Without the reorder, the claim set would be empty at
    // the time go_binary iterates, and golang-owned `link`/`compile`/
    // `asm` tools (which ship with intentionally unreadable BuildInfo)
    // would leak as `pkg:generic/link` etc.
    // Spec 1696: go_binary is a cataloger that reads the claims of the
    // catalogers listed before it; a claiming cataloger listed after it
    // rejects it, which is the order rule the comment above describes.
    let _ = include_dev;
    let _ = exclude_set;
    let go_binary_entries =
        shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::GO_BINARY);
    let go_binary_main_modules = shared_pilot.catalog.resolve(&go_binary::MAIN_MODULES).unwrap_or_default();
    // Milestone 050: capture binary count BEFORE moving entries
    // into `out`, for the source-tree-no-binary scope hint emitted
    // after the G3/G4/G5 chain finishes.
    let go_binary_entries_count = go_binary_entries.len();
    out.extend(go_binary_entries);
    // Milestone 664 US1 T033: rpm_file + ipk_file splices at their
    // original read_all positions (splice source: shared_pilot bound
    // earlier, before the pip splice). Order preserved to minimize
    // diff surface + preserve any read_all-scoped positional
    // dependencies with non-migrated readers.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::RPM_FILE));
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::IPK_FILE));

    // Milestone 188 (#455) — Helm chart reader. Auto-detects
    // `<rootfs>/Chart.yaml` presence per research §R1. `HelmRenderMode`
    // is passed via env var (WAYBILL_HELM_RENDER=1 set by scan_cmd.rs
    // when the operator passes `--helm-render`), matching the m102
    // WAYBILL_INCLUDE_VENDORED precedent for avoiding read_all
    // signature-churn. Composability preserved per m188 Clarifications
    // Q1 — helm components emit alongside other package-DB readers.
    // Spec 1697: Helm is a cataloger; its options come from the context,
    // and how the chart was extracted comes back as a fact.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::HELM));
    diagnostics.helm_extraction_mode = shared_pilot.catalog.resolve(&helm::EXTRACTION_MODE);
    // Spec 1696: maven is a cataloger that reads the claims of the
    // catalogers listed before it.
    let maven_entries = shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::MAVEN);
    let scan_target_coord = shared_pilot.catalog.resolve(&maven::SCAN_TARGET_COORD);
    out.extend(maven_entries);
    // Milestone 106 US3 (closes #277): Gradle source-tree readers
    // (`gradle.lockfile` + `buildscript-gradle.lockfile`). Emits
    // `pkg:maven/<g>/<a>@<v>` PURLs so it shares deps.dev enrichment
    // with the existing Maven path. Buildscript entries carry
    // `LifecycleScope::Build` so the existing milestone-052 emission
    // path tags them `scope: "excluded"` (CDX) /
    // `BUILD_DEPENDENCY_OF` (SPDX 2.3) automatically.
    // Milestone 664 US2 T041: gradle splice from shared-walker pilot.
    // Its scan summary was returned as a fact and is already in `diagnostics`.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::GRADLE));
    // Milestone 122 US2: Kotlin DSL Gradle source-tree reader. Regex-
    // extracts deps from `build.gradle.kts` + resolves `libs.<alias>`
    // references against `gradle/libs.versions.toml` version catalogs.
    // Emits `pkg:maven/<group>/<name>@<version>` design-tier components
    // gated by `include_dev` per clarification Q5. Multi-module
    // workspaces synthesize a `pkg:generic/<rootProject.name>@0.0.0`
    // workspace-root per FR-007. KMP source-set provenance rides
    // `waybill:kmp-source-set` as a JSON-encoded array per FR-006.
    // Milestone 664 US2 T042: kotlin_dsl splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::KOTLIN_DSL));
    // Milestone 122 US1: Swift Package Manager source-tree reader.
    // Parses `Package.resolved` lockfiles (v1/v2/v3 schema) and emits
    // `pkg:swift/<host>/<namespace>/<name>@<version>` PURLs per the
    // purl-spec swift type. `Package.swift` is detected (signals
    // SwiftPM project root) but never parsed for content in v0.1.
    // Milestone 664 US2 T052: swift splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::SWIFT));
    // Milestone 106 US4 (closes #275): NuGet source-tree reader for
    // `.csproj` / `.vbproj` / `.fsproj` with packages.lock.json
    // precedence, Directory.Packages.props (CPM) fallback, and
    // PrivateAssets-driven lifecycle-scope mapping. Emits
    // `pkg:nuget/<name>@<version>` PURLs feeding the existing
    // deps.dev enrichment path.
    // Milestone 664 US2 T044: nuget splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::NUGET));
    // Cargo supports v1-v4 and fails closed on unknown format versions.
    //
    // Milestone 134: the cargo reader now also returns per-collision
    // `DivergenceRecord`s. They land in `diagnostics.divergence_records`
    // for downstream aggregation into the document-scope
    // `waybill:purl-collisions-detected` annotation.
    // Spec 1692: cargo is a cataloger. Its entries are spliced here, where
    // they always were, and its divergence records arrive as a fact. An
    // unsupported `Cargo.lock` version is a fatal cataloger error, which
    // ended the scan when the pilot returned.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::CARGO));
    diagnostics
        .divergence_records
        .extend(shared_pilot.catalog.resolve(&cargo::DIVERGENCES).unwrap_or_default());
    // Milestone 664 US2 T038: gem splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::GEM));

    // Milestone 102: C/C++ source-tree readers (Bazel + CMake +
    // vcpkg + Conan). Skip-with-warn on parse errors per FR-015;
    // cross-platform (no `#[cfg(unix)]` per FR-013); zero new
    // Cargo deps (workspace `regex` + `serde_json` reused).
    // Milestone 664 US2 T055: bazel splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::BAZEL));
    // Milestone 664 US2 T056: cmake splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::CMAKE));
    diagnostics.cmake_declared_downloads = shared_pilot.catalog.resolve(&cmake_download::DECLARED_DOWNLOADS);
    // Milestone 664 US2 T053: vcpkg splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::VCPKG));
    // Milestone 664 US2 T054: conan splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::CONAN));
    // Spec 1530 (#1515): git submodules, and their C222 coverage.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::GIT_SUBMODULE));
    diagnostics.git_submodule_coverage = shared_pilot.catalog.resolve(&git_submodule::COVERAGE);
    diagnostics.git_submodule_dirs = shared_pilot.catalog.resolve(&git_submodule::DIRS).unwrap_or_default();
    // Spec 1693: taken here, before the catalog's remainder is closed.
    let installed_lib_records = shared_pilot.catalog.resolve(&installed_lib::RECORDS).unwrap_or_default();
    let mut cmake_fetches = shared_pilot.catalog.resolve(&cmake::FETCHES).unwrap_or_default();

    // Milestone 139: CocoaPods (iOS) ecosystem reader. One main-module
    // per project root (FR-012 + Q1 cascade) + lockfile-driven (FR-002)
    // + design-tier from Podfile (FR-005) + deployed-tier from
    // Pods/Manifest.lock (FR-006 + Q3). Subspecs encode via PURL
    // `#subpath` (per purl-spec). Zero new Cargo deps.
    // Milestone 664 US2 T048: cocoapods splice from shared-walker pilot.
    let _ = include_dev; // cocoapods reader ignores this arg.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::COCOAPODS));

    // Milestone 138: PHP/Composer ecosystem reader. One main-module
    // per `composer.json` (FR-012) + lockfile-driven (FR-002) +
    // design-tier (FR-005) + deployed-tier (FR-006 via installed.json)
    // emission with lockfile-orphan drift detection. Pure-Rust JSON
    // via `serde_json`; zero new Cargo deps.
    // Milestone 664 US2 T049: composer splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::COMPOSER));

    // Milestone 137: Dart/Flutter pub ecosystem reader. One
    // main-module per `pubspec.yaml` (FR-012) + one component per
    // lockfile entry when sibling `pubspec.lock` present (FR-002);
    // design-tier fallback (FR-005) when lockfile absent. Pure-Rust
    // YAML via `serde_yaml`; zero new Cargo deps.
    // Milestone 664 US2 T050: dart splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::DART));

    // Milestone 925 (#946): Nix flake.lock splice. The lockfile pins every
    // build input by exact revision; before this, waybill claimed none of a
    // Nix repository's files.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::NIX));

    // Milestone 140: Elixir/Mix ecosystem reader. One main-module
    // per `mix.exs` (FR-012) + lockfile-driven (FR-002) + design-tier
    // from Podfile-equivalent `mix.exs` (FR-005) emission. Three
    // source discriminators: hex (with private-org namespace +
    // repository_url per Phase 0), git (pkg:generic/ per Phase 0),
    // path. Dual SHA-256 (inner + outer) emission per FR-011 + Q3.
    // Umbrella project handling per FR-009 + Q2. Conditional-flattened
    // design-tier extraction per Q1. Zero new Cargo deps.
    // Milestone 664 US2 T051: elixir splice from shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::ELIXIR));

    // Erlang/OTP rebar3 ecosystem reader (milestone 141). Source-tier
    // emission from rebar.lock (FR-002) + design-tier fallback from
    // rebar.config (FR-005) + main-module emission from *.app.src
    // (FR-012). Four source discriminators: hex (with private-org
    // namespace + repository_url per research §R1), git (pkg:generic/
    // per the milestone-140 convention), otp-runtime (pkg:generic/
    // placeholder per Q1 over-emission contract), main-module
    // (pkg:hex/<app>@<vsn>). Inner SHA-256 hash emission per FR-011.
    // Q3 keyword family discrimination via waybill:erlang-app-dep-kind
    // annotation (required > included > optional precedence). Umbrella
    // project handling per FR-009 (one main-module per *.app.src). Zero
    // new Cargo deps.
    // Milestone 664 US1 T033: erlang splice from consolidated
    // shared-walker pilot (see run_shared_walker_pilot above).
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::ERLANG));

    // Scala/SBT ecosystem reader (milestone 142). Source-tier emission
    // from *.sbt.lock (FR-002 + Q3 content-shape gate) + design-tier
    // fallback from build.sbt (FR-005 + Q1 Scala-version-suffix
    // inference cascade) + per-subproject main-module emission via
    // FR-012 + Q2 multi-project union discovery (root build.sbt lazy
    // val parsing UNION subdir build.sbt walk; deduped by canonicalized
    // path; lazy val name wins on collision). All components use the
    // pkg:maven/<group>/<artifact>@<version> PURL shape (inherited
    // from milestone 070); the Scala-version suffix (_2.13 / _3) is
    // part of the artifactId per Maven Central convention. SHA-256
    // hashes from schema-v2 checksums per FR-011. Zero new Cargo deps.
    // Milestone 664 US1 T033: scala splice from consolidated
    // shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::SCALA));

    // Haskell ecosystem reader (milestone 143). Source-tier emission
    // from cabal.project.freeze (FR-002) + stack.yaml.lock (FR-003 +
    // Q3-style content-shape gate) + Stack snapshot placeholder per
    // FR-005 + design-tier fallback from *.cabal (FR-007) + per-package
    // main-module via FR-013 + multi-package via filesystem walk
    // (FR-011). PURL pkg:hackage/<name>@<version> (purl-spec-blessed)
    // for Hackage components; pkg:generic/stackage-<resolver>@<sha> for
    // Stackage snapshot placeholders. Q1 GHC boot-library annotation
    // (FR-014). Q2 multi-stanza union with most-binding-scope merging.
    // Q3 Hpack detect-and-warn (FR-015). Zero new Cargo deps.
    // Milestone 664 US1 T033: haskell splice from consolidated
    // shared-walker pilot.
    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::HASKELL));
    // Spec 1689: catalogers with no pinned position land here, after
    // every existing reader and before the cross-reader passes.
    let cataloger_failures = shared_pilot.catalog.take_failures();
    let catalog_rest = shared_pilot.catalog.finish();
    out.extend(catalog_rest.entries);

    // G3: when a scan produced BOTH `pkg:golang` source-tier entries
    // (from `golang.rs`'s go.sum parsing) AND `pkg:golang` analyzed-
    // tier entries (from `go_binary.rs`'s BuildInfo extraction),
    // filter the source-tier emissions to only those coords the
    // BuildInfo confirms as linked.
    //
    // Rationale: go.sum is a resolver-touched manifest — it includes
    // test-only transitives, indirect deps, and anything
    // `go mod tidy` ever fetched. BuildInfo lists what the linker
    // actually embedded in the compiled binary. On image scans that
    // carry both, BuildInfo is authoritative for "what ships."
    //
    // Source-tree-only scans (no Go binary present) are unchanged:
    // the filter no-ops when the analyzed set is empty, and go.sum
    // remains the only signal.
    apply_go_linked_filter(&mut out);

    // G4 (feature 007 US2 → milestone 049): tag test-only Go
    // entries with is_dev=Some(true) and drop them when
    // --include-dev=off. Pre-milestone-049 dropped test-only
    // unconditionally; now the full transitive prod closure is
    // emitted by default and test-only deps are filterable via the
    // existing --include-dev flag (matches npm/Poetry/Pipfile
    // semantics). When no Go source is parsed (transitive_prod_set
    // empty), this no-ops and G3 alone drives Go filtering.
    apply_go_production_set_filter(
        &mut out,
        &go_signals.production_imports,
        &go_signals.test_only_imports,
        include_dev,
    );

    // G5 (feature 007 US3): drop the project's own main module from
    // the dependency listing. Main modules come from BOTH go.mod
    // `module` directives (via `golang::read`) AND binary BuildInfo
    // `mod` lines (via `go_binary::read`); union for safety when a
    // rootfs carries multiple projects.
    let main_modules: std::collections::HashSet<String> = go_signals
        .main_modules
        .iter()
        .chain(go_binary_main_modules.iter())
        .cloned()
        .collect();
    apply_go_main_module_filter(&mut out, &main_modules);

    // Milestone 112 Part C: `go mod why -m -vendor` build-graph
    // classification. Runs after the G3/G4/G5 filters (so it queries
    // only surviving entries) and before the Part B unknown pass (so
    // classified modules never receive unknown markers). Default-on
    // when a `go` toolchain is on PATH; disabled via --no-go-mod-why /
    // WAYBILL_NO_GO_MOD_WHY; every failure mode degrades to Part B.
    let go_mod_why_outcome = apply_go_mod_why_classification(&mut out);
    diagnostics.go_mod_why = go_mod_why_outcome.status();

    // Milestone 112 Part B (runs LAST among Go passes so it observes
    // final post-filter state): mark fallback-discovered golang
    // source-tier entries no higher-fidelity signal confirms with
    // BuildInclusion::Unknown. The Part C `go mod why` classification
    // pass runs before this and removes entries from Unknown
    // eligibility by classifying them (the handoff set).
    let unknown_marked =
        apply_go_build_inclusion_unknown_markers(&mut out, &go_mod_why_outcome.classified);

    // FR-013 observability: one info-level summary line per Go source
    // scan, regardless of whether classification ran, was skipped, or
    // degraded (contracts/go-toolchain-invocation.md).
    if go_mod_why_outcome.go_workspaces_found {
        tracing::info!(
            "go-mod-why classification: analyzed={} prod={} test={} \
             not_needed={} unresolved={} unknown_marked={} \
             workspace_modules={} skipped={} elapsed_ms={} \
             preflight_invocations={}",
            go_mod_why_outcome.analyzed,
            go_mod_why_outcome.prod,
            go_mod_why_outcome.test,
            go_mod_why_outcome.not_needed,
            go_mod_why_outcome.unresolved,
            unknown_marked,
            go_mod_why_outcome.workspace_modules,
            go_mod_why_outcome.skipped.unwrap_or("none"),
            go_mod_why_outcome.elapsed_ms,
            go_mod_why_outcome.preflight_invocations,
        );
    }

    // Milestone 050: source-tree Go scan with go.mod parsed but no
    // built Go binary present. Without a binary, waybill can't
    // distinguish modules that the linker actually embedded from
    // modules that are merely in go.sum (build-tag alternatives,
    // test scaffolding). When a binary IS present, G3 tags every
    // non-BuildInfo go.sum entry with `waybill:not-linked = true`
    // so consumers can filter precisely. Emit a single
    // tracing::info hint so users know to tighten their workflow.
    // Gated to --path scans because --image scans don't give the
    // user an opportunity to run `go build`.
    if !go_signals.main_modules.is_empty()
        && go_binary_entries_count == 0
        && matches!(scan_mode, crate::scan_fs::ScanMode::Path)
    {
        let go_sum_components = out
            .iter()
            .filter(|e| {
                e.purl.ecosystem() == "golang"
                    && e.sbom_tier.as_deref() == Some("source")
            })
            .count();
        tracing::info!(
            go_modules = go_signals.main_modules.len(),
            go_sum_components,
            "no Go binary found alongside go.mod — every go.sum \
             entry is emitted unmarked. Run `go build` and re-scan \
             to annotate non-linked entries with waybill:not-linked.",
        );
    }

    // Milestone 169 T030 (US4, FR-016): dedup pass that lets
    // installed-DB emissions WIN when they collide on the same PURL
    // with archive-file emissions from the same scan. Two collisions
    // are possible in practice today:
    //
    //   - rpm installed-DB (rpmdb-sqlite / rpmdb-bdb) vs rpm archive
    //     files (rpm-file). Live rpm systems typically contain BOTH
    //     an installed DB AND cached artefacts under /var/cache/dnf/,
    //     /var/cache/yum/, etc.
    //   - opkg installed-DB (opkg-status-db) vs ipk archive files
    //     (ipk-file). Yocto build outputs land in tmp/deploy/ipk/;
    //     a runtime rootfs additionally carries /var/lib/opkg/status.
    //
    // The precedence: installed-DB wins because the installed state
    // is more authoritative than a build-cache artefact. Archive-file
    // components that don't collide with an installed-DB entry are
    // preserved unchanged. Log a per-scan drop count at INFO so
    // consumers can grep for "unexpected zero drops" as a sanity
    // check on multi-source scans.
    let mut out = dedup_installed_db_over_archive_file(out);

    // Spec 1538 (#1519, research R9): a conditional CMake fetch of a
    // repository another component already stands for is recorded on that
    // component. Every reader's entries are in `out` by now.
    cmake::fetches::merge_into_existing(&mut out, &mut cmake_fetches, rootfs);
    // Spec 1614 research R7.1: a search a fetch answers joins its evidence
    // now, after the merge above has read fetches' declaration sites.
    for (purl, file) in std::mem::take(&mut cmake_fetches.search_evidence) {
        if let Some(e) = out.iter_mut().find(|e| e.purl.as_str() == purl) {
            if e.source_path != file && !e.extra_source_paths.contains(&file) {
                e.extra_source_paths.push(file);
            }
        }
    }
    diagnostics.cmake_fetch_coverage = cmake_fetches.wire();
    // Spec 1653 (C246): only when `--cmake-build-tree` named a tree.
    diagnostics.cmake_build_tree_coverage = cmake_fetches.build_tree.as_ref().map(|c| c.wire());
    let finds = std::mem::take(&mut cmake_fetches.finds);
    diagnostics.cmake_find_coverage = (finds.read > 0).then_some(finds);
    diagnostics.cmake_links = std::mem::take(&mut cmake_fetches.links);
    diagnostics.cmake_compile_edges = std::mem::take(&mut cmake_fetches.compile_edges);
    Ok(DbScanResult {
        entries: out,
        catalog_components: catalog_rest.components,
        catalog_relationships: catalog_rest.relationships,
        catalog_facts: catalog_rest.facts.into_iter().map(|(c, f, v)| (c.as_str(), f, v)).collect(),
        cataloger_failures,
        claimed_paths: claimed,
        #[cfg(unix)]
        claimed_inodes,
        os_claimed_paths: os_claimed,
        #[cfg(unix)]
        os_claimed_inodes,
        record_owners,
        diagnostics,
        scan_target_coord,
        // Milestone 664 US2 T047: BUILD files collected by the pilot for
        // `pants_go::enrich` (called from `scan_fs/mod.rs` outside
        // `read_all`).
        pants_go_build_files,
        installed_lib_records,
        binary_tier,
        // Milestone 665: echo the operator's binary-scan suppression
        // mode back to the caller so the emitter can attach the
        // document-scope annotation. `None` when the flag was absent.
        no_binary_scan_mode: no_binary_scan,
    })
}

/// Milestone 664 US1 T033 + US2 T036+: consolidated output of every
/// reader migrated to the shared walker. `read_all` splices each Vec
/// into its original emission point via `std::mem::take`.
///
/// Members added per migration task:
/// - T033: haskell, erlang, scala, ipk, rpm (US1)
/// - T036: pip (US2)
/// - T037: cargo (US2) — cargo returns `Result<CargoReadOutput, CargoError>`,
///   not `Vec<PackageDbEntry>`. Handled via the `cargo_output` field
///   whose extraction path in `read_all` mirrors the legacy
///   `cargo::read(...)` call semantics.
/// - T042: kotlin_dsl (US2)
/// - T041: gradle (US2) — first reader to use `on_dir` + sibling-lookup;
///   also mutates `ScanDiagnostics` from finalize.
/// - T038: gem (US2) — 4 legacy walker sites consolidated to 1
///   registration via ancestor-path filtering in the callback.
/// - T039: maven (US2) — returns `(entries, Option<ScanTargetCoord>)`.
/// - T043: npm (US2) — outer project-root only per FR-005.
/// - T044: nuget (US2) — 3 sub-modules consolidated (csproj/deps_json/pe_clr).
/// - T045: pants_jvm (US2) — marker-detect only (no tree walker to
///   consolidate); gates the fixed-root read on presence signals.
/// - T046: pants_shell (US2) — collects `BUILD` files (replaces the
///   m225 `pants_common::discover_build_files` safe_walk call). Per-
///   target glob resolver in `target_resolver.rs` stays on safe_walk.
/// - T047: pants_go (US2) — enrichment-only. Collects `BUILD` files
///   (parallel dispatch alongside pants_shell) and threads them into
///   `DbScanResult.pants_go_build_files` for `pants_go::enrich`,
///   eliminating the previous pilot-plus-enrich double walk.
/// - T048: cocoapods (US2) — 3 walker sites consolidated (`Podfile.lock`
///   / `Manifest.lock` / `Podfile`); ancestor-path filter preserves
///   the legacy per-walker `Pods/` + `DerivedData/` skip predicates.
/// - T049: composer (US2) — Pass A (`composer.json`) consolidated;
///   Pass B (`vendor/composer/installed.json`) stays on `safe_walk`
///   because `vendor/` is in the shared walker's default skip set.
/// - T050: dart (US2) — single walker (`pubspec.yaml`) consolidated;
///   legacy skip set is a strict subset of the shared walker default
///   so no ancestor-path filter is needed.
/// - T051: elixir (US2) — 2 walkers consolidated (`mix.lock` +
///   `mix.exs`); ancestor-path filter enforces `_build`/`deps`/
///   `priv`/`cover` skips that are NOT in the shared walker default.
/// - T052: swift (US2) — sibling-lookup via `on_dir`, records
///   directories containing `Package.resolved` (source) or bare
///   `Package.swift` (design warn-and-skip).
/// - T053: vcpkg (US2) — marker-detect only (fixed-root scan of
///   `vcpkg.json` at scan root); gates the O(1) read on presence
///   signal plus fs-existence fallback.
/// - T054: conan (US2) — marker-detect only (fixed-root scan of
///   `conanfile.txt` + `conanfile.py` at scan root); same shape as
///   T053 vcpkg.
/// - T055: bazel (US2) — marker-detect only (fixed-root scan of
///   `MODULE.bazel` / `WORKSPACE.bazel` / `WORKSPACE` at scan root).
/// - T056: cmake (US2) — marker-detect only (subdir-targeted read of
///   `CMakeLists.txt` + `cmake/` + `Modules/` + `third_party/`).
///   Subdir-scoped `safe_walk` calls inside `discover_cmake_files`
///   stay on legacy — analogous to FR-005 npm inner-tree escape hatch.
/// - T058: golang (US2) — collects `go.mod` paths (replaces the
///   `candidate_project_roots` safe_walk site inside `legacy::read`).
///   Per-project-root `extract_go_package_main_directory_names`
///   safe_walk stays on legacy.
/// - T059: yocto_layers (US2) — collects `.bbappend` + `layer.conf`
///   paths (replaces the two secondary yocto walkers). Primary `.bb`
///   recipe walker stays on legacy (deferred T029).
#[derive(Default)]
struct SharedPilotOutput {
    /// Spec 1689: the output of every reader that runs through the
    /// `Cataloger` trait, stamped with its cataloger.
    catalog: crate::scan_fs::catalog::dispatch::CatalogOutputs,
}

/// Every shared-walker registration of a scan: the existing readers in
/// their fixed order, catalogers at their pinned positions among them, and
/// unpinned catalogers last. `Err` when two share an identifier (FR-011);
/// a test builds this for the production list so that cannot reach a scan.
fn build_pilot_registry(
    ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    catalogers: &[&dyn crate::scan_fs::catalog::Cataloger],
    skip_go_binary: bool,
    skip_binary_tier: bool,
) -> Result<
    (
        crate::scan_fs::walk_registry::ReaderRegistry,
        Vec<crate::scan_fs::catalog::failures::CatalogFailure>,
    ),
    crate::scan_fs::walk_registry::ReaderRegistryError,
> {
    use crate::scan_fs::walk_registry::{ReaderId, ReaderRegistryBuilder};
    // Two catalogers with one identifier would share a registration (and
    // a pinned one would never be registered twice for the builder to
    // notice), so the list is checked first.
    let mut seen: std::collections::HashSet<ReaderId> = std::collections::HashSet::new();
    for cataloger in catalogers {
        if !seen.insert(cataloger.id()) {
            return Err(crate::scan_fs::walk_registry::ReaderRegistryError::DuplicateReaderId(
                cataloger.id().as_str(),
            ));
        }
    }
    // Build the 5 registrations. Each failure logs + degrades gracefully
    // to empty for its reader; other readers still participate.
    let mut builder = ReaderRegistryBuilder::new();
    // Spec 1692 (FR-010): a reader whose registration cannot be built is
    // absent from the scan, and the document says so. A reader not yet on
    // the trait declares no ecosystems, so its failure withholds the
    // root's claim only (measurements/baseline.md: no built-in
    // registration can fail in a released binary).
    let failed: std::cell::RefCell<Vec<crate::scan_fs::catalog::failures::CatalogFailure>> =
        std::cell::RefCell::new(Vec::new());
    let register = |reader_name: &'static str,
                        reg: Result<
                            crate::scan_fs::walk_registry::ReaderRegistration,
                            anyhow::Error,
                        >|
     -> Option<crate::scan_fs::walk_registry::ReaderRegistration> {
        match reg {
            Ok(r) => Some(r),
            Err(err) => {
                tracing::warn!(
                    reader = reader_name,
                    error = %err,
                    "shared-walker pilot: reader registration failed; falling back to empty for this reader",
                );
                failed.borrow_mut().push(crate::scan_fs::catalog::failures::CatalogFailure {
                    cataloger: reader_name,
                    reason: crate::scan_fs::catalog::Reason::RegistrationFailed,
                    file: None,
                    input: None,
                    ecosystems: catalogers
                        .iter()
                        .find(|c| c.id().as_str() == reader_name)
                        .map(|c| c.covers().to_vec())
                        .unwrap_or_default(),
                });
                None
            }
        }
    };
    // Spec 1689: a reader that moved onto the `Cataloger` trait is still
    // registered at the position it always had (`PINNED_CATALOGERS`).
    // Spec 1703: a deselected cataloger is not registered, as go_binary is
    // not under `--no-binary-scan=go`; `finalize_all` records it.
    let pinned = |id: ReaderId| {
        if ctx.deselected.contains(&id) {
            return None;
        }
        crate::scan_fs::catalog::dispatch::registration_of(catalogers, id, ctx)
    };
    if let Some(r) = pinned(ReaderId::HASKELL).and_then(|reg| register("haskell", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::ERLANG).and_then(|reg| register("erlang", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::SCALA).and_then(|reg| register("scala", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::IPK_FILE).and_then(|reg| register("ipk_file", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::RPM_FILE).and_then(|reg| register("rpm_file", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::PIP).and_then(|reg| register("pip", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::CARGO).and_then(|reg| register("cargo", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::KOTLIN_DSL).and_then(|reg| register("kotlin_dsl", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::GRADLE).and_then(|reg| register("gradle", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::GEM).and_then(|reg| register("gem", reg)) {
        builder = builder.register(r);
    }
    // T039 (2026-08-23): maven now registered. Its `descend_into:
    // ["target"]` opts into target/ descent per contract C10.
    if let Some(r) = pinned(ReaderId::MAVEN).and_then(|reg| register("maven", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::NPM).and_then(|reg| register("npm", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::NUGET).and_then(|reg| register("nuget", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::PANTS_JVM).and_then(|reg| register("pants_jvm", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::PANTS_SHELL).and_then(|reg| register("pants_shell", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::PANTS_GO).and_then(|reg| register("pants_go", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::COCOAPODS).and_then(|reg| register("cocoapods", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::COMPOSER).and_then(|reg| register("composer", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::DART).and_then(|reg| register("dart", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::NIX).and_then(|reg| register("nix", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::ELIXIR).and_then(|reg| register("elixir", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::SWIFT).and_then(|reg| register("swift", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::VCPKG).and_then(|reg| register("vcpkg", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::CONAN).and_then(|reg| register("conan", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::GIT_SUBMODULE).and_then(|reg| register("git-submodule", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::INSTALLED_LIB).and_then(|reg| register("installed-lib", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::BAZEL).and_then(|reg| register("bazel", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::CMAKE).and_then(|reg| register("cmake", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::GOLANG).and_then(|reg| register("golang", reg)) {
        builder = builder.register(r);
    }
    if let Some(r) = pinned(ReaderId::YOCTO_LAYERS).and_then(|reg| register("yocto_layers", reg)) {
        builder = builder.register(r);
    }
    // Milestone 665 T009 (contract C1): skip go_binary registration
    // when the operator set `--no-binary-scan=go` (CLI or env). An
    // unregistered cataloger is not run, so one gate at the
    // registration site suffices to eliminate the ~2.4s BuildInfo
    // probing cost.
    if !skip_go_binary {
        if let Some(r) = pinned(ReaderId::GO_BINARY).and_then(|reg| register("go_binary", reg)) {
            builder = builder.register(r);
        }
    }
    // Milestone 664 T039 DEFERRED: maven registration NOT wired here.
    // Reason: legacy `find_maven_artifacts` deliberately visits `target/`
    // to find jars produced by `mvn package` with custom `finalName`
    // configs. The shared walker's `should_skip_default_descent` skips
    // `target/` uniformly across all readers, which breaks the
    // `maven_target_dir_jar_with_mismatched_stem_is_emitted` fixture
    // (scan_maven_executable_jar.rs). Migration requires either (a) a
    // per-reader `descend_into` allowlist API extension, or (b) a
    // hybrid split-walker design for maven. Deferred to a follow-on
    // once the API extension pattern is settled.

    // Spec 1689: catalogers with no pinned position register after every
    // existing reader.
    for cataloger in catalogers {
        let id = cataloger.id();
        if PINNED_CATALOGERS.contains(&id) {
            continue;
        }
        if skip_binary_tier && id == ReaderId::BINARY_TIER {
            continue;
        }
        if ctx.deselected.contains(&id) {
            continue;
        }
        if let Some(r) = register(id.as_str(), cataloger.registration(ctx)) {
            builder = builder.register(r);
        }
    }

    let registry = builder.build()?;
    Ok((registry, failed.into_inner()))
}

/// Spec 1689: catalogers that keep the registration position and the
/// output position they had as plain readers. See
/// `scan_fs/catalog/builtin.rs` ("Pinned positions").
const PINNED_CATALOGERS: &[crate::scan_fs::walk_registry::ReaderId] = {
    use crate::scan_fs::walk_registry::ReaderId;
    &[
        ReaderId::HASKELL,
        ReaderId::ERLANG,
        ReaderId::SCALA,
        ReaderId::CARGO,
        ReaderId::KOTLIN_DSL,
        ReaderId::GRADLE,
        ReaderId::GEM,
        ReaderId::NPM,
        ReaderId::NUGET,
        ReaderId::PANTS_JVM,
        ReaderId::PANTS_SHELL,
        ReaderId::COCOAPODS,
        ReaderId::COMPOSER,
        ReaderId::DART,
        ReaderId::NIX,
        ReaderId::ELIXIR,
        ReaderId::SWIFT,
        ReaderId::VCPKG,
        ReaderId::CONAN,
        ReaderId::BAZEL,
        // Spec 1693.
        ReaderId::PIP,
        ReaderId::GIT_SUBMODULE,
        ReaderId::INSTALLED_LIB,
        ReaderId::CMAKE,
        // Spec 1694.
        ReaderId::YOCTO_LAYERS,
        ReaderId::PANTS_GO,
        ReaderId::GOLANG,
        ReaderId::RPM_FILE,
        ReaderId::IPK_FILE,
        // Spec 1696. (The OS-package readers are not here: they have no
        // place among the walker registrations to keep.)
        ReaderId::GO_BINARY,
        ReaderId::MAVEN,
    ]
};

/// Milestone 664 US1 T033: build a single `ReaderRegistry` containing
/// all 5 migrated pilot readers, run the shared walker once, extract
/// per-reader outputs.
///
/// Design notes:
/// - **Exclusion set**: uses the operator's `exclude_set` uniformly.
///   Pre-T033, ipk_file + rpm_file ignored operator excludes (their
///   discover_* passed `ExclusionSet::default()`); consolidation makes
///   them honor operator excludes — a behavior EXPANSION but arguably
///   more correct. If any golden diverges, we know the fixture depends
///   on the legacy behavior; revisit then.
/// - **Depth cap**: 16 = max across the 5 readers (rpm=16, others=12).
///   Slight depth-cap expansion for the four <16 readers; test fixtures
///   at depths 13-16 with these patterns are unlikely.
/// - **Registration failures**: any single reader's `registration()`
///   failing (glob compile / config error) logs a warn and yields an
///   empty output for THAT reader only. The other 4 still run. If the
///   registry `.build()` itself fails, all 5 fall back to empty.
#[allow(clippy::too_many_arguments)] // Grows as readers migrate.
fn run_shared_walker_pilot(
    ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    catalogers: &[&dyn crate::scan_fs::catalog::Cataloger],
    declared_facts: &[&str],
    rootfs: &Path,
    exclude_set: &exclude_path::ExclusionSet,
    diagnostics: &mut ScanDiagnostics,
    no_binary_scan: Option<crate::cli::scan_cmd::BinaryScanMode>,
) -> Result<SharedPilotOutput, crate::scan_fs::catalog::CatalogError> {
    // Milestone 665 T009: registration-gate flags derived from
    // `--no-binary-scan=<MODE>`. Per contract C1, the go_binary reader
    // is skipped when mode = Go; `finalize()` downstream is a no-op on
    // an empty candidate-path list, so the gate at the pilot's
    // registration site suffices. Issue #775: `mode = All` implies
    // `mode = Go` (the go_binary reader is a proper subset of the
    // binary-scan tier that `All` suppresses); gate skips go_binary
    // for both Go AND All.
    let skip_go_binary = matches!(
        no_binary_scan,
        Some(crate::cli::scan_cmd::BinaryScanMode::Go)
            | Some(crate::cli::scan_cmd::BinaryScanMode::All),
    );
    use crate::scan_fs::walk_registry::{
        ReaderId, SharedWalker,
    };
    // Spec 1699: `--no-binary-scan=all` switches the binary tier off. Like
    // go_binary under either mode, it is then not registered: it does not
    // run, returns nothing, and is not recorded as having run without an
    // input.
    let skip_binary_tier = matches!(no_binary_scan, Some(crate::cli::scan_cmd::BinaryScanMode::All));

    // Spec 1693: a cataloger whose producer is not listed before it is not
    // run, and is recorded.
    let (admitted, rejected) = crate::scan_fs::catalog::inputs::admit(catalogers);
    let rejected_ids: Vec<ReaderId> =
        catalogers.iter().map(|c| c.id()).filter(|id| admitted.iter().all(|a| a.id() != *id)).collect();
    let catalogers: &[&dyn crate::scan_fs::catalog::Cataloger] = &admitted;

    let registry = build_pilot_registry(
        ctx,
        catalogers,
        skip_go_binary,
        skip_binary_tier,
    );
    let (registry, registration_failures) = match registry {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(
                error = %err,
                "shared-walker registry could not be built; no cataloger ran and none of their results are in the document",
            );
            // Spec 1696: every reader the scan has is a cataloger or reads
            // one's output, so this loses the whole inventory. It was a
            // warning and nothing in the document; it is recorded.
            let mut catalog = crate::scan_fs::catalog::dispatch::CatalogOutputs::default();
            catalog.add_failures(
                catalogers
                    .iter()
                    .map(|c| crate::scan_fs::catalog::failures::CatalogFailure {
                        cataloger: c.id().as_str(),
                        reason: crate::scan_fs::catalog::Reason::RegistrationFailed,
                        file: None,
                        input: None,
                        ecosystems: c.covers().to_vec(),
                    })
                    .collect(),
            );
            return Ok(SharedPilotOutput { catalog });
        }
    };

    let mut walker = SharedWalker::new(rootfs, &registry, exclude_set).with_max_depth(16);
    walker.run();
    let mut per_reader = walker.finish();

    // Spec 1689: every cataloger finalizes here, in list order.
    // Spec 1692: a fatal error ends the scan here; recoverable losses are
    // collected, with the registrations that could not be built.
    let mut catalog =
        crate::scan_fs::catalog::dispatch::finalize_all(catalogers, &registry, ctx, declared_facts, &rejected_ids, &mut per_reader)?;
    catalog.add_failures(rejected);
    catalog.add_failures(registration_failures);

    // Milestone 895 (FR-012a/b) — doc-scope count of dependency entries the
    // Haskell reader could not read. `None` when no `.cabal` file was read.
    // Spec 1690: the reader returns it as a fact.
    diagnostics.haskell_parse_summary = catalog.resolve(&haskell::PARSE_SUMMARY);

    // Spec 1690: the gradle reader returns its summary as a fact.
    diagnostics.gradle_scan_summary = catalog.resolve(&gradle::SCAN_SUMMARY);

    Ok(SharedPilotOutput { catalog })
}

/// Milestone 169 T030 (US4 FR-016): partition emissions by
/// evidence_kind literal into installed-DB vs archive-file categories,
/// then drop archive-file entries whose PURL already appears from an
/// installed-DB source. See the call-site comment in `read_all` for
/// the collision matrix + precedence rationale.
///
/// Categorization (per analyze-report F3 verified via `rg 'evidence_kind: Some\\('`
/// on 2026-07-06):
///
///   - installed-DB kinds: `rpmdb-sqlite`, `rpmdb-bdb`, `opkg-status-db`,
///     `alpm-local-db`, `brew-install-receipt`, `brew-cask-metadata`.
///   - archive-file kinds: `rpm-file`, `ipk-file`.
///
/// Every OTHER evidence-kind (`None`, or one of the manifest-file
/// values like `pubspec-lock`, `composer-json`, etc.) is treated as
/// installed-DB for precedence purposes — those readers don't have
/// an archive-file sibling, so misclassification wouldn't cause a
/// false drop. Adding a NEW installed-DB kind after m169 falls in
/// this bucket automatically; adding a NEW archive-file kind
/// requires extending the match arm below.
fn dedup_installed_db_over_archive_file(
    entries: Vec<PackageDbEntry>,
) -> Vec<PackageDbEntry> {
    // Build a PURL set from installed-DB emissions (non-archive-file).
    let installed_purls: std::collections::HashSet<String> = entries
        .iter()
        .filter(|e| !is_archive_file_evidence_kind(e.evidence_kind.as_deref()))
        .map(|e| e.purl.as_str().to_string())
        .collect();

    let before = entries.len();
    let out: Vec<PackageDbEntry> = entries
        .into_iter()
        .filter(|e| {
            // Drop only archive-file entries whose PURL collides with
            // an installed-DB entry from the same scan.
            if is_archive_file_evidence_kind(e.evidence_kind.as_deref()) {
                !installed_purls.contains(e.purl.as_str())
            } else {
                true
            }
        })
        .collect();
    let dropped = before.saturating_sub(out.len());
    if dropped > 0 {
        tracing::info!(
            m169_archive_file_dropped_by_installed_db = dropped,
            "installed-DB emissions won precedence over archive-file peers per m169 FR-016"
        );
    }
    out
}

/// Milestone 169 T030 — categorize an evidence_kind literal as
/// "archive-file kind" (i.e. eligible to be dropped by the dedup
/// pass when a same-PURL installed-DB peer exists in the same scan).
///
/// Extend this match arm when a new archive-file reader lands (e.g. a
/// future `.deb` file reader).
fn is_archive_file_evidence_kind(kind: Option<&str>) -> bool {
    matches!(kind, Some("rpm-file") | Some("ipk-file"))
}

/// Map an `/etc/os-release::ID` value to the PURL vendor segment used
/// for `pkg:rpm/<vendor>/...` components, per milestone 003 research R8.
///
/// The mapping covers the nine ID values waybill commits to supporting
/// in milestone 003:
///
/// | `ID=` | `<vendor>` |
/// |---|---|
/// | `rhel` | `redhat` |
/// | `centos` | `centos` |
/// | `fedora` | `fedora` |
/// | `rocky` | `rocky` |
/// | `almalinux` | `almalinux` |
/// | `amzn` | `amazon` |
/// | `ol` | `oracle` |
/// | `opensuse-leap` / `opensuse-tumbleweed` / `opensuse` | `opensuse` |
/// | `sles` | `suse` |
///
/// Any other value is returned verbatim (preserving whatever the distro
/// wrote in its os-release) so an unmapped distro still produces a
/// deterministic — if unfamiliar — PURL. This is the contract: the
/// scanner never invents a vendor, it just normalises the ones it
/// recognises.
pub fn rpm_vendor_from_id(id: &str) -> String {
    match id {
        "rhel" => "redhat".to_string(),
        "centos" => "centos".to_string(),
        "fedora" => "fedora".to_string(),
        "rocky" => "rocky".to_string(),
        "almalinux" => "almalinux".to_string(),
        "amzn" => "amazon".to_string(),
        "ol" => "oracle".to_string(),
        "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" => "opensuse".to_string(),
        "sles" => "suse".to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {

    /// #1154: the pass's outcome as C195/C196 report it.
    #[test]
    fn go_mod_why_status_tells_skipped_partial_and_complete_apart() {
        let outcome = |found: bool, classified: usize, unresolved: usize, skipped: Option<&'static str>| GoModWhyOutcome {
            go_workspaces_found: found,
            classified: (0..classified).map(|i| format!("m{i}")).collect(),
            unresolved,
            skipped,
            ..Default::default()
        };
        let status = |o: GoModWhyOutcome| o.status().map(|s| (s.status, s.reason));
        assert_eq!(status(outcome(false, 0, 0, None)), None, "no Go: no annotation");
        assert_eq!(status(outcome(true, 3, 0, None)), Some(("complete", None)));
        assert_eq!(status(outcome(true, 0, 0, Some("unresolvable-packages"))), Some(("skipped", Some("unresolvable-packages"))));
        assert_eq!(status(outcome(true, 0, 0, Some("disabled"))), Some(("skipped", Some("disabled"))));
        assert_eq!(status(outcome(true, 2, 0, Some("budget-exhausted"))), Some(("partial", Some("budget-exhausted"))));
        assert_eq!(status(outcome(true, 2, 1, None)), Some(("partial", Some("unresolved-modules"))));
    }

    use super::*;

    #[test]
    fn rpm_vendor_maps_rhel_family() {
        assert_eq!(rpm_vendor_from_id("rhel"), "redhat");
        assert_eq!(rpm_vendor_from_id("centos"), "centos");
        assert_eq!(rpm_vendor_from_id("fedora"), "fedora");
        assert_eq!(rpm_vendor_from_id("rocky"), "rocky");
        assert_eq!(rpm_vendor_from_id("almalinux"), "almalinux");
        assert_eq!(rpm_vendor_from_id("ol"), "oracle");
    }

    #[test]
    fn rpm_vendor_maps_amazon_linux() {
        assert_eq!(rpm_vendor_from_id("amzn"), "amazon");
    }

    #[test]
    fn rpm_vendor_maps_suse_family() {
        assert_eq!(rpm_vendor_from_id("opensuse-leap"), "opensuse");
        assert_eq!(rpm_vendor_from_id("opensuse-tumbleweed"), "opensuse");
        assert_eq!(rpm_vendor_from_id("opensuse"), "opensuse");
        assert_eq!(rpm_vendor_from_id("sles"), "suse");
    }

    #[test]
    fn rpm_vendor_unmapped_id_returns_verbatim() {
        // Mageia is RPM-based but not in the committed map; assert the
        // verbatim fallback so the scanner still produces a deterministic
        // PURL rather than silently misattributing the packages.
        assert_eq!(rpm_vendor_from_id("mageia"), "mageia");
        assert_eq!(rpm_vendor_from_id("openmandriva"), "openmandriva");
    }

    #[test]
    fn rpm_vendor_preserves_empty_input() {
        // Defensive: an empty ID shouldn't silently become anything
        // meaningful. Caller is responsible for treating `""` as
        // "ecosystem unknown" at the read-site.
        assert_eq!(rpm_vendor_from_id(""), "");
    }

    /// T035 — when `/etc/os-release` is absent, `read_all` must fall
    /// back to `namespace = "debian"` AND record `"ID"` in
    /// diagnostics. Same test also covers the VERSION_ID-missing
    /// diagnostic since both fields are derived from the same file.
    /// #1531 (spec 1531, T007): `os_claimed_paths` holds OS-package claims
    /// only. A dpkg `.list` entry is in both sets; a pip `RECORD` entry is in
    /// `claimed_paths` and NOT in `os_claimed_paths` — the control that the
    /// two sets differ.
    #[test]
    fn os_claimed_paths_hold_os_package_claims_only() {
        let dir = tempfile::tempdir().unwrap();
        let rootfs = dir.path();
        let dpkg_dir = rootfs.join("var/lib/dpkg");
        std::fs::create_dir_all(dpkg_dir.join("info")).unwrap();
        std::fs::write(
            dpkg_dir.join("status"),
            "Package: waybill-fixture-z-dev\nStatus: install ok installed\nVersion: 1.0\nArchitecture: amd64\n",
        )
        .unwrap();
        let owned = "usr/lib/x86_64-linux-gnu/pkgconfig/waybill-fixture-z.pc";
        std::fs::write(
            dpkg_dir.join("info/waybill-fixture-z-dev:amd64.list"),
            format!("/{owned}\n"),
        )
        .unwrap();
        std::fs::create_dir_all(rootfs.join(owned).parent().unwrap()).unwrap();
        std::fs::write(rootfs.join(owned), "Version: 1.0\n").unwrap();

        let site = rootfs.join(".venv/lib/python3.12/site-packages");
        let in_wheel = "waybill_fixture_sdk/lib/pkgconfig/waybill-fixture-w.pc";
        std::fs::create_dir_all(site.join(in_wheel).parent().unwrap()).unwrap();
        std::fs::write(site.join(in_wheel), "Version: 2.0\n").unwrap();
        let dist_info = site.join("waybill_fixture_sdk-1.0.dist-info");
        std::fs::create_dir_all(&dist_info).unwrap();
        std::fs::write(dist_info.join("RECORD"), format!("{in_wheel},,\n")).unwrap();
        std::fs::write(
            dist_info.join("METADATA"),
            "Metadata-Version: 2.1\nName: waybill-fixture-sdk\nVersion: 1.0\n",
        )
        .unwrap();

        let result = read_all(&crate::scan_fs::catalog::CatalogContext {
            root: rootfs,
            include_dev: false,
            scan_mode: crate::scan_fs::ScanMode::Path,
            include_declared_deps: true,
            scan_target_name: None,
            exclude_set: &Default::default(),
            no_binary_scan: None,
            gradle: &gradle::OPTIONS_OFF,
            offline: false,
            include_vendored: false,
            inputs: &crate::scan_fs::catalog::inputs::Inputs::NONE,
            rpm: &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT,
            go: &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF,
            helm: &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF,
            distro_version: None,
            os_id: None,
            claims: crate::scan_fs::catalog::PathClaims::none(),
            os_claims: crate::scan_fs::catalog::PathClaims::none(),
            include_test_binaries: false,
            file_tier: &crate::scan_fs::file_tier::FileTierOptions::OFF,
            resolved: &crate::scan_fs::catalog::ResolvedSet::EMPTY,
            nix_closure: crate::scan_fs::package_db::nix::closure::ClosureOptions::off(),
            deselected: &crate::scan_fs::catalog::NONE_DESELECTED,
        })
        .unwrap();

        let dpkg_path = rootfs.join(owned);
        let pip_path = site.join(in_wheel);
        assert!(result.claimed_paths.contains(&dpkg_path), "dpkg claim in the shared set");
        assert!(result.os_claimed_paths.contains(&dpkg_path), "dpkg claim in the OS set");
        // Spec 1536 (#1567): a `RECORD` claim names an owner and joins
        // neither claim set; the binary scan analyses the file.
        assert_eq!(
            result.record_owners.owner_of(&pip_path),
            Some(dist_info.as_path()),
            "control: the pip claim is recorded, with its owner"
        );
        assert!(!result.claimed_paths.contains(&pip_path), "pip claim kept out of the shared set");
        assert!(!result.os_claimed_paths.contains(&pip_path), "pip claim kept out of the OS set");
        assert!(
            result.os_claimed_paths.is_subset(&result.claimed_paths),
            "every OS claim is also a shared claim"
        );
    }

    #[test]
    fn read_all_falls_back_to_debian_namespace_when_id_missing() {
        let dir = tempfile::tempdir().unwrap();
        let rootfs = dir.path();
        // dpkg status planted, /etc/os-release intentionally absent.
        let dpkg_dir = rootfs.join("var/lib/dpkg");
        std::fs::create_dir_all(&dpkg_dir).unwrap();
        std::fs::write(
            dpkg_dir.join("status"),
            "\
Package: curl
Status: install ok installed
Version: 8.0.0
Architecture: arm64
",
        )
        .unwrap();

        let result = read_all(&crate::scan_fs::catalog::CatalogContext {
            root: rootfs,
            include_dev: false,
            scan_mode: crate::scan_fs::ScanMode::Path,
            include_declared_deps: true,
            scan_target_name: None,
            exclude_set: &Default::default(),
            no_binary_scan: None,
            gradle: &gradle::OPTIONS_OFF,
            offline: false,
            include_vendored: false,
            inputs: &crate::scan_fs::catalog::inputs::Inputs::NONE,
            rpm: &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT,
            go: &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF,
            helm: &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF,
            distro_version: None,
            os_id: None,
            claims: crate::scan_fs::catalog::PathClaims::none(),
            os_claims: crate::scan_fs::catalog::PathClaims::none(),
            include_test_binaries: false,
            file_tier: &crate::scan_fs::file_tier::FileTierOptions::OFF,
            resolved: &crate::scan_fs::catalog::ResolvedSet::EMPTY,
            nix_closure: crate::scan_fs::package_db::nix::closure::ClosureOptions::off(),
            deselected: &crate::scan_fs::catalog::NONE_DESELECTED,
        })
        .unwrap();

        let deb_entries: Vec<_> = result
            .entries
            .iter()
            .filter(|e| e.purl.as_str().starts_with("pkg:deb/"))
            .collect();
        assert!(!deb_entries.is_empty(), "expected at least one deb entry");
        for e in &deb_entries {
            assert!(
                e.purl.as_str().starts_with("pkg:deb/debian/"),
                "expected debian fallback namespace, got {}",
                e.purl.as_str()
            );
            // No distro qualifier because VERSION_ID is also missing.
            assert!(
                !e.purl.as_str().contains("distro="),
                "expected no distro qualifier when VERSION_ID missing, got {}",
                e.purl.as_str()
            );
        }
        assert!(
            result
                .diagnostics
                .os_release_missing_fields
                .iter()
                .any(|f| f == "ID"),
            "expected diagnostics to record missing ID"
        );
        assert!(
            result
                .diagnostics
                .os_release_missing_fields
                .iter()
                .any(|f| f == "VERSION_ID"),
            "expected diagnostics to record missing VERSION_ID"
        );
    }

    /// #1253 — the apk namespace comes from `/etc/os-release::ID`, so a
    /// Wolfi rootfs gets `pkg:apk/wolfi/...`, not `pkg:apk/alpine/...`.
    ///
    /// This has to run through `read_all` rather than `apk::read` to mean
    /// anything: the bug was that the dispatcher never *derived* a
    /// namespace, so a unit test handing `apk::read` the string `"wolfi"`
    /// passes against the broken dispatcher too. Mutation check: restore
    /// the `"pkg:apk/alpine/{}@{}"` literal in `build_apk_purl`, or pass
    /// `"alpine"` here instead of `&apk_namespace`, and this fails while
    /// every apk unit test stays green.
    #[test]
    fn read_all_derives_the_apk_namespace_from_os_release_id() {
        let dir = tempfile::tempdir().unwrap();
        let rootfs = dir.path();
        std::fs::create_dir_all(rootfs.join("etc")).unwrap();
        std::fs::write(
            rootfs.join("etc/os-release"),
            "ID=wolfi\nNAME=\"Wolfi\"\nVERSION_ID=20230201\n",
        )
        .unwrap();
        let apk_dir = rootfs.join("lib/apk/db");
        std::fs::create_dir_all(&apk_dir).unwrap();
        // `o:` differs from `P:`, so this also covers the #1248
        // `arch=source` PURL, which is built by the same builder.
        std::fs::write(
            apk_dir.join("installed"),
            "\
P:waybill-fixture-libssl
V:1.2.3-r0
A:x86_64
o:waybill-fixture-ssl
",
        )
        .unwrap();

        let result = read_all(&crate::scan_fs::catalog::CatalogContext {
            root: rootfs,
            include_dev: false,
            scan_mode: crate::scan_fs::ScanMode::Path,
            include_declared_deps: true,
            scan_target_name: None,
            exclude_set: &Default::default(),
            no_binary_scan: None,
            gradle: &gradle::OPTIONS_OFF,
            offline: false,
            include_vendored: false,
            inputs: &crate::scan_fs::catalog::inputs::Inputs::NONE,
            rpm: &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT,
            go: &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF,
            helm: &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF,
            distro_version: None,
            os_id: None,
            claims: crate::scan_fs::catalog::PathClaims::none(),
            os_claims: crate::scan_fs::catalog::PathClaims::none(),
            include_test_binaries: false,
            file_tier: &crate::scan_fs::file_tier::FileTierOptions::OFF,
            resolved: &crate::scan_fs::catalog::ResolvedSet::EMPTY,
            nix_closure: crate::scan_fs::package_db::nix::closure::ClosureOptions::off(),
            deselected: &crate::scan_fs::catalog::NONE_DESELECTED,
        })
        .unwrap();

        let apk_entries: Vec<_> = result
            .entries
            .iter()
            .filter(|e| e.purl.as_str().starts_with("pkg:apk/"))
            .collect();
        // Non-emptiness first: an apk reader that returned nothing would
        // satisfy every assertion below vacuously.
        assert_eq!(
            apk_entries.len(),
            1,
            "expected exactly one apk entry, got {:?}",
            apk_entries
                .iter()
                .map(|e| e.purl.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            apk_entries[0].purl.as_str(),
            "pkg:apk/wolfi/waybill-fixture-libssl@1.2.3-r0?arch=x86_64&distro=wolfi-20230201"
        );
        // The source PURL mirrors the namespace, not just the installed
        // one — both halves of what a consumer maps to an advisory feed.
        assert_eq!(
            apk_entries[0]
                .extra_annotations
                .get(waybill::os_source_package::ANN_SOURCE_PACKAGE)
                .and_then(|v| v.as_str()),
            Some("pkg:apk/wolfi/waybill-fixture-ssl@1.2.3-r0?arch=source&distro=wolfi-20230201"),
        );
    }

    /// #1253 — a rootfs with no `ID` keeps the historical `alpine`
    /// namespace, and the missing field is recorded in diagnostics. The
    /// companion to the test above: the fix must not move Alpine output,
    /// which is what every committed apk golden depends on.
    #[test]
    fn read_all_falls_back_to_the_alpine_apk_namespace_when_id_missing() {
        let dir = tempfile::tempdir().unwrap();
        let rootfs = dir.path();
        // /etc/os-release intentionally absent.
        let apk_dir = rootfs.join("lib/apk/db");
        std::fs::create_dir_all(&apk_dir).unwrap();
        std::fs::write(
            apk_dir.join("installed"),
            "\
P:waybill-fixture-libssl
V:1.2.3-r0
A:x86_64
",
        )
        .unwrap();

        let result = read_all(&crate::scan_fs::catalog::CatalogContext {
            root: rootfs,
            include_dev: false,
            scan_mode: crate::scan_fs::ScanMode::Path,
            include_declared_deps: true,
            scan_target_name: None,
            exclude_set: &Default::default(),
            no_binary_scan: None,
            gradle: &gradle::OPTIONS_OFF,
            offline: false,
            include_vendored: false,
            inputs: &crate::scan_fs::catalog::inputs::Inputs::NONE,
            rpm: &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT,
            go: &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF,
            helm: &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF,
            distro_version: None,
            os_id: None,
            claims: crate::scan_fs::catalog::PathClaims::none(),
            os_claims: crate::scan_fs::catalog::PathClaims::none(),
            include_test_binaries: false,
            file_tier: &crate::scan_fs::file_tier::FileTierOptions::OFF,
            resolved: &crate::scan_fs::catalog::ResolvedSet::EMPTY,
            nix_closure: crate::scan_fs::package_db::nix::closure::ClosureOptions::off(),
            deselected: &crate::scan_fs::catalog::NONE_DESELECTED,
        })
        .unwrap();

        let apk_entries: Vec<_> = result
            .entries
            .iter()
            .filter(|e| e.purl.as_str().starts_with("pkg:apk/"))
            .collect();
        assert_eq!(apk_entries.len(), 1, "expected exactly one apk entry");
        assert_eq!(
            apk_entries[0].purl.as_str(),
            "pkg:apk/alpine/waybill-fixture-libssl@1.2.3-r0?arch=x86_64"
        );
        assert!(
            result
                .diagnostics
                .os_release_missing_fields
                .iter()
                .any(|f| f == "ID"),
            "expected diagnostics to record missing ID"
        );
    }

    // --- G3: filter go.sum against BuildInfo ----------------------------

    fn make_entry(
        purl_str: &str,
        name: &str,
        version: &str,
        sbom_tier: Option<&str>,
    ) -> PackageDbEntry {
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl: Purl::new(purl_str).expect("valid purl"),
            name: name.to_string(),
            version: version.to_string(),
            arch: None,
            source_path: String::new(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: None,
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
            sbom_tier: sbom_tier.map(String::from),
            shade_relocation: None,
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    // --- G4: test-only closure propagation ------------------------------

    fn make_go_entry(name: &str, depends: &[&str]) -> PackageDbEntry {
        let mut e = make_entry(
            &format!("pkg:golang/{name}@v1.0.0"),
            name,
            "v1.0.0",
            Some("source"),
        );
        e.depends = depends.iter().map(|s| s.to_string()).collect();
        e
    }

    fn make_go_main_module_entry(name: &str, depends: &[&str]) -> PackageDbEntry {
        let mut e = make_go_entry(name, depends);
        e.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        e
    }

    fn scope_of<'a>(
        entries: &'a [PackageDbEntry],
        name: &str,
    ) -> &'a Option<waybill_common::resolution::LifecycleScope> {
        &entries
            .iter()
            .find(|e| e.name == name)
            .expect("entry present")
            .lifecycle_scope
    }

    /// Modules reachable ONLY through a test-only root inherit Test
    /// scope (the testify → go-spew/go-difflib case from the
    /// kusari-cli scope-gap report). Modules with any production path
    /// stay untagged, and graph-derived tags carry the
    /// `waybill:lifecycle-scope-derivation` discriminator while the
    /// direct `_test.go`-walk tag does not (back-compat).
    #[test]
    fn g4_propagates_test_scope_through_test_only_closure() {
        use waybill_common::resolution::LifecycleScope;
        let mut entries = vec![
            // Main module: depends = non-indirect requires (a, testify)
            // plus a go.sum flat-attached module (x) per milestone 091.
            make_go_main_module_entry(
                "example.com/proj",
                &[
                    "example.com/a",
                    "github.com/stretchr/testify",
                    "example.com/gosum-only-x",
                ],
            ),
            make_go_entry("example.com/a", &["gopkg.in/yaml.v3"]),
            make_go_entry(
                "github.com/stretchr/testify",
                &[
                    "github.com/davecgh/go-spew",
                    "github.com/pmezard/go-difflib",
                    "gopkg.in/yaml.v3",
                ],
            ),
            make_go_entry("github.com/davecgh/go-spew", &[]),
            make_go_entry("github.com/pmezard/go-difflib", &[]),
            make_go_entry("gopkg.in/yaml.v3", &[]),
            make_go_entry("example.com/gosum-only-x", &[]),
        ];
        let prod: std::collections::HashSet<String> =
            ["example.com/a".to_string()].into_iter().collect();
        let test_only: std::collections::HashSet<String> =
            ["github.com/stretchr/testify".to_string()]
                .into_iter()
                .collect();

        apply_go_production_set_filter(&mut entries, &prod, &test_only, true);

        // Direct test-only import: tagged, NO derivation annotation.
        assert_eq!(
            scope_of(&entries, "github.com/stretchr/testify"),
            &Some(LifecycleScope::Test)
        );
        let testify = entries
            .iter()
            .find(|e| e.name == "github.com/stretchr/testify")
            .expect("testify present");
        assert!(
            !testify
                .extra_annotations
                .contains_key("waybill:lifecycle-scope-derivation"),
            "direct test-only tag must stay byte-identical to milestone-049 output"
        );

        // Transitive test-only closure: tagged + derivation marker.
        for name in ["github.com/davecgh/go-spew", "github.com/pmezard/go-difflib"] {
            assert_eq!(
                scope_of(&entries, name),
                &Some(LifecycleScope::Test),
                "{name} is reachable only via testify and must inherit Test scope"
            );
            let e = entries.iter().find(|e| e.name == name).expect("present");
            assert_eq!(
                e.extra_annotations
                    .get("waybill:lifecycle-scope-derivation")
                    .and_then(|v| v.as_str()),
                Some("test-only-closure"),
                "{name} must carry the graph-derivation discriminator"
            );
        }

        // Reachable from prod (via a) AND test (via testify): untagged.
        assert_eq!(scope_of(&entries, "gopkg.in/yaml.v3"), &None);
        // Plain prod dep: untagged.
        assert_eq!(scope_of(&entries, "example.com/a"), &None);
        // go.sum flat-attached module with unknown build inclusion:
        // prod-rooted via the main-module edge, must stay untagged.
        assert_eq!(scope_of(&entries, "example.com/gosum-only-x"), &None);
        // The main module itself: untagged.
        assert_eq!(scope_of(&entries, "example.com/proj"), &None);
    }

    /// Milestone-049 R3 guard: a PROD dep declaring testify in its own
    /// go.mod (logrus does) makes testify — and its whole closure —
    /// prod-reachable, so the closure pass tags nothing. Only the
    /// project's own `_test.go` walk may tag the direct import.
    #[test]
    fn g4_closure_never_tags_prod_reachable_modules() {
        use waybill_common::resolution::LifecycleScope;
        let mut entries = vec![
            make_go_main_module_entry(
                "example.com/proj",
                &["github.com/sirupsen/logrus", "github.com/stretchr/testify"],
            ),
            make_go_entry(
                "github.com/sirupsen/logrus",
                &["github.com/stretchr/testify"],
            ),
            make_go_entry(
                "github.com/stretchr/testify",
                &["github.com/davecgh/go-spew"],
            ),
            make_go_entry("github.com/davecgh/go-spew", &[]),
        ];
        let prod: std::collections::HashSet<String> =
            ["github.com/sirupsen/logrus".to_string()]
                .into_iter()
                .collect();
        let test_only: std::collections::HashSet<String> =
            ["github.com/stretchr/testify".to_string()]
                .into_iter()
                .collect();

        apply_go_production_set_filter(&mut entries, &prod, &test_only, true);

        // Direct `_test.go` signal still wins for testify itself …
        assert_eq!(
            scope_of(&entries, "github.com/stretchr/testify"),
            &Some(LifecycleScope::Test)
        );
        // … but go-spew is prod-reachable (logrus → testify → go-spew)
        // so the closure pass must NOT tag it.
        assert_eq!(scope_of(&entries, "github.com/davecgh/go-spew"), &None);
    }

    /// `--include-dev=off` drops graph-derived test-only entries the
    /// same way it drops direct ones.
    #[test]
    fn g4_include_dev_off_drops_closure_tagged_entries() {
        let mut entries = vec![
            make_go_main_module_entry(
                "example.com/proj",
                &["example.com/a", "github.com/stretchr/testify"],
            ),
            make_go_entry("example.com/a", &[]),
            make_go_entry(
                "github.com/stretchr/testify",
                &["github.com/davecgh/go-spew"],
            ),
            make_go_entry("github.com/davecgh/go-spew", &[]),
        ];
        let prod: std::collections::HashSet<String> =
            ["example.com/a".to_string()].into_iter().collect();
        let test_only: std::collections::HashSet<String> =
            ["github.com/stretchr/testify".to_string()]
                .into_iter()
                .collect();

        apply_go_production_set_filter(&mut entries, &prod, &test_only, false);

        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(!names.contains(&"github.com/stretchr/testify"));
        assert!(
            !names.contains(&"github.com/davecgh/go-spew"),
            "closure-tagged entries must honor --include-dev=off"
        );
        assert!(names.contains(&"example.com/a"));
        assert!(names.contains(&"example.com/proj"));
    }

    #[test]
    fn g3_tags_go_sum_entries_without_buildinfo_match() {
        // Milestone 050: G3 tags non-BuildInfo entries with
        // waybill:not-linked rather than dropping them. Three
        // source-tier Go entries (from go.sum). Two analyzed-tier
        // (from BuildInfo) — only `logrus` overlaps. Plus non-Go
        // entries that must pass through untouched.
        let mut entries = vec![
            make_entry(
                "pkg:golang/github.com/davecgh/go-spew@v1.1.1",
                "github.com/davecgh/go-spew",
                "v1.1.1",
                Some("source"),
            ),
            make_entry(
                "pkg:golang/github.com/stretchr/testify@v1.7.0",
                "github.com/stretchr/testify",
                "v1.7.0",
                Some("source"),
            ),
            make_entry(
                "pkg:golang/github.com/sirupsen/logrus@v1.9.3",
                "github.com/sirupsen/logrus",
                "v1.9.3",
                Some("source"),
            ),
            make_entry(
                "pkg:golang/github.com/sirupsen/logrus@v1.9.3",
                "github.com/sirupsen/logrus",
                "v1.9.3",
                Some("analyzed"),
            ),
            make_entry(
                "pkg:golang/golang.org/x/sys@v0.0.0-20220715",
                "golang.org/x/sys",
                "v0.0.0-20220715",
                Some("analyzed"),
            ),
            make_entry(
                "pkg:maven/com.google.guava/guava@32.1.3-jre",
                "guava",
                "32.1.3-jre",
                Some("source"),
            ),
            make_entry(
                "pkg:cargo/serde@1.0.0",
                "serde",
                "1.0.0",
                Some("source"),
            ),
        ];

        apply_go_linked_filter(&mut entries);

        let lookup = |name: &str, tier: &str| -> Option<&PackageDbEntry> {
            entries.iter().find(|e| {
                e.name == name && e.sbom_tier.as_deref() == Some(tier)
            })
        };

        // Milestone 050 FR-001: non-BuildInfo source-tier entries
        // are TAGGED, not dropped.
        let go_spew = lookup("github.com/davecgh/go-spew", "source")
            .expect("go-spew source-tier must be retained (tagged, not dropped)");
        assert_eq!(
            go_spew.extra_annotations.get("waybill:not-linked"),
            Some(&serde_json::Value::Bool(true)),
            "go-spew must carry waybill:not-linked = true: \
             extra_annotations={:?}",
            go_spew.extra_annotations,
        );
        let testify = lookup("github.com/stretchr/testify", "source")
            .expect("testify source-tier must be retained (tagged, not dropped)");
        assert_eq!(
            testify.extra_annotations.get("waybill:not-linked"),
            Some(&serde_json::Value::Bool(true)),
        );

        // Matched source-tier entry → NOT tagged.
        let logrus_source = lookup("github.com/sirupsen/logrus", "source")
            .expect("logrus source-tier must be retained");
        assert!(
            !logrus_source
                .extra_annotations
                .contains_key("waybill:not-linked"),
            "logrus source-tier must NOT carry waybill:not-linked \
             (it's in BuildInfo): extra_annotations={:?}",
            logrus_source.extra_annotations,
        );

        // Analyzed-tier entries pass through (G3 only tags
        // source-tier).
        assert!(
            lookup("golang.org/x/sys", "analyzed").is_some(),
            "x/sys analyzed-tier must pass through",
        );

        // Non-Go entries untouched.
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"guava"), "maven must pass through: {names:?}");
        assert!(names.contains(&"serde"), "cargo must pass through: {names:?}");
    }

    #[test]
    fn g3_noop_when_no_buildinfo_present() {
        // Pure source-tree scan: go.sum entries only, no binary
        // analyzed-tier. Filter must no-op — go.sum is the only
        // available signal.
        let mut entries = vec![
            make_entry(
                "pkg:golang/github.com/davecgh/go-spew@v1.1.1",
                "github.com/davecgh/go-spew",
                "v1.1.1",
                Some("source"),
            ),
            make_entry(
                "pkg:golang/github.com/never-in-binary/pkg@v9.9.9",
                "github.com/never-in-binary/pkg",
                "v9.9.9",
                Some("source"),
            ),
        ];

        let before = entries.len();
        apply_go_linked_filter(&mut entries);
        assert_eq!(
            entries.len(),
            before,
            "filter must no-op when no BuildInfo (analyzed) entries present",
        );
    }

    #[test]
    fn g3_filter_doesnt_touch_non_go_ecosystems() {
        // Filter should only affect Go entries even when the
        // `linked` set is non-empty. A Maven / cargo / npm coord
        // that happens to share a name with an absent Go module
        // must NOT be dropped.
        let mut entries = vec![
            // One Go analyzed entry to activate the filter.
            make_entry(
                "pkg:golang/github.com/sirupsen/logrus@v1.9.3",
                "github.com/sirupsen/logrus",
                "v1.9.3",
                Some("analyzed"),
            ),
            // Non-Go source-tier entries — all must survive.
            make_entry(
                "pkg:maven/com.example/never@1.0.0",
                "never",
                "1.0.0",
                Some("source"),
            ),
            make_entry(
                "pkg:cargo/never@1.0.0",
                "never",
                "1.0.0",
                Some("source"),
            ),
            make_entry(
                "pkg:npm/never@1.0.0",
                "never",
                "1.0.0",
                Some("source"),
            ),
            make_entry(
                "pkg:pypi/never@1.0.0",
                "never",
                "1.0.0",
                Some("source"),
            ),
        ];

        let before = entries.len();
        apply_go_linked_filter(&mut entries);
        // All 5 should survive: 4 non-Go + 1 Go analyzed.
        assert_eq!(
            entries.len(),
            before,
            "non-Go ecosystems must be unaffected by G3 filter",
        );
    }

    // --- Milestone 053 FR-009 + FR-010 ------------------------------------

    /// FR-009: when a source-tree main-module entry (carrying
    /// `waybill:component-role: "main-module"`) AND a binary-derived
    /// main-module entry (same module path, no role tag) both exist,
    /// the G5 filter MUST drop the binary-derived one and preserve
    /// the synthetic source-tree entry.
    #[test]
    fn fr_009_g5_filter_preserves_synthetic_main_module_drops_binary_dup() {
        let mut synthetic = make_entry(
            "pkg:golang/example.com/proj@v1.2.3",
            "example.com/proj",
            "v1.2.3",
            Some("source"),
        );
        synthetic.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        // Binary BuildInfo's redundant emission of the same main module.
        let binary_dup = make_entry(
            "pkg:golang/example.com/proj@v0.0.0",
            "example.com/proj",
            "v0.0.0",
            Some("analyzed"),
        );
        let mut entries = vec![synthetic, binary_dup];
        let main_modules: std::collections::HashSet<String> =
            std::iter::once("example.com/proj".to_string()).collect();
        apply_go_main_module_filter(&mut entries, &main_modules);
        assert_eq!(entries.len(), 1, "binary dup must be dropped");
        assert_eq!(
            entries[0]
                .extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("main-module"),
            "the synthetic main-module entry must survive",
        );
    }

    /// FR-010: the synthetic main-module entry MUST NOT receive the
    /// `waybill:not-linked` annotation, even when a Go binary's
    /// BuildInfo lists no main-module among its Deps[]. The project
    /// itself is the linker root, never a non-linked dep.
    #[test]
    fn fr_010_g3_filter_excludes_synthetic_main_module_from_not_linked_eligibility() {
        // Linker-confirmed analyzed-tier entry (something else, not
        // the project's own main-module).
        let analyzed = make_entry(
            "pkg:golang/something/linked@v1.0.0",
            "something/linked",
            "v1.0.0",
            Some("analyzed"),
        );
        let mut main_module = make_entry(
            "pkg:golang/example.com/proj@v0.0.0-unknown",
            "example.com/proj",
            "v0.0.0-unknown",
            Some("source"),
        );
        main_module.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        let mut entries = vec![analyzed, main_module];
        apply_go_linked_filter(&mut entries);
        // The main-module is NOT in the analyzed/linked set (the
        // binary's BuildInfo never lists itself), so without the
        // FR-010 guard it would be tagged not-linked. Verify the
        // guard skips it.
        let mm = entries
            .iter()
            .find(|e| e.name == "example.com/proj")
            .expect("main-module entry preserved");
        assert!(
            !mm.extra_annotations.contains_key("waybill:not-linked"),
            "FR-010 violated: main-module was incorrectly tagged \
             waybill:not-linked. extra_annotations = {:?}",
            mm.extra_annotations,
        );
    }

    // --- Milestone 112 Part B: build-inclusion unknown markers -----------

    use waybill_common::resolution::BuildInclusion;

    fn make_go_fallback_entry(name: &str, key: &str, value: &str) -> PackageDbEntry {
        let mut e = make_go_entry(name, &[]);
        e.extra_annotations.insert(
            key.to_string(),
            serde_json::Value::String(value.to_string()),
        );
        e
    }

    fn inclusion_of(entries: &[PackageDbEntry], name: &str) -> Option<BuildInclusion> {
        entries
            .iter()
            .find(|e| e.name == name)
            .expect("entry present")
            .build_inclusion
    }

    /// go.sum-fallback entries with no higher-fidelity signal are
    /// marked Unknown (FR-001).
    #[test]
    fn unknown_marker_set_on_go_sum_fallback_entry() {
        let mut entries = vec![make_go_fallback_entry(
            "example.com/orphan",
            "waybill:resolver-step",
            "go-sum-fallback",
        )];
        apply_go_build_inclusion_unknown_markers(&mut entries, &Default::default());
        assert_eq!(
            inclusion_of(&entries, "example.com/orphan"),
            Some(BuildInclusion::Unknown),
        );
    }

    /// flat-attached orphan-backfill entries are marked Unknown too.
    #[test]
    fn unknown_marker_set_on_flat_attached_fallback_entry() {
        let mut entries = vec![make_go_fallback_entry(
            "example.com/flat",
            "waybill:orphan-reason",
            "flat-attached-fallback",
        )];
        apply_go_build_inclusion_unknown_markers(&mut entries, &Default::default());
        assert_eq!(
            inclusion_of(&entries, "example.com/flat"),
            Some(BuildInclusion::Unknown),
        );
    }

    /// FR-010: when a Go binary was scanned and the entry is NOT
    /// tagged not-linked, BuildInfo confirms inclusion — never Unknown.
    #[test]
    fn unknown_marker_exempts_buildinfo_confirmed_entry() {
        let analyzed = make_entry(
            "pkg:golang/example.com/confirmed@v1.0.0",
            "example.com/confirmed",
            "v1.0.0",
            Some("analyzed"),
        );
        // Fallback-discovered but linker-confirmed (no not-linked tag
        // after G3 because its (name, version) IS in BuildInfo).
        let confirmed = make_go_fallback_entry(
            "example.com/confirmed",
            "waybill:resolver-step",
            "go-sum-fallback",
        );
        // Fallback-discovered AND not-linked: stays Unknown-eligible.
        let mut unconfirmed = make_go_fallback_entry(
            "example.com/unconfirmed",
            "waybill:resolver-step",
            "go-sum-fallback",
        );
        unconfirmed.extra_annotations.insert(
            "waybill:not-linked".to_string(),
            serde_json::Value::Bool(true),
        );
        let mut entries = vec![analyzed, confirmed, unconfirmed];
        apply_go_build_inclusion_unknown_markers(&mut entries, &Default::default());
        let confirmed_source = entries
            .iter()
            .find(|e| e.name == "example.com/confirmed" && e.sbom_tier.as_deref() == Some("source"))
            .expect("source-tier entry present");
        assert_eq!(
            confirmed_source.build_inclusion, None,
            "BuildInfo-confirmed entry must never be marked Unknown (FR-010)",
        );
        assert_eq!(
            inclusion_of(&entries, "example.com/unconfirmed"),
            Some(BuildInclusion::Unknown),
            "not-linked fallback entry stays Unknown-eligible",
        );
    }

    /// Main-module entries are exempt from all build-inclusion passes.
    #[test]
    fn unknown_marker_exempts_main_module() {
        let mut mm = make_go_main_module_entry("example.com/proj", &[]);
        // Pathological: even if a main-module somehow carried a
        // fallback marker, the role exemption wins.
        mm.extra_annotations.insert(
            "waybill:resolver-step".to_string(),
            serde_json::Value::String("go-sum-fallback".to_string()),
        );
        let mut entries = vec![mm];
        apply_go_build_inclusion_unknown_markers(&mut entries, &Default::default());
        assert_eq!(inclusion_of(&entries, "example.com/proj"), None);
    }

    /// Graph-resolved entries (no fallback annotations) are exempt —
    /// only fallback-discovered entries are Unknown candidates.
    #[test]
    fn unknown_marker_exempts_graph_resolved_entry() {
        let mut entries = vec![make_go_entry("example.com/resolved", &[])];
        apply_go_build_inclusion_unknown_markers(&mut entries, &Default::default());
        assert_eq!(inclusion_of(&entries, "example.com/resolved"), None);
    }

    /// Test-scoped entries are never marked Unknown — a test verdict
    /// is a classification (data-model.md mutual exclusion).
    #[test]
    fn unknown_marker_exempts_test_scoped_entry() {
        let mut e = make_go_fallback_entry(
            "example.com/testonly",
            "waybill:resolver-step",
            "go-sum-fallback",
        );
        e.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Test);
        let mut entries = vec![e];
        apply_go_build_inclusion_unknown_markers(&mut entries, &Default::default());
        assert_eq!(inclusion_of(&entries, "example.com/testonly"), None);
    }

    /// Already-classified entries (NotNeeded from the go-mod-why pass)
    /// are never overwritten by the unknown pass.
    #[test]
    fn unknown_marker_exempts_already_classified_entry() {
        let mut e = make_go_fallback_entry(
            "example.com/classified",
            "waybill:resolver-step",
            "go-sum-fallback",
        );
        e.build_inclusion = Some(BuildInclusion::NotNeeded);
        let mut entries = vec![e];
        apply_go_build_inclusion_unknown_markers(&mut entries, &Default::default());
        assert_eq!(
            inclusion_of(&entries, "example.com/classified"),
            Some(BuildInclusion::NotNeeded),
        );
    }

    /// Non-golang and non-source-tier entries are untouched, and the
    /// pass never adds or removes entries (FR-011).
    #[test]
    fn unknown_marker_ignores_non_go_and_preserves_count() {
        let mut npm = make_entry(
            "pkg:npm/lodash@4.17.21",
            "lodash",
            "4.17.21",
            Some("source"),
        );
        npm.extra_annotations.insert(
            "waybill:resolver-step".to_string(),
            serde_json::Value::String("go-sum-fallback".to_string()),
        );
        let fallback = make_go_fallback_entry(
            "example.com/orphan",
            "waybill:resolver-step",
            "go-sum-fallback",
        );
        let mut entries = vec![npm, fallback];
        let before = entries.len();
        apply_go_build_inclusion_unknown_markers(&mut entries, &Default::default());
        assert_eq!(entries.len(), before, "FR-011: count unchanged");
        assert_eq!(inclusion_of(&entries, "lodash"), None);
        assert_eq!(
            inclusion_of(&entries, "example.com/orphan"),
            Some(BuildInclusion::Unknown),
        );
    }

    // --- Milestone 112 Part C: go-mod-why verdict application -----------

    use crate::scan_fs::package_db::golang::mod_why::GoModWhyVerdict;

    fn verdict_map(
        pairs: &[(&str, GoModWhyVerdict)],
    ) -> std::collections::HashMap<String, GoModWhyVerdict> {
        pairs.iter().map(|(n, v)| (n.to_string(), *v)).collect()
    }

    /// NotNeeded → BuildInclusion::NotNeeded + derivation annotation;
    /// the module joins the classified handoff set.
    #[test]
    fn verdict_not_needed_sets_build_inclusion_and_derivation() {
        let mut entries = vec![make_go_fallback_entry(
            "example.com/unneeded",
            "waybill:resolver-step",
            "go-sum-fallback",
        )];
        let verdicts =
            verdict_map(&[("example.com/unneeded", GoModWhyVerdict::NotNeeded)]);
        let classified = apply_go_mod_why_verdicts(&mut entries, &verdicts, false);
        assert_eq!(
            inclusion_of(&entries, "example.com/unneeded"),
            Some(BuildInclusion::NotNeeded),
        );
        assert_eq!(
            entries[0]
                .extra_annotations
                .get("waybill:build-inclusion-derivation")
                .and_then(|v| v.as_str()),
            Some("go-mod-why"),
        );
        assert!(classified.contains("example.com/unneeded"));
        // The unknown pass must now skip it (already classified).
        apply_go_build_inclusion_unknown_markers(&mut entries, &classified);
        assert_eq!(
            inclusion_of(&entries, "example.com/unneeded"),
            Some(BuildInclusion::NotNeeded),
        );
    }

    /// TestOnly → LifecycleScope::Test + go-mod-why derivation.
    #[test]
    fn verdict_test_only_sets_test_scope_and_derivation() {
        let mut entries = vec![make_go_entry("example.com/testdep", &[])];
        let verdicts =
            verdict_map(&[("example.com/testdep", GoModWhyVerdict::TestOnly)]);
        let classified = apply_go_mod_why_verdicts(&mut entries, &verdicts, false);
        assert_eq!(
            entries[0].lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Test),
        );
        assert_eq!(
            entries[0]
                .extra_annotations
                .get("waybill:lifecycle-scope-derivation")
                .and_then(|v| v.as_str()),
            Some("go-mod-why"),
        );
        assert!(classified.contains("example.com/testdep"));
    }

    /// TestOnly on an already-test-tagged entry: no derivation
    /// overwrite (the prior derivation — e.g. test-only-closure —
    /// wins; never clobber existing classification provenance).
    #[test]
    fn verdict_test_only_never_overwrites_existing_test_tag() {
        let mut e = make_go_entry("example.com/already", &[]);
        e.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Test);
        e.extra_annotations.insert(
            "waybill:lifecycle-scope-derivation".to_string(),
            serde_json::Value::String("test-only-closure".to_string()),
        );
        let mut entries = vec![e];
        let verdicts =
            verdict_map(&[("example.com/already", GoModWhyVerdict::TestOnly)]);
        apply_go_mod_why_verdicts(&mut entries, &verdicts, false);
        assert_eq!(
            entries[0]
                .extra_annotations
                .get("waybill:lifecycle-scope-derivation")
                .and_then(|v| v.as_str()),
            Some("test-only-closure"),
        );
    }

    /// NotNeeded on a test-tagged entry never downgrades the test
    /// classification (data-model.md precedence).
    #[test]
    fn verdict_not_needed_never_downgrades_test_tag() {
        let mut e = make_go_entry("example.com/testtagged", &[]);
        e.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Test);
        let mut entries = vec![e];
        let verdicts =
            verdict_map(&[("example.com/testtagged", GoModWhyVerdict::NotNeeded)]);
        apply_go_mod_why_verdicts(&mut entries, &verdicts, false);
        assert_eq!(inclusion_of(&entries, "example.com/testtagged"), None);
        assert_eq!(
            entries[0].lifecycle_scope,
            Some(waybill_common::resolution::LifecycleScope::Test),
        );
    }

    /// ProdNeeded leaves the entry byte-identical (FR-011) but the
    /// handoff set shields it from the unknown-marker pass.
    #[test]
    fn verdict_prod_needed_shields_fallback_entry_from_unknown_marker() {
        let mut entries = vec![make_go_fallback_entry(
            "example.com/prodfallback",
            "waybill:resolver-step",
            "go-sum-fallback",
        )];
        let verdicts = verdict_map(&[(
            "example.com/prodfallback",
            GoModWhyVerdict::ProdNeeded,
        )]);
        let classified = apply_go_mod_why_verdicts(&mut entries, &verdicts, false);
        assert_eq!(inclusion_of(&entries, "example.com/prodfallback"), None);
        assert!(
            !entries[0]
                .extra_annotations
                .contains_key("waybill:build-inclusion-derivation"),
            "ProdNeeded must leave no entry state"
        );
        assert!(classified.contains("example.com/prodfallback"));
        apply_go_build_inclusion_unknown_markers(&mut entries, &classified);
        assert_eq!(
            inclusion_of(&entries, "example.com/prodfallback"),
            None,
            "classified handoff must shield ProdNeeded fallback entries from unknown markers"
        );
    }

    /// Unresolved verdicts leave the entry untouched — it stays
    /// eligible for the unknown-marker pass.
    #[test]
    fn verdict_unresolved_falls_through_to_unknown_marker() {
        let mut entries = vec![make_go_fallback_entry(
            "example.com/unres",
            "waybill:resolver-step",
            "go-sum-fallback",
        )];
        let verdicts =
            verdict_map(&[("example.com/unres", GoModWhyVerdict::Unresolved)]);
        let classified = apply_go_mod_why_verdicts(&mut entries, &verdicts, false);
        assert!(classified.is_empty());
        apply_go_build_inclusion_unknown_markers(&mut entries, &classified);
        assert_eq!(
            inclusion_of(&entries, "example.com/unres"),
            Some(BuildInclusion::Unknown),
        );
    }

    /// Main-module entries are exempt from verdict application even
    /// when a verdict names them.
    #[test]
    fn verdict_application_exempts_main_module() {
        let mut entries =
            vec![make_go_main_module_entry("example.com/mainmod", &[])];
        let verdicts =
            verdict_map(&[("example.com/mainmod", GoModWhyVerdict::NotNeeded)]);
        let classified = apply_go_mod_why_verdicts(&mut entries, &verdicts, false);
        assert!(classified.is_empty());
        assert_eq!(inclusion_of(&entries, "example.com/mainmod"), None);
    }

    /// FR-010: BuildInfo-confirmed entries (binary present, no
    /// not-linked tag) are never modified by verdicts.
    #[test]
    fn verdict_application_exempts_buildinfo_confirmed() {
        let mut entries = vec![make_go_entry("example.com/linked", &[])];
        let verdicts =
            verdict_map(&[("example.com/linked", GoModWhyVerdict::NotNeeded)]);
        let classified = apply_go_mod_why_verdicts(&mut entries, &verdicts, true);
        assert!(classified.is_empty());
        assert_eq!(inclusion_of(&entries, "example.com/linked"), None);
    }

    /// Needed-by-ANY merge precedence: ProdNeeded > TestOnly >
    /// NotNeeded > Unresolved.
    #[test]
    fn verdict_rank_orders_needed_by_any() {
        assert!(verdict_rank(GoModWhyVerdict::ProdNeeded) > verdict_rank(GoModWhyVerdict::TestOnly));
        assert!(verdict_rank(GoModWhyVerdict::TestOnly) > verdict_rank(GoModWhyVerdict::NotNeeded));
        assert!(verdict_rank(GoModWhyVerdict::NotNeeded) > verdict_rank(GoModWhyVerdict::Unresolved));
    }

    // ------------------------------------------------------------
    // Milestone 169 T032 (US4 FR-016): dispatcher dedup pass — when
    // installed-DB + archive-file emissions collide on the same PURL,
    // installed-DB wins. Companion test verifies the partition
    // classifier catches every installed-DB evidence-kind literal
    // (defends against future readers adding new kinds without
    // updating the archive-file matcher).
    // ------------------------------------------------------------

    fn make_pkg(purl_str: &str, evidence_kind: Option<&str>) -> PackageDbEntry {
        let purl = waybill_common::types::purl::Purl::new(purl_str).unwrap();
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: "test-pkg".to_string(),
            version: "1.0".to_string(),
            arch: Some("x86_64".to_string()),
            source_path: "/tmp/synthetic".to_string(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: evidence_kind.map(str::to_string),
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
    fn t032_dispatcher_dedup_installed_db_wins_over_archive_file() {
        // Two entries collide on the same PURL: one installed-DB
        // sourced (opkg-status-db) + one archive-file sourced
        // (ipk-file). Dedup should preserve the installed-DB entry
        // and drop the archive-file peer.
        let purl = "pkg:opkg/busybox@1.36.1-r0?arch=core2-64";
        let installed = make_pkg(purl, Some("opkg-status-db"));
        let archive = make_pkg(purl, Some("ipk-file"));
        let inp = vec![installed.clone(), archive];

        let out = dedup_installed_db_over_archive_file(inp);

        assert_eq!(out.len(), 1, "collision must resolve to a single entry");
        assert_eq!(
            out[0].evidence_kind.as_deref(),
            Some("opkg-status-db"),
            "installed-DB entry must win"
        );
    }

    /// Companion test per analyze-report F3 — defends against silent
    /// dedup no-op when a new installed-DB kind is added without
    /// updating `is_archive_file_evidence_kind`. If a future reader
    /// adds a NEW kind that fits neither category, this test still
    /// passes because non-archive-file kinds default to "not
    /// droppable" (safe). If a future reader wrongly labels an
    /// installed-DB kind as archive-file, one of the collision cases
    /// below breaks.
    #[test]
    fn t032b_dedup_partition_catches_every_installed_db_reader_evidence_kind() {
        // Every currently-known installed-DB evidence-kind literal
        // (per m169 T030 pre-step grep 2026-07-06):
        for installed_kind in &[
            "rpmdb-sqlite",
            "opkg-status-db",
            "alpm-local-db",
            "brew-install-receipt",
            "brew-cask-metadata",
        ] {
            // Same PURL emitted by an installed-DB source vs the
            // archive-file source (rpm-file OR ipk-file — pick one
            // based on ecosystem for realism, but the classifier
            // shouldn't care).
            let purl = "pkg:generic/collision-test@1.0";
            let installed = make_pkg(purl, Some(installed_kind));
            let archive = make_pkg(purl, Some("ipk-file")); // any archive-file kind
            let out = dedup_installed_db_over_archive_file(vec![
                installed,
                archive,
            ]);
            assert_eq!(
                out.len(),
                1,
                "installed-DB kind {installed_kind} must be recognized by the partition classifier"
            );
            assert_eq!(
                out[0].evidence_kind.as_deref(),
                Some(*installed_kind),
                "installed-DB entry ({installed_kind}) must win over archive-file peer"
            );
        }
    }

    /// Sanity check: when NO collision exists, both entries survive.
    #[test]
    fn t032c_no_collision_preserves_both_entries() {
        let installed = make_pkg(
            "pkg:opkg/foo@1.0?arch=all",
            Some("opkg-status-db"),
        );
        let archive = make_pkg(
            "pkg:opkg/bar@2.0?arch=all",
            Some("ipk-file"),
        );
        let out = dedup_installed_db_over_archive_file(vec![installed, archive]);
        assert_eq!(out.len(), 2, "non-colliding entries must both survive");
    }
}

/// Spec 1689 (#1483 slice 1): readers that run through the `Cataloger`
/// trait, seen from `read_all`.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod catalog_tests {
    use super::*;
    use crate::scan_fs::catalog::builtin::BUILTIN_CATALOGERS;
    use crate::scan_fs::catalog::testing::{Behaviour, Synthetic, FILE_A, ID_A};
    use crate::scan_fs::catalog::{CatalogContext, Cataloger};
    use crate::scan_fs::walk_registry::ReaderId;

    fn ctx<'a>(root: &'a Path, exclude_set: &'a exclude_path::ExclusionSet, include_dev: bool) -> CatalogContext<'a> {
        CatalogContext {
            root,
            include_dev,
            scan_mode: crate::scan_fs::ScanMode::Path,
            include_declared_deps: false,
            scan_target_name: None,
            exclude_set,
            no_binary_scan: None,
            gradle: &gradle::OPTIONS_OFF,
            offline: false,
            include_vendored: false,
            inputs: &crate::scan_fs::catalog::inputs::Inputs::NONE,
            rpm: &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT,
            go: &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF,
            helm: &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF,
            distro_version: None,
            os_id: None,
            claims: crate::scan_fs::catalog::PathClaims::none(),
            os_claims: crate::scan_fs::catalog::PathClaims::none(),
            include_test_binaries: false,
            file_tier: &crate::scan_fs::file_tier::FileTierOptions::OFF,
            resolved: &crate::scan_fs::catalog::ResolvedSet::EMPTY,
            nix_closure: crate::scan_fs::package_db::nix::closure::ClosureOptions::off(),
            deselected: &crate::scan_fs::catalog::NONE_DESELECTED,
        }
    }

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    /// A tree two built-in catalogers read (gem and composer), plus the
    /// synthetic cataloger's file.
    fn tree() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "ruby/Gemfile.lock",
            "GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-gem-a (1.2.3)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  waybill-fixture-gem-a\n",
        );
        write(dir.path(), "php/composer.json", r#"{"name":"waybill-fixture/app","version":"1.0.0"}"#);
        write(
            dir.path(),
            "php/composer.lock",
            r#"{"packages":[{"name":"waybill-fixture/lib","version":"2.1.0"}],"packages-dev":[{"name":"waybill-fixture/devtool","version":"0.3.0"}]}"#,
        );
        write(dir.path(), "dart/pubspec.yaml", "name: waybill_fixture_app\nversion: 1.0.0\n");
        write(
            dir.path(),
            "dart/pubspec.lock",
            "packages:\n  waybill_fixture_pkg:\n    dependency: \"direct main\"\n    description:\n      name: waybill_fixture_pkg\n      url: \"https://pub.dev\"\n    source: hosted\n    version: \"1.4.0\"\n  waybill_fixture_devtool:\n    dependency: \"direct dev\"\n    description:\n      name: waybill_fixture_devtool\n      url: \"https://pub.dev\"\n    source: hosted\n    version: \"0.3.0\"\n",
        );
        // Spec 1690: the three readers that return a document fact.
        write(
            dir.path(),
            "jvmapp/gradle.lockfile",
            "dev.waybill.fixture:waybill-fixture-lib:1.2.3=runtimeClasspath\nempty=\n",
        );
        write(dir.path(), "jvmapp/build.gradle", "plugins { id 'java' }\n");
        write(
            dir.path(),
            "3rdparty/jvm/default.lock",
            "# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---\n# {\n#   \"version\": 1,\n#   \"generated_with_requirements\": []\n# }\n# --- END PANTS LOCKFILE METADATA ---\n\n[[entries]]\ndirectDependencies = []\ndependencies = []\nfile_name = \"waybill-fixture-jvm-1.0.0.jar\"\n\n[entries.coord]\ngroup = \"dev.waybill.fixture\"\nartifact = \"waybill-fixture-jvm\"\nversion = \"1.0.0\"\n\n[entries.file_digest]\nfingerprint = \"0000000000000000000000000000000000000000000000000000000000000001\"\nserialized_bytes_length = 1000\n",
        );
        write(dir.path(), &format!("extra/{FILE_A}"), "waybill-fixture");
        dir
    }

    /// [`tree`] plus a `.cabal` file. Kept apart because the haskell reader
    /// returns one file's dependency entries in an order that varies from
    /// run to run (it does not reach a document, where components are
    /// sorted), so a tree with Haskell in it cannot be compared entry by
    /// entry across two `read_all` calls.
    fn tree_with_haskell() -> tempfile::TempDir {
        let dir = tree();
        write(
            dir.path(),
            "hs/waybill-fixture-hs.cabal",
            "cabal-version: 2.4\nname: waybill-fixture-hs\nversion: 0.1.0\n\nlibrary\n  build-depends: base, waybill-fixture-dep >=1.0, {{ not a dependency }}\n",
        );
        dir
    }

    fn with_synthetic(s: &Synthetic) -> Vec<&dyn Cataloger> {
        let mut list: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
        list.push(s);
        list
    }

    fn purls(r: &DbScanResult) -> Vec<String> {
        r.entries.iter().map(|e| e.purl.as_str().to_string()).collect()
    }

    /// Spec 1699 (FR-007): the binary tier's entries come back apart from
    /// the package readers' entries, so no pass over those sees them.
    #[test]
    fn s1699_the_binary_tiers_entries_are_returned_apart() {
        use crate::scan_fs::walk_registry::ReaderId;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(crate::scan_fs::catalog::testing::FILE_C), "").unwrap();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let facts = crate::scan_fs::catalog::testing::test_facts();
        let names = |entries: &[PackageDbEntry]| -> Vec<String> { entries.iter().map(|e| e.name.clone()).collect() };

        // A stand-in with the tier's identifier, returning one entry.
        let tier = Synthetic::new(ReaderId::BINARY_TIER, Behaviour::Entries);
        let r = read_all_with(&ctx, &with_synthetic(&tier), &facts).unwrap();
        assert_eq!(names(&r.binary_tier.entries), ["waybill-fixture-c-0"]);
        assert!(!names(&r.entries).contains(&"waybill-fixture-c-0".to_string()), "the entry is among the readers' entries");

        // Control: the same cataloger under another identifier is a
        // reader like any other.
        let reader = Synthetic::new(crate::scan_fs::catalog::testing::ID_C, Behaviour::Entries);
        let r = read_all_with(&ctx, &with_synthetic(&reader), &facts).unwrap();
        assert!(names(&r.entries).contains(&"waybill-fixture-c-0".to_string()));
        assert!(r.binary_tier.entries.is_empty());

        // `--no-binary-scan=all`: the tier is not registered and returns
        // nothing.
        let all = crate::scan_fs::catalog::CatalogContext {
            no_binary_scan: Some(crate::cli::scan_cmd::BinaryScanMode::All),
            ..ctx
        };
        let r = read_all_with(&all, &with_synthetic(&tier), &facts).unwrap();
        assert!(r.binary_tier.entries.is_empty());
        assert!(tier.order.lock().unwrap().len() == 1, "the tier ran under --no-binary-scan=all");
    }

    /// Spec 1699: `read_all` with its default list does not run the
    /// binary tier (it is what `repo report` uses).
    #[test]
    fn s1699_read_all_alone_does_not_run_the_binary_tier() {
        let dir = tempfile::tempdir().unwrap();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let alone = read_all(&ctx).unwrap();
        assert!(alone.binary_tier.entries.is_empty() && alone.binary_tier.test_inputs.is_none());
        let scan = read_all_for_scan(&ctx).unwrap();
        // Control: a scan's list runs it (the tier always says what it
        // decided the tree is).
        assert!(scan.binary_tier.test_inputs.is_some());
    }

    // ---- Spec 1696: claims between catalogers ----

    /// A jar the maven reader identifies, written at `rel`.
    fn write_jar(root: &Path, rel: &str, artifact: &str) {
        use std::io::Write as _;
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let mut w = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
        let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        w.start_file(format!("META-INF/maven/invalid.example.waybill/{artifact}/pom.properties"), opts).unwrap();
        w.write_all(format!("groupId=invalid.example.waybill\nartifactId={artifact}\nversion=1.0.0\n").as_bytes())
            .unwrap();
        w.finish().unwrap();
    }

    /// The built-in list with `extra` inserted in front of the two readers
    /// of claims, where a cataloger that claims belongs.
    fn before_the_claims_readers(extra: &dyn Cataloger) -> Vec<&dyn Cataloger> {
        let mut list: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
        let at = list.iter().position(|c| c.id() == ReaderId::GO_BINARY).unwrap();
        list.insert(at, extra);
        list
    }

    fn records(r: &DbScanResult) -> Vec<(&'static str, crate::scan_fs::catalog::Reason, Option<&'static str>)> {
        r.cataloger_failures.iter().map(|f| (f.cataloger, f.reason, f.input)).collect()
    }

    fn maven_entry<'r>(r: &'r DbScanResult, artifact: &str) -> Option<&'r PackageDbEntry> {
        let prefix = format!("pkg:maven/invalid.example.waybill/{artifact}@");
        r.entries.iter().find(|e| e.purl.as_str().starts_with(&prefix))
    }

    /// User Story 4: a new cataloger that claims a file as OS-owned needs
    /// its own code and one place in the list. Its claim is in both claim
    /// sets and the maven reader treats the jar as owned.
    #[cfg(unix)]
    #[test]
    fn a_new_os_claim_reaches_both_sets_and_the_maven_reader() {
        let dir = tempfile::tempdir().unwrap();
        write_jar(dir.path(), "app/waybill-fixture-claimed.jar", "waybill-fixture-claimed");
        write_jar(dir.path(), "app/waybill-fixture-free.jar", "waybill-fixture-free");
        // The synthetic cataloger claims the files named `FILE_A`, by path
        // and by file identity; this one is the first jar by another name.
        std::fs::hard_link(dir.path().join("app/waybill-fixture-claimed.jar"), dir.path().join(FILE_A)).unwrap();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);

        let baseline = read_all(&ctx).unwrap();
        assert_eq!(maven_entry(&baseline, "waybill-fixture-claimed").unwrap().co_owned_by, None, "control");

        let claimer = Synthetic::new(ID_A, Behaviour::OsClaims);
        let list = before_the_claims_readers(&claimer);
        let r = read_all_with(&ctx, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        let claimed = std::fs::canonicalize(dir.path()).unwrap().join(FILE_A);
        let in_set = |set: &std::collections::HashSet<std::path::PathBuf>| {
            set.iter().any(|p| std::fs::canonicalize(p).is_ok_and(|c| c == claimed))
        };
        assert!(in_set(&r.os_claimed_paths), "the claim is not in the OS set");
        assert!(in_set(&r.claimed_paths), "the claim is not in the shared set");
        assert!(r.os_claimed_paths.is_subset(&r.claimed_paths));
        assert!(maven_entry(&r, "waybill-fixture-claimed").unwrap().co_owned_by.is_some(), "{:?}", purls(&r));
        assert_eq!(maven_entry(&r, "waybill-fixture-free").unwrap().co_owned_by, None);
        assert!(r.cataloger_failures.is_empty(), "{:?}", records(&r));
    }

    /// FR-013: the claims a reader of claims is handed are the claims the
    /// scan ends with.
    #[test]
    fn a_claims_reader_listed_last_sees_the_scans_claim_set() {
        use crate::scan_fs::catalog::testing::ID_B;
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "var/lib/dpkg/status",
            "Package: waybill-fixture-deb\nStatus: install ok installed\nVersion: 1.0\nArchitecture: amd64\n",
        );
        write(dir.path(), "var/lib/dpkg/info/waybill-fixture-deb.list", "/usr/bin/waybill-fixture-tool\n/usr/share/waybill-fixture/data\n");
        write(dir.path(), "usr/bin/waybill-fixture-tool", "waybill-fixture");
        write(dir.path(), "usr/share/waybill-fixture/data", "waybill-fixture");
        write(dir.path(), "lib/apk/db/installed", "P:waybill-fixture-apk\nV:1.0-r0\nA:x86_64\nF:usr/lib\nR:waybill-fixture-lib\n\n");
        write(dir.path(), "usr/lib/waybill-fixture-lib", "waybill-fixture");
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let reader = Synthetic::new(ID_B, Behaviour::Entries).reading_claims();
        let mut list: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
        list.push(&reader);
        let r = read_all_with(&ctx, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        let seen = reader.seen_claims.lock().unwrap().clone().unwrap();
        assert!(seen.paths.len() >= 3, "control: the two databases claimed {} paths", seen.paths.len());
        assert_eq!(seen.paths, r.claimed_paths);
        assert_eq!(seen.paths, r.os_claimed_paths, "every claim on this tree is an OS package's");
        #[cfg(unix)]
        assert_eq!(seen.inodes, r.claimed_inodes);
        assert!(r.cataloger_failures.is_empty());
    }

    /// User Story 3: with a claiming cataloger lost, the two readers of
    /// claims still run, keep their output, and are recorded.
    #[test]
    fn a_lost_claim_producer_is_recorded_against_maven_and_go_binary() {
        use crate::scan_fs::catalog::{ClaimKind, Reason};
        let dir = tempfile::tempdir().unwrap();
        write_jar(dir.path(), "app/waybill-fixture-free.jar", "waybill-fixture-free");
        write(dir.path(), FILE_A, "waybill-fixture");
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let producer = Synthetic::new(ID_A, Behaviour::Fail).declaring(ClaimKind::Os).covering(&["deb"]);
        let list = before_the_claims_readers(&producer);
        let r = read_all_with(&ctx, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert!(maven_entry(&r, "waybill-fixture-free").is_some(), "maven lost its output: {:?}", purls(&r));
        let got = records(&r);
        assert!(got.contains(&("maven", Reason::InputUnavailable, Some(ID_A.as_str()))), "{got:?}");
        assert!(got.contains(&("go_binary", Reason::InputUnavailable, Some(ID_A.as_str()))), "{got:?}");
        assert_eq!(got.len(), 3, "{got:?}");

        // The scan does not run go_binary: nothing is recorded for it.
        let no_go = CatalogContext { no_binary_scan: Some(crate::cli::scan_cmd::BinaryScanMode::Go), ..ctx };
        let got = records(&read_all_with(&no_go, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap());
        assert!(!got.iter().any(|(c, ..)| *c == "go_binary"), "{got:?}");
        assert!(got.contains(&("maven", Reason::InputUnavailable, Some(ID_A.as_str()))), "{got:?}");

        // A lost cataloger that does not claim is not their input.
        let plain = Synthetic::new(ID_A, Behaviour::Fail);
        let list = before_the_claims_readers(&plain);
        let got = records(&read_all_with(&ctx, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap());
        assert!(!got.iter().any(|(_, reason, _)| *reason == Reason::InputUnavailable), "{got:?}");
    }

    /// User Story 3, scenario 2: a reader of claims with a claiming
    /// cataloger listed after it is rejected; everything else runs.
    #[test]
    fn a_claiming_cataloger_listed_after_the_claims_readers_rejects_them() {
        use crate::scan_fs::catalog::Reason;
        let dir = tree();
        write_jar(dir.path(), "app/waybill-fixture-free.jar", "waybill-fixture-free");
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let late = Synthetic::new(ID_A, Behaviour::OsClaims);
        let list = with_synthetic(&late);
        let r = read_all_with(&ctx, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        let got = records(&r);
        assert!(got.contains(&("maven", Reason::RegistrationFailed, None)), "{got:?}");
        assert!(got.contains(&("go_binary", Reason::RegistrationFailed, None)), "{got:?}");
        assert!(maven_entry(&r, "waybill-fixture-free").is_none(), "a rejected cataloger ran");
        assert!(purls(&r).iter().any(|p| p.starts_with("pkg:gem/waybill-fixture-gem-a@")), "{:?}", purls(&r));
        // In its place, nothing is rejected.
        let list = before_the_claims_readers(&late);
        let r = read_all_with(&ctx, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert!(r.cataloger_failures.is_empty(), "{:?}", records(&r));
        assert!(maven_entry(&r, "waybill-fixture-free").is_some());
    }

    /// FR-012: the five readers that ran before the walk still put their
    /// entries first, in the order they ran. Documents sort components, so
    /// only the entry list shows this.
    #[test]
    fn the_os_package_entries_come_first_in_the_order_the_readers_ran() {
        let dir = tree();
        let root = dir.path();
        write(root, "var/lib/dpkg/status", "Package: waybill-fixture-deb\nStatus: install ok installed\nVersion: 1.0\nArchitecture: amd64\n");
        write(root, "lib/apk/db/installed", "P:waybill-fixture-apk\nV:1.0-r0\nA:x86_64\n\n");
        write(root, "var/lib/pacman/local/waybill-fixture-alpm-1.0-1/desc", "%NAME%\nwaybill-fixture-alpm\n\n%VERSION%\n1.0-1\n\n%ARCH%\nx86_64\n");
        write(root, "opt/homebrew/Cellar/waybill-fixture-formula/1.0/INSTALL_RECEIPT.json", r#"{"source":{"tap":"homebrew/core"},"runtime_dependencies":[]}"#);
        write(root, "var/lib/opkg/status", "Package: waybill-fixture-opkg\nVersion: 1.0\nArchitecture: all\nStatus: install user installed\n");
        let exclude = exclude_path::ExclusionSet::default();
        let r = read_all(&ctx(root, &exclude, false)).unwrap();
        let all = purls(&r);
        let first = |prefix: &str| all.iter().position(|p| p.starts_with(prefix)).unwrap_or_else(|| panic!("no {prefix}: {all:?}"));
        let order = ["pkg:deb/", "pkg:apk/", "pkg:alpm/", "pkg:brew/", "pkg:opkg/", "pkg:gem/"].map(first);
        assert_eq!(order[0], 0, "{all:?}");
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?} in {all:?}");
    }

    /// FR-011: what two moved readers return besides entries still reaches
    /// the result: the opkg reader's sysroot ambiguity and the maven
    /// reader's scan-target coordinate.
    #[test]
    fn the_moved_readers_other_results_reach_the_result() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // An SDK environment script beside an init.d directory: the opkg
        // reader cannot tell a sysroot from a root filesystem.
        write(root, "environment-setup-waybill-fixture", "export WAYBILL_FIXTURE=1\n");
        std::fs::create_dir_all(root.join("etc/init.d")).unwrap();
        write(root, "var/lib/opkg/status", "Package: waybill-fixture-opkg\nVersion: 1.0\nArchitecture: all\nStatus: install user installed\n");
        // A jar named after one of several coordinates it embeds: the
        // scan's own build output.
        {
            use std::io::Write as _;
            let mut w = zip::ZipWriter::new(std::fs::File::create(root.join("waybill-fixture-app.jar")).unwrap());
            let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
            for artifact in ["waybill-fixture-app", "waybill-fixture-lib-a", "waybill-fixture-lib-b"] {
                w.start_file(format!("META-INF/maven/invalid.example.waybill/{artifact}/pom.properties"), opts).unwrap();
                w.write_all(format!("groupId=invalid.example.waybill\nartifactId={artifact}\nversion=1.0.0\n").as_bytes())
                    .unwrap();
            }
            w.finish().unwrap();
        }
        let exclude = exclude_path::ExclusionSet::default();
        let r = read_all(&ctx(root, &exclude, false)).unwrap();
        assert_eq!(r.diagnostics.scan_ambiguities.len(), 1, "{:?}", r.diagnostics.scan_ambiguities);
        let coord = r.scan_target_coord.as_ref().expect("the scan-target coordinate did not reach the result");
        assert_eq!(coord.artifact, "waybill-fixture-app");
    }

    /// Spec 1697 (FR-008): the entries of the three readers moved in that
    /// slice join the list where they did when `read_all` called the
    /// readers itself. Documents sort components, so only the entry list
    /// shows this.
    #[test]
    fn the_last_readers_entries_keep_their_places() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let copy = |rel: &str, to: &str| {
            let to = root.join(to);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(fixtures.join(rel), to).unwrap();
        };
        write(root, "var/lib/opkg/status", "Package: waybill-fixture-opkg\nVersion: 1.0\nArchitecture: all\nStatus: install user installed\n");
        copy(
            "golden_inputs/yocto_manifest_basic/build/tmp/deploy/images/waybill-fixture-machine/waybill-fixture-image.manifest",
            "build/tmp/deploy/images/waybill-fixture-machine/waybill-fixture-image.manifest",
        );
        write(root, "requirements.txt", "waybill-fixture-pylib==1.2.3\n");
        copy("pants_namespace_collision/pants.toml", "pants.toml");
        copy("pants_namespace_collision/3rdparty/python/default.lock", "3rdparty/python/default.lock");
        copy("pants_namespace_collision/3rdparty/jvm/default.lock", "3rdparty/jvm/default.lock");
        write(root, "Chart.yaml", "apiVersion: v2\nname: waybill-fixture-chart\nversion: 1.2.3\n");
        write_jar(root, "app/waybill-fixture-free.jar", "waybill-fixture-free");
        let exclude = exclude_path::ExclusionSet::default();
        let r = read_all(&ctx(root, &exclude, false)).unwrap();
        let at = |what: &str, found: Option<usize>| found.unwrap_or_else(|| panic!("no {what}: {:?}", purls(&r)));
        let by_mechanism = |tier: &str, eco: &str| {
            r.entries.iter().position(|e| e.purl.ecosystem() == eco && e.source_path.contains(tier))
        };
        let order = [
            at("opkg database", by_mechanism("var/lib/opkg/status", "opkg")),
            at("yocto manifest", by_mechanism("waybill-fixture-image.manifest", "opkg")),
            at("pip", by_mechanism("requirements.txt", "pypi")),
            at("pants", by_mechanism("3rdparty/python/default.lock", "pypi")),
            at("pants_jvm", by_mechanism("3rdparty/jvm/default.lock", "maven")),
            at("helm", r.entries.iter().position(|e| e.purl.ecosystem() == "helm")),
            at("maven", by_mechanism("waybill-fixture-free.jar", "maven")),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?} in {:?}", purls(&r));
        assert_eq!(r.diagnostics.helm_extraction_mode, Some(HelmExtractionMode::Unrendered));
        assert!(r.diagnostics.pants_resolve_summary.is_some());
    }

    /// A registry that cannot be built loses every cataloger. That was a
    /// warning and a document that said nothing; each is recorded.
    #[test]
    fn a_registry_that_cannot_be_built_records_every_cataloger() {
        use crate::scan_fs::catalog::Reason;
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let again = Synthetic::new(ID_A, Behaviour::Entries);
        let mut list: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
        list.extend([&a as &dyn Cataloger, &again]);
        let r = read_all_with(&ctx, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        let got = records(&r);
        assert_eq!(got.len(), list.len(), "{got:?}");
        assert!(got.iter().all(|(_, reason, input)| *reason == Reason::RegistrationFailed && input.is_none()));
        assert!(got.iter().any(|(c, ..)| *c == "dpkg") && got.iter().any(|(c, ..)| *c == "maven"));
    }

    /// FR-013: the list is in the order the readers' `finalize` ran before
    /// they moved. Reordering it fails here by name.
    #[test]
    fn the_builtin_list_is_in_the_old_finalize_order() {
        let ids: Vec<&str> = BUILTIN_CATALOGERS.iter().map(|c| c.id().as_str()).collect();
        assert_eq!(
            ids,
            [
                // Spec 1696: `read_all` called these before the walk.
                "dpkg", "apk", "alpm", "brew", "opkg",
                // Spec 1697.
                "yocto_manifest",
                "haskell", "erlang", "scala", "cargo", "kotlin_dsl", "gradle", "gem", "npm", "nuget", "pants", "pants_jvm",
                "pants_shell", "cocoapods", "composer", "dart", "nix", "elixir", "swift", "vcpkg", "conan", "bazel",
                // Spec 1693.
                "pip", "git-submodule", "installed-lib", "cmake",
                // Spec 1694.
                "yocto_layers", "pants_go", "golang", "rpm_file", "ipk_file",
                // Spec 1696: and these after it. The last two read the
                // claims of every cataloger above.
                "rpm", "go_binary",
                // Spec 1697.
                "helm",
                "maven",
            ]
        );
    }

    /// Every built-in cataloger that takes something from the walk has a
    /// pinned position, and nothing is pinned that is not a built-in
    /// cataloger. Spec 1696: the six OS-package readers take nothing from
    /// the walk, never had a place among its registrations, and are
    /// registered after the pinned ones.
    #[test]
    fn pinned_positions_are_exactly_the_builtin_catalogers() {
        let unpinned = [
            ReaderId::DPKG,
            ReaderId::APK,
            ReaderId::ALPM,
            ReaderId::BREW,
            ReaderId::OPKG,
            ReaderId::RPM,
            // Spec 1697: these take nothing from the walk either.
            ReaderId::YOCTO_MANIFEST,
            ReaderId::PANTS,
            ReaderId::HELM,
        ];
        let mut builtin: Vec<ReaderId> =
            BUILTIN_CATALOGERS.iter().map(|c| c.id()).filter(|id| !unpinned.contains(id)).collect();
        let mut pinned = PINNED_CATALOGERS.to_vec();
        builtin.sort();
        pinned.sort();
        assert_eq!(builtin, pinned);
        for id in unpinned {
            assert!(BUILTIN_CATALOGERS.iter().any(|c| c.id() == id), "{} is not a built-in", id.as_str());
        }
    }

    /// FR-011: the production registry (existing readers plus every
    /// built-in cataloger) builds, so a duplicate identifier fails here
    /// and not as an empty scan.
    #[test]
    fn the_production_registry_builds() {
        let dir = tempfile::tempdir().unwrap();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let registry = build_pilot_registry(
            &ctx,
            BUILTIN_CATALOGERS,
            false,
            false,
        )
        .unwrap()
        .0;
        let ids = registry.reader_ids();
        for c in BUILTIN_CATALOGERS {
            assert!(ids.contains(&c.id()), "{} is not registered", c.id().as_str());
        }
        // Control: a second cataloger with a built-in's identifier does not build.
        let twin = Synthetic::new(ReaderId::GEM, Behaviour::Entries);
        let list = with_synthetic(&twin);
        assert!(build_pilot_registry(
            &ctx,
            &list,
            false,
            false,
        )
        .is_err());
    }

    /// The context's `include_dev` reaches a migrated reader (dart's
    /// `direct dev` lock entries).
    #[test]
    fn include_dev_reaches_a_migrated_reader() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let without = purls(&read_all(&ctx(dir.path(), &exclude, false)).unwrap());
        let with = purls(&read_all(&ctx(dir.path(), &exclude, true)).unwrap());
        let dev = "pkg:pub/waybill_fixture_devtool@0.3.0";
        assert!(with.iter().any(|p| p == dev), "{with:?}");
        assert!(!without.iter().any(|p| p == dev), "{without:?}");
        assert!(without.iter().any(|p| p == "pkg:pub/waybill_fixture_pkg@1.4.0"), "{without:?}");
    }

    /// FR-013: pinned readers' entries reach the output in the order they
    /// always did (gem, then composer, then dart), whatever the list order.
    #[test]
    fn pinned_readers_keep_their_output_order() {
        let dir = tree_with_haskell();
        let exclude = exclude_path::ExclusionSet::default();
        let got = purls(&read_all(&ctx(dir.path(), &exclude, false)).unwrap());
        let first = |prefix: &str| got.iter().position(|p| p.starts_with(prefix)).unwrap_or_else(|| panic!("no {prefix} in {got:?}"));
        assert!(first("pkg:gem/") < first("pkg:composer/"), "{got:?}");
        assert!(first("pkg:composer/") < first("pkg:pub/"), "{got:?}");
        // Spec 1690's three: pants_jvm and gradle (both Maven) come before
        // gem, and haskell is the last pinned reader.
        assert!(first("pkg:maven/dev.waybill.fixture/waybill-fixture-jvm") < first("pkg:maven/dev.waybill.fixture/waybill-fixture-lib"), "{got:?}");
        assert!(first("pkg:maven/dev.waybill.fixture/waybill-fixture-lib") < first("pkg:gem/"), "{got:?}");
        assert!(first("pkg:pub/") < first("pkg:hackage/"), "{got:?}");
    }

    /// Spec 1690 (FR-011): each migrated reader's fact reaches the named
    /// field that carries it to the emitters, and is absent when the tree
    /// has nothing for that reader.
    #[test]
    fn migrated_facts_reach_the_diagnostics_fields() {
        let dir = tree_with_haskell();
        let exclude = exclude_path::ExclusionSet::default();
        let r = read_all(&ctx(dir.path(), &exclude, false)).unwrap();
        let haskell = r.diagnostics.haskell_parse_summary.as_ref().expect("haskell summary");
        assert_eq!(haskell.skipped_entries, 1, "the one unreadable build-depends entry");
        let pants = r.diagnostics.pants_resolve_summary.as_ref().expect("pants summary");
        assert!(pants.discovered_resolves.iter().any(|n| n.starts_with("jvm:")), "{pants:?}");
        let gradle = r.diagnostics.gradle_scan_summary.as_ref().expect("gradle summary");
        assert_eq!(gradle.aggregate_tier.as_annotation_str(), "lockfile-only");
        // Taken by `read_all`, so none is left over.
        assert!(r.catalog_facts.is_empty(), "{:?}", r.catalog_facts);

        let empty = tempfile::tempdir().unwrap();
        write(empty.path(), "unrelated.txt", "waybill-fixture");
        let r = read_all(&ctx(empty.path(), &exclude, false)).unwrap();
        assert!(r.diagnostics.haskell_parse_summary.is_none());
        assert!(r.diagnostics.pants_resolve_summary.is_none());
        assert!(r.diagnostics.gradle_scan_summary.is_none());
    }

    /// Spec 1690 (US2): a cataloger's fact reaches the result with its
    /// producer, with no production file edited.
    #[test]
    fn an_unpinned_catalogers_facts_reach_the_result() {
        use crate::scan_fs::catalog::testing::{ALL_FACT, COUNT_FACT, FIRST_FACT, FILE_B, ID_B};
        let dir = tree_with_haskell();
        write(dir.path(), &format!("extra/{FILE_B}"), "waybill-fixture");
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let facts = crate::scan_fs::catalog::testing::test_facts();
        let a = Synthetic::new(ID_A, Behaviour::Facts);
        let b = Synthetic::new(ID_B, Behaviour::Facts);
        let mut list: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
        list.push(&a);
        list.push(&b);
        let r = read_all_with(&ctx, &list, &facts).unwrap();
        let count = |id: &str| serde_json::json!({ "count": 1 }).to_string() + id;
        let got: Vec<String> = r.catalog_facts.iter().map(|(c, f, v)| format!("{c} {f} {v}")).collect();
        assert_eq!(
            got,
            [
                format!("{} {} {}", ID_A.as_str(), COUNT_FACT.id, serde_json::json!({ "count": 1 })),
                format!("{} {} {}", ID_A.as_str(), FIRST_FACT.id, serde_json::json!({ "text": ID_A.as_str() })),
                format!("{} {} {}", ID_A.as_str(), ALL_FACT.id, serde_json::json!({ "text": ID_A.as_str() })),
                format!("{} {} {}", ID_B.as_str(), COUNT_FACT.id, serde_json::json!({ "count": 1 })),
                format!("{} {} {}", ID_B.as_str(), FIRST_FACT.id, serde_json::json!({ "text": ID_B.as_str() })),
                format!("{} {} {}", ID_B.as_str(), ALL_FACT.id, serde_json::json!({ "text": ID_B.as_str() })),
            ]
        );
        let _ = count;
        // The built-in facts were still taken into their fields.
        assert!(r.diagnostics.haskell_parse_summary.is_some());
    }

    /// Spec 1690 (FR-006): an undeclared fact costs the cataloger its whole
    /// output and nothing else.
    #[test]
    fn an_undeclared_fact_discards_only_its_cataloger() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let baseline = read_all(&ctx).unwrap();
        let s = Synthetic::new(ID_A, Behaviour::UndeclaredFact);
        let r = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        let (got, want) = (purls(&r), purls(&baseline));
        let extra: Vec<&String> = got.iter().filter(|p| !want.contains(p)).collect();
        let missing: Vec<&String> = want.iter().filter(|p| !got.contains(p)).collect();
        assert!(extra.is_empty() && missing.is_empty(), "extra {extra:?}, missing {missing:?}");
        let first = got.iter().zip(&want).position(|(a, b)| a != b);
        assert_eq!(got, want, "first difference at {first:?}: {:?} vs {:?}", first.map(|i| &got[i]), first.map(|i| &want[i]));
        assert!(r.catalog_facts.is_empty());
        assert_eq!(r.diagnostics.pants_resolve_summary, baseline.diagnostics.pants_resolve_summary);
    }

    /// A failing cataloger contributes no fact.
    #[test]
    fn a_failing_cataloger_contributes_no_fact() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let s = Synthetic::new(ID_A, Behaviour::Fail);
        let r = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert!(r.catalog_facts.is_empty());
    }

    /// US2 scenario 1 and FR-008b: an unpinned cataloger's entries land
    /// after every built-in reader's, in the order it returned them, and
    /// its components, relationships and claims reach the result.
    #[test]
    fn an_unpinned_cataloger_reaches_the_result_with_every_kind() {
        let dir = tree();
        write(dir.path(), &format!("extra/more/{FILE_A}"), "waybill-fixture");
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let baseline = read_all(&ctx).unwrap();
        let s = Synthetic::new(ID_A, Behaviour::EveryKind);
        let r = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts()).unwrap();

        let got = purls(&r);
        let base = purls(&baseline);
        assert!(base.iter().any(|p| p.starts_with("pkg:gem/")) && base.iter().any(|p| p.starts_with("pkg:composer/")), "control: {base:?}");
        assert_eq!(&got[..base.len()], &base[..], "built-in entries are unchanged and come first");
        assert_eq!(
            &got[base.len()..],
            ["pkg:generic/waybill-fixture-a-1@1.0.0", "pkg:generic/waybill-fixture-a-0@1.0.0"],
            "in the order the cataloger returned them"
        );
        assert_eq!(r.catalog_components.len(), 1);
        assert_eq!(r.catalog_components[0].name, "waybill-fixture-resolved");
        assert_eq!(r.catalog_relationships.len(), 1);
        assert_eq!(r.claimed_paths.iter().filter(|p| p.ends_with(FILE_A)).count(), 2);
        assert!(baseline.catalog_components.is_empty() && baseline.catalog_relationships.is_empty());
        assert_eq!(baseline.claimed_paths.iter().filter(|p| p.ends_with(FILE_A)).count(), 0);
    }

    /// US2 scenario 2 and FR-010: a failing cataloger costs only its own
    /// results.
    #[test]
    fn a_failing_cataloger_changes_nothing_else() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let baseline = read_all(&ctx).unwrap();
        let s = Synthetic::new(ID_A, Behaviour::Fail);
        let r = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert_eq!(purls(&r), purls(&baseline));
        assert!(r.catalog_components.is_empty() && r.catalog_relationships.is_empty());
        assert_eq!(r.claimed_paths, baseline.claimed_paths);
    }

    /// Spec 1692 (FR-003, FR-006): a recoverable failure is in the result,
    /// with a file relative to the scan root.
    #[test]
    fn a_recoverable_failure_reaches_the_result() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        assert!(read_all(&ctx).unwrap().cataloger_failures.is_empty(), "control: no built-in fails on this tree");
        let s = Synthetic::new(ID_A, Behaviour::Fail).covering(&["npm"]);
        let r = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert_eq!(r.cataloger_failures.len(), 1);
        let f = &r.cataloger_failures[0];
        assert_eq!(f.cataloger, ID_A.as_str());
        assert_eq!(f.reason, crate::scan_fs::catalog::Reason::UnsupportedLockfileVersion);
        assert_eq!(f.ecosystems, ["npm"]);
        let file = f.file.as_deref().unwrap();
        assert!(file.ends_with(FILE_A) && !file.starts_with('/'), "{file}");
    }

    /// Spec 1692 (FR-004, SC-004): a fatal error is what the readers
    /// return, with its own message and no result.
    #[test]
    fn a_fatal_cataloger_error_is_returned() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let s = Synthetic::new(ID_A, Behaviour::FailFatal);
        let err = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts())
            .err()
            .unwrap();
        assert!(matches!(err, PackageDbError::Catalog(_)));
        assert_eq!(err.to_string(), "waybill-fixture fatal failure");
        // Control: the same tree with the cataloger succeeding is `Ok`.
        let ok = Synthetic::new(ID_A, Behaviour::Entries);
        assert!(read_all_with(&ctx, &with_synthetic(&ok), &crate::scan_fs::catalog::testing::test_facts()).is_ok());
    }

    /// Spec 1692 (FR-010): a registration that cannot be built is a
    /// recorded failure, and the other readers still run.
    #[test]
    fn a_failed_registration_is_recorded() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let baseline = read_all(&ctx).unwrap();
        let s = Synthetic::new(ID_A, Behaviour::FailRegistration).covering(&["cargo"]);
        let r = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert_eq!(purls(&r), purls(&baseline));
        assert_eq!(r.cataloger_failures.len(), 1);
        let f = &r.cataloger_failures[0];
        assert_eq!(
            (f.cataloger, f.reason, f.file.as_deref(), f.ecosystems.as_slice()),
            (ID_A.as_str(), crate::scan_fs::catalog::Reason::RegistrationFailed, None, &["cargo"][..])
        );
    }

    /// Spec 1693 (FR-005, FR-006): a cataloger listed before its producer
    /// is not run and is recorded; the producer and every other reader run.
    /// Listed after it, the same pair leaves no record.
    #[test]
    fn a_cataloger_listed_before_its_producer_is_recorded_and_not_run() {
        use crate::scan_fs::catalog::testing::{reads, ID_B};
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let facts = crate::scan_fs::catalog::testing::test_facts();
        let baseline = read_all(&ctx).unwrap();
        let producer = Synthetic::new(ID_A, Behaviour::Entries).producing("v");
        let consumer = Synthetic::new(ID_B, Behaviour::Entries).reading(reads(ID_A)).covering(&["cargo"]);
        let saw = |r: &DbScanResult| -> Vec<String> {
            r.entries.iter().filter(|e| e.name.starts_with("saw-")).map(|e| e.name.clone()).collect()
        };

        let mut wrong: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
        wrong.extend([&consumer as &dyn Cataloger, &producer]);
        let r = read_all_with(&ctx, &wrong, &facts).unwrap();
        assert!(saw(&r).is_empty(), "the consumer ran: {:?}", saw(&r));
        assert!(consumer.order.lock().unwrap().is_empty());
        assert_eq!(producer.order.lock().unwrap().len(), 1, "the producer still runs");
        let got: Vec<_> = r.cataloger_failures.iter().map(|f| (f.cataloger, f.reason, f.ecosystems.clone())).collect();
        assert_eq!(got, [(ID_B.as_str(), crate::scan_fs::catalog::Reason::RegistrationFailed, vec!["cargo"])]);
        let rest: Vec<String> = purls(&r).into_iter().filter(|p| !p.starts_with("pkg:generic/waybill-fixture-a-")).collect();
        assert_eq!(rest, purls(&baseline), "every other reader's entries are unchanged");

        // Control: the right order.
        let mut right: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
        right.extend([&producer as &dyn Cataloger, &consumer]);
        let r = read_all_with(&ctx, &right, &facts).unwrap();
        assert_eq!(saw(&r), ["saw-present-v"]);
        assert!(r.cataloger_failures.is_empty());
        assert!(r.catalog_facts.is_empty(), "an internal fact is never listed: {:?}", r.catalog_facts);
    }

    /// Spec 1693 (FR-008): a consumer whose producer failed runs, keeps its
    /// entries, and is recorded with the producer's name.
    #[test]
    fn a_consumer_of_a_failed_producer_keeps_its_entries_and_is_recorded() {
        use crate::scan_fs::catalog::testing::{reads, ID_B};
        use crate::scan_fs::catalog::Reason;
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let producer = Synthetic::new(ID_A, Behaviour::Fail);
        let consumer = Synthetic::new(ID_B, Behaviour::Entries).reading(reads(ID_A));
        let mut list: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS.to_vec();
        list.extend([&producer as &dyn Cataloger, &consumer]);
        let r = read_all_with(&ctx, &list, &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert!(r.entries.iter().any(|e| e.name == "saw-unavailable"), "{:?}", purls(&r));
        let got: Vec<_> = r.cataloger_failures.iter().map(|f| (f.cataloger, f.reason, f.input)).collect();
        assert!(got.contains(&(ID_B.as_str(), Reason::InputUnavailable, Some(ID_A.as_str()))), "{got:?}");
        assert!(got.iter().any(|(c, reason, _)| *c == ID_A.as_str() && *reason != Reason::InputUnavailable), "{got:?}");
    }

    /// Spec 1693 (FR-008, FR-010): the one built-in edge. With the
    /// submodule reader lost, the CMake reader still runs, its entries are
    /// in the result, and the loss of its input is recorded. With the
    /// built-in list, nothing is recorded and no internal fact is listed.
    #[test]
    fn the_cmake_reader_runs_without_the_submodule_reader_and_is_recorded() {
        use crate::scan_fs::catalog::Reason;
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "CMakeLists.txt",
            "cmake_minimum_required(VERSION 3.25)\nproject(waybill_fixture_app)\ninclude(FetchContent)\nFetchContent_Declare(waybill-fixture-fetched URL https://example.invalid/waybill-fixture-fetched-1.0.tar.gz)\n",
        );
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let facts = crate::scan_fs::catalog::testing::test_facts();
        let fetched = |r: &DbScanResult| purls(r).iter().any(|p| p.contains("waybill-fixture-fetched"));

        let healthy = read_all_with(&ctx, BUILTIN_CATALOGERS, &facts).unwrap();
        assert!(fetched(&healthy), "control: the CMake reader emits the fetch: {:?}", purls(&healthy));
        assert!(healthy.cataloger_failures.is_empty());
        assert!(healthy.catalog_facts.is_empty(), "an internal fact was listed: {:?}", healthy.catalog_facts);
        assert!(healthy.diagnostics.cmake_fetch_coverage.is_some(), "control: the fetch accounting reached the result");

        let lost = Synthetic::new(ReaderId::GIT_SUBMODULE, Behaviour::Fail);
        let list: Vec<&dyn Cataloger> = BUILTIN_CATALOGERS
            .iter()
            .map(|c| if c.id() == ReaderId::GIT_SUBMODULE { &lost as &dyn Cataloger } else { *c })
            .collect();
        let r = read_all_with(&ctx, &list, &facts).unwrap();
        assert!(fetched(&r), "the CMake reader's entries were dropped: {:?}", purls(&r));
        let got: Vec<_> = r.cataloger_failures.iter().map(|f| (f.cataloger, f.reason, f.input)).collect();
        assert_eq!(
            got,
            [
                ("git-submodule", Reason::UnsupportedLockfileVersion, None),
                ("cmake", Reason::InputUnavailable, Some("git-submodule")),
            ]
        );
        assert_eq!(r.cataloger_failures[1].ecosystems, ["generic", "github"]);
    }

    /// Spec 1694 (FR-007): entries a cataloger pushes during the walk are
    /// part of its output. They reach the result when it succeeds, and are
    /// discarded with a recorded failure when it does not.
    #[test]
    fn entries_pushed_during_the_walk_follow_their_cataloger() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let facts = crate::scan_fs::catalog::testing::test_facts();
        let pushed = |r: &DbScanResult| r.entries.iter().filter(|e| e.name == "waybill-fixture-pushed").count();

        let ok = Synthetic::new(ID_A, Behaviour::PushesDuringWalk);
        let r = read_all_with(&ctx, &with_synthetic(&ok), &facts).unwrap();
        assert_eq!(pushed(&r), 1, "{:?}", purls(&r));
        assert!(r.cataloger_failures.is_empty());

        let failing = Synthetic::new(ID_A, Behaviour::PushesThenFails);
        let r = read_all_with(&ctx, &with_synthetic(&failing), &facts).unwrap();
        assert_eq!(pushed(&r), 0, "a failed cataloger kept an entry: {:?}", purls(&r));
        assert_eq!(r.cataloger_failures.len(), 1);
    }

    /// Spec 1692 (FR-010): an undeclared fact is a recorded failure.
    #[test]
    fn an_undeclared_fact_is_a_recorded_failure() {
        let dir = tree();
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let s = Synthetic::new(ID_A, Behaviour::UndeclaredFact);
        let r = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert_eq!(r.cataloger_failures.len(), 1);
        assert_eq!(r.cataloger_failures[0].reason, crate::scan_fs::catalog::Reason::UndeclaredFact);
    }

    /// A cataloger whose file is absent contributes nothing and nothing fails.
    #[test]
    fn a_cataloger_with_nothing_to_read_is_silent() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "unrelated.txt", "waybill-fixture");
        let exclude = exclude_path::ExclusionSet::default();
        let ctx = ctx(dir.path(), &exclude, false);
        let s = Synthetic::new(ID_A, Behaviour::EveryKind);
        let r = read_all_with(&ctx, &with_synthetic(&s), &crate::scan_fs::catalog::testing::test_facts()).unwrap();
        assert!(r.entries.is_empty() && r.catalog_components.is_empty());
    }
}
