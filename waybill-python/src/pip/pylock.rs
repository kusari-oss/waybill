//! Spec 2011 (#2039): `pylock.toml` and `pylock.<name>.toml` (PEP 751), read
//! as `uv.lock` is: one component per `[[packages]]` table, at the source
//! tier. Markers and dependency groups are not evaluated (D6).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use waybill_common::types::hash::ContentHash;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use waybill_catalog::entry::PackageDbEntry;
use super::{build_pypi_purl_str, normalize_pypi_name_for_purl};
use waybill_catalog::catalog::losses::{self, Lost};
use waybill_catalog::walk_registry::ReaderId;

/// C157's value for a component a `pylock.toml` locks.
const FORMAT: &str = "pylock";

/// The PEP 751 file names in `dir`, sorted: `pylock.toml`, and
/// `pylock.<name>.toml` where `<name>` holds no dot.
pub(super) fn pylock_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = read
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(is_pylock_name))
        .collect();
    out.sort();
    out
}

fn is_pylock_name(name: &str) -> bool {
    name == "pylock.toml"
        || name
            .strip_prefix("pylock.")
            .and_then(|r| r.strip_suffix(".toml"))
            .is_some_and(|n| !n.is_empty() && !n.contains('.'))
}

/// Every PEP 751 lock in `dir`.
pub(super) fn read_pylocks(dir: &Path) -> Option<Vec<PackageDbEntry>> {
    let mut out = Vec::new();
    for path in pylock_files(dir) {
        out.extend(read_pylock(&path));
    }
    if out.is_empty() { None } else { Some(out) }
}

fn read_pylock(path: &Path) -> Vec<PackageDbEntry> {
    let Ok(text) = std::fs::read_to_string(path) else {
        losses::unreadable(ReaderId::PIP, path);
        return Vec::new();
    };
    let parsed: toml::Value = match toml::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            losses::unreadable(ReaderId::PIP, path);
            tracing::warn!(target: "waybill::scan_fs::package_db::pip::pylock", path = %path.display(), error = %e, "pylock.toml parse failed; skipping");
            return Vec::new();
        }
    };
    // PEP 751: a reader rejects a major version it does not know.
    let version = parsed.get("lock-version").and_then(|v| v.as_str()).unwrap_or("");
    if version.split('.').next() != Some("1") {
        losses::lost(ReaderId::PIP, path, Lost::UnsupportedVersion);
        tracing::warn!(target: "waybill::scan_fs::package_db::pip::pylock", path = %path.display(), lock_version = %version, "pylock.toml: unsupported lock-version; skipping");
        return Vec::new();
    }
    parse_pylock(&parsed, path)
}

/// One `[[packages]]` table's source.
enum Source<'a> {
    Index,
    Git { url: &'a str, commit: &'a str },
    Directory { path: &'a str },
    Archive { location: String, local: bool },
}

fn str_of<'a>(tbl: &'a toml::value::Table, k: &str) -> &'a str {
    tbl.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

fn source_of(t: &toml::value::Table) -> Source<'_> {
    if let Some(vcs) = t.get("vcs").and_then(|v| v.as_table()) {
        if str_of(vcs, "type") == "git" {
            let commit = str_of(vcs, "commit-id");
            let commit = if commit.is_empty() { str_of(vcs, "requested-revision") } else { commit };
            let url = if str_of(vcs, "url").is_empty() { str_of(vcs, "path") } else { str_of(vcs, "url") };
            return Source::Git { url, commit };
        }
        return Source::Archive { location: str_of(vcs, "url").to_string(), local: false };
    }
    if let Some(dir) = t.get("directory").and_then(|v| v.as_table()) {
        return Source::Directory { path: str_of(dir, "path") };
    }
    if let Some(archive) = t.get("archive").and_then(|v| v.as_table()) {
        let url = str_of(archive, "url");
        return if url.is_empty() {
            Source::Archive { location: format!("file://{}", str_of(archive, "path")), local: true }
        } else {
            Source::Archive { location: url.to_string(), local: false }
        };
    }
    Source::Index
}

