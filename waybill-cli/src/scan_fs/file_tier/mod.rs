// `dead_code` lifted in US1.B; remaining items reach production via
// `scan_cmd::scan` once the integration in this PR lands. Allow
// kept until the final wiring change in this PR makes every item
// transitively reachable.
#![allow(dead_code)]

//! Milestone 133 US1 — file-tier component emission infrastructure.
//!
//! **Scope** (US1.A scaffolding): this module is the home of the
//! orphan file-tier walker, content-shape classifier, and hybrid
//! dedupe index. **US1.A is infrastructure-only**: the walker is
//! callable from inside this module, the unit tests exercise every
//! module independently, but the scan pipeline does not yet invoke
//! the walker — that integration ships in US1.B alongside the new
//! `--file-inventory` CLI flag, default flip, multi-format SBOM
//! emission, and the new C-rows. Until US1.B lands, every entry
//! point here is dead code from the production pipeline's
//! perspective.
//!
//! **Architecture** (per `specs/133-file-tier-components/data-model.md`):
//!
//! - [`ContentShape`] — content-shape allowlist enum (ELF / PE /
//!   Mach-O / shared lib / archive / OS package / lone manifest /
//!   exec script) and the per-file [`content_shape::classify`]
//!   function that applies FR-005's allowlist + path-prefix
//!   exclusion + adjacent-lockfile rule.
//! - [`dedupe::DedupeIndex`] — FR-011 hybrid dedupe: paths
//!   claimed by any package-tier component via the
//!   `evidence.occurrences[]` field (populated by milestone
//!   133 US2.3 for every reader) OR per-file SHA-256 hashes
//!   carried by binary-tier components. Built once per scan
//!   AFTER all package + binary readers complete.
//! - [`walker::walk_file_tier`] — drives `safe_walk` over the
//!   rootfs, classifies each file via [`ContentShape`], hashes
//!   surviving files via streaming SHA-256, dedupes against the
//!   index, and accumulates [`FileTierEntry`] records keyed by
//!   SHA-256 (per FR-006 per-unique-hash dedupe).
//!
//! **`waybill:component-paths` is a spec fabrication**: the
//! original FR-011 wording references a `waybill:component-paths`
//! property that waybill never emitted. US2 (already merged at
//! PR US2.1 / US2.2 / US2.3) ships `waybill:source-files`,
//! `waybill:layer-digest`, and standards-native
//! `evidence.occurrences[]`. The DedupeIndex here reads from the
//! third — `evidence.occurrences[]` — which after US2.3 covers
//! 2925 / 2926 components (99.96 %) on the audit baseline.

pub(crate) mod content_shape;
pub(crate) mod dedupe;
pub(crate) mod source_shape;
pub(crate) mod walker;

use std::collections::BTreeMap;
use std::path::PathBuf;

use waybill_common::resolution::{
    ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
};
use waybill_common::types::hash::{ContentHash, HashAlgorithm};
use waybill_common::types::purl::Purl;
use serde_json::json;

pub(crate) use content_shape::ContentShape;

/// CDX component type emitted for file-tier components per FR-001.
/// The CDX 1.6 schema reserves `"file"` for components that ARE
/// files at a known path; waybill file-tier entries qualify by
/// definition (the SHA-256 hash IS the identity, paths are
/// rootfs-relative).
pub(crate) const FILE_TIER_CDX_TYPE: &str = "file";

/// `waybill:component-tier` annotation key. Mark every file-tier
/// component with `value = "file"` per FR-002. Emission code paths
/// (CDX `builder.rs`, SPDX 2.3 `packages.rs`, SPDX 3 packages
/// builder) recognize this annotation and adapt — CDX overrides the
/// `type` field and drops `purl`; the SPDX paths swap the element
/// shape per the format's file-element semantics (US1.C polish).
/// The scan-side code stays format-neutral per FR-017.
pub(crate) const COMPONENT_TIER_KEY: &str = "waybill:component-tier";

/// Annotation value paired with [`COMPONENT_TIER_KEY`] for file-tier
/// emission. Plain string per existing waybill:* annotation
/// conventions (compares equal in CDX property + SPDX annotation
/// envelope round-trips).
pub(crate) const COMPONENT_TIER_FILE_VALUE: &str = "file";

