//! Spec 1683 (research R7): bounded, validated tar extraction into scratch.
//!
//! - Names are validated here, not by `tar::Entry::unpack_in`: a member
//!   whose name is absolute, has a root or prefix component, or contains
//!   `..` is skipped and counted (US3 AS2).
//! - Regular files and directories are written first. Link members are
//!   deferred until every regular file is written, so no write can pass
//!   through a link.
//! - A symlink is created only if its target, resolved lexically from the
//!   link's directory, stays under the destination; after all links exist,
//!   every created link that canonicalises outside the destination is
//!   removed. A hard link must name a regular file already extracted.
//! - Devices and FIFOs are never created.
//! - Every member counts against the scan-wide budget; a member that would
//!   pass it stops extraction with [`ExtractError::OverBudget`].

use std::io::Read;
use std::path::{Component, Path, PathBuf};

use super::Compression;

/// What is left of the scan-wide budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Remaining {
    pub(crate) bytes: u64,
    pub(crate) members: u64,
}

/// What one extraction did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ExtractReport {
    pub(crate) files: u64,
    pub(crate) links: u64,
    pub(crate) bytes: u64,
    /// Absolute, rooted or `..` names, and names that do not decode.
    pub(crate) unsafe_name: u64,
    /// Devices, FIFOs, sparse and other entries that are not created.
    pub(crate) special: u64,
    /// Links whose target leaves the destination, or names no extracted file.
    pub(crate) link_outside: u64,
}

impl ExtractReport {
    pub(crate) fn members(&self) -> u64 {
        self.files + self.links
    }
}

#[derive(Debug)]
pub(crate) enum ExtractError {
    /// A member would pass the budget. The caller removes the destination.
    OverBudget,
    /// The archive could not be opened or decoded from the start.
    Unreadable(std::io::Error),
    /// The archive broke part-way: what was written stays (spec Edge Cases).
    Truncated(ExtractReport),
}

/// A member name made safe to join under the destination, or `None`.
pub(crate) fn safe_relative(name: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in name.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// `target` read from directory `base` (both relative to the destination),
/// normalised lexically; `None` if it climbs out or is absolute.
pub(crate) fn resolve_link_target(base: &Path, target: &Path) -> Option<PathBuf> {
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    for component in base.components().chain(target.components()) {
        match component {
            Component::Normal(part) => parts.push(part.to_os_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if target.is_absolute() {
        return None;
    }
    Some(parts.iter().collect())
}

enum Deferred {
    Symlink { at: PathBuf, target: PathBuf },
    Hard { at: PathBuf, target: PathBuf },
}

fn open(archive: &Path, compression: Option<Compression>) -> std::io::Result<Box<dyn Read>> {
    let file = std::io::BufReader::new(std::fs::File::open(archive)?);
    match compression {
        None => Ok(Box::new(file)),
        Some(Compression::Gzip) => Ok(Box::new(flate2::read::GzDecoder::new(file))),
        // Spec 1684 (research R7): zstd, under the offload bundles' window bound.
        Some(Compression::Zstd) => ruzstd::decoding::StreamingDecoder::new_with_max_window_size(
            file,
            crate::scan_fs::binary::device_code::MAX_ZSTD_WINDOW,
        )
        .map(|d| Box::new(d) as Box<dyn Read>)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())),
        Some(other) => Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            format!("{} is not decoded (research R3)", other.as_str()),
        )),
    }
}

/// Whether any directory between `dst` and `dst/rel` is a symlink.
fn has_link_ancestor(dst: &Path, rel: &Path) -> bool {
    let mut at = dst.to_path_buf();
    let mut parts = rel.components().peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            break;
        }
        at.push(part);
        if std::fs::symlink_metadata(&at).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
            return true;
        }
    }
    false
}

