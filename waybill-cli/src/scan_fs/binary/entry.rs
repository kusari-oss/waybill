//! BinaryScan + binary-scan-result-to-PackageDbEntry conversion.
//!
//! Owns the intermediate `BinaryScan` type that the per-file scanner
//! in `scan.rs` produces, plus the three conversion functions that
//! turn scan results into `PackageDbEntry` rows: `version_match_to_entry`
//! (curated version strings), `make_file_level_component` (the binary
//! itself), and `note_package_to_entry` (ELF .note.package parsing).

use std::path::Path;

use waybill_common::types::hash::{ContentHash, HashAlgorithm};
use waybill_common::types::purl::Purl;
use sha2::{Digest, Sha256, Sha512};

use super::cargo_auditable;
use super::elf;
use super::fingerprints::matcher::MatchResult;
use super::macho;
use super::packer;
use super::symbol_fingerprint;
use super::version_strings;
use super::super::package_db::{rpm_vendor_from_id, PackageDbEntry};

/// Spec 1534 (#1532, US2): a bundled third-party tree a binary's embedded
/// source paths name (`third_party/<name>/`, `_deps/<name>-src/`, …). A
/// component with no version, nested under the binary that names it, with
/// the same shape as the other identities read from a binary's contents.
/// Spec 1687 C254: the vendored directory name(s) a bundled tree's component
/// came from, when [`super::embedded_paths::BUNDLED_ALIASES`] renamed it.
pub(crate) const ANN_BUNDLED_TREE_DIRECTORY: &str = "waybill:bundled-tree-directory";

pub(super) fn bundled_tree_to_entry(
    name: &str,
    directories: &[String],
    path: &Path,
    parent_purl: &str,
) -> Option<PackageDbEntry> {
    let purl = Purl::new(&format!("pkg:generic/{}", waybill_common::types::purl::encode_purl_segment(name))).ok()?;
    // Spec 1687 (research R4): keep the directory name(s) when an alias
    // renamed the tree: a string for one, a sorted JSON array for several.
    let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> = Default::default();
    if directories.iter().any(|d| d != name) {
        let value = match directories {
            [one] => one.clone(),
            many => serde_json::to_string(many).unwrap_or_default(),
        };
        extra_annotations.insert(ANN_BUNDLED_TREE_DIRECTORY.to_string(), serde_json::Value::String(value));
    }
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: name.to_string(),
        version: String::new(),
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::EmbeddedSourcePath),
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: Some(waybill_common::types::vocab::Confidence::Heuristic),
        binary_packed: None,
        raw_version: None,
        parent_purl: Some(parent_purl.to_string()),
        npm_role: None,
        co_owned_by: None,
        hashes: Vec::new(),
        extra_annotations,
        binary_role: None,
    })
}

/// Convert a symbol-fingerprint match into a `PackageDbEntry`. Milestone
/// 096 FR-004 / US3. PURL has no `@<version>` segment — symbol presence
/// alone can't pin a release. Confidence is intentionally lower than
/// `embedded-version-string` (0.4 vs 0.6 conceptually; both map to the
/// `heuristic` value in `waybill:confidence` since the CDX evidence
/// pipeline currently maps ALL package-db-derived entries to
/// `manifest-analysis` / 0.85 — see milestone-097 follow-up for a real
/// confidence-tier split). The `waybill:fingerprint-symbols-matched`
/// annotation carries the X/Y ratio for transparency per Constitution X.
pub(super) fn symbol_match_to_entry(
    m: &symbol_fingerprint::SymbolFingerprintMatch,
    path: &Path,
) -> Option<PackageDbEntry> {
    // Milestone 108 — prefer the match's explicit `target_purl` (set
    // by `scan_with_corpus` from the corpus record). The bundled-corpus
    // path emits the same `pkg:generic/<library>` shape as pre-108
    // by construction (see `symbol_fingerprint::bundled_records`).
    let purl = waybill_common::types::purl::Purl::new(&m.target_purl).ok()?;
    // Milestone 109 — when attribution rewrote the PURL to a source-
    // tier value carrying a version (e.g. `pkg:github/madler/zlib@v1.3.1`),
    // adopt that version into the PackageDbEntry's `version` field so
    // the downstream deduplicator (`resolve::deduplicator::deduplicate`)
    // keys this binary-tier component with the SAME `(ecosystem, name,
    // version, parent_purl)` tuple as the source-tier component the
    // cmake reader emitted. Without this, the two would land in
    // separate dedup buckets and the SBOM would carry two zlib
    // components — the SC-001 single-component contract requires the
    // merge.
    let version = purl.version().unwrap_or("").to_string();
    let mut extra: std::collections::BTreeMap<String, serde_json::Value> =
        Default::default();
    extra.insert(
        "waybill:fingerprint-symbols-matched".to_string(),
        serde_json::Value::String(format!("{}/{}", m.matched_count, m.total_count)),
    );
    // Milestone 108 FR-005: stamp the corpus provenance when present.
    // `None` here means the scan was bundled-only and non-opt-in, so
    // no annotation is emitted (preserves SC-003 byte-identity).
    //
    // Milestone 110 FR-017 (US3 regression-gate): when corpus-sha is
    // emitted (i.e., operator is opted in to fingerprints), ALSO emit
    // the numeric fused-confidence value as `waybill:fingerprint-
    // confidence`. Distinct from the existing `waybill:confidence`
    // enum-string carrier (C16, value=`"heuristic"`) so no collision.
    // v1 records all map to the 0.70 baseline per the design doc §7
    // "threshold-met exported symbols" entry + the 2026-06-03
    // /speckit-clarify Q3 mapping. v2 records (Phase 4) will compute
    // their own values via the fusion rule and stamp that instead.
    if let Some(ref sha) = m.corpus_sha_annotation {
        extra.insert(
            "waybill:fingerprint-corpus-sha".to_string(),
            serde_json::Value::String(sha.clone()),
        );
        extra.insert(
            "waybill:fingerprint-confidence".to_string(),
            serde_json::Value::String("0.70".to_string()),
        );
    }
    // Milestone 108 FR-013: when the same target binary triggered
    // matches against multiple corpus records (variant collision —
    // e.g., LibreSSL + OpenSSL share `SSL_*` symbols), surface the
    // sibling matches so consumers can disambiguate.
    // Spec 1639 (FR-007): C242, not C56 — this names libraries, and C56
    // names source mechanisms.
    if !m.also_matched.is_empty() {
        let names: std::collections::BTreeSet<&String> = m.also_matched.iter().collect();
        extra.insert(
            "waybill:fingerprint-also-matched".to_string(),
            serde_json::json!(names),
        );
    }
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: m.library.clone(),
        version,
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::SymbolFingerprint),
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: Some(waybill_common::types::vocab::Confidence::Heuristic),
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: Vec::new(),
        extra_annotations: extra,
        binary_role: None,
    })
}

/// Convert a v2 matcher `MatchResult` into a `PackageDbEntry` (milestone
/// 110, Phase 4 Slice B-2).
///
/// Mirrors `symbol_match_to_entry` but uses the v2 `MatchResult` shape:
/// - PURL comes directly from the matched record (carries the version
///   segment when available, unlike v1's symbol-only `pkg:generic/<lib>`).
/// - `waybill:fingerprint-confidence` carries the numeric fused score
///   from the matcher's "max + bump" fusion algorithm (vs v1's hardcoded
///   `"0.70"` baseline) — formatted "X.XX" per FR-017.
/// - `waybill:fingerprint-symbols-matched` records the indicator count
///   (e.g., `"2/3"` when 2 of 3 indicator kinds in the record matched).
///   Repurposed from the v1 symbol-count carrier; v2 records carry per-
///   indicator-KIND counts rather than per-symbol counts.
/// - No `waybill:fingerprint-corpus-sha` annotation on the v2 path —
///   the C58 carrier is v1-specific (a 12-hex git SHA from the
///   milestone-108 sibling repo). A v2-equivalent annotation
///   (`waybill:fingerprint-source-id`) ships in a follow-on slice with
///   its own C-row.
#[allow(dead_code)] // Slice B-2 final task wires this in the scan loop.
pub(super) fn v2_match_to_entry(m: &MatchResult, path: &Path) -> PackageDbEntry {
    let purl = m.purl.clone();
    let version = purl.version().unwrap_or("").to_string();
    let mut extra: std::collections::BTreeMap<String, serde_json::Value> =
        Default::default();
    // Numeric fused-confidence per FR-017 — formatted "X.XX" so the
    // annotation surface matches C59's documented value space (the
    // existing v1-path "0.70" string also fits this format).
    let score_str = format!("{:.2}", m.confidence_score.into_inner());
    extra.insert(
        "waybill:fingerprint-confidence".to_string(),
        serde_json::Value::String(score_str),
    );
    // Indicator-kind count carrier — repurposed from v1's per-symbol
    // count. v2 records carry typed indicator kinds (exported_symbols /
    // version_string / build_id / macho_uuid / pe_pdb / abi_marker);
    // the count tells operators which kinds the matcher fused.
    extra.insert(
        "waybill:fingerprint-symbols-matched".to_string(),
        serde_json::Value::String(format!(
            "{}/{}",
            m.indicators_matched.len(),
            m.indicators_matched.len()
        )),
    );
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: derive_name_from_purl(&m.purl),
        version,
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::SymbolFingerprint),
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: Some(waybill_common::types::vocab::Confidence::Heuristic),
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: Vec::new(),
        extra_annotations: extra,
        binary_role: None,
    }
}

/// Derive the human-readable `name` field from a PURL. PURL spec parses
/// `pkg:<type>/<namespace>/<name>@<version>` — we want the bare `<name>`.
#[allow(dead_code)]
fn derive_name_from_purl(purl: &Purl) -> String {
    // The Purl newtype exposes `name()` for this purpose (cf.
    // waybill-common/src/types/purl.rs).
    purl.name().to_string()
}

/// Convert a curated-scanner match into a `PackageDbEntry`.
pub(super) fn version_match_to_entry(
    m: &version_strings::EmbeddedVersionMatch,
    path: &Path,
) -> Option<PackageDbEntry> {
    let purl_str = format!(
        "pkg:generic/{}@{}",
        waybill_common::types::purl::encode_purl_segment(m.library.slug()),
        waybill_common::types::purl::encode_purl_segment(&m.version),
    );
    let purl = Purl::new(&purl_str).ok()?;
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: m.library.slug().to_string(),
        version: m.version.clone(),
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::EmbeddedVersionString),
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: Some(waybill_common::types::vocab::Confidence::Heuristic),
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: Vec::new(),
        // Spec 1962 (C333): an identification by a local source's entry
        // names that source; none is recorded under the placeholder switch.
        extra_annotations: m
            .library
            .origin()
            .filter(|_| super::identity::record::recording())
            .map(|source| {
                std::iter::once((super::identity::record::SOURCE_KEY.to_string(), serde_json::json!(source))).collect()
            })
            .unwrap_or_default(),
        binary_role: None,
    })
}

