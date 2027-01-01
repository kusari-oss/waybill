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

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use waybill_common::types::purl::{encode_purl_segment, Purl};
use serde::Deserialize;

use waybill_catalog::entry::PackageDbEntry;

// Milestone 664 US2 T053: shared-walker marker-detect registration.
use waybill_catalog::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext,
};

const VCPKG_MANIFEST: &str = "vcpkg.json";

/// vcpkg.json schema — the fields milestone 102 consumes, and since spec
/// 1979 (#2046) a port's own fields and the overlay-port configuration.
#[derive(Debug, Default, Deserialize)]
struct VcpkgManifest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default, rename = "version-semver")]
    version_semver: Option<String>,
    #[serde(default, rename = "version-date")]
    version_date: Option<String>,
    #[serde(default, rename = "version-string")]
    version_string: Option<String>,
    #[serde(default, rename = "port-version")]
    port_version: Option<u64>,
    #[serde(default)]
    license: Option<String>,
    #[serde(default, rename = "vcpkg-configuration")]
    configuration: Option<VcpkgConfiguration>,
    #[serde(default)]
    dependencies: Vec<Dependency>,
    #[serde(default)]
    overrides: Vec<Override>,
}

/// `vcpkg-configuration`, inline in a manifest or as
/// `vcpkg-configuration.json` beside it: only `overlay-ports` is read.
#[derive(Debug, Default, Deserialize)]
struct VcpkgConfiguration {
    #[serde(default, rename = "overlay-ports")]
    overlay_ports: Vec<String>,
}

/// Spec 1979 (FR-012a): C344, an overlay port's non-zero `port-version`.
pub const PORT_VERSION_KEY: &str = "waybill:vcpkg-port-version";

/// An overlay port, read from its own manifest (spec 1979, research R7).
#[derive(Debug, Clone)]
struct OverlayPort {
    manifest: PathBuf,
    /// The upstream version: the first present of `version`,
    /// `version-semver`, `version-date`, `version-string`.
    version: Option<String>,
    port_version: u64,
    license: Option<String>,
    /// The port's own dependencies, and whether each is `host: true`.
    dependencies: Vec<(String, bool)>,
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
        /// A build-machine dependency (spec 1979: build scope on a port).
        #[serde(default)]
        host: bool,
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
pub struct VcpkgMarkerState {
    pub seen: bool,
    pub paths: std::collections::BTreeSet<std::path::PathBuf>,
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
pub struct VcpkgCataloger;

impl waybill_catalog::catalog::Cataloger for VcpkgCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("vcpkg"), Tier("design"), Tier("source"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        waybill_catalog::walk_registry::ReaderId::VCPKG
    }