/// Extract `archive` into `dst` (an empty directory), charging `remaining`.
pub(crate) fn extract(
    archive: &Path,
    compression: Option<Compression>,
    dst: &Path,
    remaining: &mut Remaining,
) -> Result<ExtractReport, ExtractError> {
    let reader = open(archive, compression).map_err(ExtractError::Unreadable)?;
    let mut tar = tar::Archive::new(reader);
    let mut report = ExtractReport::default();
    let mut deferred: Vec<Deferred> = Vec::new();
    let entries = tar.entries().map_err(ExtractError::Unreadable)?;
    let mut broke = false;
    for entry in entries {
        let Ok(mut entry) = entry else {
            broke = true;
            break;
        };
        let Some(rel) = entry.path().ok().and_then(|p| safe_relative(&p)) else {
            report.unsafe_name += 1;
            continue;
        };
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            if std::fs::create_dir_all(dst.join(&rel)).is_err() {
                report.unsafe_name += 1;
            }
        } else if kind.is_symlink() || kind.is_hard_link() {
            let Some(target) = entry.link_name().ok().flatten().map(|t| t.into_owned()) else {
                report.link_outside += 1;
                continue;
            };
            deferred.push(if kind.is_symlink() {
                Deferred::Symlink { at: rel, target }
            } else {
                Deferred::Hard { at: rel, target }
            });
        } else if kind.is_file() || kind == tar::EntryType::Continuous {
            let declared = entry.header().size().unwrap_or(u64::MAX);
            if remaining.members == 0 || declared > remaining.bytes {
                return Err(ExtractError::OverBudget);
            }
            let path = dst.join(&rel);
            if let Some(parent) = path.parent() {
                if std::fs::create_dir_all(parent).is_err() {
                    report.unsafe_name += 1;
                    continue;
                }
            }
            // No link exists yet under `dst`, so creating (or replacing a
            // duplicate member's) file here cannot write through one.
            let Ok(mut file) = std::fs::File::create(&path) else {
                report.unsafe_name += 1;
                continue;
            };
            let mut limited = (&mut entry).take(remaining.bytes.saturating_add(1));
            match std::io::copy(&mut limited, &mut file) {
                Ok(n) if n > remaining.bytes => return Err(ExtractError::OverBudget),
                // The archive ended inside this member: it is the damage,
                // not a member before it (spec Edge Cases).
                Ok(n) if n < declared => {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    broke = true;
                    break;
                }
                Ok(n) => {
                    remaining.bytes -= n;
                    remaining.members -= 1;
                    report.bytes += n;
                    report.files += 1;
                }
                Err(_) => {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    broke = true;
                    break;
                }
            }
        } else {
            report.special += 1;
        }
    }
    create_links(dst, deferred, remaining, &mut report)?;
    if broke {
        Err(ExtractError::Truncated(report))
    } else {
        Ok(report)
    }
}

fn create_links(
    dst: &Path,
    deferred: Vec<Deferred>,
    remaining: &mut Remaining,
    report: &mut ExtractReport,
) -> Result<(), ExtractError> {
    let mut created: Vec<PathBuf> = Vec::new();
    for link in deferred {
        if remaining.members == 0 {
            return Err(ExtractError::OverBudget);
        }
        let made = match &link {
            Deferred::Symlink { at, target } => {
                let base = at.parent().unwrap_or(Path::new(""));
                if resolve_link_target(base, target).is_none() {
                    Err(LinkSkip::Outside)
                } else {
                    make_symlink(target, dst, at)
                }
            }
            Deferred::Hard { at, target } => make_hard_link(target, dst, at),
        };
        match made {
            Ok(path) => {
                remaining.members -= 1;
                report.links += 1;
                if matches!(link, Deferred::Symlink { .. }) {
                    created.push(path);
                }
            }
            Err(LinkSkip::Outside) => report.link_outside += 1,
            Err(LinkSkip::Platform) => report.special += 1,
        }
    }
    // A link whose target was inside lexically can still leave through a
    // `..` after another link: remove every created link that does.
    let canonical_dst = std::fs::canonicalize(dst).unwrap_or_else(|_| dst.to_path_buf());
    for link in created {
        if let Ok(resolved) = std::fs::canonicalize(&link) {
            if !resolved.starts_with(&canonical_dst) {
                let _ = std::fs::remove_file(&link);
                report.links -= 1;
                report.link_outside += 1;
            }
        }
    }
    Ok(())
}

