//! Spec 1993 (#1829): the archive each opened archive's extraction directory
//! came from, so a reader can name a module after the archive rather than the
//! numbered directory. Archive extraction (`waybill-scan`'s `scan_fs::archive`)
//! writes the table; readers read it (spec 2025: shared by both, so it sits in
//! layer 6).

/// Spec 1993 (#1829): the name a module at an opened archive's root takes,
/// in place of the numbered extraction directory's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberName {
    /// The outermost archive's file name without its archive extensions.
    pub name: String,
    /// For a source tarball or zip (not a `.gem`), the stem's part after its
    /// last `-` that is followed by a digit.
    pub version: Option<String>,
}

/// Archive extensions, longest first, stripped from a member's file name.
const ARCHIVE_SUFFIXES: &[&str] = &[".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tgz", ".tbz2", ".txz", ".tar", ".zip", ".gem"];

impl MemberName {
    /// From an archive's root-relative path (`pkg/waybill-fixture-a-1.0.0.tar.gz`).
    pub fn of(rel: &str) -> MemberName {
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

pub fn register_member(dir: &std::path::Path, name: MemberName) {
    if let Ok(mut m) = members().lock() {
        m.insert(key(dir), name);
    }
}

/// Spec 1993 (#1829): the archive a member scan's root directory was
/// extracted from, if `dir` is one.
pub fn member_name(dir: &std::path::Path) -> Option<MemberName> {
    members().lock().ok()?.get(&key(dir)).cloned()
}

/// Spec 1993 (#1829): a directory's name for a module named after it: the
/// archive's when `dir` is an opened archive's root, else its own basename.
pub fn directory_name(dir: &std::path::Path) -> Option<String> {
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
