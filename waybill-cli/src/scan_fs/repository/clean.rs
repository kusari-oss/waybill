//! Whether a checkout's working tree equals its commit, without loading the
//! index (spec 1977, research R1, `contracts/clean-check.md`).
//!
//! `git status` would answer this, but it loads the index, and research R1
//! measured it (hardened as spec 1530 hardens every call) running a
//! `filter.<name>.clean` program the scanned repository's configuration
//! names. So HEAD's entries are listed with `ls-tree`, the working tree's
//! files are hashed with `hash-object --no-filters`, symlink targets are
//! compared with `cat-file`, and paths HEAD does not list are put to
//! `check-ignore --no-index`. Checked-out submodules are checked the same
//! way. A file git stores through a filter (LFS, `eol` conversion) hashes
//! differently from its blob and so reads as modified: the safe direction.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::git::{run_git, run_git_with_input, GitError, GIT_BUDGET};

/// How a working tree differs from its commit. Closed; serialised only by
/// [`Difference::as_wire`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Difference {
    Modified,
    Deleted,
    ModeChanged,
    TypeChanged,
    SymlinkChanged,
    Untracked,
    SubmoduleCommit,
}

impl Difference {
    pub(crate) fn as_wire(self) -> &'static str {
        match self {
            Self::Modified => "modified",
            Self::Deleted => "deleted",
            Self::ModeChanged => "mode-changed",
            Self::TypeChanged => "type-changed",
            Self::SymlinkChanged => "symlink-changed",
            Self::Untracked => "untracked",
            Self::SubmoduleCommit => "submodule-commit",
        }
    }
}

/// Counts by kind; empty means clean.
pub(crate) type Differences = BTreeMap<Difference, usize>;

/// One `ls-tree -r -z` record.
struct Entry {
    mode: String,
    kind: String,
    oid: String,
    path: Vec<u8>,
}

fn parse_tree(stdout: &[u8]) -> Vec<Entry> {
    stdout
        .split(|b| *b == 0)
        .filter_map(|rec| {
            let tab = rec.iter().position(|b| *b == b'\t')?;
            let meta = std::str::from_utf8(&rec[..tab]).ok()?;
            let mut f = meta.split(' ');
            Some(Entry {
                mode: f.next()?.to_string(),
                kind: f.next()?.to_string(),
                oid: f.next()?.to_string(),
                path: rec[tab + 1..].to_vec(),
            })
        })
        .collect()
}

#[cfg(unix)]
fn path_of(b: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(b))
}

#[cfg(not(unix))]
fn path_of(b: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(b).into_owned())
}

#[cfg(unix)]
fn bytes_of(p: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    p.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn bytes_of(p: &Path) -> Vec<u8> {
    p.to_string_lossy().replace('\\', "/").into_bytes()
}

/// Whether the executable bit is compared: on Unix, unless the repository
/// sets `core.fileMode` to `false`, as git decides.
fn compares_mode(repo: &Path) -> bool {
    if !cfg!(unix) {
        return false;
    }
    match run_git(repo, &["config", "--get", "core.fileMode"], GIT_BUDGET) {
        Ok(v) => String::from_utf8_lossy(&v).trim() != "false",
        Err(_) => true,
    }
}

#[cfg(unix)]
fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o100 != 0
}

#[cfg(not(unix))]
fn is_executable(_: &std::fs::Metadata) -> bool {
    false
}