/// `waybill:file-paths` annotation key. Value is a JSON-encoded
/// string array carrying every path the entry covers, sorted
/// lex-ascending per FR-007. Capped at 100 entries; when the cap
/// fires, the companion [`FILE_PATHS_TRUNCATED_KEY`] annotation is
/// also set to `"true"`.
pub(crate) const FILE_PATHS_KEY: &str = "waybill:file-paths";

/// `waybill:file-paths-truncated` annotation key. Emitted alongside
/// [`FILE_PATHS_KEY`] when the entry's path list was capped at the
/// 100-entry limit (defensive — protects against pathological cases
/// like a `.gitignore` file content duplicated across 1000s of nested
/// repos).
pub(crate) const FILE_PATHS_TRUNCATED_KEY: &str = "waybill:file-paths-truncated";

/// FR-007 / FR-002: cap the per-entry `paths[]` length at 100
/// entries. Excess paths are dropped and the truncation flag fires.
pub(crate) const FILE_PATHS_CAP: usize = 100;

/// Per-unique-content file-tier accumulator entry. One
/// `FileTierEntry` per unique SHA-256 observed on the rootfs;
/// multiple paths with identical content collapse to a single
/// entry whose `paths` Vec carries every observed path
/// (sort-stable per FR-007).
///
/// **Conversion to `ResolvedComponent`** lives in US1.B
/// (`crate::scan_fs::file_tier::mod::file_tier_entry_to_component`)
/// alongside the new C-rows that surface
/// `waybill:component-tier`, `waybill:file-paths`,
/// `waybill:file-paths-truncated`. This entry type is the
/// in-process accumulator; emission shape comes later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileTierEntry {
    /// Lowercase-hex SHA-256 of the file's bytes. Computed via
    /// streaming hash (8 KB chunk buffer) to avoid loading huge
    /// files into memory. Mandatory per FR-008.
    pub(crate) sha256_hex: String,
    /// Spec 1712 (#1905): the same file's SHA-512, from the same read. `None`
    /// only for entries built outside the walker (unit tests).
    pub(crate) sha512_hex: Option<String>,
    /// Every path observed for this content, sorted lex-ascending
    /// per FR-007. Rootfs-relative + no leading `/` per the FR-007
    /// / FR-012 convention.
    pub(crate) paths: Vec<PathBuf>,
    /// Content-shape classification that allowed this entry. One
    /// per entry — every path the entry covers had the same shape
    /// at insert time (matching basenames + matching magic bytes).
    pub(crate) shape: ContentShape,
    /// File size in bytes at scan time. Per-content (matches the
    /// SHA-256 anchor): all paths for the entry share the same
    /// content so size is invariant.
    pub(crate) size_bytes: u64,
}

impl FileTierEntry {
    /// Construct a new entry from the first path observed for a
    /// content hash. Subsequent observations of the same hash
    /// extend the existing entry via [`FileTierEntry::push_path`].
    pub(crate) fn new(
        sha256_hex: String,
        first_path: PathBuf,
        shape: ContentShape,
        size_bytes: u64,
    ) -> Self {
        Self {
            sha256_hex,
            sha512_hex: None,
            paths: vec![first_path],
            shape,
            size_bytes,
        }
    }

    /// Append a path to an existing entry. Caller is responsible
    /// for ensuring the hash already matched and the entry is the
    /// one indexed under the same hash. The `paths` Vec is kept in
    /// insertion order during accumulation; the final sort runs
    /// once at finalization via [`FileTierEntry::finalize`].
    pub(crate) fn push_path(&mut self, path: PathBuf) {
        self.paths.push(path);
    }

    /// Sort `paths` lex-ascending per FR-007. Called once per
    /// entry at walk completion.
    pub(crate) fn finalize(&mut self) {
        self.paths.sort();
    }