/// Convert a parsed cargo-auditable manifest into per-crate
/// `PackageDbEntry` rows (milestone 029). Each manifest entry becomes
/// a `pkg:cargo/<name>@<version>` component with
/// `evidence-kind = "cargo-auditable"`, `confidence = "high"`, and
/// `parent_purl` cross-linking back to the file-level binary
/// component. Index-based `dependencies` resolve to PURL-keyed
/// `depends` edges.
///
/// PURL qualifiers per source:
/// * `registry` → no qualifier (crates.io is the implicit default).
/// * `git` / `local` / `path` / `unknown` → `?source=<source>`
///   marker so consumers can filter non-registry crates.
///
/// Output is deterministically ordered by `(name, version, source)`
/// triple — matches the cargo lockfile reader's contract so the bytes
/// are stable across scans.
pub(super) fn cargo_auditable_packages_to_entries(
    manifest: &cargo_auditable::CargoAuditableManifest,
    file_level_purl: &Purl,
    path: &Path,
) -> Vec<PackageDbEntry> {
    use waybill_common::types::purl::encode_purl_segment;

    // First pass: build parallel `Vec<Option<Purl>>` and
    // `Vec<Option<String>>` (string form, used for the
    // `Vec<String>`-typed `depends` edges and `Option<String>`-typed
    // `parent_purl` field on PackageDbEntry).
    let purls: Vec<Option<Purl>> = manifest
        .packages
        .iter()
        .map(|p| {
            let qualifier = match p.source.as_str() {
                "registry" => String::new(),
                other => format!("?source={}", encode_purl_segment(other)),
            };
            let purl_str = format!(
                "pkg:cargo/{}@{}{}",
                encode_purl_segment(&p.name),
                encode_purl_segment(&p.version),
                qualifier,
            );
            Purl::new(&purl_str).ok()
        })
        .collect();
    let purl_strs: Vec<Option<String>> = purls
        .iter()
        .map(|p| p.as_ref().map(|x| x.as_str().to_string()))
        .collect();

    // Second pass: build the entries.
    let mut entries: Vec<PackageDbEntry> = manifest
        .packages
        .iter()
        .enumerate()
        .filter_map(|(i, pkg)| {
            let purl = purls[i].clone()?;
            let depends: Vec<String> = {
                let mut d: Vec<String> = pkg
                    .dependencies
                    .iter()
                    .filter_map(|&idx| purl_strs.get(idx).and_then(|p| p.clone()))
                    .collect();
                d.sort();
                d
            };
            let mut extra: std::collections::BTreeMap<String, serde_json::Value> =
                Default::default();
            // Only emit `kind` annotation when present and not the
            // implied default ("runtime"). build/dev kinds are
            // worth surfacing for downstream filtering.
            if let Some(ref k) = pkg.kind {
                if k != "runtime" {
                    extra.insert(
                        "waybill:cargo-auditable-kind".to_string(),
                        serde_json::Value::String(k.clone()),
                    );
                }
            }
            // Spec 1640 (#1647, D18): the declared source, without userinfo, for
            // both the raw source annotation and the VCS URL.
            let source = waybill::identifiers::sanitize::sanitize_declared_url(&pkg.source, &path.display().to_string()).into_owned();
            // Source annotation only when not "registry" (the
            // crates.io default is implied by the bare PURL).
            if source != "registry" {
                extra.insert(
                    "waybill:cargo-auditable-source".to_string(),
                    serde_json::Value::String(source.clone()),
                );
            }
            // Milestone 131 US2c (FR-014): for crates.io-sourced
            // entries, the license is published on the crates.io
            // registry but NOT in the .dep-v0 section. Signal
            // downstream tooling (a future deps.dev enrichment
            // milestone) where to look. For "local" / "git" / "unknown"
            // / other sources, no annotation is added (we don't know
            // where the license is).
            if source == "registry"
                || source.starts_with("registry+https://")
                || source == "crates-io"
                || source == "crates.io"
            {
                extra.insert(
                    "waybill:license-source".to_string(),
                    serde_json::Value::String("registry-required".to_string()),
                );
            }
            // Milestone 131 US3 (FR-020 + C98): when the source field
            // carries a parseable `git+https://...` URL, extract it
            // (stripping the `git+` prefix, any trailing `.git`, and
            // the `#<rev>` fragment) and stash under
            // `waybill:cargo-vcs-source-url`. The downstream
            // `external_refs_from_purl` helper at scan_fs/mod.rs reads
            // this annotation to emit a `vcs`-type ExternalReference
            // on the resolved component.
            if let Some(vcs_url) = parse_cargo_auditable_git_source(&source) {
                extra.insert(
                    "waybill:cargo-vcs-source-url".to_string(),
                    serde_json::Value::String(vcs_url),
                );
            }
            Some(PackageDbEntry {
                extra_source_paths: Vec::new(),
                depends_ecosystem: None,
                build_inclusion: None,
                purl,
                name: pkg.name.clone(),
                version: pkg.version.clone(),
                arch: None,
                source_path: path.to_string_lossy().into_owned(),
                depends,
                maintainer: None,
                licenses: vec![],
                lifecycle_scope: None,
                requirement_ranges: Vec::new(),
                source_type: None,
                sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
                shade_relocation: None,
                buildinfo_status: None,
                evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::CargoAuditable),
                binary_class: None,
                binary_stripped: None,
                linkage_kind: None,
                detected_go: None,
                confidence: Some(waybill_common::types::vocab::Confidence::High),
                binary_packed: None,
                raw_version: None,
                parent_purl: Some(file_level_purl.as_str().to_string()),
                npm_role: None,
                co_owned_by: None,
                hashes: Vec::new(),
                extra_annotations: extra,
                binary_role: None,
            })
        })
        .collect();

    // Determinism: sort by (name, version, source) triple.
    entries.sort_by(|a, b| {
        let a_src = a
            .extra_annotations
            .get("waybill:cargo-auditable-source")
            .and_then(|v| v.as_str())
            .unwrap_or("registry");
        let b_src = b
            .extra_annotations
            .get("waybill:cargo-auditable-source")
            .and_then(|v| v.as_str())
            .unwrap_or("registry");
        (a.name.as_str(), a.version.as_str(), a_src)
            .cmp(&(b.name.as_str(), b.version.as_str(), b_src))
    });

    entries
}

/// Milestone 131 US3 (FR-020): parse a cargo-auditable `source` field
/// for a `git+https://...` URL and return the cleaned URL. Strips the
/// `git+` prefix, any trailing `.git`, and the `#<rev>` fragment per
/// CDX best practice. Returns `None` when the source field isn't a
/// git URL (registry/local/unknown all return None).
///
/// Examples:
/// - `"git+https://github.com/serde-rs/serde.git#a1b2c3d"` → `Some("https://github.com/serde-rs/serde")`
/// - `"git+https://gitlab.com/foo/bar"` → `Some("https://gitlab.com/foo/bar")`
/// - `"registry"` / `"local"` / `"unknown"` → `None`
pub(super) fn parse_cargo_auditable_git_source(source: &str) -> Option<String> {
    let stripped = source.strip_prefix("git+")?;
    // Drop the #<rev> fragment if present.
    let no_fragment = stripped.split('#').next().unwrap_or(stripped);
    // Drop trailing `.git` if present.
    let no_dotgit = no_fragment
        .strip_suffix(".git")
        .unwrap_or(no_fragment);
    // Sanity: must look like an http(s) URL.
    if !no_dotgit.starts_with("https://") && !no_dotgit.starts_with("http://") {
        return None;
    }
    Some(no_dotgit.to_string())
}

