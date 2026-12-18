//! Spec 1977 (#2023, research R6): a git-sourced crate's licence, read from
//! its own manifest in cargo's git checkout cache on the scanning host
//! (`contracts/git-crate-licence.md`).
//!
//! The checkout is identified by commit, not by cargo's directory hash
//! (which cargo changed in 1.85): a candidate counts only if its `HEAD`
//! resolves to the full commit `Cargo.lock` pinned. A git commit names its
//! whole tree, so that checkout holds exactly the pinned content whatever
//! repository it was fetched from, and a same-named fork at another commit
//! (`korran/ufmt` beside `ufmt`) never matches. Refs are read as files; no
//! git process runs here.
//!
//! The host's cache is outside the scanned tree, so every licence taken
//! from it is marked (C340, Constitution XII). Directory scans only: an
//! image's crates are not the host's.

use std::path::{Path, PathBuf};

use waybill_common::types::license::SpdxExpression;

use crate::scan_fs::package_db::PackageDbEntry;

/// C340's key.
pub(crate) const HOST_CACHE_FACTS_KEY: &str = "waybill:host-cache-facts";

/// The manifest walk's bounds: depth below the checkout, and manifests read.
const MAX_DEPTH: usize = 6;
const MAX_MANIFESTS: usize = 2000;

