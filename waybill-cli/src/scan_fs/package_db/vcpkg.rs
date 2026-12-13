//! vcpkg manifest-mode reader (milestone 102 US3).
//!
//! Parses `vcpkg.json` at the scan root and emits one `pkg:vcpkg/<name>`
//! (or `pkg:vcpkg/<name>@<version>`) component per `dependencies[]` entry.
//! Both the string-form (`"zlib"`) and the object-form
//! (`{"name": "openssl", "version>=": "3.0.0"}`) are supported.
//! `overrides[]` entries substitute the version of an existing dep.
//!
//! Per spec FR-007 + Contract 7. Parse failures (truncated/invalid JSON)
//! emit a `tracing::warn!` and return zero components per FR-015.
//! Cross-platform (no `#[cfg(unix)]` per FR-013).
//!
//! No new Cargo deps — uses workspace `serde` + `serde_json`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use waybill_common::types::purl::{encode_purl_segment, Purl};
use serde::Deserialize;

use super::PackageDbEntry;

// Milestone 664 US2 T053: shared-walker marker-detect registration.
use crate::scan_fs::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext,
};

const VCPKG_MANIFEST: &str = "vcpkg.json";

/// vcpkg.json schema — just the fields milestone 102 consumes.
#[derive(Debug, Deserialize)]
struct VcpkgManifest {
    #[serde(default)]
    dependencies: Vec<Dependency>,
    #[serde(default)]
    overrides: Vec<Override>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Dependency {
    /// `"zlib"` — string-form, no version.
    Simple(String),
    /// `{"name": "openssl", "version>=": "3.0.0", ...}` — object-form.
    Detailed {
        name: String,
        /// vcpkg uses `version>=` in JSON. The `>=` characters survive
        /// the serde rename because JSON object keys are arbitrary
        /// Unicode strings.
        #[serde(rename = "version>=")]
        version_ge: Option<String>,
        // Other vcpkg fields (features, host, default-features, etc.)
        // are accepted-but-ignored — milestone 102 only consumes
        // name + version-floor.
    },
}

#[derive(Debug, Deserialize)]
struct Override {
    name: String,
    version: String,
}

/// Milestone 664 US2 T053: marker-detect state, recording every
/// `vcpkg.json` the shared walker dispatched. Until #1521 only the flag
/// was kept and only the scan root's manifest was read.
#[derive(Default, Debug)]
pub(crate) struct VcpkgMarkerState {
    pub(crate) seen: bool,
    pub(crate) paths: std::collections::BTreeSet<std::path::PathBuf>,
}

fn on_vcpkg_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    if path.file_name().and_then(|s| s.to_str()) != Some(VCPKG_MANIFEST) {
        return;
    }
    let Some(state) = ctx.state::<Mutex<VcpkgMarkerState>>(ReaderId::VCPKG) else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.seen = true;
    guard.paths.insert(path.to_path_buf());
}

/// Spec 1689: this reader as a cataloger. The one way it is run.
pub(crate) struct VcpkgCataloger;

impl crate::scan_fs::catalog::Cataloger for VcpkgCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("vcpkg"), Tier("source"), Evidence("manifest")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        crate::scan_fs::walk_registry::ReaderId::VCPKG
    }

    fn covers(&self) -> &'static [&'static str] {
        &["vcpkg"]
    }

    fn registration(
        &self,
        _ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<crate::scan_fs::walk_registry::ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
        registration: &crate::scan_fs::walk_registry::ReaderRegistration,
    ) -> Result<crate::scan_fs::catalog::CatalogOutput, crate::scan_fs::catalog::CatalogError> {
        Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(finalize(extract_marker(registration), ctx.root)))
    }
}

fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&["**/vcpkg.json"])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::VCPKG,
        state: Some(Arc::new(Mutex::new(VcpkgMarkerState::default()))),
        patterns,
        on_file: Some(on_vcpkg_file),
        on_dir: None,
        descend_into: None,
    })
}

