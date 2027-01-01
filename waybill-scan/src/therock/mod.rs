//! Spec 1705 (#1541): TheRock's build manifest,
//! `share/therock/therock_manifest.json`.
//!
//! A tree built by TheRock (an install prefix, or the core wheel's
//! `_rocm_sdk_core/`) ships the manifest of the build: TheRock's own commit,
//! the ROCm release, and every submodule's repository, pinned commit and
//! patches. This reader gives each submodule the identity the git-submodule
//! reader gives a source scan of the same submodule, and TheRock itself a
//! component at its commit carrying the release (never as a version:
//! Clarification 3).
//!
//! What the reader cannot do alone is done after the binary scan
//! ([`join`]): attributing binaries to the submodule their compiled sources
//! lie under, recording a submodule as the source of the installed packages
//! built from it, and naming the renamed system libraries
//! (`lib/rocm_sysdeps/lib/librocm_sysdeps_<x>`) no record reaches.

pub mod join;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Deserialize;

use waybill_catalog::entry::PackageDbEntry;
use waybill_catalog::facts::{FactDecl, Rule};
use waybill_catalog::walk_registry::{globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext};

/// C55 value of a component this reader emits.
pub const SOURCE_MECHANISM: waybill_common::types::vocab::SourceMechanism = waybill_common::types::vocab::SourceMechanism::TherockManifest;
/// C55 value of an upstream library named for a renamed system library.
pub const SYSDEPS_MECHANISM: waybill_common::types::vocab::SourceMechanism = waybill_common::types::vocab::SourceMechanism::TherockSysdeps;
/// A submodule's path in TheRock's tree and the patches TheRock applies.
pub const ANN_SUBMODULE: &str = "waybill:therock-submodule";
/// The ROCm release a TheRock build belongs to, on TheRock's component.
pub const ANN_RELEASE: &str = "waybill:therock-release";
/// Spec 1713 (FR-013): internal; marks the `rocm` release component that a
/// manifest at the scan root names, for `root_selector`'s TheRock rung.
/// Never emitted (`root_selector::is_internal_emission_key`).
pub const RELEASE_ROOT_KEY: &str = "waybill:therock-release-root";
/// Spec 1713: where a manifest names the whole tree it is in.
const ROOT_MANIFEST: &str = "share/therock/therock_manifest.json";

const MANIFEST: &str = "therock_manifest.json";
/// TheRock's repository. The manifest records only its commit; it is
/// TheRock's own output, so the repository is TheRock's.
const THEROCK_URL: &str = "https://github.com/ROCm/TheRock";

/// Spec 1705 FR-008: every submodule path of every manifest, for the binary
/// scan's embedded-path extraction. Internal.
pub static SUBMODULE_PATHS: FactDecl<BTreeSet<String>> =
    FactDecl { id: "therock-submodule-paths", rule: Rule::KeepFirst, to_json: None };

#[derive(Debug, Deserialize)]
struct Manifest {
    the_rock_commit: String,
    #[serde(default)]
    rocm_package_version: Option<String>,
    #[serde(default)]
    rocm_version: Option<String>,
    #[serde(default)]
    submodules: Vec<RawSubmodule>,
}

#[derive(Debug, Deserialize)]
struct RawSubmodule {
    submodule_name: String,
    submodule_path: String,
    #[serde(default)]
    submodule_url: Option<String>,
    pin_sha: String,
    #[serde(default)]
    patches: Vec<String>,
}

fn is_commit(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Default)]
struct State {
    paths: BTreeSet<PathBuf>,
}

fn on_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    if !is_manifest(path) {
        return;
    }
    let Some(state) = ctx.state::<Mutex<State>>(ReaderId::THEROCK) else { return };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.paths.insert(path.to_path_buf());
}

/// `<…>/share/therock/therock_manifest.json`.
fn is_manifest(path: &Path) -> bool {
    path.file_name().and_then(|s| s.to_str()) == Some(MANIFEST)
        && path.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str()) == Some("therock")
        && path.parent().and_then(Path::parent).and_then(|p| p.file_name()).and_then(|s| s.to_str()) == Some("share")
}

fn registration() -> anyhow::Result<ReaderRegistration> {
    Ok(ReaderRegistration {
        reader_id: ReaderId::THEROCK,
        state: Some(Arc::new(Mutex::new(State::default()))),
        patterns: globset_from_patterns(&["**/therock_manifest.json"])?,
        on_file: Some(on_file),
        on_dir: None,
        descend_into: None,
    })
}

/// Spec 1705: this reader as a cataloger.
pub struct TheRockCataloger;

impl waybill_catalog::catalog::Cataloger for TheRockCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("generic"), Ecosystem("github"), Tier("source"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        ReaderId::THEROCK
    }

    fn covers(&self) -> &'static [&'static str] {
        // The git-submodule reader's identities: a forge PURL for the
        // repositories TheRock pins (all on GitHub), else generic.
        &["generic", "github"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        let paths = registration
            .state
            .as_ref()
            .and_then(|s| s.downcast_ref::<Mutex<State>>())
            .map(|m| match m.lock() {
                Ok(mut g) => std::mem::take(&mut g.paths),
                Err(p) => std::mem::take(&mut p.into_inner().paths),
            })
            .unwrap_or_default();
        let mut entries = Vec::new();
        let mut submodule_paths = BTreeSet::new();
        for path in paths {
            read_manifest(&path, ctx.root, &mut entries, &mut submodule_paths);
        }
        let out = waybill_catalog::catalog::CatalogOutput::from_entries(entries);
        Ok(if submodule_paths.is_empty() { out } else { out.with_fact(&SUBMODULE_PATHS, submodule_paths) })
    }
}