    /// Convert this file-tier accumulator entry into a
    /// `ResolvedComponent` ready for the SBOM emission pipeline.
    ///
    /// **Placeholder PURL strategy** (FR-009 — "no PURL"):
    /// `ResolvedComponent.purl` is non-optional, so we synthesize a
    /// content-addressed placeholder PURL
    /// (`pkg:generic/file-tier?content-sha256=<sha>`) for
    /// in-process identity. The CDX / SPDX 2.3 / SPDX 3 emission
    /// code paths recognize the [`COMPONENT_TIER_KEY`] annotation
    /// and STRIP the PURL field at write time, so the on-disk SBOM
    /// honors FR-009. The placeholder is never serialized.
    ///
    /// **Name** (FR-009): basename of the first sorted path.
    ///
    /// **Version**: empty string (file-tier components have no
    /// version concept).
    ///
    /// **Hashes**: SHA-256 in the canonical `ContentHash` form.
    ///
    /// **Annotations** seeded:
    /// - `waybill:component-tier = "file"` (FR-002)
    /// - `waybill:file-paths = <sorted JSON array of paths>` (FR-007)
    ///   — native JSON array, NOT a JSON-string-encoded array.
    ///   The stringified-array shape (pre-milestone-145) was a wire
    ///   bug; consumers were forced to do a second `JSON.parse(value)`
    ///   to extract the paths. Fixed in milestone 145 US1 per
    ///   `specs/145-annotation-parity-fixes/contracts/file-paths-shape.md`.
    /// - `waybill:file-paths-truncated = "true"` (only when capped)
    pub(crate) fn into_resolved_component(self) -> ResolvedComponent {
        let basename = self
            .paths
            .first()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();

        let placeholder_purl_raw = format!(
            "pkg:generic/file-tier?content-sha256={}",
            self.sha256_hex
        );
        let purl = Purl::new(&placeholder_purl_raw)
            .expect("placeholder file-tier PURL syntax is valid");

        let mut hashes: Vec<ContentHash> =
            ContentHash::with_algorithm(HashAlgorithm::Sha256, &self.sha256_hex).ok().into_iter().collect();
        hashes.extend(
            self.sha512_hex.as_deref().and_then(|h| ContentHash::with_algorithm(HashAlgorithm::Sha512, h).ok()),
        );

        // Cap path list at FILE_PATHS_CAP and set the truncated
        // flag when we drop overflow. FR-007 demands sorted-
        // ascending; `finalize()` already sorted, so a simple
        // truncate keeps determinism.
        let truncated = self.paths.len() > FILE_PATHS_CAP;
        let mut paths_str: Vec<String> = self
            .paths
            .iter()
            .take(FILE_PATHS_CAP)
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        // Keep sort-stable in the emitted property too.
        paths_str.sort();

        let mut extra_annotations: BTreeMap<String, serde_json::Value> = BTreeMap::new();
        // Spec 2017 (research R4): a `#!` script is interpreted code, for the
        // BSI profile's executable property. Internal, never emitted.
        if matches!(self.shape, ContentShape::ExecScript) {
            extra_annotations.insert(crate::generate::bsi::INTERPRETED_KEY.to_string(), serde_json::Value::Bool(true));
        }
        extra_annotations.insert(
            COMPONENT_TIER_KEY.to_string(),
            json!(COMPONENT_TIER_FILE_VALUE),
        );
        // Milestone 145 US1 (FR-001 + research §A): emit the value as a
        // native JSON array, NOT a JSON-string-encoding of the array.
        // Pre-145: `Value::String("[\"path1\",\"path2\"]")`.
        // Post-145: `Value::Array([Value::String("path1"), ...])`.
        extra_annotations.insert(FILE_PATHS_KEY.to_string(), json!(paths_str));
        if truncated {
            extra_annotations.insert(FILE_PATHS_TRUNCATED_KEY.to_string(), json!("true"));
        }

        ResolvedComponent {
            purl,
            name: basename,
            version: String::new(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::HashMatch,
                confidence: 1.0,
                source_connection_ids: vec![],
                source_file_paths: paths_str.clone(),
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: vec![],
            hashes,
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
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
            external_references: vec![],
            extra_annotations,
            binary_role: None,
        }
    }
}

/// Operator-facing file-inventory mode per FR-015. Wired through
/// from the `--file-inventory` CLI flag to the orphan walker.
///
/// **Milestone 671**: added [`FileInventoryMode::SourceTree`] variant.
/// Because the new variant carries an `Option<SourceShapeSet>` (a
/// `BTreeSet`, not `Copy`), the enum no longer derives `Copy`.
/// Existing call sites in `scan_cmd.rs` compare via `!=` /  `match`
/// / borrow — no by-value dispatch broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileInventoryMode {
    /// **Default (US1.B)**: no file-tier emission. Preserves
    /// byte-identity with pre-milestone-133 SBOMs. US1.C flips
    /// this default to [`FileInventoryMode::Orphan`].
    Off,
    /// **US1.C default (planned)**: emit file-tier components for
    /// content surviving the FR-005 allowlist AND failing the
    /// FR-011 hybrid dedupe.
    Orphan,
    /// **US3**: emit a file-tier component for every regular file
    /// surviving the FR-005 allowlist, regardless of dedupe
    /// coverage. Used by forensic / compliance consumers cataloguing
    /// every hash on disk.
    Full,
    /// **Milestone 671** — surfaces source-code file extensions
    /// (`.py`, `.c`, `.h`, etc., per `source_shape::SourceShape::ALL`)
    /// as file-tier components. Opt-in only; default-mode byte-
    /// identity preserved (FR-007).
    ///
    /// - `restriction: None` → all 21 FR-002 shapes eligible.
    /// - `restriction: Some(set)` → only shapes in the set are
    ///   eligible; remaining FR-002 extensions get `shape_skipped`.
    ///
    /// The restriction subset arrives via a companion CLI flag
    /// (`--file-inventory-source-shapes`, wired by T009 in
    /// `scan_cmd.rs`). The [`Self::parse`] function's string layer
    /// only handles the mode value (`"source-tree"`); the CLI
    /// combines the two flag values into the final variant.
    SourceTree {
        restriction: Option<source_shape::SourceShapeSet>,
    },
}