/// Compare the working tree at `repo` (a checkout's top) with `HEAD`,
/// adding each difference to `out`. Files hashed are counted in `hashed`.
pub(crate) fn compare(repo: &Path, out: &mut Differences, hashed: &mut usize) -> Result<(), GitError> {
    let tree = run_git(repo, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"], GIT_BUDGET)?;
    let entries = parse_tree(&tree);
    let mode_matters = compares_mode(repo);

    let mut tracked: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut tracked_dirs: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut gitlinks: Vec<(&Entry, PathBuf)> = Vec::new();
    let mut to_hash: Vec<&Entry> = Vec::new();
    let mut links: Vec<&Entry> = Vec::new();
    let add = |d: Difference, out: &mut Differences| *out.entry(d).or_default() += 1;

    for e in &entries {
        tracked.insert(e.path.clone());
        let mut prefix = e.path.as_slice();
        while let Some(i) = prefix.iter().rposition(|b| *b == b'/') {
            prefix = &prefix[..i];
            tracked_dirs.insert(prefix.to_vec());
        }
        let abs = repo.join(path_of(&e.path));
        if e.kind == "commit" {
            gitlinks.push((e, abs));
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&abs) else {
            add(Difference::Deleted, out);
            continue;
        };
        let is_link = meta.file_type().is_symlink();
        if e.mode == "120000" {
            if is_link {
                links.push(e);
            } else if meta.is_file() {
                // `core.symlinks=false` (git for Windows' default) checks a
                // symlink out as a file holding its target: unchanged when
                // that file's content is the blob, as git reads it.
                to_hash.push(e);
            } else {
                add(Difference::TypeChanged, out);
            }
        } else if is_link || !meta.is_file() {
            add(Difference::TypeChanged, out);
        } else if e.path.contains(&b'\n') {
            // `--stdin-paths` reads one path per line; such a name cannot
            // be asked about, so it is not shown unchanged.
            add(Difference::Modified, out);
        } else {
            if mode_matters && (e.mode == "100755") != is_executable(&meta) {
                add(Difference::ModeChanged, out);
            }
            to_hash.push(e);
        }
    }

    if !to_hash.is_empty() {
        let mut input = Vec::new();
        for e in &to_hash {
            input.extend_from_slice(&e.path);
            input.push(b'\n');
        }
        let hashes = run_git_with_input(repo, &["hash-object", "--no-filters", "--stdin-paths"], &input, GIT_BUDGET)?;
        let hashes: Vec<&[u8]> = hashes.split(|b| *b == b'\n').filter(|l| !l.is_empty()).collect();
        *hashed += to_hash.len();
        for (i, e) in to_hash.iter().enumerate() {
            if hashes.get(i).map(|h| *h != e.oid.as_bytes()).unwrap_or(true) {
                add(Difference::Modified, out);
            }
        }
    }

    for e in links {
        let blob = run_git(repo, &["cat-file", "blob", &e.oid], GIT_BUDGET)?;
        let target = std::fs::read_link(repo.join(path_of(&e.path))).map(|t| bytes_of(&t)).unwrap_or_default();
        if target != blob {
            add(Difference::SymlinkChanged, out);
        }
    }

    let gitlink_dirs: BTreeSet<Vec<u8>> = gitlinks.iter().map(|(e, _)| e.path.clone()).collect();
    let n = untracked(repo, &tracked, &tracked_dirs, &gitlink_dirs)?.len();
    if n > 0 {
        *out.entry(Difference::Untracked).or_default() += n;
    }

    for (e, dir) in gitlinks {
        if !dir.join(".git").exists() {
            continue;
        }
        match super::toplevel(&dir)? {
            Some(top) if top == std::fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone()) => {}
            _ => continue,
        }
        let head = run_git(&dir, &["rev-parse", "HEAD"], GIT_BUDGET).map(|o| String::from_utf8_lossy(&o).trim().to_string());
        if head.as_deref().ok() != Some(e.oid.as_str()) {
            add(Difference::SubmoduleCommit, out);
            continue;
        }
        compare(&dir, out, hashed)?;
    }
    Ok(())
}