/// Cross-format scan result. Common fields populated from all three
/// formats via `object::read::File::imports()`; `note_package`,
/// `build_id`, `runpath`, and `debuglink` are ELF-specific and stay at
/// their default values for Mach-O / PE.
pub(crate) struct BinaryScan {
    pub binary_class: waybill_common::types::vocab::BinaryClass,
    pub imports: Vec<String>,
    pub has_dynamic: bool,
    pub stripped: bool,
    pub note_package: Option<elf::ElfNotePackage>,
    /// Lowercase-hex `NT_GNU_BUILD_ID` note from `.note.gnu.build-id`
    /// (milestone 023). Typically 40 hex chars (20-byte SHA-1).
    /// `None` for non-ELF or for ELF binaries built with
    /// `-Wl,--build-id=none`.
    pub build_id: Option<String>,
    /// `DT_RPATH` / `DT_RUNPATH` paths in declaration order, dedup'd
    /// (milestone 023). `$ORIGIN` and similar substitutions are
    /// recorded raw — expansion is runtime-context-dependent.
    pub runpath: Vec<String>,
    /// `.gnu_debuglink` reference (milestone 023): NUL-terminated
    /// filename + LE CRC32 of the referenced .debug file. Pointer
    /// only — waybill does not chase or verify the .debug file.
    pub debuglink: Option<elf::DebuglinkEntry>,
    /// Spec 1709 (#1915): the ELF file's own `DT_SONAME`. `None` for
    /// non-ELF files and ELF files without one.
    pub soname: Option<String>,
    /// Mach-O `LC_UUID` 16-byte identity, hex-encoded lowercase
    /// (milestone 024). The macOS analog of `build_id`. `None` for
    /// non-Mach-O or for Mach-O binaries built with `ld -no_uuid`.
    /// Read from the FIRST slice on fat binaries.
    pub macho_uuid: Option<String>,
    /// Mach-O `LC_RPATH` paths in declaration order, dedup'd
    /// (milestone 024). `@executable_path`, `@loader_path`, `@rpath`
    /// recorded raw — substitution is runtime-context-dependent.
    /// Read from the FIRST slice on fat binaries.
    pub macho_rpath: Vec<String>,
    /// Mach-O minimum-OS version (milestone 024). Format
    /// `<platform>:<version>` (e.g. `"macos:14.0"`, `"ios:17.5"`).
    /// Prefers `LC_BUILD_VERSION` (newer); falls back to
    /// `LC_VERSION_MIN_MACOSX` etc. when LC_BUILD_VERSION absent.
    pub macho_min_os: Option<String>,
    /// Mach-O codesign identifier (milestone 030). From the
    /// `LC_CODE_SIGNATURE` SuperBlob's `CodeDirectory.identOffset`
    /// — typically the bundle ID (`com.apple.bash`) for app-signed
    /// binaries or the basename for ad-hoc-signed ones. `None` for
    /// non-Mach-O or unsigned binaries. Read from the FIRST slice
    /// on fat binaries.
    pub macho_codesign_identifier: Option<String>,
    /// Mach-O codesign flags (milestone 030). Decoded names from
    /// the `CodeDirectory.flags` u32 bitfield (e.g.
    /// `["hardened-runtime", "library-validation"]`); unrecognized
    /// bits surface as `unknown-0x<hex>`. Empty Vec for non-Mach-O
    /// or unsigned binaries. Alphabetically sorted.
    pub macho_codesign_flags: Vec<String>,
    /// Mach-O codesign team ID (milestone 030). 10-char Apple
    /// Team ID from `CodeDirectory.teamOffset` (CD version ≥
    /// 0x20200). `None` for non-Mach-O, unsigned, or ad-hoc-signed
    /// binaries.
    pub macho_codesign_team_id: Option<String>,
    /// PE CodeView pdb-id (milestone 028). Format
    /// `<guid-hex-lowercase>:<age>` — the symbol-server identity
    /// pair from the `IMAGE_DIRECTORY_ENTRY_DEBUG` directory's
    /// CodeView Type-2 record. `None` for non-PE binaries, stripped
    /// PEs without `IMAGE_DEBUG_DIRECTORY`, or NB10 (Type-1) PDBs.
    pub pe_pdb_id: Option<String>,
    /// PE machine type (milestone 028). Lowercase string form of
    /// `IMAGE_FILE_HEADER.Machine` (`"amd64"`, `"i386"`, `"arm64"`,
    /// `"unknown"`, etc.). `None` for non-PE binaries.
    pub pe_machine: Option<String>,
    /// PE subsystem (milestone 028). Lowercase string form of
    /// `IMAGE_OPTIONAL_HEADER.Subsystem` (`"console"`,
    /// `"windows-gui"`, `"efi-application"`, `"unknown"`, etc.).
    /// `None` for non-PE binaries.
    pub pe_subsystem: Option<String>,
    /// cargo-auditable manifest extracted from the binary's `.dep-v0`
    /// linker section (milestone 029). Cross-format: ELF `.dep-v0`,
    /// Mach-O `__DATA,.dep-v0`, PE `.dep-v0`. `None` for binaries
    /// not built with `cargo auditable build`. Read from the FIRST
    /// slice on fat Mach-O binaries.
    pub cargo_auditable: Option<cargo_auditable::CargoAuditableManifest>,
    /// Concatenated read-only string-section bytes per FR-025 /
    /// research R6. Fed to the curated version-string scanner.
    /// Capped at 16 MB per binary.
    pub string_region: Vec<u8>,
    /// UPX or similar packer signature if detected (R7). `None`
    /// means no packer recognised; the linkage list is complete.
    pub packer: Option<packer::PackerKind>,
    /// The symbol names this file DEFINES, fed to every symbol-fingerprint
    /// matcher (milestone 096 FR-004; spec 1688, #1814): ELF `.dynsym`
    /// entries that are not undefined, Mach-O global symbols that are not
    /// undefined (leading `_` stripped), PE export names. Imports are left
    /// out: a program that calls a library does not contain it. Empty for
    /// fat Mach-O and for files with no such symbols.
    pub symbol_names: Vec<String>,
    /// Spec 1685 (research R3): the ELF `.dynsym` entries this file
    /// DEFINES (not undefined). The bundled-library fingerprints match
    /// these only, so a program importing a library's API never matches
    /// it (FR-012). Empty for Mach-O, PE and fat Mach-O.
    pub defined_symbols: Vec<String>,
    /// Spec 1644 FR-003: the symbols named in `version_strings::ANCHOR_SYMBOLS`
    /// this binary defines (ELF `.dynsym` and, since spec 1647, `.symtab`;
    /// Mach-O globals that are not undefined; PE exports), each with its
    /// table and binding. Never emitted.
    pub anchor_symbols: Vec<super::version_strings::AnchorSymbol>,
    /// Spec 1706: the test or benchmark framework runner symbols this ELF
    /// file imports (undefined in `.dynsym`), and those it defines (in
    /// `.dynsym` or `.symtab`). Only names in `test_runner::FRAMEWORKS`.
    /// Never emitted.
    pub runner_imports: Vec<String>,
    pub runner_defined: Vec<String>,
    /// Spec 1647 census: `exec`, `dyn`, `rel` or `other` for an ELF file;
    /// `None` otherwise. Never emitted.
    pub elf_type: Option<&'static str>,
    /// Spec 1682: `Some` when the file is an AMDGPU code object. Such a
    /// file has no host linkage, so `imports` is empty.
    pub device: Option<(super::device_code::DeviceCode, super::device_code::TargetSource)>,
    /// Spec 1682: a host ELF's `.hip_fatbin` section, as (section size,
    /// what it holds). `Err(size)` when the section parses as neither
    /// bundle form.
    pub embedded_device: Option<Result<(u64, super::device_code::DeviceCode, super::device_code::BundleStats), u64>>,
    /// ELF `.comment` section's NUL-delimited compiler stamps per
    /// milestone-098 FR-001. Within-binary deduped; per-entry length
    /// capped at 4 KiB; total length capped at 64 KiB with a final
    /// `"... (truncated)"` marker entry if the cap is hit. Empty for
    /// non-ELF binaries or ELF binaries lacking the section
    /// (`strip --remove-section=.comment` or `cc -fno-ident`).
    pub comment_stamps: Vec<String>,
    /// Full `LC_BUILD_VERSION` record per milestone-098 FR-002. `None`
    /// for non-Mach-O or for Mach-O binaries lacking the command
    /// (legacy `LC_VERSION_MIN_*`-only builds). When present, drives
    /// the `waybill:macho-build-version` + `waybill:macho-build-tools`
    /// annotation emission on the file-level binary component.
    pub macho_build_version: Option<macho::MachoBuildVersion>,
    /// PE linker-version `<major>.<minor>` string per milestone-098
    /// FR-003. Always emitted (`Some(...)`) for any PE binary that
    /// reaches the file-level emission path — packed/obfuscated PEs
    /// with zeroed optional-header bytes emit `"0.0"` (informative,
    /// correlates with `waybill:binary-packed`). `None` for non-PE.
    pub pe_linker_version: Option<String>,
    /// Milestone 104 — role classification (Application /
    /// SharedLibrary / Object / Other) derived from the format
    /// header. Drives the format-native component-type field at
    /// emission time.
    pub binary_role: waybill_common::resolution::BinaryRole,
}

/// Spec 1536 (FR-008, research R6): the name auditwheel's renaming hid.
///
/// auditwheel copies a wheel's shared-library dependencies into a sibling
/// `<pkg>.libs/` directory and appends a content hash to each name:
/// `libscipy_openblas64_-4b78795a.so` in NumPy's `manylinux` wheel (measured,
/// `measurements/wheels.md`). Only a file directly in a `*.libs` directory is
/// considered, so a library elsewhere whose name merely ends in eight hex
/// digits keeps it. `None` when the path is not that shape.
pub(super) fn auditwheel_unhashed_name(path: &Path) -> Option<String> {
    static HASHED: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let dir = path.parent()?.file_name()?.to_str()?;
    if !dir.ends_with(".libs") || dir == ".libs" {
        return None;
    }
    let name = path.file_name()?.to_str()?;
    let re = HASHED.get_or_init(|| {
        regex::Regex::new(r"^(?P<stem>.+)-[0-9a-f]{8}(?P<ext>\.so(?:\..+)?)$").expect("static pattern compiles")
    });
    let caps = re.captures(name)?;
    Some(format!("{}{}", &caps["stem"], &caps["ext"]))
}

/// Rename a file-level component, keeping its `file-sha256` identity.
pub(super) fn rename_file_level(entry: &mut PackageDbEntry, name: &str) {
    let Some(sha) = entry.purl.as_str().split_once("?file-sha256=").map(|(_, s)| s.to_string()) else {
        return;
    };
    let encoded = waybill_common::types::purl::encode_purl_segment(name);
    if let Ok(purl) = Purl::new(&format!("pkg:generic/{encoded}?file-sha256={sha}")) {
        entry.purl = purl;
        entry.name = name.to_string();
    }
}

#[cfg(test)]
pub(super) fn make_file_level_component(
    path: &Path,
    bytes: &[u8],
    scan: &BinaryScan,
    detected_go: bool,
) -> PackageDbEntry {
    make_file_level_component_hashed(path, &digests(bytes), scan, detected_go)
}

/// Lowercase hex SHA-256 of `bytes`: a binary's file-level identity.
pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Spec 1712 (#1905): a file's SHA-256 (its identity) and SHA-512 (BSI
/// TR-03183-2's hash of the deployable component), lowercase hex, always
/// computed together from one read of the file (FR-002).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FileDigests {
    pub(crate) sha256: String,
    pub(crate) sha512: String,
}

impl FileDigests {
    /// Both digests, SHA-256 first, as a component's hashes.
    pub(crate) fn hashes(&self) -> Vec<ContentHash> {
        vec![
            ContentHash::sha256(&self.sha256).expect("Sha256 hex is always well-formed"),
            ContentHash::with_algorithm(HashAlgorithm::Sha512, &self.sha512).expect("Sha512 hex is always well-formed"),
        ]
    }
}

/// Spec 1712: both digests of bytes already in memory.
pub(crate) fn digests(bytes: &[u8]) -> FileDigests {
    FileDigests { sha256: sha256_hex(bytes), sha512: format!("{:x}", Sha512::digest(bytes)) }
}

/// Spec 1712: both digests of a file, streamed once, each chunk fed to both
/// hashers (an archive can be gigabytes).
pub(crate) fn digest_file(path: &Path) -> std::io::Result<FileDigests> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let (mut a, mut b) = (Sha256::new(), Sha512::new());
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        a.update(&buf[..n]);
        b.update(&buf[..n]);
    }
    Ok(FileDigests { sha256: format!("{:x}", a.finalize()), sha512: format!("{:x}", b.finalize()) })
}

