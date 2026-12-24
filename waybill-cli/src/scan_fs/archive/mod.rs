//! Spec 1683 (#1530): archives inside a scanned tree.
//!
//! Every archive the binary tier's walk finds is a file component
//! (`binary::entry::make_archive_component`). A tar the scan can read is
//! extracted into scratch and scanned as if extracted ([`descend`]); every
//! other archive is listed, with its reason, in C252
//! `waybill:archives-not-opened`. See `specs/1683-nested-archives/`.

pub(crate) mod detect;
pub(crate) mod documents;
pub(crate) mod extract;
pub(crate) mod merge;

use std::path::PathBuf;

pub(crate) use detect::{ArchiveKind, Compression};

/// C252's key.
pub(crate) const NOT_OPENED_KEY: &str = "waybill:archives-not-opened";

/// The separator between an archive's path and a member's path in an
/// occurrence path (FR-006).
pub(crate) const MEMBER_SEPARATOR: &str = "!/";

/// One archive found by discovery (data-model.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveCandidate {
    /// Absolute path, as discovery reports it.
    pub(crate) path: PathBuf,
    /// Root-relative, `/`-separated.
    pub(crate) rel: String,
    pub(crate) kind: ArchiveKind,
    pub(crate) size: u64,
}

/// Why an archive was not descended into (FR-003). A closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum NotOpenedReason {
    UnsupportedCompression,
    NotSupportedFormat,
    OverBudget,
    NestingDepth,
    Unreadable,
}

impl NotOpenedReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::UnsupportedCompression => "unsupported-compression",
            Self::NotSupportedFormat => "not-supported-format",
            Self::OverBudget => "over-budget",
            Self::NestingDepth => "nesting-depth",
            Self::Unreadable => "unreadable",
        }
    }
}

/// One archive the scan declined (a C252 entry).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotOpened {
    /// The occurrence-path form: `rel` at depth 1, `<a>!/<b>` inside one.
    pub(crate) path: String,
    pub(crate) reason: NotOpenedReason,
    pub(crate) kind: ArchiveKind,
}

impl NotOpened {
    fn wire(&self) -> serde_json::Value {
        let mut entry = serde_json::Map::new();
        if let Some(c) = self.kind.compression() {
            entry.insert("compression".into(), c.as_str().into());
        }
        entry.insert("format".into(), self.kind.format().into());
        entry.insert("path".into(), self.path.clone().into());
        entry.insert("reason".into(), self.reason.as_str().into());
        serde_json::Value::Object(entry)
    }
}

/// The C252 value: entries sorted by path, then reason. `None` when empty,
/// so a document with nothing declined carries no C252 (FR-012).
pub(crate) fn not_opened_wire(not_opened: &[NotOpened]) -> Option<String> {
    if not_opened.is_empty() {
        return None;
    }
    let mut sorted: Vec<&NotOpened> = not_opened.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path).then(a.reason.cmp(&b.reason)));
    let values: Vec<serde_json::Value> = sorted.iter().map(|n| n.wire()).collect();
    Some(serde_json::Value::Array(values).to_string())
}

/// The limits on descent for one scan (data-model.md, research R4/R5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// Member bytes, summed over every archive the scan opens.
    pub max_bytes: u64,
    /// Members (files and links), summed over every archive the scan opens.
    pub max_members: u64,
    /// The deepest archive opened; depth 1 is an archive in the tree.
    pub max_depth: u8,
}

impl Default for Budget {
    /// Research R4: each limit is the smallest power of two at least twice
    /// the measured maximum (the ROCm devel wheel's `_devel.tar`: 3,089,222,884
    /// member bytes, 19,104 members). R5: depth 3, reasoned from the
    /// `docker save` layout (no nesting was measured).
    fn default() -> Self {
        Self { max_bytes: 8 << 30, max_members: 65_536, max_depth: 3 }
    }
}

/// Counts for the FR-014 line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counters {
    pub(crate) seen: usize,
    pub(crate) opened: usize,
    pub(crate) members_scanned: u64,
    pub(crate) bytes_read: u64,
    pub(crate) unsafe_name: u64,
    pub(crate) special: u64,
    pub(crate) link_outside: u64,
    pub(crate) test_input_skipped: usize,
    pub(crate) summaries_not_merged: usize,
}

