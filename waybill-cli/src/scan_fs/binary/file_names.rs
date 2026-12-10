//! Spec 1715 (#1913): the names of files in the scanned tree that a binary
//! carries in its read-only data. A test launching a helper or loading a
//! kernel names it there; the test-scope pass decides from these names
//! (`scan_fs::test_scope::naming`).
//!
//! A name counts only as a whole NUL-delimited string, or as the last
//! segment of a string that is a path with no whitespace. A word inside a
//! longer string does not: on the ROCm SDK, tokens matched only common words
//! (`copy`, `count`, `module`), while whole strings reached every file the
//! looser forms did (research R1).

use std::collections::{BTreeMap, HashSet};

/// Internal annotation: the tree file names a binary carries, each with how
/// it was found (`{name: "W"|"P"}`). Never emitted.
pub(crate) const NAMES_FILES_KEY: &str = "waybill:names-files";
/// Internal annotation: the directory segments of a binary's compiled,
/// non-toolchain source paths. Never emitted.
pub(crate) const COMPILED_SOURCE_DIRS_KEY: &str = "waybill:compiled-source-dirs";

/// How a name was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Strength {
    /// The whole string is the name.
    Whole,
    /// The string is a path whose last segment is the name.
    PathSegment,
}

impl Strength {
    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Whole => "W",
            Self::PathSegment => "P",
        }
    }
}

/// The names in `tree_names` that `region` (NUL-separated strings) carries,
/// other than `own_name`. A name found both ways keeps [`Strength::Whole`].
pub(crate) fn named(region: &[u8], tree_names: &HashSet<String>, own_name: &str) -> BTreeMap<String, Strength> {
    let mut out: BTreeMap<String, Strength> = BTreeMap::new();
    if tree_names.is_empty() {
        return out;
    }
    let mut note = |name: &str, how: Strength| {
        if name.is_empty() || name == own_name || !tree_names.contains(name) {
            return;
        }
        let e = out.entry(name.to_string()).or_insert(how);
        if how < *e {
            *e = how;
        }
    };
    for chunk in region.split(|b| *b == 0) {
        let Ok(s) = std::str::from_utf8(chunk) else { continue };
        note(s, Strength::Whole);
        if s.contains('/') && !s.chars().any(char::is_whitespace) {
            if let Some(last) = s.rsplit('/').next() {
                note(last, Strength::PathSegment);
            }
        }
    }
    out
}

/// The JSON value of [`NAMES_FILES_KEY`].
pub(crate) fn wire(names: &BTreeMap<String, Strength>) -> serde_json::Value {
    serde_json::Value::Object(names.iter().map(|(n, s)| (n.clone(), serde_json::Value::String(s.wire().to_string()))).collect())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn tree(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    fn region(strings: &[&[u8]]) -> Vec<u8> {
        let mut r = vec![0u8];
        for s in strings {
            r.extend_from_slice(s);
            r.push(0);
        }
        r
    }

    fn got(strings: &[&[u8]], names: &[&str]) -> Vec<(String, Strength)> {
        named(&region(strings), &tree(names), "self").into_iter().collect()
    }

    #[test]
    fn a_whole_string_names_a_file() {
        assert_eq!(got(&[b"kern.hsaco"], &["kern.hsaco"]), vec![("kern.hsaco".to_string(), Strength::Whole)]);
    }

    #[test]
    fn a_paths_last_segment_names_a_file() {
        assert_eq!(got(&[b"./helper"], &["helper"]), vec![("helper".to_string(), Strength::PathSegment)]);
        assert_eq!(got(&[b"/opt/x/kern.hsaco"], &["kern.hsaco"]), vec![("kern.hsaco".to_string(), Strength::PathSegment)]);
    }

    #[test]
    fn a_token_inside_a_longer_string_names_nothing() {
        assert!(got(&[b"run helper now"], &["helper"]).is_empty());
        assert!(got(&[b"Usage: helper [options]"], &["helper"]).is_empty());
    }

    #[test]
    fn a_substring_names_nothing() {
        assert!(got(&[b"a.code.bak"], &["a.code"]).is_empty());
        assert!(got(&[b"xa.code"], &["a.code"]).is_empty());
    }

    #[test]
    fn a_path_with_whitespace_names_nothing() {
        assert!(got(&[b"./helper --flag /x/kern.hsaco"], &["kern.hsaco", "helper"]).is_empty());
    }

    #[test]
    fn a_non_utf8_chunk_is_skipped() {
        assert!(got(&[b"\xffkern.hsaco"], &["kern.hsaco"]).is_empty());
        assert_eq!(got(&[b"\xff\xfe", b"kern.hsaco"], &["kern.hsaco"]).len(), 1);
    }

    #[test]
    fn the_binarys_own_name_is_dropped() {
        assert!(got(&[b"self", b"./self"], &["self"]).is_empty());
    }

    #[test]
    fn a_name_found_both_ways_keeps_whole() {
        assert_eq!(got(&[b"./helper", b"helper"], &["helper"]), vec![("helper".to_string(), Strength::Whole)]);
    }

    #[test]
    fn a_name_not_in_the_tree_is_dropped() {
        assert!(got(&[b"kern.hsaco"], &["other"]).is_empty());
        assert!(named(&region(&[b"kern.hsaco"]), &HashSet::new(), "self").is_empty());
    }

    #[test]
    fn the_wire_form_is_an_object_of_strengths() {
        let n = named(&region(&[b"a", b"./b"]), &tree(&["a", "b"]), "self");
        assert_eq!(wire(&n), serde_json::json!({"a": "W", "b": "P"}));
    }
}