/// [`make_file_level_component`] with the SHA-256 already computed, so the
/// hash can run on a worker thread with the read (#1611 follow-up).
pub(super) fn make_file_level_component_hashed(
    path: &Path,
    digests: &FileDigests,
    scan: &BinaryScan,
    detected_go: bool,
) -> PackageDbEntry {
    let sha256 = digests.sha256.as_str();

    // File-level binary components get a synthetic pkg:generic PURL
    // keyed on sha256 so they have a stable identity. The filename
    // is preserved via the `name` field for human readability.
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    // Filename can carry arbitrary chars; percent-encode for PURL
    // name-segment conformance.
    let encoded_filename = waybill_common::types::purl::encode_purl_segment(&filename);
    let purl_str = format!("pkg:generic/{encoded_filename}?file-sha256={sha256}");
    let purl = Purl::new(&purl_str).unwrap_or_else(|_| {
        // Fallback: use a bare generic purl if filename has chars PURL
        // can't handle. Keyed on sha256 alone.
        Purl::new(&format!("pkg:generic/binary?file-sha256={sha256}"))
            .expect("bare pkg:generic must parse")
    });

    let linkage = if scan.has_dynamic && !scan.imports.is_empty() {
        waybill_common::types::vocab::LinkageKind::Dynamic
    } else if !scan.has_dynamic {
        waybill_common::types::vocab::LinkageKind::Static
    } else {
        waybill_common::types::vocab::LinkageKind::Dynamic
    };

    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: filename,
        version: String::new(),
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: Some(scan.binary_class),
        binary_stripped: Some(scan.stripped),
        // Spec 1682 FR-002: a GPU code object has no host linkage.
        linkage_kind: if scan.device.is_some() { None } else { Some(linkage) },
        // G1: milestone 004 US2 R8 cross-link — set when the same
        // bytes carry `runtime/debug.BuildInfo` so downstream
        // consumers can pair the file-level `pkg:generic/<name>`
        // component with its `pkg:golang/<module>@<version>`
        // siblings from `go_binary.rs`.
        detected_go: if detected_go { Some(true) } else { None },
        confidence: None,
        // Milestone 096 Clarification Q2: always-emit
        // `waybill:binary-packed` on every file-level binary
        // component. Value is the lowercase packer name when one is
        // detected (currently `"upx"` only), `"none"` otherwise.
        // Matches the existing `waybill:binary-stripped` always-emit
        // convention so downstream filters can use value-equality
        // without presence checks.
        binary_packed: Some(scan.packer.map_or(waybill_common::types::vocab::BinaryPacked::NotPacked, |p| p.vocabulary())),
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        // Spec 1711 (#1904): the digest the PURL names, in the hash field
        // every format reads it from; spec 1712 (#1905): and its SHA-512.
        hashes: digests.hashes(),
        extra_annotations: device_code_annotations(scan, build_binary_identity_annotations(scan)),
        // Milestone 104 — every file-level binary component carries
        // the role classified from the format header.
        binary_role: Some(scan.binary_role),
    }
}

/// Spec 1682: C250 on a GPU code object, C251 on a host carrying device
/// code in `.hip_fatbin`.
fn device_code_annotations(
    scan: &BinaryScan,
    mut bag: std::collections::BTreeMap<String, serde_json::Value>,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    use super::device_code::{embedded_wire, DEVICE_CODE_KEY, EMBEDDED_DEVICE_CODE_KEY, HIP_FATBIN_SECTION};
    if let Some((d, _)) = &scan.device {
        bag.insert(DEVICE_CODE_KEY.to_string(), d.to_wire());
    }
    if let Some(Ok((size, d, _))) = &scan.embedded_device {
        bag.insert(EMBEDDED_DEVICE_CODE_KEY.to_string(), embedded_wire(HIP_FATBIN_SECTION, *size, d));
    }
    bag
}

/// Spec 1682: the file-level component of a bitcode file or an offload
/// bundle. It is a file (role `Object`), has no linkage and no version, and
/// carries C250; its identity has the same form as every file-level binary.
pub(super) fn make_device_code_component(
    path: &Path,
    digests: &FileDigests,
    code: &super::device_code::DeviceCode,
) -> PackageDbEntry {
    let sha256 = digests.sha256.as_str();
    let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("unknown").to_string();
    let encoded_filename = waybill_common::types::purl::encode_purl_segment(&filename);
    let purl = Purl::new(&format!("pkg:generic/{encoded_filename}?file-sha256={sha256}")).unwrap_or_else(|_| {
        Purl::new(&format!("pkg:generic/binary?file-sha256={sha256}")).expect("bare pkg:generic must parse")
    });
    let class = match code.kind {
        super::device_code::DeviceCodeKind::LlvmBitcode => waybill_common::types::vocab::BinaryClass::LlvmBitcode,
        _ => waybill_common::types::vocab::BinaryClass::ClangOffloadBundle,
    };
    let mut extra_annotations = std::collections::BTreeMap::new();
    extra_annotations.insert(super::device_code::DEVICE_CODE_KEY.to_string(), code.to_wire());
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: filename,
        version: String::new(),
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: Some(class),
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: digests.hashes(),
        extra_annotations,
        binary_role: Some(waybill_common::resolution::BinaryRole::Object),
    }
}

/// Spec 1709 (#1916): the file-level component of a static library. Its
/// identity has the same form as every file-level binary, with no version;
/// like an archive's, it carries its content hash. It is never opened
/// (#1534). Role `StaticLibrary`, C10 `ar`.
pub(crate) fn make_static_library_component(path: &Path, digests: &FileDigests) -> PackageDbEntry {
    let sha256 = digests.sha256.as_str();
    let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("unknown").to_string();
    let encoded_filename = waybill_common::types::purl::encode_purl_segment(&filename);
    let purl = Purl::new(&format!("pkg:generic/{encoded_filename}?file-sha256={sha256}")).unwrap_or_else(|_| {
        Purl::new(&format!("pkg:generic/binary?file-sha256={sha256}")).expect("bare pkg:generic must parse")
    });
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: filename,
        version: String::new(),
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: Some(super::static_lib::CLASS),
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: digests.hashes(),
        extra_annotations: std::collections::BTreeMap::new(),
        binary_role: Some(waybill_common::resolution::BinaryRole::StaticLibrary),
    }
}

/// Spec 1683 (data-model "Archive component"): the file-level component of
/// an archive the binary walk found, opened or not. Its identity has the
/// same form as every file-level binary, with no version (FR-011); unlike
/// a binary's, it carries its content hash (FR-002). Role `Archive`, C10
/// `archive`.
pub(crate) fn make_archive_component(path: &Path, digests: &FileDigests) -> PackageDbEntry {
    let sha256 = digests.sha256.as_str();
    let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("unknown").to_string();
    let encoded_filename = waybill_common::types::purl::encode_purl_segment(&filename);
    let purl = Purl::new(&format!("pkg:generic/{encoded_filename}?file-sha256={sha256}")).unwrap_or_else(|_| {
        Purl::new(&format!("pkg:generic/archive?file-sha256={sha256}")).expect("bare pkg:generic must parse")
    });
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: filename,
        version: String::new(),
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: Some(ARCHIVE_CLASS),
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: digests.hashes(),
        // C197: an archive has no version to find (FR-011: none is taken
        // from its name), so its empty version is explained (invariant I8).
        extra_annotations: std::collections::BTreeMap::from([(
            crate::scan_fs::package_db::pants_resolve::VERSION_ABSENCE_KEY.to_string(),
            serde_json::Value::String(crate::scan_fs::package_db::pants_resolve::BY_CONSTRUCTION.to_string()),
        )]),
        binary_role: Some(waybill_common::resolution::BinaryRole::Archive),
    }
}

/// Spec 1683: C10's value for an archive.
pub(crate) const ARCHIVE_CLASS: waybill_common::types::vocab::BinaryClass = waybill_common::types::vocab::BinaryClass::Archive;

/// Merge per-format identity annotations into a single bag. ELF,
/// Mach-O, and PE fields are mutually exclusive in practice (a
/// `BinaryScan` has one binary_class), so the bags don't overlap; the
/// merge is a simple extend. Four identity-cohort helpers contribute
/// as of milestone 029 (the three binary-format identity helpers
/// plus the cross-format cargo-auditable cross-link annotation).
fn build_binary_identity_annotations(
    scan: &BinaryScan,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut bag = build_elf_identity_annotations(scan);
    bag.extend(build_macho_identity_annotations(scan));
    bag.extend(build_pe_identity_annotations(scan));
    bag.extend(build_cargo_auditable_cross_link(scan));
    bag
}

/// Milestone 029: emit `waybill:detected-cargo-auditable = true` when
/// the binary carries a parsed cargo-auditable manifest. Cross-link
/// annotation that lets consumers find the per-crate
/// `pkg:cargo/<name>@<version>` components emitted by
/// `cargo_auditable_packages_to_entries` without scanning every
/// component. The Rust analog of `waybill:detected-go = true` (set
/// directly on `PackageDbEntry::detected_go` for Go binaries via the
/// milestone-005 `detected_go` field — kept typed because Go support
/// predates the bag).
fn build_cargo_auditable_cross_link(
    scan: &BinaryScan,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut bag = std::collections::BTreeMap::new();
    if scan.cargo_auditable.is_some() {
        bag.insert(
            "waybill:detected-cargo-auditable".to_string(),
            serde_json::Value::Bool(true),
        );
    }
    bag
}

/// Milestone 023: translate the three ELF identity fields on
/// `BinaryScan` into bag entries for emission. Each annotation is
/// included only when the source field is populated, so non-ELF
/// binaries (Mach-O, PE) and ELF binaries built with
/// `-Wl,--build-id=none` (etc.) emit no empty annotations.
fn build_elf_identity_annotations(
    scan: &BinaryScan,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut bag = std::collections::BTreeMap::new();
    if let Some(ref id) = scan.build_id {
        bag.insert(
            "waybill:elf-build-id".to_string(),
            serde_json::Value::String(id.clone()),
        );
    }
    if !scan.runpath.is_empty() {
        bag.insert(
            "waybill:elf-runpath".to_string(),
            serde_json::json!(scan.runpath),
        );
    }
    if let Some(ref dl) = scan.debuglink {
        bag.insert(
            "waybill:elf-debuglink".to_string(),
            serde_json::json!({
                "file": dl.file,
                "crc32": format!("{:08x}", dl.crc32),
            }),
        );
    }
    // Milestone 098 FR-001 — ELF `.comment` compiler stamps.
    // Omit when empty (FR-007); presence of the property signals
    // "we extracted ≥1 stamp", absence is the explicit
    // "we don't know who built it" signal.
    if !scan.comment_stamps.is_empty() {
        bag.insert(
            "waybill:elf-compiler-stamps".to_string(),
            serde_json::json!(scan.comment_stamps),
        );
    }
    bag
}