enum LinkSkip {
    Outside,
    #[cfg_attr(unix, allow(dead_code))]
    Platform,
}

/// Create the parent directories of `dst/at`, refusing any path that would
/// pass through a link or replace something already there.
fn link_path(dst: &Path, at: &Path) -> Result<PathBuf, LinkSkip> {
    let path = dst.join(at);
    if has_link_ancestor(dst, at) || std::fs::symlink_metadata(&path).is_ok() {
        return Err(LinkSkip::Outside);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|_| LinkSkip::Outside)?;
    }
    if has_link_ancestor(dst, at) {
        return Err(LinkSkip::Outside);
    }
    Ok(path)
}

fn make_symlink(target: &Path, dst: &Path, at: &Path) -> Result<PathBuf, LinkSkip> {
    let path = link_path(dst, at)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, &path).map(|_| path).map_err(|_| LinkSkip::Outside)
    }
    #[cfg(not(unix))]
    {
        // Creating a symlink on Windows needs a privilege (research R7).
        let _ = (target, path);
        Err(LinkSkip::Platform)
    }
}

/// A hard link must name a regular file this extraction wrote.
fn make_hard_link(target: &Path, dst: &Path, at: &Path) -> Result<PathBuf, LinkSkip> {
    let source = safe_relative(target).map(|t| dst.join(t)).ok_or(LinkSkip::Outside)?;
    let is_file = std::fs::symlink_metadata(&source).map(|m| m.is_file()).unwrap_or(false);
    if !is_file || has_link_ancestor(dst, target) {
        return Err(LinkSkip::Outside);
    }
    let path = link_path(dst, at)?;
    std::fs::hard_link(&source, &path).map(|_| path).map_err(|_| LinkSkip::Outside)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// A ustar header written by hand: the `tar` crate refuses `..` names.
    fn header(name: &str, kind: u8, size: usize, link: &str) -> Vec<u8> {
        let mut h = vec![0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..108].copy_from_slice(b"0000644\0");
        h[108..116].copy_from_slice(b"0000000\0");
        h[116..124].copy_from_slice(b"0000000\0");
        h[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
        h[136..148].copy_from_slice(b"00000000000\0");
        h[156] = kind;
        h[157..157 + link.len()].copy_from_slice(link.as_bytes());
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        h[148..156].copy_from_slice(b"        ");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        h
    }

    enum M<'a> {
        F(&'a str, &'a [u8]),
        L(&'a str, &'a str),
    }

    fn tar_of(members: &[M<'_>]) -> Vec<u8> {
        let mut out = Vec::new();
        for m in members {
            match m {
                M::F(name, data) => {
                    out.extend(header(name, b'0', data.len(), ""));
                    out.extend_from_slice(data);
                    out.resize(out.len().div_ceil(512) * 512, 0);
                }
                M::L(name, target) => out.extend(header(name, b'2', 0, target)),
            }
        }
        out.extend([0u8; 1024]);
        out
    }

    fn run(bytes: &[u8], remaining: &mut Remaining) -> (tempfile::TempDir, Result<ExtractReport, ExtractError>) {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.tar");
        std::fs::write(&archive, bytes).unwrap();
        let dst = dir.path().join("dst");
        std::fs::create_dir(&dst).unwrap();
        let r = extract(&archive, None, &dst, remaining);
        (dir, r)
    }

    fn plenty() -> Remaining {
        Remaining { bytes: 1 << 20, members: 100 }
    }

    #[test]
    fn name_validation() {
        assert_eq!(safe_relative(Path::new("a/b")), Some(PathBuf::from("a/b")));
        assert_eq!(safe_relative(Path::new("./a/./b")), Some(PathBuf::from("a/b")));
        assert_eq!(safe_relative(Path::new("../x")), None);
        assert_eq!(safe_relative(Path::new("/etc/x")), None);
        assert_eq!(safe_relative(Path::new("a/../../x")), None);
        assert_eq!(safe_relative(Path::new("a/../x")), None, "any `..` is refused");
        assert_eq!(safe_relative(Path::new("")), None);
        assert_eq!(safe_relative(Path::new(".")), None);
        #[cfg(windows)]
        assert_eq!(safe_relative(Path::new(r"C:\x")), None);
    }

    #[test]
    fn link_target_resolution() {
        assert_eq!(resolve_link_target(Path::new("lib"), Path::new("libx.so.1")), Some(PathBuf::from("lib/libx.so.1")));
        assert_eq!(resolve_link_target(Path::new("lib/a"), Path::new("../b")), Some(PathBuf::from("lib/b")));
        assert_eq!(resolve_link_target(Path::new("lib"), Path::new("..")), Some(PathBuf::new()));
        assert_eq!(resolve_link_target(Path::new("lib"), Path::new("../../outside")), None);
        assert_eq!(resolve_link_target(Path::new("lib"), Path::new("/etc/passwd")), None);
    }

    #[test]
    fn budget_boundary() {
        let bytes = tar_of(&[M::F("a.txt", b"0123456789")]);
        let mut exact = Remaining { bytes: 10, members: 1 };
        let (_d, r) = run(&bytes, &mut exact);
        assert_eq!(r.unwrap().bytes, 10, "equal to the budget is allowed");
        assert_eq!(exact, Remaining { bytes: 0, members: 0 });
        let (_d, r) = run(&bytes, &mut Remaining { bytes: 9, members: 1 });
        assert!(matches!(r, Err(ExtractError::OverBudget)), "one byte over");
        let (_d, r) = run(&bytes, &mut Remaining { bytes: 10, members: 0 });
        assert!(matches!(r, Err(ExtractError::OverBudget)), "one member over");
    }

    #[test]
    fn escaping_members_are_counted_and_not_written() {
        let bytes = tar_of(&[
            M::F("../waybill-fixture-up", b"x"),
            M::F("/waybill-fixture-abs", b"x"),
            M::L("lib/out", "../../outside"),
            M::F("lib/ok.txt", b"ok"),
        ]);
        let (dir, r) = run(&bytes, &mut plenty());
        let report = r.unwrap();
        assert_eq!(report.unsafe_name, 2);
        assert_eq!(report.link_outside, 1);
        assert_eq!(report.files, 1);
        assert!(!dir.path().join("waybill-fixture-up").exists());
        assert!(!Path::new("/waybill-fixture-abs").exists());
        assert!(std::fs::symlink_metadata(dir.path().join("dst/lib/out")).is_err());
        assert!(dir.path().join("dst/lib/ok.txt").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn a_dotdot_after_a_link_is_caught() {
        // `a/l` -> `..` is inside (it names the destination). `m` ->
        // `a/l/../..` is inside lexically, but `..` after the link climbs out
        // of the destination; the canonical check removes it.
        let bytes = tar_of(&[M::F("a/keep.txt", b"k"), M::L("a/l", ".."), M::L("m", "a/l/../..")]);
        let (dir, r) = run(&bytes, &mut plenty());
        let report = r.unwrap();
        assert!(std::fs::symlink_metadata(dir.path().join("dst/a/l")).is_ok());
        assert!(std::fs::symlink_metadata(dir.path().join("dst/m")).is_err());
        assert_eq!(report.link_outside, 1);
        assert_eq!(report.links, 1);
    }

    #[cfg(unix)]
    #[test]
    fn links_in_tree_are_kept() {
        let bytes = tar_of(&[M::F("lib/libx.so.1", b"elf"), M::L("lib/libx.so", "libx.so.1")]);
        let (dir, r) = run(&bytes, &mut plenty());
        assert_eq!(r.unwrap().links, 1);
        assert_eq!(std::fs::read(dir.path().join("dst/lib/libx.so")).unwrap(), b"elf");
    }

    #[test]
    fn truncation_keeps_what_was_written() {
        let mut bytes = tar_of(&[M::F("a.txt", b"first"), M::F("b.txt", &[7u8; 2000])]);
        bytes.truncate(512 * 3 + 100);
        let (dir, r) = run(&bytes, &mut plenty());
        let Err(ExtractError::Truncated(report)) = r else { panic!("expected truncation") };
        assert_eq!(report.files, 1);
        assert!(dir.path().join("dst/a.txt").is_file());
    }
}