    fn covers(&self) -> &'static [&'static str] {
        &["vcpkg"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<waybill_catalog::walk_registry::ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &waybill_catalog::walk_registry::ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        Ok(waybill_catalog::catalog::CatalogOutput::from_entries(finalize(extract_marker(registration), ctx.root)))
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
    // Spec 1979 (FR-011, FR-014): the overlay ports each project manifest
    // names, read as ports. Their manifests are never read as projects,
    // even under a directory named `ports`.
    let root = std::fs::canonicalize(scan_root).unwrap_or_else(|_| scan_root.to_path_buf());
    let candidates: Vec<PathBuf> = unique.iter().filter(|p| !is_registry_port(p)).cloned().collect();
    let mut overlays: std::collections::BTreeMap<PathBuf, std::collections::BTreeMap<String, OverlayPort>> =
        Default::default();
    let mut port_manifests: std::collections::BTreeSet<PathBuf> = Default::default();
    for manifest in &candidates {
        let ports = overlay_ports(manifest, &root);
        port_manifests.extend(ports.values().map(|p| p.manifest.clone()));
        overlays.insert(manifest.clone(), ports);
    }
    let (ports, manifests): (Vec<_>, Vec<_>) =
        unique.into_iter().filter(|p| !port_manifests.contains(p)).partition(|p| is_registry_port(p));
    if !ports.is_empty() {
        tracing::info!(
            target: "waybill::scan_fs::package_db::vcpkg",
            skipped = ports.len(),
            "vcpkg: skipping port manifests (ports/<name>/vcpkg.json) in a vcpkg registry tree",
        );
    }
    let no_ports = std::collections::BTreeMap::new();
    manifests.iter().flat_map(|p| read_manifest_with(p, overlays.get(p).unwrap_or(&no_ports))).collect()
}

/// Spec 1979 (FR-011): the overlay ports `manifest` names, inline in
/// `vcpkg-configuration.overlay-ports` or in a `vcpkg-configuration.json`
/// beside it, keyed by each port manifest's `name`. An entry resolves from
/// the manifest's directory, only within the scan root, and is one port (it
/// holds a `vcpkg.json`) or a directory of ports.
fn overlay_ports(manifest: &Path, root: &Path) -> std::collections::BTreeMap<String, OverlayPort> {
    let mut out = std::collections::BTreeMap::new();
    let Some(dir) = manifest.parent() else { return out };
    let read_json = |p: &Path| std::fs::read_to_string(p).ok();
    let mut entries: Vec<String> = Vec::new();
    if let Some(text) = read_json(manifest) {
        if let Ok(m) = serde_json::from_str::<VcpkgManifest>(&text) {
            entries.extend(m.configuration.map(|c| c.overlay_ports).unwrap_or_default());
        }
    }
    if let Some(text) = read_json(&dir.join("vcpkg-configuration.json")) {
        if let Ok(c) = serde_json::from_str::<VcpkgConfiguration>(&text) {
            entries.extend(c.overlay_ports);
        }
    }
    for entry in entries {
        let Ok(path) = std::fs::canonicalize(dir.join(&entry)) else { continue };
        if !path.starts_with(root) || !path.is_dir() {
            continue;
        }
        let port_dirs: Vec<PathBuf> = if path.join(VCPKG_MANIFEST).is_file() {
            vec![path]
        } else {
            let mut dirs: Vec<PathBuf> = std::fs::read_dir(&path)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.join(VCPKG_MANIFEST).is_file())
                .collect();
            dirs.sort();
            dirs
        };
        for port_dir in port_dirs {
            let manifest_path = port_dir.join(VCPKG_MANIFEST);
            let Some(text) = read_json(&manifest_path) else { continue };
            let Ok(m) = serde_json::from_str::<VcpkgManifest>(&text) else {
                // Spec 2007 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::VCPKG, &manifest_path);
                tracing::warn!(target: "waybill::scan_fs::package_db::vcpkg", path = %manifest_path.display(), "vcpkg: an overlay port's manifest does not parse; skipped");
                continue;
            };
            let name = m.name.clone().or_else(|| port_dir.file_name().map(|n| n.to_string_lossy().into_owned()));
            let Some(name) = name else { continue };
            let version = m.version.or(m.version_semver).or(m.version_date).or(m.version_string);
            let dependencies = m
                .dependencies
                .iter()
                .map(|d| match d {
                    Dependency::Simple(n) => (n.clone(), false),
                    Dependency::Detailed { name, host, .. } => (name.clone(), *host),
                })
                .collect();
            out.entry(name).or_insert(OverlayPort {
                manifest: manifest_path,
                version,
                port_version: m.port_version.unwrap_or(0),
                license: m.license,
                dependencies,
            });
        }
    }
    out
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

#[cfg(test)]
fn read_manifest(manifest_path: &Path) -> Vec<PackageDbEntry> {
    read_manifest_with(manifest_path, &std::collections::BTreeMap::new())
}

fn read_manifest_with(
    manifest_path: &Path,
    ports: &std::collections::BTreeMap<String, OverlayPort>,
) -> Vec<PackageDbEntry> {
    if !manifest_path.is_file() {
        return Vec::new();
    }
    let source_path = manifest_path.to_string_lossy().to_string();
    let raw = match std::fs::read_to_string(manifest_path) {
        Ok(s) => s,
        Err(e) => {
            // Spec 2007 (#2156): the document says so.
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::VCPKG, manifest_path);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::vcpkg",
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
            // Spec 2007 (#2156): the document says so.
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::VCPKG, manifest_path);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::vcpkg",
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
            Dependency::Detailed { name, version_ge, .. } => {
                (name.clone(), version_ge.clone())
            }
        };
        // Spec 1979 (FR-012, FR-013): an overlay port provides this
        // dependency, so its version and licence are the port's, and the
        // port's own dependencies are its dependencies, not the project's.
        if let Some(port) = ports.get(&name) {
            entries.extend(port_entries(&name, port, ports));
            continue;
        }
        // Override wins per spec Edge Cases: it pins a version.
        if let Some(pinned) = override_versions.get(&name) {
            if let Some(entry) = build_entry(&name, pinned, &source_path) {
                entries.push(entry);
            }
            continue;
        }
        let Some(mut entry) = build_entry(&name, "", &source_path) else {
            continue;
        };
        // Spec 1981 (#2079, FR-009): `version>=` is a floor. What is built
        // comes from the baseline and every other constraint, so the floor
        // is a requirement range on a versionless, design-tier component,
        // never its version.
        if let Some(floor) = declared_version {
            entry.requirement_ranges = vec![format!(">={floor}")];
            entry.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Design);
            entry.extra_annotations.insert(
                "waybill:unresolved-reason".to_string(),
                serde_json::Value::String(FLOOR_REASON.to_string()),
            );
        }
        entries.push(entry);
    }
    entries
}

