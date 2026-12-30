//! Milestone 224: coursier lockfile TOML parser + Entry → PackageDbEntry mapping.
//!
//! Coursier lockfiles produced by `pants generate-lockfiles` under
//! `3rdparty/jvm/*.lock`. Schema shape verified empirically 2026-08-01
//! against `github.com/pantsbuild/example-jvm @ main`. See
//! `specs/224-pants-coursier-jvm/research.md` §R1.
//!
//! The header block up to `# --- END PANTS LOCKFILE METADATA` is a
//! JSON document embedded in TOML comments (`# ` prefix per line). The
//! FR-011 discriminator is the literal `# --- BEGIN PANTS LOCKFILE METADATA`
//! substring; its absence identifies a standalone coursier lockfile
//! (not Pants-generated) and triggers an INFO-level skip (not WARN).
//!
//! Full fail-open behavior boundaries at
//! `specs/224-pants-coursier-jvm/contracts/coursier-lockfile-schema.md`
//! §"Fail-open behavior boundaries".

use std::path::Path;

use serde::Deserialize;
use serde_json::json;
use waybill_common::types::hash::ContentHash;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use super::coordinate::parse_coord_string;
use super::resolve_classifier::classify_resolve_with_source;
use waybill_catalog::entry::PackageDbEntry;

/// Reason a candidate lockfile was skipped without producing entries.
/// The orchestrator tallies each variant into the FR-010 log's
/// corresponding counter (`lockfiles_skipped_non_pants` for
/// [`SkipReason::NotPants`], `lockfiles_skipped_corrupt` for the
/// other two).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SkipReason {
    #[error("not a Pants-generated coursier lockfile; skipping")]
    NotPants,
    #[error("Pants metadata invalid: {0}")]
    MetadataInvalid(String),
    #[error("TOML body parse error: {0}")]
    TomlParseError(String),
}

/// Top-level coursier lockfile shape (post header-strip).
#[derive(Debug, Deserialize)]
pub struct CoursierLockfile {
    /// Zero or more locked distributions. May be empty for a
    /// partially-generated lockfile (INFO, not WARN).
    #[serde(default)]
    pub entries: Vec<Entry>,
    /// Milestone 1064 (#924, research R3): the header's
    /// `generated_with_requirements`, the resolve's declared top-level
    /// requirements. Not part of the TOML body; filled in by [`parse`].
    #[serde(skip)]
    pub generated_with_requirements: Vec<String>,
}

