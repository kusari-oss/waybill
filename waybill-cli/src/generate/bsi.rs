//! Spec 1712 (#1905, #1906): BSI TR-03183-2's hash of the deployable
//! component, and its placement under `--profile bsi-tr-03183`.
//!
//! A component's deployable file is the file waybill hashed for it:
//! - a file-level binary, static library or archive (`?file-sha256=`);
//! - a file-tier component;
//! - a package identified from an artifact file on disk (`.whl`, `.deb`,
//!   `.jar`, …; research R14), marked by [`DEPLOYABLE_ARTIFACT_KEY`].
//!
//! Anything else has no deployable file of its own (TR §3.2.1, §3.2.2): a
//! package from a database, lockfile or manifest, or an identity found
//! inside a binary.

use waybill_common::resolution::ResolvedComponent;
use waybill_common::types::hash::HashAlgorithm;

/// Internal: set on a component identified from an artifact file the scan
/// hashed. Never emitted (`root_selector::is_internal_emission_key`).
pub const DEPLOYABLE_ARTIFACT_KEY: &str = "waybill:deployable-artifact";

/// `sbom scan --profile` (spec 1712, FR-010): output a standard asks for
/// that waybill does not write by default. One profile so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Profile {
    /// BSI TR-03183-2's placement of the deployable component's hash and
    /// filename (§8.2, Table 9).
    #[value(name = "bsi-tr-03183")]
    BsiTr03183,
}

impl Profile {
    /// The name `--profile` takes and C262 records.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BsiTr03183 => "bsi-tr-03183",
        }
    }
}

/// C262 (spec 1712): document scope, present only with the profile.
pub const PROFILE_KEY: &str = "waybill:profile";

/// CycloneDX property for the TR's "filename of the component" (§8.2).
pub const FILENAME_PROPERTY: &str = "bsi:component:filename";

/// What kind of component a deployable file belongs to, which decides the
/// SPDX 3 shape (research R3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeployableKind {
    /// A package (file-level binary, or a package from an artifact file): in
    /// SPDX 3 it gains a `hasDistributionArtifact` `software_File`.
    Package,
    /// A file-tier component: in SPDX 3 it is itself a `software_File`.
    File,
}

/// A component's deployable file (research R5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deployable {
    /// Scan-root-relative, `/`-separated.
    pub path: String,
    /// The path's last segment.
    pub filename: String,
    /// `path` with characters an IRI does not allow percent-encoded: a
    /// schema-valid relative `iri-reference` (research R4).
    pub url: String,
    /// Lowercase hex, when the component carries one.
    pub sha512: Option<String>,
    pub kind: DeployableKind,
}

/// The component's deployable file, or `None` when it has none.
pub fn deployable(c: &ResolvedComponent) -> Option<Deployable> {
    let file_tier = c.extra_annotations.get(crate::scan_fs::file_tier::COMPONENT_TIER_KEY).and_then(|v| v.as_str())
        == Some(crate::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE);
    let kind = if file_tier {
        DeployableKind::File
    } else if c.purl.as_str().contains("?file-sha256=") || c.extra_annotations.contains_key(DEPLOYABLE_ARTIFACT_KEY) {
        DeployableKind::Package
    } else {
        return None;
    };
    let mut paths: Vec<&String> = c.evidence.source_file_paths.iter().collect();
    paths.sort();
    let path = paths.first()?.replace('\\', "/");
    let filename = path.rsplit('/').next().unwrap_or(&path).to_string();
    let sha512 = c.hashes.iter().find(|h| h.algorithm == HashAlgorithm::Sha512).map(|h| h.value.as_str().to_string());
    Some(Deployable { url: iri_path(&path), path, filename, sha512, kind })
}

/// C350 (spec 2017): where a component's written version came from, when its
/// producer assigned none. Present only under the profile.
pub const VERSION_DERIVATION_KEY: &str = "waybill:version-derivation";
/// C350's value for a version that is the file's modification time (TR
/// Table 3, "Component version", rule 3).
pub const VERSION_FROM_FILE_MTIME: &str = "file-mtime";

/// Internal (spec 2017, research R4): set by the file tier on a file whose
/// first line is `#!`. Never emitted (`root_selector::is_internal_emission_key`).
pub const INTERPRETED_KEY: &str = "waybill:interpreted-code";

