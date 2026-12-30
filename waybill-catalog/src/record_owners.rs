//! Spec 1536 and 1696: which installed Python distribution's `RECORD` lists
//! which file. The pip reader collects it (`collect_record_owners`) and
//! publishes it as the [`RECORD_OWNERS`] fact; the binary scan and the Go
//! binary reader read it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Spec 1536 (#1567): the files each `.dist-info/RECORD` lists, mapped to
/// the `.dist-info` that lists them.
///
/// These used to go into the claim set the OS package databases share, and
/// a claimed file skipped binary analysis entirely. A Python package is not
/// the binary it ships: a wheel vendors third-party native code, which the
/// binary scan must still see. So a `RECORD` claim is kept apart. It names an
/// owner, and the binary scan analyses the file and nests the result under
/// that owner (`scan_fs::binary::owned`).
///
/// Lookup mirrors `binary::is_path_claimed`: the walker's path, then its
/// canonical form, then (Unix) its device and inode.
#[derive(Debug, Default, Clone)]
pub struct RecordOwners {
    by_path: std::collections::BTreeMap<PathBuf, PathBuf>,
    #[cfg(unix)]
    by_inode: std::collections::BTreeMap<(u64, u64), PathBuf>,
    files_by_owner: std::collections::BTreeMap<PathBuf, BTreeSet<String>>,
}

impl RecordOwners {
    pub fn is_empty(&self) -> bool {
        self.by_path.is_empty()
    }

    /// The `.dist-info` whose `RECORD` lists `walker_path`.
    pub fn owner_of(&self, walker_path: &Path) -> Option<&Path> {
        if let Some(o) = self.by_path.get(walker_path) {
            return Some(o);
        }
        if let Ok(canonical) = std::fs::canonicalize(walker_path) {
            if let Some(o) = self.by_path.get(&canonical) {
                return Some(o);
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if let Ok(meta) = std::fs::metadata(walker_path) {
                if let Some(o) = self.by_inode.get(&(meta.dev(), meta.ino())) {
                    return Some(o);
                }
            }
        }
        None
    }

    /// Whether `owner`'s `RECORD` lists a file whose name is `file_name`.
    /// Internal links are matched this way: auditwheel and delocate point a
    /// vendored library at its sibling through an rpath, which the linkage
    /// probe does not follow, and the sibling is always in the same `RECORD`.
    pub fn owner_lists_file_named(&self, owner: &Path, file_name: &str) -> bool {
        self.files_by_owner.get(owner).is_some_and(|names| names.contains(file_name))
    }

    /// First insert wins. Callers insert `.dist-info` directories in sorted
    /// order, so two `RECORD`s listing one file resolve to the one that sorts
    /// first, whatever the scan order (FR-010).
    pub fn insert(
        &mut self,
        owner: &Path,
        abs_path: PathBuf,
        parent_cache: &mut std::collections::HashMap<PathBuf, Option<PathBuf>>,
    ) {
        if let (Some(parent), Some(basename)) = (abs_path.parent(), abs_path.file_name()) {
            let canonical_parent = parent_cache
                .entry(parent.to_path_buf())
                .or_insert_with(|| std::fs::canonicalize(parent).ok())
                .clone();
            if let Some(canonical_parent) = canonical_parent {
                let canonical = canonical_parent.join(basename);
                if canonical != abs_path {
                    self.by_path.entry(canonical).or_insert_with(|| owner.to_path_buf());
                }
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if let Ok(meta) = std::fs::metadata(&abs_path) {
                self.by_inode.entry((meta.dev(), meta.ino())).or_insert_with(|| owner.to_path_buf());
            }
        }
        if let Some(name) = abs_path.file_name().and_then(|n| n.to_str()) {
            self.files_by_owner.entry(owner.to_path_buf()).or_default().insert(name.to_string());
        }
        self.by_path.entry(abs_path).or_insert_with(|| owner.to_path_buf());
    }
}

/// Spec 1696: which installed distribution's `RECORD` lists which file.
/// Internal: it holds absolute paths.
pub static RECORD_OWNERS: crate::facts::FactDecl<RecordOwners> =
    crate::facts::FactDecl {
        id: "pip-record-owners",
        rule: crate::facts::Rule::KeepFirst,
        to_json: None,
    };