impl FileInventoryMode {
    /// Parse the operator-facing string form. Accepts `off`,
    /// `orphan`, `full`, `source-tree` case-insensitively. Returns
    /// `None` for unknown values so the CLI layer can produce a
    /// clap-style error message.
    ///
    /// The `source-tree` value maps to `SourceTree { restriction: None }`;
    /// the restriction subset arrives via `--file-inventory-source-shapes`
    /// and is combined at the CLI layer.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "orphan" => Some(Self::Orphan),
            "full" => Some(Self::Full),
            "source-tree" => Some(Self::SourceTree { restriction: None }),
            _ => None,
        }
    }
}

/// The file tier's options for one scan (spec 1700): built and validated
/// once, before the scan, and read by every run of the file tier (the
/// scan's and each opened archive's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTierOptions {
    /// `--file-inventory`, with `--file-inventory-source-shapes` folded
    /// into `SourceTree`.
    pub mode: FileInventoryMode,
    /// `--file-inventory-size-limit`.
    pub size_limit_bytes: u64,
    /// #934: honour the default-descent skip set (`build/`, `dist/`, …):
    /// `true` for a directory scan, `false` for an image rootfs.
    pub skip_build_dirs: bool,
}

impl FileTierOptions {
    /// No file tier: a context built outside a scan.
    pub(crate) const OFF: FileTierOptions =
        FileTierOptions { mode: FileInventoryMode::Off, size_limit_bytes: 0, skip_build_dirs: true };

    /// The options from the flags. An unknown mode, or a shape
    /// restriction under any mode but `source-tree`, is an error; the
    /// texts are the ones the scan command has always printed.
    pub fn from_flags(
        mode: &str,
        source_shapes: Option<source_shape::SourceShapeSet>,
        size_limit_bytes: u64,
        image_scan: bool,
    ) -> Result<Self, String> {
        let parsed = FileInventoryMode::parse(mode).ok_or_else(|| {
            format!("--file-inventory expects one of: off, orphan, full, source-tree (got: {mode:?})")
        })?;
        let mode = match (parsed, source_shapes) {
            (FileInventoryMode::SourceTree { .. }, restriction) => FileInventoryMode::SourceTree { restriction },
            (_, Some(_)) => {
                return Err(format!(
                    "--file-inventory-source-shapes is only meaningful when \
                     --file-inventory=source-tree (got: --file-inventory={mode:?}). \
                     See specs/671-file-tier-cpython/contracts/source_shape_restriction.md."
                ));
            }
            (other, None) => other,
        };
        Ok(FileTierOptions { mode, size_limit_bytes, skip_build_dirs: !image_scan })
    }
}

