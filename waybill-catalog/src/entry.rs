//! `PackageDbEntry`, the record every package reader produces (spec 2025:
//! moved from `waybill-cli/src/scan_fs/package_db/mod.rs`).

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
    pub buildinfo_status: Option<waybill_common::types::vocab::BuildinfoStatus>,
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
    pub sbom_tier: Option<waybill_common::types::vocab::SbomTier>,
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
    pub evidence_kind: Option<waybill_common::types::vocab::EvidenceKind>,
    /// Milestone 004 US2 — file-level binary classifier (`"elf"` /
    /// `"macho"` / `"pe"`). Set only on file-level binary components
    /// emitted by the new `scan_fs::binary` reader.
    pub binary_class: Option<waybill_common::types::vocab::BinaryClass>,
    /// Milestone 004 US2 — true when format-appropriate debug / symbol
    /// / version metadata is absent on a file-level binary component.
    pub binary_stripped: Option<bool>,
    /// Milestone 004 US2 — `"dynamic"` / `"static"` / `"mixed"` on
    /// file-level binary components.
    pub linkage_kind: Option<waybill_common::types::vocab::LinkageKind>,
    /// Milestone 004 US2 — set to `Some(true)` on a file-level binary
    /// component when the Go BuildInfo extractor also matched on the
    /// same binary (R8 flat cross-link).
    pub detected_go: Option<bool>,
    /// Milestone 004 US2 — `"heuristic"` on components emitted via the
    /// curated embedded-version-string scanner (FR-025).
    pub confidence: Option<waybill_common::types::vocab::Confidence>,
    /// Milestone 004 US2 — `"upx"` when a UPX packer signature was
    /// detected on a file-level binary component. `None` otherwise.
    pub binary_packed: Option<waybill_common::types::vocab::BinaryPacked>,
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