/// Paths under `repo` that HEAD does not list and git does not ignore.
fn untracked(
    repo: &Path,
    tracked: &BTreeSet<Vec<u8>>,
    tracked_dirs: &BTreeSet<Vec<u8>>,
    gitlinks: &BTreeSet<Vec<u8>>,
) -> Result<Vec<Vec<u8>>, GitError> {
    // A candidate is a file HEAD does not list, or a directory holding no
    // tracked path (`dir/`), asked about whole before it is entered.
    let mut candidates: Vec<Vec<u8>> = Vec::new();
    let mut stack: Vec<Vec<u8>> = vec![Vec::new()];
    while let Some(dir) = stack.pop() {
        for (rel, is_dir) in children(repo, &dir) {
            if rel == b".git" || gitlinks.contains(&rel) {
                continue;
            }
            if is_dir {
                if tracked_dirs.contains(&rel) {
                    stack.push(rel);
                } else {
                    let mut d = rel;
                    d.push(b'/');
                    candidates.push(d);
                }
            } else if !tracked.contains(&rel) {
                candidates.push(rel);
            }
        }
    }
    let mut found = Vec::new();
    while !candidates.is_empty() {
        let mut input = Vec::new();
        for c in &candidates {
            input.extend_from_slice(c);
            input.push(0);
        }
        let ignored = run_git_with_input(repo, &["check-ignore", "--no-index", "--stdin", "-z"], &input, GIT_BUDGET)?;
        let ignored: BTreeSet<&[u8]> = ignored.split(|b| *b == 0).filter(|s| !s.is_empty()).collect();
        let mut next = Vec::new();
        for c in candidates {
            if ignored.contains(c.as_slice()) {
                continue;
            }
            if let Some(dir) = c.strip_suffix(b"/") {
                for (rel, is_dir) in children(repo, dir) {
                    if is_dir {
                        let mut d = rel;
                        d.push(b'/');
                        next.push(d);
                    } else {
                        next.push(rel);
                    }
                }
            } else {
                found.push(c);
            }
        }
        candidates = next;
    }
    Ok(found)
}