fn extract_marker(registration: &ReaderRegistration) -> VcpkgMarkerState {
    let Some(state_arc) = registration.state.as_ref() else {
        return VcpkgMarkerState::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<VcpkgMarkerState>>() else {
        return VcpkgMarkerState::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Post-walker entry — gates the O(1) fixed-root read on marker
/// presence + defensive fs-existence fallback (preserves FR-006
/// byte-identity for pathological layouts where the walker missed
/// the manifest via exclusion or symlink resolution).
fn finalize(
    marker: VcpkgMarkerState,
    scan_root: &Path,
) -> Vec<PackageDbEntry> {
    let mut paths = marker.paths;
    let root = scan_root.join(VCPKG_MANIFEST);
    if root.is_file() {
        paths.insert(root);
    }
    let unique: std::collections::BTreeSet<std::path::PathBuf> = paths
        .into_iter()
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
        .collect();
    let (ports, manifests): (Vec<_>, Vec<_>) = unique.into_iter().partition(|p| is_registry_port(p));
    if !ports.is_empty() {
        tracing::info!(
            skipped = ports.len(),
            "vcpkg: skipping port manifests (ports/<name>/vcpkg.json) in a vcpkg registry tree",
        );
    }
    manifests.iter().flat_map(|p| read_manifest(p)).collect()
}

/// `…/ports/<name>/vcpkg.json` is a port definition in a vcpkg registry
/// (a vendored vcpkg checkout holds thousands), not a project's manifest.
fn is_registry_port(manifest: &Path) -> bool {
    manifest
        .parent()
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .is_some_and(|n| n == "ports")
}

/// Read the `vcpkg.json` at `scan_root` and emit one `PackageDbEntry`
/// per declared dependency. Returns empty when no manifest is present
/// or when parsing fails (parse errors logged via `tracing::warn!`).
#[cfg(test)]
pub fn read(scan_root: &Path) -> Vec<PackageDbEntry> {
    read_manifest(&scan_root.join(VCPKG_MANIFEST))
}

fn read_manifest(manifest_path: &Path) -> Vec<PackageDbEntry> {
    if !manifest_path.is_file() {
        return Vec::new();
    }
    let source_path = manifest_path.to_string_lossy().to_string();
    let raw = match std::fs::read_to_string(manifest_path) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(
                path = %manifest_path.display(),
                error = %e,
                "failed to read vcpkg.json"
            );
            return Vec::new();
        }
    };
    let manifest: VcpkgManifest = match serde_json::from_str(&raw) {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!(
                path = %manifest_path.display(),
                error = %e,
                "failed to parse vcpkg.json (skipping; FR-015)"
            );
            return Vec::new();
        }
    };

    // Index overrides by name for O(1) post-process lookup.
    let mut override_versions: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for o in &manifest.overrides {
        override_versions.insert(o.name.clone(), o.version.clone());
    }

    let mut entries = Vec::new();
    for dep in &manifest.dependencies {
        let (name, declared_version) = match dep {
            Dependency::Simple(n) => (n.clone(), None),
            Dependency::Detailed { name, version_ge } => {
                (name.clone(), version_ge.clone())
            }
        };
        // Override wins per spec Edge Cases.
        let version = override_versions
            .get(&name)
            .cloned()
            .or(declared_version)
            .unwrap_or_default();
        if let Some(entry) = build_entry(&name, &version, &source_path) {
            entries.push(entry);
        }
    }
    entries
}

fn build_vcpkg_purl(name: &str, version: &str) -> Option<Purl> {
    let purl_str = if version.is_empty() {
        format!("pkg:vcpkg/{}", encode_purl_segment(name))
    } else {
        format!(
            "pkg:vcpkg/{}@{}",
            encode_purl_segment(name),
            encode_purl_segment(version)
        )
    };
    Purl::new(&purl_str).ok()
}