/// Spec 2017 (#1924, D2, D3): a versionless component's file modification
/// time, as RFC 3339 §5.6 `date-time` in UTC to the second. `None` when the
/// component has a version or no deployable file, or when the file's time
/// cannot be read (an archive member's path is not on disk: its header time is
/// not kept), or is before 1970 or after now.
pub fn derived_version(c: &ResolvedComponent, scan_roots: &[std::path::PathBuf]) -> Option<String> {
    if !c.version.is_empty() {
        return None;
    }
    let d = deployable(c)?;
    let modified = std::fs::metadata(scan_roots.first()?.join(&d.path)).ok()?.modified().ok()?;
    if modified > std::time::SystemTime::now() {
        return None;
    }
    let t: chrono::DateTime<chrono::Utc> = modified.into();
    (t.timestamp() >= 0).then(|| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

/// Spec 2017 (#1924): give each versionless D2 component its derived version
/// and C350. Only ever called under the profile.
pub fn apply_derived_versions(components: &mut [ResolvedComponent], scan_roots: &[std::path::PathBuf]) {
    for c in components.iter_mut() {
        if let Some(v) = derived_version(c, scan_roots) {
            c.version = v;
            c.extra_annotations.insert(VERSION_DERIVATION_KEY.to_string(), serde_json::Value::String(VERSION_FROM_FILE_MTIME.to_string()));
        }
    }
}

/// Spec 2017 (#1907, D5): the TR's three properties of one component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Properties {
    pub executable: bool,
    pub archive: bool,
    pub structured: bool,
}

impl Properties {
    /// CycloneDX property names and values (§8.2).
    pub fn cyclonedx(self) -> [(&'static str, &'static str); 3] {
        [
            ("bsi:component:executable", if self.executable { "executable" } else { "non-executable" }),
            ("bsi:component:archive", if self.archive { "archive" } else { "no archive" }),
            ("bsi:component:structured", if self.structured { "structured" } else { "unstructured" }),
        ]
    }

    /// SPDX 3 `software_additionalPurpose` values (§8.2): `executable` and
    /// `archive` only when true; `container` when structured, else `firmware`.
    pub fn spdx3_purposes(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.executable {
            out.push("executable");
        }
        if self.archive {
            out.push("archive");
        }
        out.push(if self.structured { "container" } else { "firmware" });
        out
    }
}

/// §8.2's comment on the SPDX 3 file that carries the purposes.
pub const SPDX3_PURPOSE_COMMENT: &str = "software_additionalPurpose field is used to indicate the properties of BSI TR-03183-2";

const SCRIPT_EXTENSIONS: &[&str] = &["sh", "bash", "py", "rb", "pl", "php", "js", "mjs", "cjs", "ts", "lua", "ps1"];

/// Spec 2017 (D5, research R3): the package URLs of the file-level binaries a
/// package record was read from: a cargo-auditable or ELF-note package nested
/// under one, or a Go module whose source file is the binary's own path.
pub fn binaries_with_records(components: &[ResolvedComponent]) -> std::collections::HashSet<String> {
    use waybill_common::types::vocab::EvidenceKind;
    let mut out = std::collections::HashSet::new();
    let mut binary_by_path: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    for c in components {
        if c.purl.as_str().contains("?file-sha256=") {
            for p in &c.evidence.source_file_paths {
                binary_by_path.insert(p.as_str(), c.purl.as_str());
            }
        }
    }
    for c in components {
        if let (Some(parent), Some(EvidenceKind::CargoAuditable | EvidenceKind::ElfNotePackage)) = (&c.parent_purl, c.evidence_kind) {
            out.insert(parent.clone());
        }
        if c.purl.ecosystem() == "golang" {
            for p in &c.evidence.source_file_paths {
                if let Some(binary) = binary_by_path.get(p.as_str()) {
                    out.insert((*binary).to_string());
                }
            }
        }
    }
    out
}

/// Spec 2017 (#1907, D5): the three properties of a component, by kind, from
/// its deployable form. `None` for a logical component (§8.1.2, §8.1.3): the subject,
/// a main module, a synthesized project or workspace root.
pub fn properties(c: &ResolvedComponent, with_records: &std::collections::HashSet<String>) -> Option<Properties> {
    use waybill_common::resolution::BinaryRole;
    let role = c.extra_annotations.get(crate::generate::root_selector::COMPONENT_ROLE_KEY).and_then(|v| v.as_str());
    if matches!(role, Some("main-module" | "workspace-root")) {
        return None;
    }
    let archive = Properties { executable: false, archive: true, structured: true };
    if matches!(c.binary_role, Some(BinaryRole::Archive | BinaryRole::StaticLibrary))
        || c.binary_class == Some(waybill_common::types::vocab::BinaryClass::Archive)
    {
        // An archive, and a static library (an `ar` archive of objects).
        return Some(archive);
    }
    if c.purl.as_str().contains("?file-sha256=") {
        return Some(Properties { executable: true, archive: false, structured: with_records.contains(c.purl.as_str()) });
    }
    if deployable(c).is_some_and(|d| d.kind == DeployableKind::File) {
        let by_name = c.evidence.source_file_paths.iter().any(|p| {
            p.rsplit('.').next().is_some_and(|ext| p.contains('.') && SCRIPT_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        });
        let executable = c.extra_annotations.contains_key(INTERPRETED_KEY) || by_name;
        return Some(Properties { executable, archive: false, structured: false });
    }
    // A package (database, lockfile, manifest, artifact file) or a
    // declaration: its ecosystem's distribution form, as Table 7's rpm example.
    Some(archive)
}

/// Percent-encodes what an IRI reference does not allow in a path: space,
/// control characters, `"<>\^`{|}` and `%` itself. Everything else,
/// non-ASCII included (IRIs allow it), is kept.
pub fn iri_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for ch in path.chars() {
        let encode = ch.is_control() || matches!(ch, ' ' | '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}' | '%');
        if encode {
            let mut buf = [0u8; 4];
            for b in ch.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn component(purl: &str, paths: &[&str]) -> ResolvedComponent {
        use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
        let purl = waybill_common::types::purl::Purl::new(purl).unwrap();
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: purl.name().to_string(),
            version: purl.version().unwrap_or("").to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                source_connection_ids: vec![],
                source_file_paths: paths.iter().map(|p| p.to_string()).collect(),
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

    /// Spec 2017 (research R3): a Go module whose source file is a binary's
    /// path, and a cargo-auditable package nested under one, each mark that
    /// binary as having an embedded record; a binary with neither is not.
    #[test]
    fn binaries_with_records_by_path_and_by_nesting() {
        let go = "pkg:generic/waybill-fixture-go?file-sha256=aa";
        let rs = "pkg:generic/waybill-fixture-rs?file-sha256=bb";
        let plain = "pkg:generic/waybill-fixture-c?file-sha256=cc";
        let mut crate_ = component("pkg:cargo/waybill-fixture-crate@1.0.0", &["bin/rs"]);
        crate_.parent_purl = Some(rs.to_string());
        crate_.evidence_kind = Some(waybill_common::types::vocab::EvidenceKind::CargoAuditable);
        let all = vec![
            component(go, &["bin/go"]),
            component("pkg:golang/example.invalid/waybill-fixture-dep@v1.0.0", &["bin/go"]),
            component(rs, &["bin/rs"]),
            crate_,
            component(plain, &["bin/c"]),
            component("pkg:golang/example.invalid/waybill-fixture-src@v1.0.0", &["src/go.mod"]),
        ];
        let got = binaries_with_records(&all);
        assert!(got.contains(go) && got.contains(rs), "{got:?}");
        assert!(!got.contains(plain), "{got:?}");
    }

    #[test]
    fn iri_path_encodes_only_what_an_iri_forbids() {
        assert_eq!(iri_path("opt/lib/with space/libx-p%41ct.so.1"), "opt/lib/with%20space/libx-p%2541ct.so.1");
        assert_eq!(iri_path("share/b.tar!/inner/liby.so.1"), "share/b.tar!/inner/liby.so.1");
        assert_eq!(iri_path("a\"b<c>d\\e^f`g{h|i}j"), "a%22b%3Cc%3Ed%5Ce%5Ef%60g%7Bh%7Ci%7Dj");
        assert_eq!(iri_path("lib/libé.so"), "lib/libé.so");
        assert_eq!(iri_path("a\tb"), "a%09b");
    }
}
