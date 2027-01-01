//! Spec 1962 (research R6): the identity corpus cache.
//!
//! ```text
//! <root>/<commit>/meta.json            {"commit", "date"}
//! <root>/<commit>/libraries/*.json     that commit's entries
//! <root>/<commit>/symbols/*.json       its symbol sets (spec 1965; empty
//!                                      when the commit has none)
//! <root>/current.json                  {"commit", "date", "fetched_at"}
//! ```
//!
//! A commit directory with no `symbols/` was written by a waybill from
//! before spec 1965. It is not taken for a commit with no symbol sets:
//! reading it fails, and storing the commit again replaces it.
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

/// Whether commit `commit` is cached by this waybill: its `meta.json` and
/// its `symbols/` directory are both there.
pub fn is_complete(root: &Path, commit: &str) -> bool {
    let dest = root.join(commit);
    dest.join("meta.json").is_file() && dest.join("symbols").is_dir() && dest.join("cpe").is_dir()
}

/// Stores commit `commit`'s files. A commit already cached is left as it
/// is: a commit's contents never change. An entry an older waybill wrote
/// (no `symbols/`, or since spec 1967 no `cpe/`) is replaced.
pub fn store(root: &Path, commit: &str, date: Option<&str>, files: &super::fetch::CorpusFiles) -> Result<(), String> {
    let dest = root.join(commit);
    if is_complete(root, commit) {
        return Ok(());
    }
    std::fs::create_dir_all(root).map_err(|e| io(root, e))?;
    let staging = root.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
    let write = || -> Result<(), String> {
        let empty = BTreeMap::new();
        for (dir, dir_files) in [
            ("libraries", &files.libraries),
            ("symbols", files.symbols.as_ref().unwrap_or(&empty)),
            ("cpe", files.cpe.as_ref().unwrap_or(&empty)),
        ] {
            let into = staging.join(dir);
            std::fs::create_dir_all(&into).map_err(|e| io(&into, e))?;
            for (name, bytes) in dir_files {
                if name.contains('/') || name.contains('\\') || name.starts_with('.') {
                    return Err(format!("{name:?} is not a file name"));
                }
                std::fs::write(into.join(name), bytes).map_err(|e| io(&into.join(name), e))?;
            }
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
    if dest.exists() {
        // An older waybill's entry for this commit.
        let _ = std::fs::remove_dir_all(&dest);
    }
    if let Err(e) = std::fs::rename(&staging, &dest) {
        let _ = std::fs::remove_dir_all(&staging);
        // Another writer stored the same commit first.
        if is_complete(root, commit) {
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

/// A cached commit: its files, and its date.
#[derive(Debug, PartialEq, Eq)]
pub struct Cached {
    pub files: super::fetch::CorpusFiles,
    pub date: Option<String>,
}

/// Why a cached commit cannot be read, when an older waybill wrote it.
pub const OLDER_ENTRY: &str =
    "cached by a waybill from before the CPE data (no cpe/); `waybill corpus update` fetches it again";

/// A cached commit's files and date. An entry an older waybill wrote is
/// refused ([`OLDER_ENTRY`]), never read as a commit with no symbol sets or
/// no CPE data (spec 1967: such a commit is refused before it is stored).
pub fn read(root: &Path, commit: &str) -> Result<Cached, String> {
    let dir = root.join(commit);
    let meta_path = dir.join("meta.json");
    let meta: Meta = serde_json::from_slice(&std::fs::read(&meta_path).map_err(|e| io(&meta_path, e))?)
        .map_err(|e| io(&meta_path, e))?;
    if meta.commit != commit {
        return Err(io(&meta_path, format!("names commit {}", meta.commit)));
    }
    if !dir.join("symbols").is_dir() || !dir.join("cpe").is_dir() {
        return Err(io(&dir, OLDER_ENTRY));
    }
    let libraries = super::decode::json_files(&dir.join("libraries")).map_err(|e| e.to_string())?;
    let symbols = super::decode::json_files(&dir.join("symbols")).map_err(|e| e.to_string())?;
    let symbols = (!symbols.is_empty()).then_some(symbols);
    let cpe = super::decode::json_files(&dir.join("cpe")).map_err(|e| e.to_string())?;
    let cpe = (!cpe.is_empty()).then_some(cpe);
    Ok(Cached { files: super::fetch::CorpusFiles { libraries, symbols, cpe }, date: meta.date })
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
        let libraries: BTreeMap<String, Vec<u8>> = [("index.json".to_string(), b"{}".to_vec())].into_iter().collect();
        let files = super::super::fetch::CorpusFiles { libraries, symbols: None, cpe: None };
        store(root, &sha, Some("2026-12-01T00:00:00Z"), &files).unwrap();
        store(root, &sha, None, &Default::default()).unwrap();
        assert_eq!(read(root, &sha).unwrap(), Cached { files, date: Some("2026-12-01T00:00:00Z".into()) }, "a stored commit is not rewritten");
        assert_eq!(find(root, "ab00"), Some(sha.clone()));
        assert_eq!(find(root, &sha), Some(sha.clone()));
        assert_eq!(find(root, "cd00"), None);
        let other = format!("ab{}", "1".repeat(38));
        store(root, &other, None, &Default::default()).unwrap();
        assert_eq!(find(root, "ab"), None, "an ambiguous prefix names nothing");

        assert_eq!(current(root).unwrap(), None);
        let c = Current { commit: sha.clone(), date: None, fetched_at: "2026-12-15T00:00:00Z".into() };
        write_current(root, &c).unwrap();
        assert_eq!(current(root).unwrap(), Some(c));
        std::fs::write(root.join("current.json"), b"{").unwrap();
        assert!(current(root).is_err());
        assert!(!std::fs::read_dir(root).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".tmp-")));
        let bad = super::super::fetch::CorpusFiles {
            libraries: [("../x.json".to_string(), Vec::new())].into_iter().collect(),
            symbols: None,
            cpe: None,
        };
        assert!(store(root, &"c".repeat(40), None, &bad).is_err());
    }

    /// Spec 1965 (T010): an entry with no `symbols/` was written before
    /// symbol sets; reading it is refused, and storing the commit again
    /// replaces it. A commit that truly has none stores an empty
    /// `symbols/` and reads back as none.
    #[test]
    fn s1965_older_entries_are_not_read_as_no_symbols() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let sha = "e".repeat(40);
        let dir = root.join(&sha);
        std::fs::create_dir_all(dir.join("libraries")).unwrap();
        std::fs::write(dir.join("libraries/index.json"), b"{}").unwrap();
        std::fs::write(dir.join("meta.json"), format!("{{\"commit\": \"{sha}\", \"date\": null}}")).unwrap();
        assert!(!is_complete(root, &sha));
        assert!(read(root, &sha).unwrap_err().contains("before the CPE data"));
        let symbols: BTreeMap<String, Vec<u8>> = [("index.json".to_string(), b"{}".to_vec())].into_iter().collect();
        let libraries: BTreeMap<String, Vec<u8>> = [("index.json".to_string(), b"{}".to_vec())].into_iter().collect();
        let files = super::super::fetch::CorpusFiles { libraries: libraries.clone(), symbols: Some(symbols), cpe: None };
        store(root, &sha, None, &files).unwrap();
        assert!(is_complete(root, &sha));
        assert_eq!(read(root, &sha).unwrap().files, files);
        let none = "f".repeat(40);
        store(root, &none, None, &super::super::fetch::CorpusFiles { libraries, symbols: None, cpe: None }).unwrap();
        assert!(is_complete(root, &none));
        assert_eq!(read(root, &none).unwrap().files.symbols, None);
    }

    /// Spec 1967 (T017): an entry a spec 1965 or 1966 waybill wrote has
    /// `symbols/` and no `cpe/`. Reading it is refused, never read as a
    /// commit with no CPE data; storing the commit again replaces it, and
    /// a full entry reads back equal.
    #[test]
    fn s1967_an_entry_without_cpe_is_older() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let sha = "d".repeat(40);
        let dir = root.join(&sha);
        for d in ["libraries", "symbols"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
            std::fs::write(dir.join(d).join("index.json"), b"{}").unwrap();
        }
        std::fs::write(dir.join("meta.json"), format!("{{\"commit\": \"{sha}\", \"date\": null}}")).unwrap();
        assert!(!is_complete(root, &sha));
        assert_eq!(read(root, &sha).unwrap_err(), io(&dir, OLDER_ENTRY));
        let one = |n: &str| -> BTreeMap<String, Vec<u8>> { [(n.to_string(), b"{}".to_vec())].into_iter().collect() };
        let files = super::super::fetch::CorpusFiles {
            libraries: one("index.json"),
            symbols: Some(one("index.json")),
            cpe: Some(one("index.json")),
        };
        store(root, &sha, None, &files).unwrap();
        assert!(is_complete(root, &sha));
        assert_eq!(read(root, &sha).unwrap().files, files);
    }
}