fn purl_str(name: &str, version: &str, source: &Source<'_>, source_path: &str) -> String {
    match source {
        Source::Git { url, commit } => {
            let vcs_url = super::uv_lock::git_vcs_url(url, commit, source_path);
            let version = (!version.is_empty()).then_some(version);
            Purl::from_parts("pypi", &normalize_pypi_name_for_purl(name), version, &[("vcs_url", &vcs_url)])
                .map(|p| p.as_str().to_string())
                .unwrap_or_else(|_| build_pypi_purl_str(name, version.unwrap_or("")))
        }
        Source::Directory { .. } | Source::Archive { .. } => {
            if version.is_empty() {
                format!("pkg:generic/{}", encode_purl_segment(name))
            } else {
                format!("pkg:generic/{}@{}", encode_purl_segment(name), encode_purl_segment(version))
            }
        }
        Source::Index => build_pypi_purl_str(name, version),
    }
}

/// The sha256 hashes of `sdist`, `wheels[]` and `archive`, which PEP 751
/// records as `hashes = { sha256 = "<hex>" }`.
fn hashes_of(t: &toml::value::Table) -> Vec<ContentHash> {
    let from = |tbl: &toml::value::Table| -> Option<ContentHash> {
        let hex = tbl.get("hashes")?.as_table()?.get("sha256")?.as_str()?;
        ContentHash::sha256(hex).ok()
    };
    let mut out: Vec<ContentHash> = Vec::new();
    for key in ["sdist", "archive"] {
        if let Some(h) = t.get(key).and_then(|v| v.as_table()).and_then(from) {
            out.push(h);
        }
    }
    for w in t.get("wheels").and_then(|v| v.as_array()).into_iter().flatten() {
        if let Some(h) = w.as_table().and_then(from) {
            out.push(h);
        }
    }
    out.sort_by(|a, b| a.value.as_str().cmp(b.value.as_str()));
    out.dedup_by(|a, b| a.value.as_str() == b.value.as_str());
    out
}

/// The artifact URL, as uv.lock's (#800): the sdist's, else the only wheel's.
fn artifact_url(t: &toml::value::Table) -> Option<&str> {
    if let Some(u) = t.get("sdist").and_then(|v| v.as_table()).and_then(|s| s.get("url")).and_then(|v| v.as_str()) {
        return Some(u);
    }
    let wheels = t.get("wheels")?.as_array()?;
    match wheels.as_slice() {
        [only] => only.as_table()?.get("url")?.as_str(),
        _ => None,
    }
}

