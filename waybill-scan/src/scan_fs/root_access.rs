//! Spec 1702 (#1879): whether a directory the operator names can be read.
//!
//! Every walker skips a directory it cannot list, and drops an entry it
//! cannot examine. That is right below the root, where it is a partial loss
//! (#1864). At the root it means the scan sees nothing and states a complete
//! graph of nothing. So a root is checked here first, with the same two
//! operations the walkers use, rather than with permission bits: listing the
//! directory, and examining its first entry. An empty directory lists no
//! entry, nothing is missed, and it passes.
//!
//! Measured on every case in `specs/1702-unreadable-scan-root/measurements/modes.md`.

use std::path::{Path, PathBuf};

/// What could not be done with the directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Its entries could not be listed.
    List,
    /// It listed entries, and the first could not be examined.
    ExamineEntries,
}

/// A directory the scan would see nothing in.
#[derive(Debug, thiserror::Error)]
#[error("{}: {source}", match .operation { Operation::List => "cannot list it", Operation::ExamineEntries => "cannot examine its entries" })]
pub struct RootAccessError {
    pub path: PathBuf,
    pub operation: Operation,
    #[source]
    pub source: std::io::Error,
}

/// `Ok` when `path` can be listed and, if it has entries, its first entry
/// can be examined.
pub fn ensure_readable_dir(path: &Path) -> Result<(), RootAccessError> {
    let fail = |operation, source| RootAccessError { path: path.to_path_buf(), operation, source };
    let mut entries = std::fs::read_dir(path).map_err(|e| fail(Operation::List, e))?;
    match entries.next() {
        None => Ok(()),
        Some(Err(e)) => Err(fail(Operation::List, e)),
        Some(Ok(entry)) => match std::fs::symlink_metadata(entry.path()) {
            Ok(_) => Ok(()),
            Err(e) => Err(fail(Operation::ExamineEntries, e)),
        },
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1702_readable_and_empty_directories_pass() {
        let d = tempfile::tempdir().unwrap();
        assert!(ensure_readable_dir(d.path()).is_ok(), "an empty directory");
        std::fs::write(d.path().join("a"), "x").unwrap();
        assert!(ensure_readable_dir(d.path()).is_ok());
    }

    #[test]
    fn s1702_a_missing_directory_cannot_be_listed() {
        let d = tempfile::tempdir().unwrap();
        let e = ensure_readable_dir(&d.path().join("absent")).unwrap_err();
        assert_eq!(e.operation, Operation::List);
    }

    #[cfg(unix)]
    #[test]
    fn s1702_modes() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("root");
        std::fs::create_dir(&p).unwrap();
        std::fs::write(p.join("a"), "x").unwrap();
        let set = |m: u32| std::fs::set_permissions(&p, std::fs::Permissions::from_mode(m)).unwrap();
        set(0o000);
        if std::fs::read_dir(&p).is_ok() {
            set(0o755);
            // A skip would be invisible in CI's output; there it fails.
            assert!(std::env::var_os("CI").is_none(), "CI must run the mode tests as a non-root user");
            eprintln!("S1702-MODE-TESTS-SKIPPED: the effective user can list a mode-000 directory");
            return;
        }
        let outcome = |m: u32| {
            set(m);
            let r = ensure_readable_dir(&p).map_err(|e| e.operation);
            set(0o755);
            r
        };
        assert_eq!(outcome(0o000), Err(Operation::List));
        assert_eq!(outcome(0o111), Err(Operation::List));
        assert_eq!(outcome(0o444), Err(Operation::ExamineEntries));
        assert_eq!(outcome(0o555), Ok(()));
        // An empty directory at 444 lists nothing, so nothing is missed.
        std::fs::remove_file(p.join("a")).unwrap();
        assert_eq!(outcome(0o444), Ok(()));
    }
}