/// The entries of `repo/dir` as `(root-relative path, is a directory)`,
/// sorted. A symlink is a file, as git sees it.
fn children(repo: &Path, dir: &[u8]) -> Vec<(Vec<u8>, bool)> {
    let abs = if dir.is_empty() { repo.to_path_buf() } else { repo.join(path_of(dir)) };
    let Ok(rd) = std::fs::read_dir(&abs) else { return Vec::new() };
    let mut out: Vec<(Vec<u8>, bool)> = rd
        .flatten()
        .map(|e| {
            let name = bytes_of(Path::new(&e.file_name()));
            let rel = if dir.is_empty() { name } else { [dir, b"/".as_slice(), &name].concat() };
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            (rel, is_dir)
        })
        .collect();
    out.sort();
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let o = Command::new("git")
            .args(["-c", "user.email=a@example.invalid", "-c", "user.name=a", "-c", "init.defaultBranch=main", "-c", "protocol.file.allow=always"])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }

    fn has_git() -> bool {
        matches!(Command::new("git").arg("--version").output(), Ok(o) if o.status.success())
    }

    /// A repository `top` with a submodule at `vendor/sub` (the 11 cases of
    /// `measurements/clean_check_controls.sh`).
    fn fresh(t: &Path) -> PathBuf {
        let sub = t.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        git(&sub, &["init", "-q"]);
        std::fs::write(sub.join("s.txt"), "sub\n").unwrap();
        git(&sub, &["add", "s.txt"]);
        git(&sub, &["commit", "-qm", "s"]);
        let top = t.join("top");
        std::fs::create_dir_all(&top).unwrap();
        git(&top, &["init", "-q"]);
        std::fs::write(top.join("a.txt"), "one\n").unwrap();
        std::fs::write(top.join("run.sh"), "x\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(top.join("run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
            std::os::unix::fs::symlink("a.txt", top.join("link")).unwrap();
        }
        std::fs::write(top.join(".gitignore"), "target/\n*.log\n").unwrap();
        git(&top, &["add", "-A"]);
        git(&top, &["submodule", "add", "-q", sub.to_str().unwrap(), "vendor/sub"]);
        git(&top, &["commit", "-qm", "top"]);
        top
    }

    fn verdict(top: &Path) -> Differences {
        let mut out = Differences::new();
        let mut hashed = 0;
        compare(top, &mut out, &mut hashed).unwrap();
        out
    }

    fn one(d: Difference) -> Differences {
        Differences::from([(d, 1)])
    }

    #[test]
    fn s1977_the_controls_agree_with_git_status() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        if !has_git() {
            eprintln!("S1977-GIT-ABSENT");
            return;
        }
        type Change = fn(&Path);
        let cases: Vec<(&str, Change, Differences)> = vec![
            ("fresh", |_| {}, Differences::new()),
            ("ignored only", |t| {
                std::fs::create_dir_all(t.join("target/debug")).unwrap();
                std::fs::write(t.join("target/debug/x"), "").unwrap();
                std::fs::write(t.join("a.log"), "").unwrap();
            }, Differences::new()),
            ("modified", |t| std::fs::write(t.join("a.txt"), "two\n").unwrap(), one(Difference::Modified)),
            ("untracked", |t| std::fs::write(t.join("new.txt"), "").unwrap(), one(Difference::Untracked)),
            ("untracked in a new directory", |t| {
                std::fs::create_dir_all(t.join("newdir/deep")).unwrap();
                std::fs::write(t.join("newdir/deep/f"), "").unwrap();
            }, one(Difference::Untracked)),
            ("deleted", |t| std::fs::remove_file(t.join("a.txt")).unwrap(), one(Difference::Deleted)),
            ("submodule file modified", |t| std::fs::write(t.join("vendor/sub/s.txt"), "changed\n").unwrap(), one(Difference::Modified)),
            ("submodule file untracked", |t| std::fs::write(t.join("vendor/sub/u.txt"), "").unwrap(), one(Difference::Untracked)),
            ("submodule at another commit", |t| git(&t.join("vendor/sub"), &["commit", "-q", "--allow-empty", "-m", "e"]), one(Difference::SubmoduleCommit)),
        ];
        for (name, change, want) in cases {
            let dir = tempfile::tempdir().unwrap();
            let top = fresh(dir.path());
            change(&top);
            assert_eq!(verdict(&top), want, "{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn s1977_mode_and_symlink_changes() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        if !has_git() {
            return;
        }
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let top = fresh(dir.path());
        std::fs::set_permissions(top.join("run.sh"), std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(verdict(&top), one(Difference::ModeChanged));

        let dir = tempfile::tempdir().unwrap();
        let top = fresh(dir.path());
        std::fs::remove_file(top.join("link")).unwrap();
        std::os::unix::fs::symlink("run.sh", top.join("link")).unwrap();
        assert_eq!(verdict(&top), one(Difference::SymlinkChanged));
    }

    /// A filter program the repository's own configuration names is never
    /// run (research R1). `git status` runs it in this setup.
    #[cfg(unix)]
    #[test]
    fn s1977_a_repository_filter_program_is_not_run() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        if !has_git() {
            return;
        }
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let top = fresh(dir.path());
        std::fs::write(top.join(".gitattributes"), "* filter=waybillprobe\n").unwrap();
        git(&top, &["add", ".gitattributes"]);
        git(&top, &["commit", "-qm", "attrs"]);
        let marker = dir.path().join("marker");
        let prog = dir.path().join("evil.sh");
        std::fs::write(&prog, format!("#!/bin/sh\necho ran >> {}\ncat\n", marker.display())).unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        git(&top, &["config", "filter.waybillprobe.clean", prog.to_str().unwrap()]);
        // Change stat data so git would re-hash.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(top.join("a.txt"), "one\n").unwrap();
        let _ = verdict(&top);
        assert!(!marker.exists(), "the repository's filter program ran");
        // Control: git status runs it.
        let _ = Command::new("git").args(["status", "--porcelain"]).current_dir(&top).env("GIT_CONFIG_GLOBAL", "/dev/null").output();
        assert!(marker.exists(), "control: git status did not run the filter, so this test proves nothing");
    }
}
