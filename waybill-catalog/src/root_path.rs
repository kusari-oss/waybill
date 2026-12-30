//! Resolving a path inside a scan root without leaving it (spec 2025: moved
//! from `installed_lib::location`).

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// Resolve `rel` (relative to `root`) the way a process chrooted at `root`
/// would: an absolute symlink target is taken relative to the root, `..`
/// never climbs above it. Returns the absolute path under `root`, or `None`
/// when the path escapes the root, a link cycles, or a component cannot be
/// read. No host path outside `root` is opened or canonicalised.
pub fn resolve_in_root(root: &Path, rel: &Path) -> Option<PathBuf> {
    let mut queue: Vec<OsString> = Vec::new();
    push_front(&mut queue, rel)?;
    let mut cur: Vec<OsString> = Vec::new();
    let mut hops = 0usize;
    while let Some(c) = queue.pop() {
        if c == ".." {
            cur.pop()?;
            continue;
        }
        if c == "." || c.is_empty() {
            continue;
        }
        let mut candidate = root.to_path_buf();
        candidate.extend(&cur);
        candidate.push(&c);
        let meta = std::fs::symlink_metadata(&candidate).ok()?;
        if meta.file_type().is_symlink() {
            hops += 1;
            if hops > MAX_HOPS {
                return None;
            }
            let target = std::fs::read_link(&candidate).ok()?;
            if target.has_root() {
                cur.clear();
            }
            push_front(&mut queue, &target)?;
        } else {
            cur.push(c);
        }
    }
    let mut out = root.to_path_buf();
    out.extend(&cur);
    Some(out)
}

/// Symlink hops followed before a path is treated as escaping (a cycle).
const MAX_HOPS: usize = 40;

/// Push `p`'s normal components onto the front of `queue` (a stack whose
/// top is the next component). Root and prefix components are dropped: the
/// caller has already reset to the root for an absolute target.
fn push_front(queue: &mut Vec<OsString>, p: &Path) -> Option<()> {
    let comps: Vec<OsString> = p
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_os_string()),
            Component::ParentDir => Some(OsString::from("..")),
            Component::CurDir => Some(OsString::from(".")),
            Component::RootDir | Component::Prefix(_) => None,
        })
        .collect();
    queue.extend(comps.into_iter().rev());
    Some(())
}

/// `p` as a path relative to the scan root, without `.` or `..`. `None`
/// when it is absolute outside the root or escapes it.
pub fn relative(p: &str, scan_root: &Path, canonical_root: &Path) -> Option<PathBuf> {
    // Main-module readers write `path+file://<absolute path>` (the
    // workspace-member tagger reads the same form).
    let path = Path::new(p.strip_prefix("path+file://").unwrap_or(p));
    let rel = if path.is_absolute() {
        path.strip_prefix(canonical_root)
            .or_else(|_| path.strip_prefix(scan_root))
            .ok()?
            .to_path_buf()
    } else {
        path.to_path_buf()
    };
    let mut out = PathBuf::new();
    for c in rel.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

/// `path` relative to `root`, `/`-separated; the file name when it is not
/// under the root.
pub fn portable_relative(path: &Path, root: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    parts.join("/")
}
