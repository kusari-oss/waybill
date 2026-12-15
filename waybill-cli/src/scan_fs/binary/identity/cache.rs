//! Spec 1962 (research R6): the identity corpus cache.
//!
//! ```text
//! <root>/<commit>/meta.json            {"commit", "date"}
//! <root>/<commit>/libraries/*.json     that commit's entries
//! <root>/current.json                  {"commit", "date", "fetched_at"}
//! ```
//!
//! `<root>` is `WAYBILL_IDENTITY_CACHE_DIR`, else
//! `$XDG_CACHE_HOME/waybill/identity`, else `~/.cache/waybill/identity`.
//! A commit's directory is written whole, under a temporary name, then
//! renamed; `current.json` likewise. Only `waybill corpus update` writes
//! `current.json`; `--corpus-rev` adds commit directories and never changes
//! it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const CACHE_ENV: &str = "WAYBILL_IDENTITY_CACHE_DIR";

pub fn root() -> PathBuf {
    if let Some(p) = std::env::var_os(CACHE_ENV).filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|p| !p.is_empty()) {
        return PathBuf::from(xdg).join("waybill").join("identity");
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default();
    PathBuf::from(home).join(".cache").join("waybill").join("identity")
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Meta {
    commit: String,
    date: Option<String>,
}

/// `current.json`: the commit `waybill corpus update` last took.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Current {
    pub commit: String,
    pub date: Option<String>,
    pub fetched_at: String,
}

fn io(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// Writes `bytes` to `path` through a temporary file in the same directory
/// and a rename, so a reader never sees half a file.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path.parent().ok_or_else(|| io(path, "no parent directory"))?;
    std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    let tmp = dir.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
    std::fs::write(&tmp, bytes).map_err(|e| io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        io(path, e)
    })
}

/// Stores commit `commit`'s entries. A commit already cached is left as
/// it is: a commit's contents never change.
pub fn store(root: &Path, commit: &str, date: Option<&str>, files: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let dest = root.join(commit);
    if dest.join("meta.json").is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(root).map_err(|e| io(root, e))?;
    let staging = root.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
    let write = || -> Result<(), String> {
        let libraries = staging.join("libraries");
        std::fs::create_dir_all(&libraries).map_err(|e| io(&libraries, e))?;
        for (name, bytes) in files {
            if name.contains('/') || name.contains('\\') || name.starts_with('.') {
                return Err(format!("{name:?} is not a file name"));
            }
            std::fs::write(libraries.join(name), bytes).map_err(|e| io(&libraries.join(name), e))?;
        }
        let meta = serde_json::to_vec_pretty(&Meta { commit: commit.into(), date: date.map(str::to_string) })
            .map_err(|e| e.to_string())?;
        std::fs::write(staging.join("meta.json"), meta).map_err(|e| io(&staging, e))?;
        Ok(())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&staging, &dest) {
        let _ = std::fs::remove_dir_all(&staging);
        // Another writer stored the same commit first.
        if dest.join("meta.json").is_file() {
            return Ok(());
        }
        return Err(io(&dest, e));
    }
    Ok(())
}

/// The full commit of the cached directory `rev` names: the commit itself,
/// or the one cached commit it begins. `None` when none, or more than one,
/// matches.
pub fn find(root: &Path, rev: &str) -> Option<String> {
    let mut matches: Vec<String> = std::fs::read_dir(root)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.len() == 40 && n.starts_with(rev))
        .filter(|n| root.join(n).join("meta.json").is_file())
        .collect();
    matches.sort();
    (matches.len() == 1).then(|| matches.remove(0))
}

/// A cached commit: its entries' files, by name, and its date.
#[derive(Debug, PartialEq, Eq)]
pub struct Cached {
    pub files: BTreeMap<String, Vec<u8>>,
    pub date: Option<String>,
}

/// A cached commit's entries and date.
pub fn read(root: &Path, commit: &str) -> Result<Cached, String> {
    let dir = root.join(commit);
    let meta_path = dir.join("meta.json");
    let meta: Meta = serde_json::from_slice(&std::fs::read(&meta_path).map_err(|e| io(&meta_path, e))?)
        .map_err(|e| io(&meta_path, e))?;
    if meta.commit != commit {
        return Err(io(&meta_path, format!("names commit {}", meta.commit)));
    }
    let files = super::decode::json_files(&dir.join("libraries")).map_err(|e| e.to_string())?;
    Ok(Cached { files, date: meta.date })
}

/// `current.json`, if `waybill corpus update` has written one.
pub fn current(root: &Path) -> Result<Option<Current>, String> {
    let path = root.join("current.json");
    match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|e| io(&path, e)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(&path, e)),
    }
}

pub fn write_current(root: &Path, current: &Current) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(current).map_err(|e| e.to_string())?;
    write_atomically(&root.join("current.json"), &bytes)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1962_store_find_read_and_current() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let sha = format!("ab{}", "0".repeat(38));
        let files: BTreeMap<String, Vec<u8>> = [("index.json".to_string(), b"{}".to_vec())].into_iter().collect();
        store(root, &sha, Some("2026-12-01T00:00:00Z"), &files).unwrap();
        store(root, &sha, None, &BTreeMap::new()).unwrap();
        assert_eq!(read(root, &sha).unwrap(), Cached { files, date: Some("2026-12-01T00:00:00Z".into()) }, "a stored commit is not rewritten");
        assert_eq!(find(root, "ab00"), Some(sha.clone()));
        assert_eq!(find(root, &sha), Some(sha.clone()));
        assert_eq!(find(root, "cd00"), None);
        let other = format!("ab{}", "1".repeat(38));
        store(root, &other, None, &BTreeMap::new()).unwrap();
        assert_eq!(find(root, "ab"), None, "an ambiguous prefix names nothing");

        assert_eq!(current(root).unwrap(), None);
        let c = Current { commit: sha.clone(), date: None, fetched_at: "2026-12-15T00:00:00Z".into() };
        write_current(root, &c).unwrap();
        assert_eq!(current(root).unwrap(), Some(c));
        std::fs::write(root.join("current.json"), b"{").unwrap();
        assert!(current(root).is_err());
        assert!(!std::fs::read_dir(root).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".tmp-")));
        assert!(store(root, &"c".repeat(40), None, &[("../x.json".to_string(), Vec::new())].into_iter().collect()).is_err());
    }
}