/// Milestone 024 + 030: translate the Mach-O identity + codesign
/// fields on `BinaryScan` into bag entries. Same skip-on-empty
/// contract as the ELF helper. Each annotation key names the source
/// LC_* command as a stable cross-format identity hint:
/// - `waybill:macho-uuid` ← LC_UUID (milestone 024)
/// - `waybill:macho-rpath` ← LC_RPATH (024)
/// - `waybill:macho-min-os` ← LC_BUILD_VERSION or LC_VERSION_MIN_* (024)
/// - `waybill:macho-codesign-identifier` ← LC_CODE_SIGNATURE
///   SuperBlob CodeDirectory.identOffset (milestone 030)
/// - `waybill:macho-codesign-flags` ← CodeDirectory.flags (030)
/// - `waybill:macho-codesign-team-id` ← CodeDirectory.teamOffset (030)
fn build_macho_identity_annotations(
    scan: &BinaryScan,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut bag = std::collections::BTreeMap::new();
    if let Some(ref uuid) = scan.macho_uuid {
        bag.insert(
            "waybill:macho-uuid".to_string(),
            serde_json::Value::String(uuid.clone()),
        );
    }
    if !scan.macho_rpath.is_empty() {
        bag.insert(
            "waybill:macho-rpath".to_string(),
            serde_json::json!(scan.macho_rpath),
        );
    }
    if let Some(ref min_os) = scan.macho_min_os {
        bag.insert(
            "waybill:macho-min-os".to_string(),
            serde_json::Value::String(min_os.clone()),
        );
    }
    if let Some(ref id) = scan.macho_codesign_identifier {
        bag.insert(
            "waybill:macho-codesign-identifier".to_string(),
            serde_json::Value::String(id.clone()),
        );
    }
    if !scan.macho_codesign_flags.is_empty() {
        bag.insert(
            "waybill:macho-codesign-flags".to_string(),
            serde_json::json!(scan.macho_codesign_flags),
        );
    }
    if let Some(ref team) = scan.macho_codesign_team_id {
        bag.insert(
            "waybill:macho-codesign-team-id".to_string(),
            serde_json::Value::String(team.clone()),
        );
    }
    // Milestone 098 FR-002 — LC_BUILD_VERSION full record. Emits two
    // properties when the load command is present:
    //   - `waybill:macho-build-version`: structured object with
    //     platform/min_os/sdk
    //   - `waybill:macho-build-tools`: array of {tool, version} pairs
    //     (only when the tools list is non-empty)
    // Omitted entirely (FR-007) when LC_BUILD_VERSION is absent — the
    // milestone-024 `waybill:macho-min-os` flat property continues to
    // emit independently for legacy LC_VERSION_MIN_* binaries.
    if let Some(ref bv) = scan.macho_build_version {
        bag.insert(
            "waybill:macho-build-version".to_string(),
            serde_json::json!({
                "platform": bv.platform,
                "min_os": bv.min_os,
                "sdk": bv.sdk,
            }),
        );
        if !bv.tools.is_empty() {
            let tools_json: Vec<serde_json::Value> = bv
                .tools
                .iter()
                .map(|(tool, version)| serde_json::json!({"tool": tool, "version": version}))
                .collect();
            bag.insert(
                "waybill:macho-build-tools".to_string(),
                serde_json::Value::Array(tools_json),
            );
        }
    }
    bag
}

/// Milestone 028: translate the three PE identity fields on
/// `BinaryScan` into bag entries. Same skip-on-empty contract as the
/// ELF + Mach-O helpers. Bag keys carry the source IMAGE_* field for
/// cross-format identity:
/// - `waybill:pe-pdb-id`    ← IMAGE_DEBUG_DIRECTORY CodeView record
/// - `waybill:pe-machine`   ← IMAGE_FILE_HEADER.Machine
/// - `waybill:pe-subsystem` ← IMAGE_OPTIONAL_HEADER.Subsystem
fn build_pe_identity_annotations(
    scan: &BinaryScan,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut bag = std::collections::BTreeMap::new();
    if let Some(ref id) = scan.pe_pdb_id {
        bag.insert(
            "waybill:pe-pdb-id".to_string(),
            serde_json::Value::String(id.clone()),
        );
    }
    if let Some(ref machine) = scan.pe_machine {
        bag.insert(
            "waybill:pe-machine".to_string(),
            serde_json::Value::String(machine.clone()),
        );
    }
    if let Some(ref subsystem) = scan.pe_subsystem {
        bag.insert(
            "waybill:pe-subsystem".to_string(),
            serde_json::Value::String(subsystem.clone()),
        );
    }
    // Milestone 098 FR-003 — PE linker-version always-emit on
    // parseable PEs. `pe_linker_version` is `Some(...)` whenever
    // the PE parser succeeded (zero-zero → "0.0"); `None` only when
    // parse_pe_identity itself failed, in which case waybill already
    // dropped the binary upstream.
    if let Some(ref lv) = scan.pe_linker_version {
        bag.insert(
            "waybill:pe-linker-version".to_string(),
            serde_json::Value::String(lv.clone()),
        );
    }
    bag
}