fn build_entry(name: &str, version: &str, source_path: &str) -> Option<PackageDbEntry> {
    let purl = build_vcpkg_purl(name, version)?;
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: name.to_string(),
        version: version.to_string(),
        arch: None,
        source_path: source_path.to_string(),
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
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        shade_relocation: None,
        extra_annotations: {
            // C/C++ provenance: explicit source-mechanism annotation
            // (closed-enum value `vcpkg-manifest`). See cmake.rs for
            // the full rationale + enum docs.
            let mut a: std::collections::BTreeMap<String, serde_json::Value> =
                Default::default();
            a.insert(
                "waybill:source-mechanism".to_string(),
                serde_json::json!("vcpkg-manifest"),
            );
            a
        },
        binary_role: None,
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn empty_when_no_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(read(tmp.path()).is_empty());
    }

    #[test]
    fn simple_string_dependency_emits_no_version() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("vcpkg.json"),
            r#"{"dependencies": ["zlib"]}"#,
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].purl.as_str(), "pkg:vcpkg/zlib");
    }

    #[test]
    fn detailed_dependency_with_version_ge_emits_version() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("vcpkg.json"),
            r#"{"dependencies": [{"name": "openssl", "version>=": "3.0.0"}]}"#,
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].purl.as_str(), "pkg:vcpkg/openssl@3.0.0");
    }

    #[test]
    fn override_substitutes_version() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("vcpkg.json"),
            r#"{
                "dependencies": [{"name": "openssl", "version>=": "3.0.0"}],
                "overrides": [{"name": "openssl", "version": "3.2.1"}]
            }"#,
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].purl.as_str(), "pkg:vcpkg/openssl@3.2.1");
    }

    #[test]
    fn malformed_json_skips_silently_with_warn() {
        let tmp = tempfile::tempdir().unwrap();
        // Truncated — unbalanced braces.
        std::fs::write(
            tmp.path().join("vcpkg.json"),
            r#"{"dependencies": ["zlib""#,
        )
        .unwrap();
        // No panic; zero components per FR-015.
        assert!(read(tmp.path()).is_empty());
    }

    #[test]
    fn source_mechanism_annotation_vcpkg_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("vcpkg.json"),
            r#"{"dependencies":["zlib","openssl"]}"#,
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 2);
        for e in &entries {
            assert_eq!(
                e.extra_annotations
                    .get("waybill:source-mechanism")
                    .and_then(|v| v.as_str()),
                Some("vcpkg-manifest"),
                "every vcpkg entry should carry source-mechanism: vcpkg-manifest; got: {:?}",
                e.extra_annotations.get("waybill:source-mechanism"),
            );
        }
    }

    /// #1521: the issue's repro — a nested `vcpkg.json` is read; a port
    /// manifest in a vcpkg registry tree (`ports/<name>/vcpkg.json`) is not.
    #[test]
    fn s1521_nested_manifest_is_read_and_registry_ports_are_not() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("vcpkg.json");
        let nested = tmp.path().join("libs/a/vcpkg.json");
        let port = tmp.path().join("third_party/vcpkg/ports/waybill-fixture-port/vcpkg.json");
        for p in [&nested, &port] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        }
        std::fs::write(&root, r#"{"name":"waybill-fixture-root","dependencies":["waybill-fixture-rootdep"]}"#).unwrap();
        std::fs::write(&nested, r#"{"name":"waybill-fixture-a","dependencies":["waybill-fixture-nesteddep"]}"#).unwrap();
        std::fs::write(&port, r#"{"name":"waybill-fixture-port","dependencies":["waybill-fixture-portdep"]}"#).unwrap();
        let marker = VcpkgMarkerState {
            seen: true,
            paths: [root, nested, port].into_iter().collect(),
        };
        let mut purls: Vec<String> =
            finalize(marker, tmp.path()).iter().map(|e| e.purl.as_str().to_string()).collect();
        purls.sort();
        assert_eq!(purls, ["pkg:vcpkg/waybill-fixture-nesteddep", "pkg:vcpkg/waybill-fixture-rootdep"]);
    }
}