/// The host's cargo home: `$CARGO_HOME`, else `~/.cargo`.
fn cargo_home() -> Option<PathBuf> {
    if let Some(h) = std::env::var_os("CARGO_HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".cargo"))
}

/// The commit `HEAD` names in the checkout `dir`: a hex object name, or
/// one `ref:` followed through `.git/<ref>` or `.git/packed-refs`.
pub(crate) fn resolve_head(dir: &Path) -> Option<String> {
    let git = dir.join(".git");
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    let Some(reference) = head.strip_prefix("ref: ") else {
        return Some(head.to_string());
    };
    if let Ok(v) = std::fs::read_to_string(git.join(reference)) {
        return Some(v.trim().to_string());
    }
    let packed = std::fs::read_to_string(git.join("packed-refs")).ok()?;
    packed.lines().find_map(|l| {
        let (oid, name) = l.split_once(' ')?;
        (name.trim() == reference).then(|| oid.to_string())
    })
}

/// Every complete checkout of `commit` in `home`'s cache.
fn checkouts_at(home: &Path, commit: &str) -> Vec<PathBuf> {
    let Ok(repos) = std::fs::read_dir(home.join("git").join("checkouts")) else { return Vec::new() };
    let mut out = Vec::new();
    for repo in repos.flatten() {
        let Ok(revs) = std::fs::read_dir(repo.path()) else { continue };
        for rev in revs.flatten() {
            let name = rev.file_name().to_string_lossy().into_owned();
            if name.len() < 7 || !commit.starts_with(&name) {
                continue;
            }
            let dir = rev.path();
            if dir.join(".cargo-ok").exists() && resolve_head(&dir).as_deref() == Some(commit) {
                out.push(dir);
            }
        }
    }
    out.sort();
    out
}

/// Every `Cargo.toml` under `dir`, depth-bounded, not entering `.git` or
/// `target`, not following symlinks, sorted.
pub(crate) fn manifests(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let name = e.file_name();
            if t.is_dir() && !t.is_symlink() && depth < MAX_DEPTH && name != ".git" && name != "target" {
                stack.push((e.path(), depth + 1));
            } else if t.is_file() && name == "Cargo.toml" && out.len() < MAX_MANIFESTS {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out
}

/// The licence the manifest of `name` at `version` declares in the
/// checkout `dir`, with workspace inheritance. `None` when no manifest
/// matches or it declares none.
fn licence_in(dir: &Path, name: &str, version: &str) -> Vec<SpdxExpression> {
    let all = manifests(dir);
    let workspace = super::WorkspaceContext::build_from_manifests(&all);
    for manifest in &all {
        let Ok(text) = std::fs::read_to_string(manifest) else { continue };
        let Ok(parsed) = toml::from_str::<toml::Value>(&text) else { continue };
        let Some(package) = parsed.get("package") else { continue };
        if package.get("name").and_then(|v| v.as_str()) != Some(name) {
            continue;
        }
        let manifest_dir = manifest.parent().unwrap_or(dir);
        let declared_version = match package.get("version") {
            Some(v) if v.as_str().is_some() => v.as_str().map(str::to_string),
            Some(v) if v.get("workspace").and_then(|w| w.as_bool()) == Some(true) => {
                workspace.lookup_for_member(manifest_dir).map(str::to_string)
            }
            _ => None,
        };
        if declared_version.as_deref() != Some(version) {
            continue;
        }
        return super::resolve_cargo_declared_license(manifest, manifest_dir, package, &workspace).into_licenses();
    }
    Vec::new()
}

/// The pinned commit of a git-sourced lock entry, from its purl's
/// `vcs_url` (`git+<url>@<commit>`, spec 1971).
fn pinned_commit(entry: &PackageDbEntry) -> Option<String> {
    let vcs = entry.purl.qualifier("vcs_url")?;
    let (_, commit) = vcs.rsplit_once('@')?;
    let is_hex = (commit.len() == 40 || commit.len() == 64) && commit.bytes().all(|b| b.is_ascii_hexdigit());
    is_hex.then(|| commit.to_ascii_lowercase())
}

/// Give each git-sourced entry with no licence the licence its own
/// manifest declares in the host's checkout cache, marked with C340.
/// Returns how many entries gained one.
pub(crate) fn apply(entries: &mut [PackageDbEntry]) -> usize {
    let Some(home) = cargo_home() else { return 0 };
    let mut by_commit: std::collections::HashMap<String, Vec<PathBuf>> = std::collections::HashMap::new();
    let mut gained = 0;
    for e in entries.iter_mut() {
        if e.source_type.as_deref() != Some("git") || !e.licenses.is_empty() {
            continue;
        }
        let Some(commit) = pinned_commit(e) else { continue };
        let dirs = by_commit.entry(commit.clone()).or_insert_with(|| checkouts_at(&home, &commit));
        // Several checkouts at one commit hold the same tree.
        let Some(dir) = dirs.first() else { continue };
        let licences = licence_in(dir, &e.name, &e.version);
        if licences.is_empty() {
            continue;
        }
        e.licenses = licences;
        e.extra_annotations.insert(
            HOST_CACHE_FACTS_KEY.to_string(),
            serde_json::json!({"cache": "cargo-git-checkout", "fields": ["licenses"]}),
        );
        gained += 1;
    }
    if gained > 0 {
        tracing::info!(gained, "cargo: git crate licences read from the host's checkout cache");
    }
    gained
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    const C: &str = "1d0743c1ffffc68bc05ca8eeb81c166192863f33";

    fn checkout(dir: &Path, head: &str, refs: &[(&str, &str)], packed: Option<&str>) {
        std::fs::create_dir_all(dir.join(".git/refs/heads")).unwrap();
        std::fs::write(dir.join(".git/HEAD"), head).unwrap();
        for (r, v) in refs {
            std::fs::write(dir.join(".git").join(r), v).unwrap();
        }
        if let Some(p) = packed {
            std::fs::write(dir.join(".git/packed-refs"), p).unwrap();
        }
    }

    #[test]
    fn s1977_head_resolution() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("detached");
        checkout(&d, &format!("{C}\n"), &[], None);
        assert_eq!(resolve_head(&d).as_deref(), Some(C));
        let d = t.path().join("loose");
        checkout(&d, "ref: refs/heads/main\n", &[("refs/heads/main", &format!("{C}\n"))], None);
        assert_eq!(resolve_head(&d).as_deref(), Some(C));
        let d = t.path().join("packed");
        checkout(&d, "ref: refs/heads/main\n", &[], Some(&format!("# pack-refs with: peeled\n{C} refs/heads/main\n")));
        assert_eq!(resolve_head(&d).as_deref(), Some(C));
        let d = t.path().join("missing");
        checkout(&d, "ref: refs/heads/main\n", &[], None);
        assert_eq!(resolve_head(&d), None);
    }

    #[test]
    fn s1977_the_manifest_walk_is_bounded_and_skips_build_output() {
        let t = tempfile::tempdir().unwrap();
        for p in ["Cargo.toml", "a/Cargo.toml", "target/x/Cargo.toml", ".git/Cargo.toml", "1/2/3/4/5/6/Cargo.toml", "1/2/3/4/5/6/7/Cargo.toml"] {
            let f = t.path().join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "").unwrap();
        }
        let got: Vec<String> = manifests(t.path()).iter().map(|p| p.strip_prefix(t.path()).unwrap().to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(got, ["1/2/3/4/5/6/Cargo.toml", "Cargo.toml", "a/Cargo.toml"]);
    }
}
