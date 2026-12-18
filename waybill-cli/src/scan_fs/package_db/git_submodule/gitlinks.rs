//! Read gitlinks with a hardened `git ls-tree` (spec 1530, research R1,
//! R2, R15).
//!
//! The repository is untrusted: every call goes through
//! [`crate::scan_fs::repository::git`], which refuses any command that loads
//! the index (spec 1530 research R1, spec 1977 research R1). This module
//! runs only `ls-tree`, `rev-parse` and `config --get`.
//!
//! Nothing read from `.gitmodules` is ever passed to `git`: every argument
//! is either a constant or the repository's own path.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub(crate) use crate::scan_fs::repository::git::{GitError, GIT_BUDGET};
use crate::scan_fs::repository::git::run_git;

/// One tree entry of mode `160000`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gitlink {
    /// Relative to the repository's top level.
    pub(crate) path: PathBuf,
    pub(crate) commit: String,
}

/// Every gitlink in the repository's `HEAD` tree. An empty repository (no
/// `HEAD` yet) has none.
pub(crate) fn read_gitlinks(repo: &Path) -> Result<Vec<Gitlink>, GitError> {
    match run_git(repo, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"], GIT_BUDGET) {
        Ok(stdout) => Ok(parse_ls_tree(&stdout)),
        Err(GitError::Failed(msg)) if msg.contains("Not a valid object name") || msg.contains("ambiguous argument 'HEAD'") => {
            Ok(Vec::new())
        }
        Err(e) => Err(e),
    }
}

/// Parse `ls-tree -z` output, keeping mode-`160000` entries only. Records
/// are `<mode> SP <type> SP <object> TAB <path> NUL`.
pub(crate) fn parse_ls_tree(stdout: &[u8]) -> Vec<Gitlink> {
    stdout
        .split(|b| *b == 0)
        .filter_map(|rec| {
            let tab = rec.iter().position(|b| *b == b'\t')?;
            let (meta, path) = (&rec[..tab], &rec[tab + 1..]);
            let meta = std::str::from_utf8(meta).ok()?;
            let mut fields = meta.split(' ');
            let (mode, kind, object) = (fields.next()?, fields.next()?, fields.next()?);
            if mode != "160000" || kind != "commit" {
                return None;
            }
            Some(Gitlink { path: path_from_bytes(path), commit: object.to_string() })
        })
        .collect()
}

#[cfg(unix)]
fn path_from_bytes(b: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(OsStr::from_bytes(b))
}

#[cfg(not(unix))]
fn path_from_bytes(b: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(b).into_owned())
}

/// The top level of the repository containing `dir`, canonicalized; `None`
/// when `dir` is not inside a repository.
pub(crate) fn toplevel(dir: &Path) -> Result<Option<PathBuf>, GitError> {
    match run_git(dir, &["rev-parse", "--show-toplevel"], GIT_BUDGET) {
        Ok(stdout) => {
            let s = String::from_utf8_lossy(&stdout);
            let p = PathBuf::from(s.trim_end_matches(['\n', '\r']));
            Ok(Some(std::fs::canonicalize(&p).unwrap_or(p)))
        }
        Err(GitError::Failed(msg)) if msg.contains("not a git repository") => Ok(None),
        Err(e) => Err(e),
    }
}

/// Spec 1977 (#2015): every path the tree of `commit` lists, in the
/// repository `repo` (a submodule's checkout), relative to it. `None` when
/// git cannot list it (the pinned commit's objects are not there).
pub(crate) fn list_tree(repo: &Path, commit: &str) -> Option<Vec<PathBuf>> {
    let out = run_git(repo, &["ls-tree", "-r", "-z", "--name-only", "--full-tree", commit], GIT_BUDGET).ok()?;
    Some(out.split(|b| *b == 0).filter(|p| !p.is_empty()).map(path_from_bytes).collect())
}

/// The commit a repository's working tree has checked out.
pub(crate) fn head_commit(repo: &Path) -> Option<String> {
    run_git(repo, &["rev-parse", "HEAD"], GIT_BUDGET)
        .ok()
        .map(|o| String::from_utf8_lossy(&o).trim().to_string())
        .filter(|s| !s.is_empty())
}

/// `remote.origin.url`, for resolving relative submodule URLs (research R8).
pub(crate) fn origin_url(repo: &Path) -> Option<String> {
    run_git(repo, &["config", "--get", "remote.origin.url"], GIT_BUDGET)
        .ok()
        .map(|o| String::from_utf8_lossy(&o).trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1530_parse_ls_tree_keeps_only_gitlinks() {
        let raw = b"100644 blob 1111111111111111111111111111111111111111\t.gitmodules\0\
160000 commit 9ada6e3b6f74fa7770f46bf8ab6dc4e2a9d59564\tthird_party/dep\0\
040000 tree 2222222222222222222222222222222222222222\tsrc\0\
160000 commit 3333333333333333333333333333333333333333\twith space/x\0";
        let got = parse_ls_tree(raw);
        assert_eq!(
            got,
            vec![
                Gitlink { path: PathBuf::from("third_party/dep"), commit: "9ada6e3b6f74fa7770f46bf8ab6dc4e2a9d59564".into() },
                Gitlink { path: PathBuf::from("with space/x"), commit: "3333333333333333333333333333333333333333".into() },
            ]
        );
    }
}
