//! Spec 1683 (#1530): archives inside a scanned tree.
//!
//! Every archive the binary tier's walk finds is a file component
//! (`binary::entry::make_archive_component`). A tar the scan can read is
//! extracted into scratch and scanned as if extracted (`waybill-cli`'s
//! `scan_fs::archive::descend`, which calls the scanner); every
//! other archive is listed, with its reason, in C252
//! `waybill:archives-not-opened`. See `specs/1683-nested-archives/`.

pub mod detect;
pub mod documents;
pub mod extract;

use std::path::PathBuf;

pub use detect::{ArchiveKind, Compression};

/// C252's key.
pub const NOT_OPENED_KEY: &str = "waybill:archives-not-opened";

/// The separator between an archive's path and a member's path in an
/// occurrence path (FR-006).
pub const MEMBER_SEPARATOR: &str = "!/";

/// One archive found by discovery (data-model.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveCandidate {
    /// Absolute path, as discovery reports it.
    pub path: PathBuf,
    /// Root-relative, `/`-separated.
    pub rel: String,
    pub kind: ArchiveKind,
    pub size: u64,
}

/// Why an archive was not descended into (FR-003). A closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotOpenedReason {
    UnsupportedCompression,
    NotSupportedFormat,
    OverBudget,
    NestingDepth,
    Unreadable,
}

impl NotOpenedReason {
    pub fn as_str(self) -> &'static str {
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
    pub path: String,
    pub reason: NotOpenedReason,
    pub kind: ArchiveKind,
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
pub fn not_opened_wire(not_opened: &[NotOpened]) -> Option<String> {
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
    pub seen: usize,
    pub opened: usize,
    pub members_scanned: u64,
    pub bytes_read: u64,
    pub unsafe_name: u64,
    pub special: u64,
    pub link_outside: u64,
    pub test_input_skipped: usize,
    pub summaries_not_merged: usize,
}

/// What a scan found about archives: carried on `ScanResult`.
#[derive(Debug, Clone, Default)]
pub struct ArchiveFindings {
    /// Archives in this scan's tree, sorted by `rel`; `descend` consumes them.
    pub candidates: Vec<ArchiveCandidate>,
    pub not_opened: Vec<NotOpened>,
    pub counters: Counters,
    /// The archives' own file components, kept out of the binary entries
    /// so that passes over those (the installed-library resolver's
    /// embedded-path count) do not see them; `scan_path` adds them after.
    pub components: Vec<waybill_catalog::entry::PackageDbEntry>,
    /// Spec 2003 (#1880): what the file tier skipped inside the opened
    /// archives (their members' file-inventory counters), summed over every
    /// level. The scan's own walk is counted separately.
    pub member_file_inventory: crate::file_tier::walker::WalkerStats,
}

pub use waybill_catalog::archive_members::{member_name, register_member, MemberName};