pub fn parse_pylock(root: &toml::Value, path: &Path) -> Vec<PackageDbEntry> {
    let source_path = path.to_string_lossy().into_owned();
    let Some(packages) = root.get("packages").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let tables: Vec<&toml::value::Table> = packages.iter().filter_map(|p| p.as_table()).collect();
    let name_of = |t: &toml::value::Table| t.get("name").and_then(|v| v.as_str()).map(str::trim).unwrap_or("").to_string();
    let version_of = |t: &toml::value::Table| t.get("version").and_then(|v| v.as_str()).map(str::trim).unwrap_or("").to_string();
    // An edge names a package by name, and by version where the lock has
    // several: resolved to this lock's entry, as uv.lock's are.
    let mut purl_of: HashMap<(String, String), String> = HashMap::new();
    let mut only_version: HashMap<String, Option<String>> = HashMap::new();
    for t in &tables {
        let name = name_of(t);
        if name.is_empty() {
            continue;
        }
        let version = version_of(t);
        let key = normalize_pypi_name_for_purl(&name);
        purl_of.insert((key.clone(), version.clone()), purl_str(&name, &version, &source_of(t), &source_path));
        only_version.entry(key).and_modify(|v| *v = None).or_insert(Some(version));
    }
    let target = |dep: &toml::Value| -> Option<String> {
        let t = dep.as_table()?;
        let name = t.get("name")?.as_str()?;
        let key = normalize_pypi_name_for_purl(name);
        let version = t
            .get("version")
            .and_then(|v| v.as_str())
            .map(|v| v.trim().to_string())
            .or_else(|| only_version.get(&key).cloned().flatten());
        let pinned = version.and_then(|v| purl_of.get(&(key, v)));
        Some(pinned.cloned().unwrap_or_else(|| name.to_string()))
    };

    let mut out = Vec::new();
    for t in tables {
        let name = name_of(t);
        if name.is_empty() {
            losses::unreadable(ReaderId::PIP, path);
            continue;
        }
        let version = version_of(t);
        let source = source_of(t);
        let purl_string = purl_str(&name, &version, &source, &source_path);
        let Ok(purl) = Purl::new(&purl_string) else {
            losses::unnamed(ReaderId::PIP, &format!("{name} {version}"), path);
            continue;
        };
        let declared = |u: &str| waybill_catalog::identifiers::sanitize::sanitize_declared_url(u, &source_path).into_owned();
        let mut extra: std::collections::BTreeMap<String, serde_json::Value> = Default::default();
        extra.insert("waybill:python-lockfile-format".to_string(), serde_json::Value::String(FORMAT.to_string()));
        let source_type = match &source {
            Source::Index => {
                if let Some(index) = t.get("index").and_then(|v| v.as_str()) {
                    let index = declared(index);
                    if index.trim_end_matches('/') != super::uv_lock::DEFAULT_PYPI_REGISTRY {
                        extra.insert("waybill:pypi-source-url".to_string(), serde_json::Value::String(index));
                    }
                }
                if let Some(url) = artifact_url(t) {
                    extra.insert(super::uv_lock::ARTIFACT_URL_KEY.to_string(), serde_json::Value::String(declared(url)));
                }
                None
            }
            Source::Git { url, commit } => {
                extra.insert("waybill:source-url".to_string(), serde_json::Value::String(format!("{}@{}", declared(url), commit)));
                Some("git".to_string())
            }
            Source::Directory { path } => {
                extra.insert("waybill:source-url".to_string(), serde_json::Value::String(format!("file://{path}")));
                Some("local".to_string())
            }
            Source::Archive { location, local } => {
                extra.insert("waybill:source-url".to_string(), serde_json::Value::String(declared(location)));
                Some(if *local { "local" } else { "url" }.to_string())
            }
        };
        // PEP 751 makes `dependencies` optional: absent says nothing.
        let depends: Vec<String> = match t.get("dependencies").and_then(|v| v.as_array()) {
            Some(arr) => arr.iter().filter_map(&target).collect(),
            None => {
                waybill_catalog::entry::DependenciesUnread::List.mark(&mut extra);
                Vec::new()
            }
        };
        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name,
            version,
            arch: None,
            source_path: source_path.clone(),
            depends,
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type,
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
            hashes: hashes_of(t),
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
            shade_relocation: None,
            extra_annotations: extra,
            binary_role: None,
        });
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn pylock_names() {
        for (name, read) in [
            ("pylock.toml", true),
            ("pylock.docs.toml", true),
            ("pylock..toml", false),
            ("pylock.a.b.toml", false),
            ("pylock.json", false),
            ("my-pylock.toml", false),
        ] {
            assert_eq!(is_pylock_name(name), read, "{name}");
        }
    }

    #[test]
    fn dependencies_resolve_to_this_lock_and_absence_is_unread() {
        let doc: toml::Value = toml::from_str(
            r#"
lock-version = "1.0"
[[packages]]
name = "A"
version = "1.0"
dependencies = [{ name = "b" }]
[[packages]]
name = "b"
version = "2.0"
"#,
        )
        .unwrap();
        let out = parse_pylock(&doc, Path::new("/x/pylock.toml"));
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].depends, vec!["pkg:pypi/b@2.0".to_string()]);
        assert!(!out[0].extra_annotations.contains_key(waybill_catalog::entry::DEPENDENCIES_UNREAD_KEY));
        assert!(out[1].extra_annotations.contains_key(waybill_catalog::entry::DEPENDENCIES_UNREAD_KEY));
    }
}