/// Spec 1979 (FR-012, FR-012a, FR-013): the dependency `name` an overlay
/// port provides, at the port's upstream version, with its licence and a
/// non-zero `port-version` (C344), and an entry for each of the port's own
/// dependencies, sourced from the port's manifest: `host: true` ones at
/// build scope. A port dependency that another overlay port provides takes
/// that port's version and licence.
fn port_entries(
    name: &str,
    port: &OverlayPort,
    ports: &std::collections::BTreeMap<String, OverlayPort>,
) -> Vec<PackageDbEntry> {
    let port_source = port.manifest.to_string_lossy().to_string();
    let mut out = Vec::new();
    let Some(mut entry) = build_entry(name, port.version.as_deref().unwrap_or(""), &port_source) else {
        return out;
    };
    entry.licenses = port_licence(port);
    if port.port_version > 0 {
        entry.extra_annotations.insert(PORT_VERSION_KEY.to_string(), serde_json::json!(port.port_version.to_string()));
    }
    entry.depends = port.dependencies.iter().map(|(n, _)| n.clone()).collect();
    out.push(entry);
    for (dep, host) in &port.dependencies {
        let provider = ports.get(dep).filter(|p| p.manifest != port.manifest);
        let version = provider.and_then(|p| p.version.as_deref()).unwrap_or("");
        let Some(mut e) = build_entry(dep, version, &port_source) else { continue };
        if let Some(p) = provider {
            e.licenses = port_licence(p);
        }
        if *host {
            e.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Build);
        }
        out.push(e);
    }
    out
}

/// A port's `license`, declared, through the rule every manifest licence
/// follows (`declared_license::resolve`).
fn port_licence(port: &OverlayPort) -> Vec<waybill_common::types::license::SpdxExpression> {
    port.license
        .as_deref()
        .map(|raw| waybill_catalog::declared_license::resolve(raw, &port.manifest).into_licenses())
        .unwrap_or_default()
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

/// C151 reason for a `version>=` floor no override pins (spec 1981).
const FLOOR_REASON: &str = "a version>= floor only; no override pins a version";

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
            waybill_common::types::vocab::set_source_mechanism(&mut a, waybill_common::types::vocab::SourceMechanism::VcpkgManifest);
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
    /// Spec 1981 (#2079): a floor is a requirement, not the version built.
    fn detailed_dependency_with_version_ge_is_versionless_with_floor_range() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("vcpkg.json"),
            r#"{"dependencies": [{"name": "openssl", "version>=": "3.0.0"}]}"#,
        )
        .unwrap();
        let entries = read(tmp.path());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].purl.as_str(), "pkg:vcpkg/openssl");
        assert_eq!(entries[0].version, "");
        assert_eq!(entries[0].requirement_ranges, vec![">=3.0.0".to_string()]);
        assert_eq!(entries[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
        assert!(entries[0].extra_annotations.contains_key("waybill:unresolved-reason"));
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