/// What a scan found about archives: carried on `ScanResult`.
#[derive(Debug, Clone, Default)]
pub struct ArchiveFindings {
    /// Archives in this scan's tree, sorted by `rel`; [`descend`] consumes them.
    pub(crate) candidates: Vec<ArchiveCandidate>,
    pub(crate) not_opened: Vec<NotOpened>,
    pub(crate) counters: Counters,
    /// The archives' own file components, kept out of the binary entries
    /// so that passes over those (the installed-library resolver's
    /// embedded-path count) do not see them; `scan_path` adds them after.
    pub(crate) components: Vec<crate::scan_fs::package_db::PackageDbEntry>,
    /// Spec 2003 (#1880): what the file tier skipped inside the opened
    /// archives (their members' file-inventory counters), summed over every
    /// level. The scan's own walk is counted separately.
    pub(crate) member_file_inventory: crate::scan_fs::file_tier::walker::WalkerStats,
}

/// A scan of one directory with the parent scan's flags (research R8):
/// `scan_fs::scan_path` with no scan-target name and no exclusions.
pub type Rescan<'a> = dyn Fn(&std::path::Path) -> Result<crate::scan_fs::ScanResult, crate::scan_fs::ScanError> + 'a;

/// Spec 1683: open every tar in `result`'s tree the budget admits, scan it
/// as if extracted, and merge what it holds; list every archive not
/// opened, with its reason. `root` is the directory `result` scanned.
pub fn descend(result: &mut crate::scan_fs::ScanResult, root: &std::path::Path, budget: &Budget, rescan: &Rescan<'_>) {
    if result.archives.candidates.is_empty() {
        log(&result.archives);
        return;
    }
    let scratch = match tempfile::Builder::new().prefix("waybill-archives-").tempdir() {
        Ok(dir) => Some(dir),
        Err(e) => {
            tracing::warn!(error = %e, "no scratch directory for archives; none is opened");
            None
        }
    };
    let mut state = State {
        budget: *budget,
        remaining: extract::Remaining { bytes: budget.max_bytes, members: budget.max_members },
        next_dir: 0,
    };
    level(result, root, 1, scratch.as_ref().map(|d| d.path()), &mut state, rescan);
    log(&result.archives);
    // `scratch` is removed here, and on every early return above.
}

struct State {
    budget: Budget,
    remaining: extract::Remaining,
    next_dir: u64,
}

