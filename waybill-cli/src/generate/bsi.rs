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

    #[test]
    fn iri_path_encodes_only_what_an_iri_forbids() {
        assert_eq!(iri_path("opt/lib/with space/libx-p%41ct.so.1"), "opt/lib/with%20space/libx-p%2541ct.so.1");
        assert_eq!(iri_path("share/b.tar!/inner/liby.so.1"), "share/b.tar!/inner/liby.so.1");
        assert_eq!(iri_path("a\"b<c>d\\e^f`g{h|i}j"), "a%22b%3Cc%3Ed%5Ce%5Ef%60g%7Bh%7Ci%7Dj");
        assert_eq!(iri_path("lib/libé.so"), "lib/libé.so");
        assert_eq!(iri_path("a\tb"), "a%09b");
    }
}