impl CoursierLockfile {
    /// The declared top-level requirements as `group:artifact`, the form
    /// coursier `depends` use and the name index resolves (#1103). An entry
    /// reads `group:artifact:version,url=…,jar=…`; anything without both a
    /// group and an artifact is skipped. Sorted and deduplicated.
    pub fn top_level_coordinates(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .generated_with_requirements
            .iter()
            .filter_map(|req| {
                let coord = req.split(',').next()?.trim();
                let mut parts = coord.split(':');
                let group = parts.next()?.trim();
                let artifact = parts.next()?.trim();
                (!group.is_empty() && !artifact.is_empty())
                    .then(|| format!("{group}:{artifact}"))
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

/// One locked distribution. Maps 1:1 to an emitted `PackageDbEntry`
/// in the happy path.
///
/// The `directDependencies` field is NOT modeled on this struct.
/// Real-world coursier lockfiles emit it in multiple shapes (empty
/// array, string array, coord-table array); serde's default field-
/// tolerance silently ignores the field at whatever shape upstream
/// chooses. See issue #756 for the historical context — the field
/// was previously typed `Vec<String>` and rejected the coord-table
/// shape, which is the shape recent `pants generate-lockfiles`
/// versions produce by default. The parsed value was never consumed
/// downstream, so the field was removed rather than complicated.
///
/// The `dependencies` field DOES need to be modeled because it feeds
/// the dep-graph edges. Real-world lockfiles emit it in either the
/// legacy string form (`"group:artifact:version"`) or the coord-table
/// form (`[[entries.dependencies]] { group, artifact, version }`); the
/// `DependencyRef` enum accepts both.
#[derive(Debug, Deserialize)]
pub struct Entry {
    /// Transitive resolved deps. This is the ground truth for the
    /// dependency graph. Each element is either a legacy
    /// `"group:artifact:version"` string or a coord-table entry.
    #[serde(default)]
    pub dependencies: Vec<DependencyRef>,
    /// The artifact filename (e.g., `"guava-31.0.1-jre.jar"`). Recorded
    /// on the parsed struct for future diagnostic use; v1 does NOT
    /// emit this into the SBOM per data-model.md §"Decision on
    /// waybill:file-name".
    #[serde(default)]
    pub file_name: Option<String>,
    /// The Maven coordinate triple + optional classifier + packaging.
    pub coord: EntryCoord,
    /// Optional artifact hash. Absent when the artifact was resolved
    /// but not downloaded (rare — some `url=not_provided` scenarios).
    #[serde(default)]
    pub file_digest: Option<EntryFileDigest>,
}

/// A single element inside `Entry.dependencies`. Real coursier lockfiles
/// emit dep references in either of two shapes; this enum tolerates both.
/// See issue #756 discovery: the coord-table shape was previously rejected
/// with a whole-lockfile skip.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum DependencyRef {
    /// Legacy string form: `"group:artifact:version"`. Parsed further at
    /// emission time via `parse_coord_string`.
    String(String),
    /// Coord-table form: `[[entries.dependencies]] { group, artifact, version }`.
    /// Fields beyond group/artifact/version (packaging, classifier) may be
    /// present in the TOML but are not needed for edge extraction; serde
    /// silently accepts extra fields.
    CoordTable {
        group: String,
        artifact: String,
        #[serde(default)]
        #[allow(dead_code)]
        version: Option<String>,
    },
}

/// Maven coordinate + optional qualifiers.
#[derive(Debug, Deserialize)]
pub struct EntryCoord {
    pub group: String,
    pub artifact: String,
    pub version: String,
    /// `"jar"` (Maven default), `"war"`, `"pom"`, `"aar"` (Android), etc.
    /// Emitted as PURL `?type=<value>` qualifier when non-`jar`.
    #[serde(default)]
    pub packaging: Option<String>,
    /// Optional Maven classifier (`"sources"`, `"javadoc"`, platform tags
    /// like `"linux-x86_64"`). Emitted as PURL `?classifier=<value>`
    /// qualifier when present + non-empty.
    #[serde(default)]
    pub classifier: Option<String>,
    /// Optional fetch URL. When present + non-empty, emitted as
    /// `waybill:source-url` annotation (reuses m223 C144 catalog row).
    #[serde(default)]
    pub url: Option<String>,
}

/// sha256 fingerprint (+ optional serialized byte length).
#[derive(Debug, Deserialize)]
pub struct EntryFileDigest {
    /// Hex-encoded sha256. Recorded as `ContentHash::sha256` on the
    /// PackageDbEntry.
    pub fingerprint: String,
    /// Byte length of the serialized artifact. Kept on the struct for
    /// future diagnostic use; v1 does NOT emit this into the SBOM.
    #[serde(default)]
    pub serialized_bytes_length: Option<u64>,
}

/// Pants header metadata JSON (embedded inside the `# ` comment block
/// above the TOML body). Only `version` gates further parsing.
#[derive(Debug, Deserialize)]
pub struct PantsMetadata {
    /// Metadata schema version. Only `1` is supported; other values
    /// trigger WARN + skip of the whole lockfile.
    pub version: u32,
    /// Original coordinate strings the operator passed to
    /// `pants generate-lockfiles`: the resolve's declared top-level
    /// requirements (m1064, carried onto [`CoursierLockfile`]).
    #[serde(default)]
    pub generated_with_requirements: Vec<String>,
}

/// FR-011 discriminator: the literal Pants header substring.
const PANTS_HEADER_BEGIN: &str = "# --- BEGIN PANTS LOCKFILE METADATA";
const PANTS_HEADER_END: &str = "# --- END PANTS LOCKFILE METADATA";

/// Return true iff the line begins the Pants metadata header block.
/// Tight prefix-match on the trimmed line: prevents false positives
/// from documentation comments that mention the marker inline.
fn is_header_begin(line: &str) -> bool {
    line.trim_start().starts_with(PANTS_HEADER_BEGIN)
}

/// Return true iff the line ends the Pants metadata header block.
fn is_header_end(line: &str) -> bool {
    line.trim_start().starts_with(PANTS_HEADER_END)
}

/// Parse a coursier lockfile per contracts/coursier-lockfile-schema.md
/// §"Fail-open behavior boundaries":
///
/// 1. Absent Pants header → `Err(SkipReason::NotPants)` (INFO at caller).
/// 2. Header present but embedded metadata JSON invalid or
///    `version != 1` → `Err(SkipReason::MetadataInvalid)` (WARN).
/// 3. Header valid, but TOML body malformed → `Err(SkipReason::TomlParseError)` (WARN).
///
/// The caller is responsible for adding path context to any log line.
pub fn parse(bytes: &[u8]) -> Result<CoursierLockfile, SkipReason> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| SkipReason::TomlParseError(format!("invalid UTF-8: {e}")))?;

    if !text.lines().any(is_header_begin) {
        return Err(SkipReason::NotPants);
    }

    // Extract lines between BEGIN and END; strip the leading `# `
    // from each; concatenate to form the metadata JSON blob.
    let mut in_block = false;
    let mut json_lines: Vec<&str> = Vec::new();
    for line in text.lines() {
        if is_header_begin(line) {
            in_block = true;
            continue;
        }
        if is_header_end(line) {
            in_block = false;
            continue;
        }
        if in_block {
            let stripped = line
                .strip_prefix("# ")
                .or_else(|| line.strip_prefix("#"))
                .unwrap_or(line);
            json_lines.push(stripped);
        }
    }
    let json_blob = json_lines.join("\n");
    let metadata: PantsMetadata = serde_json::from_str(&json_blob).map_err(|e| {
        SkipReason::MetadataInvalid(format!("metadata JSON parse: {e}"))
    })?;
    if metadata.version != 1 {
        return Err(SkipReason::MetadataInvalid(format!(
            "unsupported metadata version {} (expected 1)",
            metadata.version,
        )));
    }
    // Strip the header comment block from the TOML body. The header
    // spans a contiguous run of `# `-prefixed lines that includes
    // BEGIN and END markers; everything BEFORE the first BEGIN marker
    // and everything AFTER the END marker is TOML body. Some Pants
    // versions also emit a plain comment banner (e.g., "This lockfile
    // was autogenerated...") that is safe to keep — TOML ignores it.
    let body = strip_pants_header(text);

    let mut lock: CoursierLockfile = toml::from_str(&body)
        .map_err(|e| SkipReason::TomlParseError(format!("{e}")))?;
    lock.generated_with_requirements = metadata.generated_with_requirements;
    Ok(lock)
}

/// Strip the `# --- BEGIN ... END ---` block plus its inner `#`-lines
/// out of the input, leaving TOML body content intact.
fn strip_pants_header(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_block = false;
    for line in text.lines() {
        if is_header_begin(line) {
            in_block = true;
            continue;
        }
        if is_header_end(line) {
            in_block = false;
            continue;
        }
        if in_block {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Convert one `Entry` into a `PackageDbEntry` per data-model.md
/// §"PackageDbEntry field mapping". Returns `None` + WARN on:
/// - empty group / artifact / version
/// - PURL construction failure
pub fn entry_to_package_db_entry(
    entry: &Entry,
    lockfile_path: &Path,
    resolve_name: &str,
    declared_by_tool: bool,
) -> Option<PackageDbEntry> {
    let group = entry.coord.group.trim();
    let artifact = entry.coord.artifact.trim();
    let version = entry.coord.version.trim();
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        // Spec 2007 (#2156): the document says so.
        waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_JVM, lockfile_path);
        tracing::warn!(
            target: "waybill::scan_fs::package_db::pants_jvm::lockfile",
            lockfile = %lockfile_path.display(),
            resolve = %resolve_name,
            "pants-coursier-jvm reader: entry has empty group/artifact/version; skipping"
        );
        return None;
    }

    // Inline PURL construction per research.md §R3 option B. Mirrors
    // the maven.rs pattern for classifier/type qualifiers.
    let mut purl_str = format!(
        "pkg:maven/{}/{}@{}",
        encode_purl_segment(group),
        encode_purl_segment(artifact),
        encode_purl_segment(version),
    );
    // Append qualifiers: ?classifier=<c>&type=<packaging>. Only include
    // packaging when it's set AND non-`jar` (jar is the Maven default;
    // emitting it clutters PURLs). Only include classifier when it's
    // set AND non-empty.
    let has_classifier = entry
        .coord
        .classifier
        .as_deref()
        .filter(|s| !s.is_empty())
        .is_some();
    let has_packaging = entry
        .coord
        .packaging
        .as_deref()
        .filter(|s| !s.is_empty() && *s != "jar")
        .is_some();
    if has_classifier || has_packaging {
        let mut first = true;
        if let Some(cls) = entry
            .coord
            .classifier
            .as_deref()
            .filter(|s| !s.is_empty())
        {
            purl_str.push_str(if first { "?" } else { "&" });
            purl_str.push_str("classifier=");
            purl_str.push_str(&encode_purl_segment(cls));
            first = false;
        }
        if let Some(pkg) = entry
            .coord
            .packaging
            .as_deref()
            .filter(|s| !s.is_empty() && *s != "jar")
        {
            purl_str.push_str(if first { "?" } else { "&" });
            purl_str.push_str("type=");
            purl_str.push_str(&encode_purl_segment(pkg));
        }
    }
    let purl = Purl::new(&purl_str)
        .map_err(|e| {
            // Spec 2007 (#2156): the document says so.
            waybill_catalog::catalog::losses::unnamed(waybill_catalog::walk_registry::ReaderId::PANTS_JVM, &format!("{group}:{artifact}:{version}"), lockfile_path);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pants_jvm::lockfile",
                lockfile = %lockfile_path.display(),
                resolve = %resolve_name,
                purl_str = %purl_str,
                error = %e,
                "pants-coursier-jvm reader: PURL construction failed; skipping entry"
            );
        })
        .ok()?;

    // Dep edges: parse dependencies[] into `<group>:<artifact>` strings
    // (no version) matching the Maven reader's `depends` convention at
    // `maven.rs:4121`. The shared `name_to_purl` index at
    // `scan_fs/mod.rs:578-585` inserts an extra `"groupId:artifactId"` key
    // for every maven entry so edge resolution works without version-string
    // coordination. Handles both the legacy string shape and the coord-table
    // shape (per issue #756); coord-table entries are already structured, so
    // no parse_coord_string call is needed for that variant.
    let depends: Vec<String> = entry
        .dependencies
        .iter()
        .filter_map(|d| match d {
            DependencyRef::String(s) => match parse_coord_string(s) {
                Some(c) => Some(format!("{}:{}", c.group, c.artifact)),
                None => {
                    // Spec 2007 (#2156): the document says so.
                    waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_JVM, lockfile_path);
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::pants_jvm::lockfile",
                        lockfile = %lockfile_path.display(),
                        resolve = %resolve_name,
                        coord_string = %s,
                        "pants-coursier-jvm reader: dependency coord string unparseable; dropping edge"
                    );
                    None
                }
            },
            DependencyRef::CoordTable { group, artifact, .. } => {
                if group.trim().is_empty() || artifact.trim().is_empty() {
                    // Spec 2007 (#2156): the document says so.
                    waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_JVM, lockfile_path);
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::pants_jvm::lockfile",
                        lockfile = %lockfile_path.display(),
                        resolve = %resolve_name,
                        "pants-coursier-jvm reader: dependency coord-table entry has empty group/artifact; dropping edge"
                    );
                    None
                } else {
                    Some(format!("{}:{}", group.trim(), artifact.trim()))
                }
            }
        })
        .collect();

    // Hashes: at most one sha256 per entry.
    let hashes: Vec<ContentHash> = entry
        .file_digest
        .as_ref()
        .and_then(|d| ContentHash::sha256(&d.fingerprint).ok())
        .into_iter()
        .collect();

    // Annotations: always pants-resolve; source-url iff non-empty.
    let mut extra_annotations = std::collections::BTreeMap::new();
    // #911 — membership is a lex-sorted JSON array, even for one resolve.
    extra_annotations.insert(
        waybill_catalog::pants_resolve::ANNOTATION_KEY.to_string(),
        waybill_catalog::pants_resolve::write([resolve_name]),
    );
    // #919 (m922) — which Pants language namespace this resolve lives in. The
    // split groups on it; without it two resolves sharing a name merge into one
    // document. Taken from THIS reader's identity, never inferred from the
    // component's PURL ecosystem — a Python resolve routinely contains
    // pkg:generic/* members, so ecosystem carries no namespace signal (R2).
    extra_annotations.insert(
        waybill_catalog::pants_resolve::NAMESPACE_KEY.to_string(),
        waybill_catalog::pants_resolve::write_namespace(
            waybill_catalog::pants_resolve::LanguageNamespace::Jvm,
        ),
    );
    if let Some(url) = entry.coord.url.as_deref().filter(|s| !s.is_empty()) {
        // Spec 1640 (#1647, D9).
        let url = waybill_catalog::identifiers::sanitize::sanitize_declared_url(url, &lockfile_path.display().to_string());
        extra_annotations.insert(
            "waybill:source-url".to_string(),
            json!(url),
        );
    }

    // Silence dead-code warnings for file_name + serialized_bytes_length;
    // the fields are declared for schema documentation and future use per
    // data-model.md.
    let _ = &entry.file_name;
    if let Some(fd) = entry.file_digest.as_ref() {
        let _ = fd.serialized_bytes_length;
    }

    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        purl,
        name: artifact.to_string(),
        version: version.to_string(),
        arch: None,
        source_path: lockfile_path.display().to_string(),
        depends,
        maintainer: None,
        lifecycle_scope: Some(classify_resolve_with_source(resolve_name, declared_by_tool).0),
        requirement_ranges: Vec::new(),
        source_type: None,
        licenses: Vec::new(),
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
        hashes,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
        build_inclusion: None,
    })
}