/// Convert a parsed `.note.package` payload into a `PackageDbEntry`
/// per FR-024. Vendor derived from `distro` via the milestone-003
/// `rpm_vendor_from_id` map for RPM-family notes.
pub(super) fn note_package_to_entry(
    note: &elf::ElfNotePackage,
    path: &Path,
    os_release_id: Option<&str>,
    os_release_version_id: Option<&str>,
) -> Option<PackageDbEntry> {
    if note.name.is_empty() || note.version.is_empty() {
        return None;
    }
    let mut qualifiers = note
        .architecture
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|a| format!("?arch={a}"))
        .unwrap_or_default();

    // Spec 1707 (#1891): the note names its OS with `os` (UAPI.8), or with
    // the non-standard `distro` when `os` is absent. Otherwise the scan's
    // `/etc/os-release` `ID`, then a per-type default (v6 fix: an unclaimed
    // Fedora binary with no OS in its note was `pkg:rpm/rpm/...`).
    fn present(v: Option<&str>) -> Option<&str> {
        v.map(str::trim).filter(|s| !s.is_empty())
    }
    let note_os = present(note.os.as_deref()).or(present(note.distro.as_deref())).map(str::to_lowercase);
    let os_release_id = present(os_release_id).map(str::to_lowercase);
    let resolve_vendor = |default_fallback: &str, normalise: fn(&str) -> String| -> (String, bool) {
        match (&note_os, &os_release_id) {
            (Some(os), _) => (normalise(os), true),
            (None, Some(id)) => (normalise(id), false),
            (None, None) => (default_fallback.to_string(), false),
        }
    };
    // The `distro=<vendor>-<version>` qualifier. When the note names its OS,
    // the version is its `osVersion`, or the scan's `VERSION_ID` only when
    // the scan's `ID` is the same OS (Q1, Q2). Otherwise, as before, the
    // scan's `VERSION_ID`.
    let note_os_version = present(note.os_version.as_deref());
    let os_release_version_id = present(os_release_version_id);
    let append_distro_qualifier =
        |qualifiers: &mut String, vendor: &str, from_note: bool, normalise: fn(&str) -> String| {
            let version = if from_note {
                note_os_version.or_else(|| {
                    os_release_id.as_deref().map(normalise).filter(|id| id == vendor).and(os_release_version_id)
                })
            } else {
                os_release_version_id
            };
            if let Some(version_id) = version {
                let prefix = if qualifiers.is_empty() { '?' } else { '&' };
                qualifiers.push(prefix);
                qualifiers.push_str("distro=");
                qualifiers.push_str(vendor);
                qualifiers.push('-');
                qualifiers.push_str(version_id);
            }
        };
    fn as_is(id: &str) -> String {
        id.to_string()
    }

    // purl-spec § Character encoding: `+` and other non-allowed chars
    // MUST be percent-encoded in BOTH the name and version segments.
    // The note.{name,version} came out of an ELF `.note.package`
    // section and can carry real-world package coords with `+` (RPMs
    // like `libstdc++`, semver versions like `1.0+build.1`). Route
    // both through the canonical encoder so all five arms below emit
    // spec-conformant PURLs.
    let encoded_name = waybill_common::types::purl::encode_purl_segment(&note.name);
    let encoded_version = waybill_common::types::purl::encode_purl_segment(&note.version);
    let purl_str = match note.note_type.as_str() {
        "rpm" => {
            // rpm_vendor_from_id normalizes `rhel`→`redhat`, `ol`→`oracle`,
            // etc. Same mapping used by rpm.rs for the rpmdb reader, and
            // applied to the scan's `ID` before it is compared.
            let (vendor, from_note) = resolve_vendor("rpm", rpm_vendor_from_id);
            append_distro_qualifier(&mut qualifiers, &vendor, from_note, rpm_vendor_from_id);
            format!("pkg:rpm/{vendor}/{encoded_name}@{encoded_version}{qualifiers}")
        }
        "deb" => {
            let (vendor, from_note) = resolve_vendor("debian", as_is);
            append_distro_qualifier(&mut qualifiers, &vendor, from_note, as_is);
            format!("pkg:deb/{vendor}/{encoded_name}@{encoded_version}{qualifiers}")
        }
        "apk" => {
            let (vendor, from_note) = resolve_vendor("alpine", as_is);
            append_distro_qualifier(&mut qualifiers, &vendor, from_note, as_is);
            format!("pkg:apk/{vendor}/{encoded_name}@{encoded_version}{qualifiers}")
        }
        "alpm" | "pacman" => {
            format!("pkg:alpm/arch/{encoded_name}@{encoded_version}{qualifiers}")
        }
        _ => format!("pkg:generic/{encoded_name}@{encoded_version}"),
    };

    let purl = Purl::new(&purl_str).ok()?;
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: note.name.clone(),
        version: note.version.clone(),
        arch: note.architecture.clone(),
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        shade_relocation: None,
        buildinfo_status: None,
        evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::ElfNotePackage),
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
        extra_annotations: Default::default(),
        binary_role: None,
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {

    /// Spec 1536 FR-008: the measured NumPy shape, and its edges.
    #[test]
    fn auditwheel_hash_is_stripped_only_in_a_libs_directory() {
        let p = |s: &str| std::path::PathBuf::from(s);
        assert_eq!(
            auditwheel_unhashed_name(&p("/w/numpy.libs/libscipy_openblas64_-4b78795a.so")).as_deref(),
            Some("libscipy_openblas64_.so")
        );
        assert_eq!(
            auditwheel_unhashed_name(&p("/w/waybill_fixture_pkg.libs/libfoo-0123abcd.so.1")).as_deref(),
            Some("libfoo.so.1")
        );
        assert_eq!(auditwheel_unhashed_name(&p("/w/waybill_fixture_pkg/libfoo-0123abcd.so.1")), None, "outside *.libs");
        assert_eq!(auditwheel_unhashed_name(&p("/w/.libs/libfoo-0123abcd.so.1")), None, "a bare .libs is not auditwheel's");
        assert_eq!(auditwheel_unhashed_name(&p("/w/x.libs/libfoo-0123abcz.so.1")), None, "not hex");
        assert_eq!(auditwheel_unhashed_name(&p("/w/x.libs/libfoo-0123abc.so.1")), None, "seven digits");
        assert_eq!(auditwheel_unhashed_name(&p("/w/x.libs/libfoo-0123abcd.dylib")), None, "not .so");
        assert_eq!(auditwheel_unhashed_name(&p("/w/x.libs/libfoo.so.1")), None, "no suffix");
    }
    use super::*;

    /// Spec 1707 (#1891): a note with `os_keys` set, as UAPI.8 writes them.
    fn s1707_note(ty: &str, os: Option<&str>, os_version: Option<&str>, distro: Option<&str>) -> elf::ElfNotePackage {
        elf::ElfNotePackage {
            note_type: ty.into(),
            name: "waybill-fixture-libc".into(),
            version: "1.0-1".into(),
            architecture: Some("amd64".into()),
            distro: distro.map(Into::into),
            os_cpe: None,
            os: os.map(Into::into),
            os_version: os_version.map(Into::into),
        }
    }

    fn s1707_purl(note: &elf::ElfNotePackage, id: Option<&str>, version_id: Option<&str>) -> String {
        note_package_to_entry(note, Path::new("/opt/x"), id, version_id).unwrap().purl.as_str().to_string()
    }

    /// data-model.md, note OS resolution, one assertion per row.
    #[test]
    fn s1707_note_os_names_the_namespace_and_the_qualifier() {
        let base = "waybill-fixture-libc@1.0-1?arch=amd64";
        let ubuntu = s1707_note("deb", Some("ubuntu"), None, None);
        // `os` and `osVersion`: both from the note, whatever the scan says.
        let both = s1707_note("deb", Some("ubuntu"), Some("24.04"), None);
        assert_eq!(s1707_purl(&both, None, None), format!("pkg:deb/ubuntu/{base}&distro=ubuntu-24.04"));
        assert_eq!(s1707_purl(&both, Some("debian"), Some("12")), format!("pkg:deb/ubuntu/{base}&distro=ubuntu-24.04"));
        // `os` without `osVersion`: the scan's version only for the same OS.
        assert_eq!(s1707_purl(&ubuntu, None, None), format!("pkg:deb/ubuntu/{base}"));
        assert_eq!(s1707_purl(&ubuntu, Some("debian"), Some("12")), format!("pkg:deb/ubuntu/{base}"));
        assert_eq!(s1707_purl(&ubuntu, Some("ubuntu"), Some("24.04")), format!("pkg:deb/ubuntu/{base}&distro=ubuntu-24.04"));
        assert_eq!(s1707_purl(&ubuntu, Some("ubuntu"), None), format!("pkg:deb/ubuntu/{base}"));
        // `os` outranks `distro`.
        let disagree = s1707_note("deb", Some("ubuntu"), None, Some("debian"));
        assert_eq!(s1707_purl(&disagree, None, None), format!("pkg:deb/ubuntu/{base}"));
        // `distro` alone names the namespace, and its qualifier follows the
        // same rule (Q2).
        let distro = s1707_note("deb", None, None, Some("debian"));
        assert_eq!(s1707_purl(&distro, None, None), format!("pkg:deb/debian/{base}"));
        assert_eq!(s1707_purl(&distro, Some("ubuntu"), Some("24.04")), format!("pkg:deb/debian/{base}"));
        assert_eq!(s1707_purl(&distro, Some("debian"), Some("12")), format!("pkg:deb/debian/{base}&distro=debian-12"));
        // Neither: unchanged, the scan's OS and version.
        let neither = s1707_note("deb", None, None, None);
        assert_eq!(s1707_purl(&neither, None, None), format!("pkg:deb/debian/{base}"));
        assert_eq!(s1707_purl(&neither, Some("ubuntu"), Some("24.04")), format!("pkg:deb/ubuntu/{base}&distro=ubuntu-24.04"));
        // rpm: the scan's `ID` is normalised before it is compared.
        let rhel = s1707_note("rpm", Some("rhel"), None, None);
        assert_eq!(s1707_purl(&rhel, Some("rhel"), Some("9")), format!("pkg:rpm/redhat/{base}&distro=redhat-9"));
        assert_eq!(s1707_purl(&s1707_note("rpm", Some("rhel"), Some("9"), None), None, None), format!("pkg:rpm/redhat/{base}&distro=redhat-9"));
        // apk.
        assert_eq!(s1707_purl(&s1707_note("apk", Some("wolfi"), None, None), None, None), format!("pkg:apk/wolfi/{base}"));
        // alpm and unknown types are not changed by `os`.
        assert_eq!(s1707_purl(&s1707_note("alpm", Some("ubuntu"), None, None), None, None), format!("pkg:alpm/arch/{base}"));
        assert_eq!(s1707_purl(&s1707_note("waybill-fixture-pm", Some("ubuntu"), None, None), None, None), "pkg:generic/waybill-fixture-libc@1.0-1");
    }

    /// Spec Edge Cases: empty values are absent; `os` is trimmed and
    /// lowercased, as `distro` always was.
    #[test]
    fn s1707_note_os_values_are_trimmed_and_empty_is_absent() {
        let base = "waybill-fixture-libc@1.0-1?arch=amd64";
        let empty_os = s1707_note("deb", Some(""), Some("24.04"), Some("debian"));
        assert_eq!(s1707_purl(&empty_os, None, None), format!("pkg:deb/debian/{base}&distro=debian-24.04"));
        let empty_version = s1707_note("deb", Some("ubuntu"), Some(" "), None);
        assert_eq!(s1707_purl(&empty_version, Some("ubuntu"), Some("24.04")), format!("pkg:deb/ubuntu/{base}&distro=ubuntu-24.04"));
        let spaced = s1707_note("deb", Some(" Ubuntu "), None, None);
        assert_eq!(s1707_purl(&spaced, Some("ubuntu"), Some("24.04")), format!("pkg:deb/ubuntu/{base}&distro=ubuntu-24.04"));
    }

    #[test]
    fn note_package_rpm_produces_canonical_purl() {
        let note = elf::ElfNotePackage {
            note_type: "rpm".into(),
            name: "curl".into(),
            version: "8.2.1".into(),
            architecture: Some("x86_64".into()),
            distro: Some("fedora".into()),
            os_cpe: None,
            os: None,
            os_version: None,
        };
        let entry =
            note_package_to_entry(&note, Path::new("/opt/curl"), None, None).unwrap();
        assert_eq!(
            entry.purl.as_str(),
            "pkg:rpm/fedora/curl@8.2.1?arch=x86_64"
        );
        assert_eq!(entry.evidence_kind, Some(waybill_common::types::vocab::EvidenceKind::ElfNotePackage));
        assert_eq!(entry.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
    }

    #[test]
    fn note_package_rpm_uses_os_release_namespace_when_note_distro_absent() {
        // Conformance bug 1 fix: when the ELF note has no distro field
        // but the scan's /etc/os-release ID is known, use the os-release
        // ID instead of the bare "rpm" fallback. Fixes Fedora ghosts
        // emitting pkg:rpm/rpm/<name>.
        let note = elf::ElfNotePackage {
            note_type: "rpm".into(),
            name: "ModemManager".into(),
            version: "1.22.0-3.fc40".into(),
            architecture: Some("aarch64".into()),
            distro: None,
            os_cpe: None,
            os: None,
            os_version: None,
        };
        let entry = note_package_to_entry(
            &note,
            Path::new("/usr/libexec/mm-plugin-broadband"),
            Some("fedora"),
            Some("40"),
        )
        .unwrap();
        assert_eq!(
            entry.purl.as_str(),
            "pkg:rpm/fedora/ModemManager@1.22.0-3.fc40?arch=aarch64&distro=fedora-40"
        );
    }

    #[test]
    fn note_package_rpm_prefers_note_distro_over_os_release() {
        // Precedence: ELF note's own `distro` wins over os-release ID.
        let note = elf::ElfNotePackage {
            note_type: "rpm".into(),
            name: "curl".into(),
            version: "8.2.1".into(),
            architecture: Some("x86_64".into()),
            distro: Some("rocky".into()),
            os_cpe: None,
            os: None,
            os_version: None,
        };
        // Note says rocky, os-release (hypothetically wrong) says fedora.
        // rocky wins; rpm_vendor_from_id keeps rocky→rocky. Fedora's
        // VERSION_ID is not Rocky's version, so no distro qualifier is
        // appended (spec 1707, Q2; it was `distro=rocky-9`).
        let entry = note_package_to_entry(
            &note,
            Path::new("/usr/bin/curl"),
            Some("fedora"),
            Some("9"),
        )
        .unwrap();
        assert_eq!(
            entry.purl.as_str(),
            "pkg:rpm/rocky/curl@8.2.1?arch=x86_64"
        );
    }

    #[test]
    fn note_package_rpm_percent_encodes_plus_in_name() {
        let note = elf::ElfNotePackage {
            note_type: "rpm".into(),
            name: "libstdc++".into(),
            version: "14.2.1-3.fc40".into(),
            architecture: Some("aarch64".into()),
            distro: Some("fedora".into()),
            os_cpe: None,
            os: None,
            os_version: None,
        };
        let entry = note_package_to_entry(
            &note,
            Path::new("/usr/lib64/libstdc++.so.6"),
            Some("fedora"),
            Some("40"),
        )
        .unwrap();
        let purl = entry.purl.as_str();
        assert!(
            purl.contains("/libstdc%2B%2B@"),
            "expected percent-encoded `++` in ELF-note PURL; got {purl}",
        );
        assert!(
            !purl.contains("libstdc++"),
            "literal `++` must not appear; got {purl}",
        );
    }

    #[test]
    fn note_package_rpm_percent_encodes_mid_name_plus() {
        let note = elf::ElfNotePackage {
            note_type: "rpm".into(),
            name: "perl-Text-Tabs+Wrap".into(),
            version: "2024.001-1.fc40".into(),
            architecture: Some("noarch".into()),
            distro: Some("fedora".into()),
            os_cpe: None,
            os: None,
            os_version: None,
        };
        let entry = note_package_to_entry(
            &note,
            Path::new("/usr/share/perl5/Text/Tabs.pm"),
            Some("fedora"),
            Some("40"),
        )
        .unwrap();
        assert!(
            entry.purl.as_str().contains("/perl-Text-Tabs%2BWrap@"),
            "mid-name `+` must percent-encode; got {}",
            entry.purl.as_str()
        );
    }

    #[test]
    fn note_package_rpm_falls_back_to_rpm_when_no_context() {
        // Final fallback: no note distro, no os-release. Emits the
        // original bare "rpm" namespace. In practice this should never
        // happen on a real scan (os-release is read first), but the
        // defensive default preserves PURL validity.
        let note = elf::ElfNotePackage {
            note_type: "rpm".into(),
            name: "foo".into(),
            version: "1.0".into(),
            architecture: None,
            distro: None,
            os_cpe: None,
            os: None,
            os_version: None,
        };
        let entry =
            note_package_to_entry(&note, Path::new("/bin/foo"), None, None).unwrap();
        assert_eq!(entry.purl.as_str(), "pkg:rpm/rpm/foo@1.0");
    }

    #[test]
    fn note_package_alpm_uses_arch_namespace() {
        let note = elf::ElfNotePackage {
            note_type: "alpm".into(),
            name: "bash".into(),
            version: "5.2.015-1".into(),
            architecture: Some("x86_64".into()),
            distro: Some("Arch Linux".into()),
            os_cpe: None,
            os: None,
            os_version: None,
        };
        let entry = note_package_to_entry(
            &note,
            Path::new("/usr/bin/bash"),
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            entry.purl.as_str(),
            "pkg:alpm/arch/bash@5.2.015-1?arch=x86_64"
        );
    }

    #[test]
    fn note_package_deb_falls_back_to_debian_vendor() {
        let note = elf::ElfNotePackage {
            note_type: "deb".into(),
            name: "vim".into(),
            version: "9.0.0".into(),
            architecture: Some("amd64".into()),
            distro: None,
            os_cpe: None,
            os: None,
            os_version: None,
        };
        // No os-release context either → "debian" fallback.
        let entry = note_package_to_entry(
            &note,
            Path::new("/usr/bin/vim"),
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            entry.purl.as_str(),
            "pkg:deb/debian/vim@9.0.0?arch=amd64"
        );
    }

    #[test]
    fn note_package_deb_uses_os_release_namespace_for_ubuntu() {
        // Ubuntu image: ELF note lacks distro, os-release says ubuntu.
        let note = elf::ElfNotePackage {
            note_type: "deb".into(),
            name: "openssh-server".into(),
            version: "1:9.6p1-3ubuntu13".into(),
            architecture: Some("amd64".into()),
            distro: None,
            os_cpe: None,
            os: None,
            os_version: None,
        };
        let entry = note_package_to_entry(
            &note,
            Path::new("/usr/sbin/sshd"),
            Some("ubuntu"),
            Some("24.04"),
        )
        .unwrap();
        assert_eq!(
            entry.purl.as_str(),
            "pkg:deb/ubuntu/openssh-server@1:9.6p1-3ubuntu13?arch=amd64&distro=ubuntu-24.04"
        );
    }

    #[test]
    fn note_package_unknown_type_becomes_generic() {
        let note = elf::ElfNotePackage {
            note_type: "xbps".into(),
            name: "foo".into(),
            version: "1.0".into(),
            architecture: None,
            distro: None,
            os_cpe: None,
            os: None,
            os_version: None,
        };
        let entry =
            note_package_to_entry(&note, Path::new("/bin/foo"), None, None).unwrap();
        assert_eq!(entry.purl.as_str(), "pkg:generic/foo@1.0");
    }

    fn fake_binary_scan() -> BinaryScan {
        BinaryScan {
            binary_class: waybill_common::types::vocab::BinaryClass::Elf,
            imports: Vec::new(),
            has_dynamic: false,
            stripped: false,
            note_package: None,
            build_id: None,
            runpath: Vec::new(),
            debuglink: None,
            soname: None,
            macho_uuid: None,
            macho_rpath: Vec::new(),
            macho_min_os: None,
            macho_codesign_identifier: None,
            macho_codesign_flags: Vec::new(),
            macho_codesign_team_id: None,
            pe_pdb_id: None,
            pe_machine: None,
            pe_subsystem: None,
            cargo_auditable: None,
            string_region: Vec::new(),
            packer: None,
            symbol_names: Vec::new(),
            defined_symbols: Vec::new(),
            anchor_symbols: Vec::new(),
            runner_imports: Vec::new(),
            runner_defined: Vec::new(),
            elf_type: None,
            device: None,
            embedded_device: None,
            comment_stamps: Vec::new(),
            macho_build_version: None,
            pe_linker_version: None,
            binary_role: waybill_common::resolution::BinaryRole::Application,
        }
    }

    #[test]
    fn make_file_level_component_sets_detected_go_when_flag_set() {
        // G1 wiring: `make_file_level_component` receives
        // `detected_go = true` when the caller's `go_in_linux`
        // check fires. The emitted PackageDbEntry carries
        // `detected_go = Some(true)` so the CDX emitter surfaces
        // `waybill:detected-go = true` on the file-level
        // component, cross-linking it with the sibling
        // `pkg:golang/.../module@version` entries from
        // `go_binary.rs`.
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("goapp");
        std::fs::write(&path, b"dummy-bytes").unwrap();
        let scan = fake_binary_scan();
        let entry =
            make_file_level_component(&path, b"dummy-bytes", &scan, true);
        assert_eq!(entry.name, "goapp");
        assert_eq!(entry.detected_go, Some(true));
        assert_eq!(entry.binary_class, Some(waybill_common::types::vocab::BinaryClass::Elf));
        assert!(
            entry.purl.as_str().starts_with("pkg:generic/goapp"),
            "expected pkg:generic/goapp PURL: {}",
            entry.purl.as_str(),
        );
    }

    #[test]
    fn make_file_level_component_leaves_detected_go_none_for_non_go() {
        // Regression guard: non-Go file-level entries (plain ELF,
        // Mach-O binaries without BuildInfo) keep `detected_go =
        // None` so the CDX property is only emitted when the
        // cross-link is real.
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("plain-tool");
        std::fs::write(&path, b"plain-bytes").unwrap();
        let scan = fake_binary_scan();
        let entry =
            make_file_level_component(&path, b"plain-bytes", &scan, false);
        assert_eq!(entry.detected_go, None);
    }

    /// Milestone 023: when BinaryScan carries all three ELF identity
    /// fields, the bag picks up exactly three entries with the
    /// expected key-value shapes.
    #[test]
    fn make_file_level_component_populates_bag_with_all_three_elf_signals() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("with-all");
        std::fs::write(&path, b"sample").unwrap();

        let mut scan = fake_binary_scan();
        scan.build_id = Some("deadbeef".repeat(5));
        scan.runpath = vec!["$ORIGIN/../lib".to_string(), "/opt/vendor/lib".to_string()];
        scan.debuglink = Some(elf::DebuglinkEntry {
            file: "with-all.debug".to_string(),
            crc32: 0xdeadbeef,
        });

        let entry = make_file_level_component(&path, b"sample", &scan, false);
        assert_eq!(entry.extra_annotations.len(), 3);
        assert_eq!(
            entry.extra_annotations.get("waybill:elf-build-id"),
            Some(&serde_json::Value::String("deadbeef".repeat(5))),
        );
        assert_eq!(
            entry.extra_annotations.get("waybill:elf-runpath"),
            Some(&serde_json::json!([
                "$ORIGIN/../lib",
                "/opt/vendor/lib"
            ])),
        );
        assert_eq!(
            entry.extra_annotations.get("waybill:elf-debuglink"),
            Some(&serde_json::json!({
                "file": "with-all.debug",
                "crc32": "deadbeef",
            })),
        );
    }

    /// When BinaryScan carries no ELF identity fields, the bag is
    /// empty — no `waybill:elf-*` annotations slip through.
    #[test]
    fn make_file_level_component_empty_bag_when_elf_signals_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("plain");
        std::fs::write(&path, b"plain").unwrap();

        let scan = fake_binary_scan(); // all three fields default-empty
        let entry = make_file_level_component(&path, b"plain", &scan, false);
        assert!(entry.extra_annotations.is_empty());
    }

    /// Mixed case: only build-id present. The bag emits only the
    /// build-id key — no empty runpath array, no empty debuglink.
    #[test]
    fn make_file_level_component_bag_skips_unpopulated_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("with-build-id-only");
        std::fs::write(&path, b"only-build-id").unwrap();

        let mut scan = fake_binary_scan();
        scan.build_id = Some("c0ffee".to_string());
        // runpath stays empty; debuglink stays None.

        let entry = make_file_level_component(&path, b"only-build-id", &scan, false);
        assert_eq!(entry.extra_annotations.len(), 1);
        assert_eq!(
            entry.extra_annotations.get("waybill:elf-build-id"),
            Some(&serde_json::Value::String("c0ffee".to_string())),
        );
        assert!(!entry.extra_annotations.contains_key("waybill:elf-runpath"));
        assert!(!entry.extra_annotations.contains_key("waybill:elf-debuglink"));
    }

    /// Milestone 028: a fully-populated PE BinaryScan emits all three
    /// PE bag keys with the expected values.
    #[test]
    fn make_file_level_component_populates_bag_with_all_three_pe_signals() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sample.exe");
        std::fs::write(&path, b"sample").unwrap();

        let mut scan = fake_binary_scan();
        scan.binary_class = waybill_common::types::vocab::BinaryClass::Pe;
        scan.pe_pdb_id = Some("0123456789abcdeffedcba9876543210:7".to_string());
        scan.pe_machine = Some("amd64".to_string());
        scan.pe_subsystem = Some("console".to_string());

        let entry = make_file_level_component(&path, b"sample", &scan, false);
        assert_eq!(entry.extra_annotations.len(), 3);
        assert_eq!(
            entry.extra_annotations.get("waybill:pe-pdb-id"),
            Some(&serde_json::Value::String(
                "0123456789abcdeffedcba9876543210:7".to_string(),
            )),
        );
        assert_eq!(
            entry.extra_annotations.get("waybill:pe-machine"),
            Some(&serde_json::Value::String("amd64".to_string())),
        );
        assert_eq!(
            entry.extra_annotations.get("waybill:pe-subsystem"),
            Some(&serde_json::Value::String("console".to_string())),
        );
    }

    /// Milestone 028: a partially-populated PE BinaryScan (e.g. a
    /// stripped exe with no CodeView record but valid machine +
    /// subsystem) emits only the populated bag keys.
    #[test]
    fn make_file_level_component_pe_bag_skips_unpopulated_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("stripped.exe");
        std::fs::write(&path, b"stripped").unwrap();

        let mut scan = fake_binary_scan();
        scan.binary_class = waybill_common::types::vocab::BinaryClass::Pe;
        // pe_pdb_id stays None (stripped binary).
        scan.pe_machine = Some("arm64".to_string());
        scan.pe_subsystem = Some("efi-application".to_string());

        let entry = make_file_level_component(&path, b"stripped", &scan, false);
        assert_eq!(entry.extra_annotations.len(), 2);
        assert!(!entry.extra_annotations.contains_key("waybill:pe-pdb-id"));
        assert_eq!(
            entry.extra_annotations.get("waybill:pe-machine"),
            Some(&serde_json::Value::String("arm64".to_string())),
        );
        assert_eq!(
            entry.extra_annotations.get("waybill:pe-subsystem"),
            Some(&serde_json::Value::String("efi-application".to_string())),
        );
    }

    /// Milestone 029: a populated cargo-auditable manifest emits the
    /// `waybill:detected-cargo-auditable = true` cross-link annotation
    /// on the file-level component.
    #[test]
    fn make_file_level_component_emits_detected_cargo_auditable_when_manifest_present() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("rust-binary");
        std::fs::write(&path, b"sample").unwrap();

        let mut scan = fake_binary_scan();
        scan.cargo_auditable =
            Some(cargo_auditable::CargoAuditableManifest { packages: Vec::new() });

        let entry = make_file_level_component(&path, b"sample", &scan, false);
        assert_eq!(
            entry.extra_annotations.get("waybill:detected-cargo-auditable"),
            Some(&serde_json::Value::Bool(true)),
        );
    }

    /// Milestone 029: when no manifest is present, the cross-link
    /// annotation does NOT emit (no false-true).
    #[test]
    fn make_file_level_component_omits_detected_cargo_auditable_when_manifest_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("not-rust-binary");
        std::fs::write(&path, b"plain").unwrap();

        let scan = fake_binary_scan(); // cargo_auditable = None

        let entry = make_file_level_component(&path, b"plain", &scan, false);
        assert!(!entry
            .extra_annotations
            .contains_key("waybill:detected-cargo-auditable"));
    }

    /// Milestone 029: a 3-crate manifest emits 3 per-crate
    /// PackageDbEntry components with the expected fields, sorted
    /// deterministically by `(name, version, source)` triple.
    #[test]
    fn cargo_auditable_packages_to_entries_emits_per_crate_components() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("rust-binary");
        std::fs::write(&path, b"sample").unwrap();

        let manifest = cargo_auditable::CargoAuditableManifest {
            packages: vec![
                cargo_auditable::CargoAuditablePackage {
                    name: "myapp".to_string(),
                    version: "1.2.3".to_string(),
                    source: "local".to_string(),
                    kind: Some("runtime".to_string()),
                    dependencies: vec![1, 2],
                    root: true,
                },
                cargo_auditable::CargoAuditablePackage {
                    name: "serde".to_string(),
                    version: "1.0.193".to_string(),
                    source: "registry".to_string(),
                    kind: Some("runtime".to_string()),
                    dependencies: Vec::new(),
                    root: false,
                },
                cargo_auditable::CargoAuditablePackage {
                    name: "tokio".to_string(),
                    version: "1.35.1".to_string(),
                    source: "registry".to_string(),
                    kind: Some("runtime".to_string()),
                    dependencies: Vec::new(),
                    root: false,
                },
            ],
        };

        let file_level_purl = waybill_common::types::purl::Purl::new(
            "pkg:generic/rust-binary?file-sha256=deadbeef",
        )
        .unwrap();

        let entries =
            cargo_auditable_packages_to_entries(&manifest, &file_level_purl, &path);

        assert_eq!(entries.len(), 3);
        // Sorted by (name, version, source) → myapp, serde, tokio.
        assert_eq!(entries[0].name, "myapp");
        assert_eq!(entries[1].name, "serde");
        assert_eq!(entries[2].name, "tokio");

        // myapp is `local`-sourced → ?source=local qualifier on PURL.
        assert_eq!(
            entries[0].purl.as_str(),
            "pkg:cargo/myapp@1.2.3?source=local"
        );
        // serde + tokio are `registry`-sourced → no qualifier.
        assert_eq!(entries[1].purl.as_str(), "pkg:cargo/serde@1.0.193");
        assert_eq!(entries[2].purl.as_str(), "pkg:cargo/tokio@1.35.1");

        // Every entry shares the contracted evidence-kind + confidence.
        for e in &entries {
            assert_eq!(e.evidence_kind, Some(waybill_common::types::vocab::EvidenceKind::CargoAuditable));
            assert_eq!(e.confidence, Some(waybill_common::types::vocab::Confidence::High));
            assert_eq!(
                e.parent_purl.as_deref(),
                Some("pkg:generic/rust-binary?file-sha256=deadbeef"),
            );
        }

        // myapp's `dependencies: [1, 2]` resolves to the serde+tokio
        // PURLs in sorted order.
        assert_eq!(
            entries[0].depends,
            vec![
                "pkg:cargo/serde@1.0.193".to_string(),
                "pkg:cargo/tokio@1.35.1".to_string()
            ]
        );

        // myapp carries the `waybill:cargo-auditable-source = "local"`
        // annotation (non-registry sources surface). Runtime kind is
        // suppressed (the implied default).
        assert_eq!(
            entries[0]
                .extra_annotations
                .get("waybill:cargo-auditable-source"),
            Some(&serde_json::Value::String("local".to_string())),
        );
        assert!(!entries[0]
            .extra_annotations
            .contains_key("waybill:cargo-auditable-kind"));
    }

    // ============================================================
    // Milestone 131 US3 — parse_cargo_auditable_git_source.
    // ============================================================

    #[test]
    fn parse_git_source_strips_prefix_and_rev_fragment() {
        let out = parse_cargo_auditable_git_source(
            "git+https://github.com/serde-rs/serde.git#a1b2c3d4e5f6",
        );
        assert_eq!(out, Some("https://github.com/serde-rs/serde".to_string()));
    }

    #[test]
    fn parse_git_source_strips_dotgit_when_no_fragment() {
        let out =
            parse_cargo_auditable_git_source("git+https://github.com/serde-rs/serde.git");
        assert_eq!(out, Some("https://github.com/serde-rs/serde".to_string()));
    }

    #[test]
    fn parse_git_source_passes_through_url_without_dotgit() {
        let out = parse_cargo_auditable_git_source("git+https://gitlab.com/foo/bar");
        assert_eq!(out, Some("https://gitlab.com/foo/bar".to_string()));
    }

    #[test]
    fn parse_git_source_handles_http_not_only_https() {
        let out = parse_cargo_auditable_git_source("git+http://internal.example/foo.git");
        assert_eq!(out, Some("http://internal.example/foo".to_string()));
    }

    #[test]
    fn parse_git_source_returns_none_for_registry() {
        assert!(parse_cargo_auditable_git_source("registry").is_none());
    }

    #[test]
    fn parse_git_source_returns_none_for_local() {
        assert!(parse_cargo_auditable_git_source("local").is_none());
    }

    #[test]
    fn parse_git_source_returns_none_for_unknown() {
        assert!(parse_cargo_auditable_git_source("unknown").is_none());
    }

    #[test]
    fn parse_git_source_returns_none_for_non_http_scheme() {
        // `git+ssh://...` not supported (rare, requires keypair anyway).
        assert!(parse_cargo_auditable_git_source("git+ssh://git@github.com/foo/bar.git").is_none());
    }

    #[test]
    fn cargo_auditable_packages_to_entries_emits_vcs_url_for_git_source() {
        use super::cargo_auditable::{CargoAuditableManifest, CargoAuditablePackage};
        let manifest = CargoAuditableManifest {
            packages: vec![CargoAuditablePackage {
                name: "mycrate".to_string(),
                version: "0.1.0".to_string(),
                source: "git+https://github.com/example/mycrate.git#abc123".to_string(),
                kind: Some("runtime".to_string()),
                dependencies: vec![],
                root: false,
            }],
        };
        let file_level_purl = waybill_common::types::purl::Purl::new(
            "pkg:generic/binary?file-sha256=deadbeef",
        )
        .unwrap();
        let path = std::path::PathBuf::from("/bin/binary");
        let entries =
            cargo_auditable_packages_to_entries(&manifest, &file_level_purl, &path);
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0]
                .extra_annotations
                .get("waybill:cargo-vcs-source-url")
                .and_then(|v| v.as_str()),
            Some("https://github.com/example/mycrate"),
        );
    }

    /// Spec 1640 D-18 (#1647): a cargo-auditable git source with userinfo
    /// reaches neither the raw source annotation nor the VCS URL.
    #[test]
    fn s1640_a_credentialled_git_source_is_stripped() {
        use super::cargo_auditable::{CargoAuditableManifest, CargoAuditablePackage};
        let manifest = CargoAuditableManifest {
            packages: vec![CargoAuditablePackage {
                name: "waybill-fixture-crate".to_string(),
                version: "0.1.0".to_string(),
                source: "git+https://wbfxuser:wbfxtoken7c41@git.example/org/waybill-fixture-crate.git#abc123".to_string(),
                kind: Some("runtime".to_string()),
                dependencies: vec![],
                root: false,
            }],
        };
        let purl = waybill_common::types::purl::Purl::new("pkg:generic/binary?file-sha256=deadbeef").unwrap();
        let entries = cargo_auditable_packages_to_entries(&manifest, &purl, &std::path::PathBuf::from("/bin/binary"));
        let ann = |k: &str| entries[0].extra_annotations.get(k).and_then(|v| v.as_str()).map(str::to_string);
        assert_eq!(ann("waybill:cargo-vcs-source-url").as_deref(), Some("https://git.example/org/waybill-fixture-crate"));
        assert_eq!(
            ann("waybill:cargo-auditable-source").as_deref(),
            Some("git+https://git.example/org/waybill-fixture-crate.git#abc123")
        );
        let all = serde_json::to_string(&entries[0].extra_annotations).unwrap();
        assert!(!all.contains("wbfxuser") && !all.contains("wbfxtoken7c41"), "{all}");
    }

    /// Spec 1639 F-1 (FR-007): a symbol-fingerprint collision is C242,
    /// `waybill:fingerprint-also-matched`, sorted; never C56.
    #[test]
    fn s1639_a_fingerprint_collision_is_c242_not_c56() {
        let m = super::symbol_fingerprint::SymbolFingerprintMatch {
            library: "waybill-fixture-ssl".to_string(),
            matched_count: 10,
            total_count: 10,
            target_purl: "pkg:generic/waybill-fixture-ssl".to_string(),
            corpus_sha_annotation: None,
            also_matched: vec!["waybill-fixture-tls".to_string(), "waybill-fixture-crypto".to_string()],
        };
        let e = super::symbol_match_to_entry(&m, std::path::Path::new("/usr/lib/libwaybill-fixture.so")).unwrap();
        assert_eq!(
            e.extra_annotations["waybill:fingerprint-also-matched"],
            serde_json::json!(["waybill-fixture-crypto", "waybill-fixture-tls"])
        );
        assert!(!e.extra_annotations.contains_key("waybill:also-detected-via"), "{:?}", e.extra_annotations);
    }
}