/// One manifest: TheRock's component, and one per submodule pinned to a
/// commit. A file that does not parse is skipped with a warning.
fn read_manifest(path: &Path, root: &Path, entries: &mut Vec<PackageDbEntry>, paths: &mut BTreeSet<String>) {
    let manifest: Manifest = match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| {
        serde_json::from_slice(&b).map_err(|e| e.to_string())
    }) {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::therock", reader = "therock", path = %path.display(), error = %e, "TheRock manifest skipped");
            waybill_catalog::catalog::losses::unreadable(ReaderId::THEROCK, path);
            return;
        }
    };
    let rel = path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/");
    let mut submodule_purls = Vec::new();
    for s in &manifest.submodules {
        if !is_commit(&s.pin_sha) {
            tracing::warn!(target: "waybill::scan_fs::package_db::therock", reader = "therock", submodule = %s.submodule_name, pin = %s.pin_sha, "TheRock submodule pin is not a commit; skipped");
            waybill_catalog::catalog::losses::form_not_read(ReaderId::THEROCK, &format!("{} {}", s.submodule_name, s.pin_sha), path);
            continue;
        }
        let Some(id) = waybill_catalog::git_submodule_identity::identity(
            s.submodule_url.as_deref(),
            None,
            Path::new(&s.submodule_path),
            &s.pin_sha,
        ) else {
            waybill_catalog::catalog::losses::unnamed(ReaderId::THEROCK, &s.submodule_path, path);
            continue;
        };
        paths.insert(s.submodule_path.trim_matches('/').to_string());
        let mut ann = BTreeMap::new();
        waybill_common::types::vocab::set_source_mechanism(&mut ann, SOURCE_MECHANISM);
        ann.insert(
            ANN_SUBMODULE.to_string(),
            serde_json::json!({ "name": s.submodule_name, "path": s.submodule_path, "patches": s.patches, "url": id.url }),
        );
        submodule_purls.push(id.purl.as_str().to_string());
        entries.push(entry(id.purl, id.name, s.pin_sha.clone(), path, Vec::new(), ann));
    }
    if !is_commit(&manifest.the_rock_commit) {
        tracing::warn!(target: "waybill::scan_fs::package_db::therock", reader = "therock", commit = %manifest.the_rock_commit, "TheRock commit is not a commit; TheRock component skipped");
        waybill_catalog::catalog::losses::form_not_read(ReaderId::THEROCK, &format!("the_rock_commit {}", manifest.the_rock_commit), path);
        return;
    }
    let Some(id) =
        waybill_catalog::git_submodule_identity::identity(Some(THEROCK_URL), None, Path::new("TheRock"), &manifest.the_rock_commit)
    else {
        return;
    };
    let mut ann = BTreeMap::new();
    waybill_common::types::vocab::set_source_mechanism(&mut ann, SOURCE_MECHANISM);
    ann.insert(
        ANN_RELEASE.to_string(),
        serde_json::json!({
            "manifest": rel,
            "rocm_package_version": manifest.rocm_package_version,
            "rocm_version": manifest.rocm_version,
        }),
    );
    let therock_purl = id.purl.as_str().to_string();
    entries.push(entry(id.purl, id.name, manifest.the_rock_commit.clone(), path, submodule_purls, ann));
    // Spec 1713 (FR-013, FR-014): a manifest at the scan root names the
    // release the tree is: `pkg:generic/rocm@<rocm_package_version>`, built
    // from TheRock at its commit. TheRock keeps its commit as its version
    // (spec 1705); the release is the root's.
    let Some(release) = manifest.rocm_package_version.as_deref().filter(|v| !v.is_empty()) else { return };
    if rel != ROOT_MANIFEST {
        return;
    }
    let Ok(purl) = waybill_common::types::purl::Purl::new(&format!(
        "pkg:generic/rocm@{}",
        waybill_common::types::purl::encode_purl_segment(release)
    )) else {
        tracing::warn!(target: "waybill::scan_fs::package_db::therock", reader = "therock", release, "TheRock release is not a PURL version; no release root");
        return;
    };
    let mut ann = BTreeMap::new();
    waybill_common::types::vocab::set_source_mechanism(&mut ann, SOURCE_MECHANISM);
    ann.insert("waybill:component-role".to_string(), serde_json::json!("main-module"));
    ann.insert(RELEASE_ROOT_KEY.to_string(), serde_json::json!(true));
    ann.insert(
        join::SOURCE_VCS_KEY.to_string(),
        serde_json::json!([format!("git+{THEROCK_URL}@{}", manifest.the_rock_commit)]),
    );
    entries.push(entry(purl, "rocm".to_string(), release.to_string(), path, vec![therock_purl], ann));
}

fn entry(
    purl: waybill_common::types::purl::Purl,
    name: String,
    commit: String,
    manifest: &Path,
    depends: Vec<String>,
    extra_annotations: BTreeMap<String, serde_json::Value>,
) -> PackageDbEntry {
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name,
        version: commit,
        arch: None,
        source_path: manifest.to_string_lossy().into_owned(),
        depends,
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
        extra_annotations,
        binary_role: None,
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1705_only_share_therock_manifests_are_read() {
        assert!(is_manifest(Path::new("/x/share/therock/therock_manifest.json")));
        assert!(is_manifest(Path::new("/x/_rocm_sdk_core/share/therock/therock_manifest.json")));
        assert!(!is_manifest(Path::new("/x/therock/therock_manifest.json")));
        assert!(!is_manifest(Path::new("/x/share/other/therock_manifest.json")));
    }

    #[test]
    fn s1705_a_commit_is_forty_hex_digits() {
        assert!(is_commit("4230b2b515f3cd055f19e41da06cdf0b3b24b2de"));
        assert!(!is_commit("main"));
        assert!(!is_commit("4230b2b5"));
    }
}