/// Milestone 1064 (#924, research R3) — the component that OWNS a declared
/// JVM resolve, mirroring `pants::lockfile::resolve_component_entry`.
///
/// It is not a package: no upstream, nothing to fetch, no vulnerability
/// surface (m868 FR-002a). `depends` is the lockfile's declared top-level
/// requirements, never "entries nothing else depends on".
pub fn resolve_component_entry(
    lock: &CoursierLockfile,
    lockfile_path: &Path,
    resolve_name: &str,
    declared_by_tool: bool,
) -> Option<PackageDbEntry> {
    use waybill_catalog::pants_resolve;
    if resolve_name.trim().is_empty() {
        return None;
    }
    let purl = pants_resolve::anchor_purl(pants_resolve::LanguageNamespace::Jvm, resolve_name)?;
    let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
        Default::default();
    extra_annotations.insert("waybill:component-kind".to_string(), json!("lockfile-resolve"));
    // m1156 (#1216 population 1) — same marker and same value as the Python
    // reader. The claim is about the anchor's nature, not its namespace.
    extra_annotations.insert(
        pants_resolve::VERSION_ABSENCE_KEY.to_string(),
        json!(pants_resolve::BY_CONSTRUCTION),
    );
    extra_annotations.insert(
        pants_resolve::ANNOTATION_KEY.to_string(),
        pants_resolve::write([resolve_name]),
    );
    extra_annotations.insert(
        pants_resolve::NAMESPACE_KEY.to_string(),
        pants_resolve::write_namespace(pants_resolve::LanguageNamespace::Jvm),
    );
    let (scope, source) = classify_resolve_with_source(resolve_name, declared_by_tool);
    extra_annotations.insert(
        "waybill:resolve-classification-source".to_string(),
        json!(source.as_wire_str()),
    );
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: Some("maven".to_string()),
        build_inclusion: None,
        purl,
        name: resolve_name.to_string(),
        version: String::new(),
        arch: None,
        source_path: lockfile_path.display().to_string(),
        depends: lock.top_level_coordinates(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: Some(scope),
        requirement_ranges: Vec::new(),
        source_type: None,
        buildinfo_status: None,
        evidence_kind: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        extra_annotations,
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
        shade_relocation: None,
        binary_role: None,
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const VALID_PANTS_LOCKFILE: &str = r#"# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---
# {
#   "version": 1,
#   "generated_with_requirements": []
# }
# --- END PANTS LOCKFILE METADATA ---

[[entries]]
directDependencies = []
dependencies = []
file_name = "core-1.0.0.jar"

[entries.coord]
group = "dev.waybill.fixture"
artifact = "core"
version = "1.0.0"

[entries.file_digest]
fingerprint = "0000000000000000000000000000000000000000000000000000000000000001"
"#;

    // ---- parse() tests ----

    fn lock_with_requirements(reqs: &[&str]) -> CoursierLockfile {
        CoursierLockfile {
            entries: Vec::new(),
            generated_with_requirements: reqs.iter().map(|r| r.to_string()).collect(),
        }
    }

    #[test]
    fn parse_keeps_generated_with_requirements() {
        let body = VALID_PANTS_LOCKFILE.replace(
            r#""generated_with_requirements": []"#,
            r#""generated_with_requirements": ["org.example:a:1.0,url=not_provided,jar=not_provided,force_version=False"]"#,
        );
        let lock = parse(body.as_bytes()).unwrap();
        assert_eq!(lock.top_level_coordinates(), vec!["org.example:a".to_string()]);
    }

    #[test]
    fn top_level_coordinates_are_group_artifact_sorted_and_deduplicated() {
        let lock = lock_with_requirements(&[
            "org.z:z:2.0,url=not_provided,jar=not_provided,force_version=False",
            "org.a:a:1.0",
            "org.a:a:1.1,force_version=True",
        ]);
        assert_eq!(
            lock.top_level_coordinates(),
            vec!["org.a:a".to_string(), "org.z:z".to_string()]
        );
    }

    #[test]
    fn top_level_coordinates_skip_requirements_without_group_and_artifact() {
        let lock = lock_with_requirements(&["", "lonely", ":artifact:1.0", "group::1.0"]);
        assert!(lock.top_level_coordinates().is_empty());
    }

    #[test]
    fn resolve_component_is_a_jvm_qualified_anchor_owning_its_top_levels() {
        let lock = lock_with_requirements(&["org.a:a:1.0"]);
        let anchor =
            resolve_component_entry(&lock, Path::new("3rdparty/jvm/java17.lock"), "java17", false)
                .unwrap();
        assert_eq!(anchor.purl.as_str(), "pkg:generic/java17?pants-namespace=jvm");
        assert_eq!(anchor.depends, vec!["org.a:a".to_string()]);
        assert_eq!(anchor.depends_ecosystem.as_deref(), Some("maven"));
        assert_eq!(
            anchor.extra_annotations.get("waybill:component-kind"),
            Some(&json!("lockfile-resolve"))
        );
        assert!(resolve_component_entry(&lock, Path::new("x.lock"), " ", false).is_none());
    }

    /// Milestone 1156 (#1216 population 1) — FR-002: the JVM anchor carries
    /// the SAME key and the SAME value as the Python anchor. The claim is
    /// about the anchor's nature, not its language namespace, so a consumer
    /// reading one Pants document must not have to learn two spellings.
    ///
    /// Both readers take the pair from `pants_resolve`, so this test is the
    /// evidence that the shared constants reached this site rather than a
    /// literal having been pasted and then drifted.
    #[test]
    fn jvm_resolve_anchor_declares_its_version_absence() {
        let lock = lock_with_requirements(&["org.a:a:1.0"]);
        let anchor =
            resolve_component_entry(&lock, Path::new("3rdparty/jvm/java17.lock"), "java17", false)
                .unwrap();
        assert_eq!(anchor.version, "");
        assert_eq!(
            anchor
                .extra_annotations
                .get(waybill_catalog::pants_resolve::VERSION_ABSENCE_KEY),
            Some(&json!(waybill_catalog::pants_resolve::BY_CONSTRUCTION))
        );
        assert_eq!(
            waybill_catalog::pants_resolve::VERSION_ABSENCE_KEY,
            "waybill:version-absence"
        );
        assert_eq!(waybill_catalog::pants_resolve::BY_CONSTRUCTION, "by-construction");
    }

    #[test]
    fn parse_valid_pants_coursier_lockfile() {
        let lock = parse(VALID_PANTS_LOCKFILE.as_bytes()).expect("valid parse");
        assert_eq!(lock.entries.len(), 1);
        assert_eq!(lock.entries[0].coord.group, "dev.waybill.fixture");
        assert_eq!(lock.entries[0].coord.artifact, "core");
        assert_eq!(lock.entries[0].coord.version, "1.0.0");
    }

    #[test]
    fn parse_missing_header_returns_notpants() {
        // Valid TOML but no Pants metadata header — should be
        // classified as standalone coursier lockfile (NOT corrupt).
        let text = r#"
[[entries]]
directDependencies = []
dependencies = []

[entries.coord]
group = "com.example"
artifact = "lib"
version = "1.0.0"
"#;
        let err = parse(text.as_bytes()).unwrap_err();
        assert_eq!(err, SkipReason::NotPants);
    }

    #[test]
    fn parse_bad_metadata_version_returns_metadatainvalid() {
        let text = r#"# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---
# {"version": 99}
# --- END PANTS LOCKFILE METADATA ---
[[entries]]
[entries.coord]
group = "g"
artifact = "a"
version = "v"
"#;
        let err = parse(text.as_bytes()).unwrap_err();
        assert!(
            matches!(err, SkipReason::MetadataInvalid(_)),
            "expected MetadataInvalid, got {err:?}",
        );
    }

    #[test]
    fn parse_malformed_toml_body_returns_tomlparseerror() {
        let text = r#"# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---
# {"version": 1}
# --- END PANTS LOCKFILE METADATA ---
this is = = not = valid toml
"#;
        let err = parse(text.as_bytes()).unwrap_err();
        assert!(
            matches!(err, SkipReason::TomlParseError(_)),
            "expected TomlParseError, got {err:?}",
        );
    }

    // ---- issue #756 shape-tolerance tests (feature 676 FR-007) ----

    /// T-A (FR-007 clause a): one entry with a single coord-table
    /// directDependencies member parses without error. Since the field
    /// is now unmodeled on `Entry`, serde silently ignores it.
    #[test]
    fn parse_coord_table_single_direct_dep() {
        let text = r#"# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---
# {"version": 1}
# --- END PANTS LOCKFILE METADATA ---
[[entries]]
file_name = "guava-31.0.1-jre.jar"
[[entries.directDependencies]]
group = "com.google.guava"
artifact = "listenablefuture"
version = "9999.0-empty-to-avoid-conflict-with-guava"
[entries.coord]
group = "com.google.guava"
artifact = "guava"
version = "31.0.1-jre"
"#;
        let lock = parse(text.as_bytes()).expect("coord-table shape must parse");
        assert_eq!(lock.entries.len(), 1);
        assert_eq!(lock.entries[0].coord.artifact, "guava");
    }

    /// T-B (FR-007 clause b): one entry with three coord-table
    /// directDependencies members parses without error.
    #[test]
    fn parse_coord_table_multi_direct_deps() {
        let text = r#"# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---
# {"version": 1}
# --- END PANTS LOCKFILE METADATA ---
[[entries]]
file_name = "root.jar"
[[entries.directDependencies]]
group = "com.example"
artifact = "a"
version = "1.0.0"
[[entries.directDependencies]]
group = "com.example"
artifact = "b"
version = "2.0.0"
[[entries.directDependencies]]
group = "com.example"
artifact = "c"
version = "3.0.0"
[entries.coord]
group = "com.example"
artifact = "root"
version = "1.0.0"
"#;
        let lock = parse(text.as_bytes()).expect("multi-coord-table shape must parse");
        assert_eq!(lock.entries.len(), 1);
    }

    /// T-C (FR-007 clause c): a lockfile with two entries — one using
    /// empty-array directDependencies, the other using coord-table
    /// directDependencies plus coord-table dependencies. Both parse.
    /// The coord-table `dependencies` on entry two produces two edges.
    #[test]
    fn parse_mixed_empty_and_coord_table_shapes() {
        let text = r#"# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---
# {"version": 1}
# --- END PANTS LOCKFILE METADATA ---
[[entries]]
directDependencies = []
dependencies = []
file_name = "leaf.jar"
[entries.coord]
group = "com.example"
artifact = "leaf"
version = "1.0.0"

[[entries]]
file_name = "root.jar"
[[entries.directDependencies]]
group = "com.example"
artifact = "dep1"
version = "1.0.0"
[[entries.dependencies]]
group = "com.example"
artifact = "dep1"
version = "1.0.0"
[[entries.dependencies]]
group = "com.example"
artifact = "dep2"
version = "2.0.0"
[entries.coord]
group = "com.example"
artifact = "root"
version = "1.0.0"
"#;
        let lock = parse(text.as_bytes()).expect("mixed shapes must parse");
        assert_eq!(lock.entries.len(), 2);
        assert_eq!(lock.entries[0].dependencies.len(), 0);
        assert_eq!(lock.entries[1].dependencies.len(), 2);
        // Verify the coord-table dependencies were parsed into the
        // CoordTable variant, not the String variant.
        assert!(matches!(
            &lock.entries[1].dependencies[0],
            DependencyRef::CoordTable { .. }
        ));
    }

    /// T-D (FR-007 clause e): legacy string-form directDependencies +
    /// legacy string-form dependencies both parse. The string form is
    /// synthetic — not verified in the wild — but the delete-field fix
    /// implies serde's default field-tolerance handles it identically
    /// to any other shape.
    #[test]
    fn parse_legacy_string_form_deps() {
        let text = r#"# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---
# {"version": 1}
# --- END PANTS LOCKFILE METADATA ---
[[entries]]
directDependencies = ["com.example:leaf:1.0.0"]
dependencies = ["com.example:leaf:1.0.0"]
file_name = "root.jar"
[entries.coord]
group = "com.example"
artifact = "root"
version = "1.0.0"
"#;
        let lock = parse(text.as_bytes()).expect("legacy string form must parse");
        assert_eq!(lock.entries.len(), 1);
        assert_eq!(lock.entries[0].dependencies.len(), 1);
        assert!(matches!(
            &lock.entries[0].dependencies[0],
            DependencyRef::String(_)
        ));
    }

    /// T-E (FR-007 clause d): entry with empty coord.group is skipped
    /// by `entry_to_package_db_entry` (existing FR-004 fail-open
    /// behavior). Locks in the current-code contract post-fix.
    #[test]
    fn malformed_coord_group_returns_none() {
        let entry = make_entry(
            "", // empty group triggers the existing per-entry validation
            "artifact",
            "1.0.0",
            None,
            None,
            None,
            None,
        );
        let result = entry_to_package_db_entry(
            &entry,
            &PathBuf::from("/fake/lockfile.lock"),
            "test-resolve",
            false,
        );
        assert!(result.is_none(), "empty-group entry must be skipped");
    }

    // ---- entry_to_package_db_entry() tests ----

    fn make_entry(
        group: &str,
        artifact: &str,
        version: &str,
        packaging: Option<&str>,
        classifier: Option<&str>,
        url: Option<&str>,
        digest: Option<&str>,
    ) -> Entry {
        Entry {
            dependencies: Vec::new(),
            file_name: None,
            coord: EntryCoord {
                group: group.to_string(),
                artifact: artifact.to_string(),
                version: version.to_string(),
                packaging: packaging.map(String::from),
                classifier: classifier.map(String::from),
                url: url.map(String::from),
            },
            file_digest: digest.map(|d| EntryFileDigest {
                fingerprint: d.to_string(),
                serialized_bytes_length: None,
            }),
        }
    }

    #[test]
    fn entry_happy_path_plain() {
        let entry = make_entry(
            "com.example",
            "lib",
            "1.0.0",
            None,
            None,
            None,
            Some("0000000000000000000000000000000000000000000000000000000000000001"),
        );
        let out = entry_to_package_db_entry(&entry, &PathBuf::from("/x/default.lock"), "default", false)
            .expect("emit ok");
        assert_eq!(out.purl.as_str(), "pkg:maven/com.example/lib@1.0.0");
        assert_eq!(out.name, "lib");
        assert_eq!(out.version, "1.0.0");
        assert_eq!(out.hashes.len(), 1);
        assert_eq!(out.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        assert_eq!(
            // #911 — membership is a JSON array, even for one resolve.
            waybill_catalog::pants_resolve::read(&out.extra_annotations),
            vec!["default".to_string()],
        );
        assert!(!out.extra_annotations.contains_key("waybill:source-url"));
    }

    #[test]
    fn entry_with_classifier_and_war_packaging() {
        let entry = make_entry(
            "com.example",
            "native",
            "1.0.0",
            Some("so"),
            Some("linux-x86_64"),
            None,
            None,
        );
        let out = entry_to_package_db_entry(&entry, &PathBuf::from("/x/default.lock"), "default", false)
            .expect("emit ok");
        let purl = out.purl.as_str();
        assert!(purl.contains("classifier=linux-x86_64"), "purl: {purl}");
        assert!(purl.contains("type=so"), "purl: {purl}");
    }

    #[test]
    fn entry_with_url_emits_source_url_annotation() {
        let entry = make_entry(
            "com.example",
            "lib",
            "1.0.0",
            None,
            None,
            Some("https://mirror.example.test/lib-1.0.0.jar"),
            None,
        );
        let out = entry_to_package_db_entry(&entry, &PathBuf::from("/x/default.lock"), "default", false)
            .expect("emit ok");
        assert_eq!(
            out.extra_annotations
                .get("waybill:source-url")
                .and_then(|v| v.as_str()),
            Some("https://mirror.example.test/lib-1.0.0.jar"),
        );
    }

    #[test]
    fn entry_with_empty_version_skipped() {
        let entry = make_entry("com.example", "lib", "", None, None, None, None);
        let out = entry_to_package_db_entry(&entry, &PathBuf::from("/x/default.lock"), "default", false);
        assert!(out.is_none());
    }
}