/// The file tier's skip counters (C93 to C95, C168). Internal: the scan
/// command takes the scan's; an opened archive's are dropped (spec 1700
/// D3, as before).
pub(crate) static WALKER_STATS: crate::scan_fs::catalog::facts::FactDecl<walker::WalkerStats> =
    crate::scan_fs::catalog::facts::FactDecl {
        id: "file-tier-walker-stats",
        rule: crate::scan_fs::catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1700: the file tier as a resolved-phase cataloger. It reports the
/// files no component in `ctx.resolved` accounts for, and walks the tree
/// itself.
pub(crate) struct FileTierCataloger;

impl crate::scan_fs::catalog::Cataloger for FileTierCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("generic"), Tier("file"), Evidence("file")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        crate::scan_fs::walk_registry::ReaderId::FILE_TIER
    }

    fn phase(&self) -> crate::scan_fs::catalog::Phase {
        crate::scan_fs::catalog::Phase::Resolved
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
        let options = ctx.file_tier;
        if options.mode == FileInventoryMode::Off {
            return Ok(crate::scan_fs::catalog::CatalogOutput::default());
        }
        // Milestone 133 US1.C: when `--exclude-path` names the scan root
        // itself, every reader emits nothing and so does this walker. The
        // leading `/` is stripped so the absolute root matches the
        // stripped literal in the set.
        let root_excluded = {
            let canon = std::fs::canonicalize(ctx.root).unwrap_or_else(|_| ctx.root.to_path_buf());
            let s = canon.to_string_lossy().into_owned();
            !ctx.exclude_set.is_empty() && ctx.exclude_set.matches(s.trim_start_matches('/'))
        };
        if root_excluded {
            tracing::info!(
                scan_root = %ctx.root.display(),
                "file-tier walker skipped: scan root is on --exclude-path"
            );
            return Ok(crate::scan_fs::catalog::CatalogOutput::default());
        }
        let exclusion_globs = content_shape::build_orphan_exclusion_globs();
        let dedupe_index = match options.mode {
            // Full mode bypasses de-duplication: every file that passes the
            // content-shape allowlist is reported.
            FileInventoryMode::Full => dedupe::DedupeIndex::default(),
            // #1524: the binaries the binary tier skipped as test inputs are
            // accounted for by C223, so they are not reported in their place.
            _ => dedupe::DedupeIndex::build(ctx.resolved.components)
                .with_claimed_paths(ctx.resolved.accounted),
        };
        let source_tree_restriction = match &options.mode {
            FileInventoryMode::SourceTree { restriction } => Some(restriction.as_ref()),
            _ => None,
        };
        let walker_cfg = walker::WalkerConfig {
            size_limit_bytes: options.size_limit_bytes,
            exclusion_globs: &exclusion_globs,
            dedupe_index: &dedupe_index,
            exclude_set: ctx.exclude_set,
            source_tree_restriction,
            skip_build_dirs: options.skip_build_dirs,
        };
        let (entries, stats) = walker::walk_file_tier(ctx.root, &walker_cfg);
        tracing::info!(
            file_tier_components = entries.len(),
            mode = ?options.mode,
            shape_skipped = stats.shape_skipped,
            dedupe_skipped = stats.dedupe_skipped,
            oversize_skipped = stats.oversize_skipped,
            special_skipped = stats.special_skipped,
            unreadable_skipped = stats.unreadable_skipped,
            "file-tier walker complete"
        );
        let components = entries.into_iter().map(FileTierEntry::into_resolved_component).collect();
        Ok(crate::scan_fs::catalog::CatalogOutput::default()
            .with_components(components, Vec::new())
            .with_fact(&WALKER_STATS, stats))
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Spec 1700: the options are validated once, with the texts the scan
    /// command has always printed.
    #[test]
    fn s1700_the_options_keep_their_validation() {
        let py: source_shape::SourceShapeSet = std::iter::once(source_shape::SourceShape::Py).collect();
        let o = FileTierOptions::from_flags("orphan", None, 7, false).unwrap();
        assert_eq!(o, FileTierOptions { mode: FileInventoryMode::Orphan, size_limit_bytes: 7, skip_build_dirs: true });
        let o = FileTierOptions::from_flags("FULL", None, 7, true).unwrap();
        assert_eq!((o.mode, o.skip_build_dirs), (FileInventoryMode::Full, false), "an image scan inventories build directories");
        let o = FileTierOptions::from_flags("source-tree", Some(py.clone()), 7, false).unwrap();
        assert_eq!(o.mode, FileInventoryMode::SourceTree { restriction: Some(py.clone()) });
        let o = FileTierOptions::from_flags("source-tree", None, 7, false).unwrap();
        assert_eq!(o.mode, FileInventoryMode::SourceTree { restriction: None });
        assert_eq!(
            FileTierOptions::from_flags("sideways", None, 7, false).unwrap_err(),
            r#"--file-inventory expects one of: off, orphan, full, source-tree (got: "sideways")"#
        );
        assert_eq!(
            FileTierOptions::from_flags("orphan", Some(py), 7, false).unwrap_err(),
            "--file-inventory-source-shapes is only meaningful when --file-inventory=source-tree \
             (got: --file-inventory=\"orphan\"). See specs/671-file-tier-cpython/contracts/source_shape_restriction.md."
        );
        assert_eq!(FileTierOptions::OFF.mode, FileInventoryMode::Off);
    }

    #[test]
    fn new_entry_starts_with_one_path() {
        let e = FileTierEntry::new(
            "abc123".to_string(),
            PathBuf::from("opt/foo"),
            ContentShape::ElfBinary,
            42,
        );
        assert_eq!(e.paths.len(), 1);
        assert_eq!(e.paths[0], PathBuf::from("opt/foo"));
        assert_eq!(e.sha256_hex, "abc123");
        assert_eq!(e.shape, ContentShape::ElfBinary);
        assert_eq!(e.size_bytes, 42);
    }

    #[test]
    fn push_path_appends_in_order() {
        let mut e = FileTierEntry::new(
            "abc123".to_string(),
            PathBuf::from("z/last"),
            ContentShape::ElfBinary,
            10,
        );
        e.push_path(PathBuf::from("a/first"));
        e.push_path(PathBuf::from("m/middle"));
        assert_eq!(
            e.paths,
            vec![
                PathBuf::from("z/last"),
                PathBuf::from("a/first"),
                PathBuf::from("m/middle"),
            ]
        );
    }

    #[test]
    fn finalize_sorts_paths_lex_ascending() {
        let mut e = FileTierEntry::new(
            "abc123".to_string(),
            PathBuf::from("z/last"),
            ContentShape::ElfBinary,
            10,
        );
        e.push_path(PathBuf::from("a/first"));
        e.push_path(PathBuf::from("m/middle"));
        e.finalize();
        assert_eq!(
            e.paths,
            vec![
                PathBuf::from("a/first"),
                PathBuf::from("m/middle"),
                PathBuf::from("z/last"),
            ]
        );
    }

    #[test]
    fn into_resolved_component_seeds_required_annotations() {
        let mut e = FileTierEntry::new(
            "0".repeat(64),
            PathBuf::from("opt/custom/foo"),
            ContentShape::ElfBinary,
            42,
        );
        e.finalize();
        let c = e.into_resolved_component();
        assert_eq!(c.name, "foo");
        assert_eq!(c.version, "");
        assert_eq!(c.hashes.len(), 1);
        assert_eq!(c.hashes[0].algorithm, HashAlgorithm::Sha256);
        assert_eq!(
            c.extra_annotations
                .get(COMPONENT_TIER_KEY)
                .and_then(|v| v.as_str()),
            Some(COMPONENT_TIER_FILE_VALUE)
        );
        // Milestone 145 US1: file-paths emitted as a native JSON array
        // (NOT a JSON-string-encoding of the array). Pre-145 this test
        // round-tripped through `serde_json::from_str(value)`; post-145
        // the value IS the array directly.
        let fp = c
            .extra_annotations
            .get(FILE_PATHS_KEY)
            .expect("file-paths annotation present");
        let parsed: Vec<String> = fp
            .as_array()
            .expect("file-paths is array (milestone 145 US1)")
            .iter()
            .map(|v| v.as_str().expect("path is string").to_string())
            .collect();
        assert_eq!(parsed, vec!["opt/custom/foo".to_string()]);
        // Single path → no truncated flag.
        assert!(!c.extra_annotations.contains_key(FILE_PATHS_TRUNCATED_KEY));
    }

    #[test]
    fn into_resolved_component_caps_paths_and_sets_truncated_flag() {
        let mut e = FileTierEntry::new(
            "1".repeat(64),
            PathBuf::from("opt/dup-0"),
            ContentShape::ElfBinary,
            10,
        );
        for i in 1..FILE_PATHS_CAP + 5 {
            e.push_path(PathBuf::from(format!("opt/dup-{i:03}")));
        }
        e.finalize();
        let c = e.into_resolved_component();
        // Milestone 145 US1: file-paths is a native JSON array (NOT a
        // JSON-string-encoding of the array). See the sibling test
        // above for the rationale.
        let fp = c
            .extra_annotations
            .get(FILE_PATHS_KEY)
            .expect("file-paths annotation present");
        let parsed: Vec<String> = fp
            .as_array()
            .expect("file-paths is array (milestone 145 US1)")
            .iter()
            .map(|v| v.as_str().expect("path is string").to_string())
            .collect();
        assert_eq!(parsed.len(), FILE_PATHS_CAP);
        assert_eq!(
            c.extra_annotations
                .get(FILE_PATHS_TRUNCATED_KEY)
                .and_then(|v| v.as_str()),
            Some("true")
        );
    }

    #[test]
    fn into_resolved_component_placeholder_purl_is_valid_and_content_addressed() {
        let sha = "abcd".repeat(16);
        let mut e = FileTierEntry::new(
            sha.clone(),
            PathBuf::from("opt/foo"),
            ContentShape::ElfBinary,
            10,
        );
        e.finalize();
        let c = e.into_resolved_component();
        // Placeholder PURL embeds the SHA-256 so different
        // contents distinct identities even before the
        // waybill:component-tier-driven PURL drop at emission.
        assert!(c.purl.as_str().contains(&sha));
        assert!(c.purl.as_str().starts_with("pkg:generic/file-tier"));
    }

    /// Milestone 145 US1 T004 (SC-002): the `waybill:file-paths`
    /// annotation value MUST be a `Value::Array`, NOT a `Value::String`
    /// holding a JSON-string-encoding of the array. Guards against
    /// regression of the pre-145 double-encoding bug.
    #[test]
    fn mikebom_file_paths_is_native_array_not_stringified() {
        let mut e = FileTierEntry::new(
            "abcd".repeat(16),
            PathBuf::from("usr/sbin/losetup"),
            ContentShape::ElfBinary,
            10,
        );
        e.finalize();
        let c = e.into_resolved_component();
        let value = c
            .extra_annotations
            .get(FILE_PATHS_KEY)
            .expect("waybill:file-paths is present");
        assert!(
            value.is_array(),
            "FR-001 violation: expected Value::Array, got {value:?}"
        );
        let arr = value.as_array().expect("file-paths is array");
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0].as_str(), Some("usr/sbin/losetup"));
    }

    #[test]
    fn file_inventory_mode_parse_accepts_known_values() {
        assert_eq!(FileInventoryMode::parse("off"), Some(FileInventoryMode::Off));
        assert_eq!(
            FileInventoryMode::parse("ORPHAN"),
            Some(FileInventoryMode::Orphan)
        );
        assert_eq!(
            FileInventoryMode::parse("full"),
            Some(FileInventoryMode::Full)
        );
        assert_eq!(FileInventoryMode::parse("bogus"), None);
    }

    /// Milestone 671 T005: `source-tree` is accepted (case-insensitive)
    /// and produces `SourceTree { restriction: None }`. The restriction
    /// subset arrives via a separate CLI flag; parse() has no way to
    /// carry it.
    #[test]
    fn file_inventory_mode_parse_accepts_source_tree() {
        assert_eq!(
            FileInventoryMode::parse("source-tree"),
            Some(FileInventoryMode::SourceTree { restriction: None })
        );
        assert_eq!(
            FileInventoryMode::parse("SOURCE-TREE"),
            Some(FileInventoryMode::SourceTree { restriction: None })
        );
        // Regression guard — `sourcetree` (no dash) is NOT accepted.
        assert_eq!(FileInventoryMode::parse("sourcetree"), None);
    }
}