fn level(
    result: &mut crate::scan_fs::ScanResult,
    root: &std::path::Path,
    depth: u8,
    scratch: Option<&std::path::Path>,
    state: &mut State,
    rescan: &Rescan<'_>,
) {
    let candidates = std::mem::take(&mut result.archives.candidates);
    for candidate in candidates {
        let refuse = |reason| NotOpened { path: candidate.rel.clone(), reason, kind: candidate.kind };
        let compression = match candidate.kind {
            ArchiveKind::Zip | ArchiveKind::SevenZip => {
                result.archives.not_opened.push(refuse(NotOpenedReason::NotSupportedFormat));
                continue;
            }
            ArchiveKind::Stream(_) => {
                result.archives.not_opened.push(refuse(NotOpenedReason::UnsupportedCompression));
                continue;
            }
            ArchiveKind::BadStream(_) => {
                result.archives.not_opened.push(refuse(NotOpenedReason::Unreadable));
                continue;
            }
            ArchiveKind::Tar(compression) => compression,
        };
        if depth > state.budget.max_depth {
            result.archives.not_opened.push(refuse(NotOpenedReason::NestingDepth));
            continue;
        }
        if state.budget.max_bytes == 0 || state.budget.max_members == 0 {
            result.archives.not_opened.push(refuse(NotOpenedReason::OverBudget));
            continue;
        }
        let Some(scratch) = scratch else {
            result.archives.not_opened.push(refuse(NotOpenedReason::Unreadable));
            continue;
        };
        state.next_dir += 1;
        let dir = scratch.join(state.next_dir.to_string());
        if std::fs::create_dir(&dir).is_err() {
            result.archives.not_opened.push(refuse(NotOpenedReason::Unreadable));
            continue;
        }
        // #1826: the canonical spelling, so the sub-scan's root, the
        // absolute paths its readers record (main-module markers are
        // canonicalized) and the merge's `Mount` agree. macOS's temporary
        // directory sits under the `/var` -> `/private/var` link.
        let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
        let before = state.remaining;
        let (report, truncated) = match extract::extract(&candidate.path, compression, &dir, &mut state.remaining) {
            Ok(report) => (report, false),
            Err(extract::ExtractError::Truncated(report)) => (report, true),
            Err(extract::ExtractError::OverBudget) => {
                state.remaining = before;
                let _ = std::fs::remove_dir_all(&dir);
                result.archives.not_opened.push(refuse(NotOpenedReason::OverBudget));
                continue;
            }
            Err(extract::ExtractError::Unreadable(e)) => {
                tracing::debug!(path = %candidate.path.display(), error = %e, "archive unreadable");
                state.remaining = before;
                let _ = std::fs::remove_dir_all(&dir);
                result.archives.not_opened.push(refuse(NotOpenedReason::Unreadable));
                continue;
            }
        };
        {
            let c = &mut result.archives.counters;
            c.opened += 1;
            c.members_scanned += report.members();
            c.bytes_read += report.bytes;
            c.unsafe_name += report.unsafe_name;
            c.special += report.special;
            c.link_outside += report.link_outside;
        }
        // Spec 1993 (#1829): the member's archive name, the outermost
        // archive's for a nested one, for readers that name a module after
        // its directory.
        let name = member_name(root).unwrap_or_else(|| MemberName::of(&candidate.rel));
        register_member(&dir, name);
        match rescan(&dir) {
            Ok(mut child) => {
                level(&mut child, &dir, depth + 1, Some(scratch), state, rescan);
                let mount = merge::Mount { root, rel: &candidate.rel, scratch: &dir };
                merge::merge(result, child, &mount);
                if truncated {
                    result.archives.not_opened.push(refuse(NotOpenedReason::Unreadable));
                }
            }
            Err(e) => {
                tracing::warn!(path = %candidate.path.display(), error = %e, "scan of an extracted archive failed");
                result.archives.not_opened.push(refuse(NotOpenedReason::Unreadable));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The FR-014 line.
fn log(findings: &ArchiveFindings) {
    let c = &findings.counters;
    if c.seen + c.test_input_skipped == 0 {
        return;
    }
    let by = |r: NotOpenedReason| findings.not_opened.iter().filter(|n| n.reason == r).count();
    tracing::info!(
        target: "waybill::archive",
        seen = c.seen,
        opened = c.opened,
        unsupported_compression = by(NotOpenedReason::UnsupportedCompression),
        not_supported_format = by(NotOpenedReason::NotSupportedFormat),
        over_budget = by(NotOpenedReason::OverBudget),
        nesting_depth = by(NotOpenedReason::NestingDepth),
        unreadable = by(NotOpenedReason::Unreadable),
        members_scanned = c.members_scanned,
        bytes_read = c.bytes_read,
        unsafe_name = c.unsafe_name,
        special = c.special,
        link_outside = c.link_outside,
        test_input_skipped = c.test_input_skipped,
        summaries_not_merged = c.summaries_not_merged,
        "archives (spec 1683)"
    );
}

/// Spec 1993 (#1829): the name a module at an opened archive's root takes,
/// in place of the numbered extraction directory's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MemberName {
    /// The outermost archive's file name without its archive extensions.
    pub(crate) name: String,
    /// For a source tarball or zip (not a `.gem`), the stem's part after its
    /// last `-` that is followed by a digit.
    pub(crate) version: Option<String>,
}

/// Archive extensions, longest first, stripped from a member's file name.
const ARCHIVE_SUFFIXES: &[&str] = &[".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tgz", ".tbz2", ".txz", ".tar", ".zip", ".gem"];

impl MemberName {
    /// From an archive's root-relative path (`pkg/waybill-fixture-a-1.0.0.tar.gz`).
    pub(crate) fn of(rel: &str) -> MemberName {
        let file = rel.rsplit(['/', '\\']).next().unwrap_or(rel);
        let lower = file.to_ascii_lowercase();
        let suffix = ARCHIVE_SUFFIXES.iter().find(|s| lower.ends_with(**s)).copied();
        let stem = match suffix {
            Some(s) => &file[..file.len() - s.len()],
            None => file,
        };
        if suffix == Some(".gem") {
            return MemberName { name: stem.to_string(), version: None };
        }
        // The last `-` followed by a digit splits name from version:
        // `x-1.0-rc1` is `x` 1.0-rc1, `waybill-fixture-0-0.1.0` is
        // `waybill-fixture-0` 0.1.0 (spec 1993 FR-008).
        let split = stem
            .char_indices()
            .filter(|(i, c)| *c == '-' && *i > 0 && stem[i + 1..].starts_with(|d: char| d.is_ascii_digit()))
            .map(|(i, _)| i)
            .next_back();
        match split {
            Some(i) => MemberName { name: stem[..i].to_string(), version: Some(stem[i + 1..].to_string()) },
            None => MemberName { name: stem.to_string(), version: None },
        }
    }
}

fn members() -> &'static std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, MemberName>> {
    static M: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, MemberName>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

fn key(dir: &std::path::Path) -> std::path::PathBuf {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
}

fn register_member(dir: &std::path::Path, name: MemberName) {
    if let Ok(mut m) = members().lock() {
        m.insert(key(dir), name);
    }
}

/// Spec 1993 (#1829): the archive a member scan's root directory was
/// extracted from, if `dir` is one.
pub(crate) fn member_name(dir: &std::path::Path) -> Option<MemberName> {
    members().lock().ok()?.get(&key(dir)).cloned()
}

/// Spec 1993 (#1829): a directory's name for a module named after it: the
/// archive's when `dir` is an opened archive's root, else its own basename.
pub(crate) fn directory_name(dir: &std::path::Path) -> Option<String> {
    match member_name(dir) {
        Some(m) => Some(m.name),
        None => dir.file_name().and_then(|n| n.to_str()).map(str::to_string),
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1993_member_name_tests {
    use super::*;

    #[test]
    fn s1993_member_names() {
        let m = |rel: &str| {
            let n = MemberName::of(rel);
            (n.name, n.version)
        };
        let some = |n: &str, v: &str| (n.to_string(), Some(v.to_string()));
        assert_eq!(m("waybill-fixture-a-1.0.0.tar.gz"), some("waybill-fixture-a", "1.0.0"));
        assert_eq!(m("vendor/waybill-fixture-0-0.1.0.tgz"), some("waybill-fixture-0", "0.1.0"));
        assert_eq!(m("x-1.0-rc1.zip"), some("x", "1.0-rc1"));
        assert_eq!(m("waybill-fixture-app.tar.gz"), ("waybill-fixture-app".to_string(), None));
        assert_eq!(m("pkg/waybill-fixture-app.gem"), ("waybill-fixture-app".to_string(), None));
        assert_eq!(m("pkg/ffi-1.17.2-x86_64-linux.gem"), ("ffi-1.17.2-x86_64-linux".to_string(), None));
        assert_eq!(m("Waybill-Fixture-2.0.TAR.GZ"), some("Waybill-Fixture", "2.0"));
    }

    #[test]
    fn s1993_directory_name_falls_back_to_the_basename() {
        let d = tempfile::tempdir().unwrap();
        let member = d.path().join("7");
        std::fs::create_dir(&member).unwrap();
        assert_eq!(directory_name(&member).as_deref(), Some("7"));
        register_member(&member, MemberName::of("waybill-fixture-a-1.0.0.tar.gz"));
        assert_eq!(directory_name(&member).as_deref(), Some("waybill-fixture-a"));
        assert_eq!(directory_name(&member.join("sub")).as_deref(), Some("sub"));
    }
}
