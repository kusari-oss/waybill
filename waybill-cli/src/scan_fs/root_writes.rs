//! Spec 1975 (#2035): what changed under a scan root.
//!
//! A [`ScanRootFingerprint`] lists every entry under a directory by its
//! root-relative path, with its kind, length and modification time. Two
//! fingerprints taken around a scan, or around an opt-in subprocess that may
//! write (a plugin, Gradle's build outputs), say which files were created,
//! changed or removed. Symlinks are listed, not followed, so the walk stays
//! inside the root; an entry that cannot be read is listed with its error
//! kind instead of failing the walk.
//!
//! Content is not hashed: a write that keeps both the length and the
//! nanosecond modification time is not a realistic case, and hashing would
//! read the whole tree (research R5).

use std::collections::BTreeMap;
use std::path::Path;

/// One entry's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EntryState {
    File { len: u64, mtime_ns: i128 },
    Dir,
    Symlink { len: u64, mtime_ns: i128 },
    Other { len: u64, mtime_ns: i128 },
    Unreadable(std::io::ErrorKind),
}

/// What happened to one path between two fingerprints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Change {
    Created,
    Changed,
    Removed,
}

impl Change {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Change::Created => "created",
            Change::Changed => "changed",
            Change::Removed => "removed",
        }
    }
}

/// One changed path, root-relative with `/` separators.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RootChange {
    pub(crate) path: String,
    pub(crate) change: Change,
}

/// Every entry under a root, by root-relative path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ScanRootFingerprint {
    entries: BTreeMap<String, EntryState>,
}

fn mtime_ns(meta: &std::fs::Metadata) -> i128 {
    match meta.modified().map(|t| t.duration_since(std::time::UNIX_EPOCH)) {
        Ok(Ok(d)) => d.as_nanos() as i128,
        Ok(Err(e)) => -(e.duration().as_nanos() as i128),
        Err(_) => 0,
    }
}

fn state_of(meta: &std::fs::Metadata) -> EntryState {
    let ft = meta.file_type();
    let (len, mtime_ns) = (meta.len(), mtime_ns(meta));
    if ft.is_dir() {
        EntryState::Dir
    } else if ft.is_symlink() {
        EntryState::Symlink { len, mtime_ns }
    } else if ft.is_file() {
        EntryState::File { len, mtime_ns }
    } else {
        EntryState::Other { len, mtime_ns }
    }
}

impl ScanRootFingerprint {
    /// Walks `root` (not following symlinks). A root that cannot be listed
    /// gives an empty fingerprint with the root itself marked unreadable.
    pub(crate) fn take(root: &Path) -> ScanRootFingerprint {
        let mut entries = BTreeMap::new();
        let mut stack = vec![(root.to_path_buf(), String::new())];
        while let Some((dir, rel)) = stack.pop() {
            let read = match std::fs::read_dir(&dir) {
                Ok(r) => r,
                Err(e) => {
                    entries.insert(rel.clone(), EntryState::Unreadable(e.kind()));
                    continue;
                }
            };
            for entry in read {
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        entries.insert(format!("{rel}<unlistable>"), EntryState::Unreadable(e.kind()));
                        continue;
                    }
                };
                let name = entry.file_name().to_string_lossy().into_owned();
                let child = if rel.is_empty() { name } else { format!("{rel}/{name}") };
                match std::fs::symlink_metadata(entry.path()) {
                    Ok(meta) => {
                        let state = state_of(&meta);
                        if state == EntryState::Dir {
                            stack.push((entry.path(), child.clone()));
                        }
                        entries.insert(child, state);
                    }
                    Err(e) => {
                        entries.insert(child, EntryState::Unreadable(e.kind()));
                    }
                }
            }
        }
        ScanRootFingerprint { entries }
    }

    /// The paths created, changed or removed from `self` to `after`, sorted.
    pub(crate) fn diff(&self, after: &ScanRootFingerprint) -> Vec<RootChange> {
        let mut out = Vec::new();
        for (path, state) in &after.entries {
            match self.entries.get(path) {
                None => out.push(RootChange { path: path.clone(), change: Change::Created }),
                Some(before) if before != state => out.push(RootChange { path: path.clone(), change: Change::Changed }),
                Some(_) => {}
            }
        }
        for path in self.entries.keys().filter(|p| !after.entries.contains_key(*p)) {
            out.push(RootChange { path: path.clone(), change: Change::Removed });
        }
        out.sort();
        out
    }
}

/// C337 (spec 1975, FR-006): the files under the scan root that a writer
/// the scan cannot keep out (a plugin, Gradle's build outputs) created,
/// changed or removed, and those writers.
pub(crate) const SCAN_ROOT_WRITES_KEY: &str = "waybill:scan-root-writes";

/// C337's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScanRootWrites {
    pub(crate) files: Vec<RootChange>,
    /// The recorded writers that ran, sorted: `plugin:<cataloger id>`, `gradle`.
    pub(crate) by: Vec<String>,
}

/// C337, a document fact (spec 1722): never merged out of an archive member,
/// whose scan runs no plugin and no Gradle.
pub(crate) static SCAN_ROOT_WRITES_DOC: crate::scan_fs::catalog::facts::DocumentFact<ScanRootWrites> =
    crate::scan_fs::catalog::facts::DocumentFact {
        id: "scan-root-writes",
        keys: &[SCAN_ROOT_WRITES_KEY],
        rows: |w| {
            let files: Vec<serde_json::Value> =
                w.files.iter().map(|c| serde_json::json!({"path": c.path, "change": c.change.as_str()})).collect();
            vec![crate::scan_fs::catalog::facts::Row::new(SCAN_ROOT_WRITES_KEY, serde_json::json!({"files": files, "by": w.by}))]
        },
        across: crate::scan_fs::catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// Spec 1975 (FR-007): the variable that turns on the test-suite check.
/// `.cargo/config.toml` sets it for everything cargo runs; it is read
/// only in debug builds.
pub(crate) const CHECK_ENV: &str = "WAYBILL_CHECK_SCAN_ROOT_UNCHANGED";

/// The test-suite check's first fingerprint, when the check is on: a debug
/// build with [`CHECK_ENV`] set to a non-empty value (an empty value turns
/// off what `.cargo/config.toml` sets, which cargo never overrides). A
/// release build never reads the variable.
pub(crate) fn debug_check_start(root: &Path) -> Option<ScanRootFingerprint> {
    if cfg!(debug_assertions) && std::env::var_os(CHECK_ENV).is_some_and(|v| !v.is_empty()) {
        Some(ScanRootFingerprint::take(root))
    } else {
        None
    }
}

/// What changed under `root` since `before`, apart from `allowed`.
pub(crate) fn debug_check_finish(before: Option<&ScanRootFingerprint>, root: &Path, allowed: &[RootChange]) -> Vec<RootChange> {
    let Some(before) = before else {
        return Vec::new();
    };
    before
        .diff(&ScanRootFingerprint::take(root))
        .into_iter()
        .filter(|c| !allowed.iter().any(|a| a.path == c.path))
        .collect()
}

/// The error line the check prints.
pub(crate) fn describe(changes: &[RootChange]) -> String {
    let list: Vec<String> = changes.iter().map(|c| format!("{} ({})", c.path, c.change.as_str())).collect();
    format!("the scan changed files under the scan root: {}", list.join(", "))
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn later(path: &Path) {
        // Move the modification time forward without changing the length.
        let f = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        let t = std::fs::metadata(path).unwrap().modified().unwrap() + std::time::Duration::from_secs(5);
        f.set_modified(t).unwrap();
    }

    fn changes(before: &ScanRootFingerprint, after: &ScanRootFingerprint) -> Vec<(String, &'static str)> {
        before.diff(after).into_iter().map(|c| (c.path, c.change.as_str())).collect()
    }

    #[test]
    fn created_changed_and_removed_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::write(r.join("same"), "x").unwrap();
        std::fs::write(r.join("longer"), "x").unwrap();
        std::fs::write(r.join("touched"), "x").unwrap();
        std::fs::write(r.join("gone"), "x").unwrap();
        let before = ScanRootFingerprint::take(r);
        std::fs::write(r.join("longer"), "xyz").unwrap();
        later(&r.join("touched"));
        std::fs::remove_file(r.join("gone")).unwrap();
        std::fs::create_dir(r.join("newdir")).unwrap();
        std::fs::write(r.join("newdir/new"), "y").unwrap();
        let after = ScanRootFingerprint::take(r);
        assert_eq!(
            changes(&before, &after),
            [
                ("gone".to_string(), "removed"),
                ("longer".to_string(), "changed"),
                ("newdir".to_string(), "created"),
                ("newdir/new".to_string(), "created"),
                ("touched".to_string(), "changed"),
            ]
        );
        assert!(ScanRootFingerprint::take(r).diff(&after).is_empty(), "unchanged tree, no change");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_is_listed_not_followed() {
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("target-file"), "x").unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
        let before = ScanRootFingerprint::take(dir.path());
        std::fs::write(outside.path().join("written-outside"), "y").unwrap();
        let after = ScanRootFingerprint::take(dir.path());
        assert!(before.diff(&after).is_empty(), "a write behind a symlink is outside the root");
        assert!(after.entries.contains_key("link") && !after.entries.contains_key("link/target-file"));
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_directory_is_listed_with_its_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::write(locked.join("inside"), "x").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let permissions_bind = std::fs::read_dir(&locked).is_err();
        let fp = ScanRootFingerprint::take(dir.path());
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        if !permissions_bind {
            println!("S1975-MODE-TESTS-SKIPPED: permissions do not bind (running as root)");
            return;
        }
        // Listed (its own metadata is readable), then marked unreadable when
        // its contents cannot be listed.
        assert_eq!(fp.entries.get("locked"), Some(&EntryState::Unreadable(std::io::ErrorKind::PermissionDenied)));
        assert!(!fp.entries.contains_key("locked/inside"));
    }
}
