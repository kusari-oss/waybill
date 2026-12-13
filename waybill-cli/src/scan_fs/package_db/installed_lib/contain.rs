//! Spec 1714 (#1914) US1: a binary its owners name is contained in them.
//!
//! Two kinds of owner:
//!
//! - a component that lists the binary in C227
//!   `waybill:embedded-path-binaries`: an installed record (spec 1534), a
//!   TheRock submodule (spec 1705) or a vendored tree (spec 1714 US3);
//! - the records that attribute it (exported targets, record names, `-l`
//!   names), as spec 1705's selection chose them (`file_package_owners`).
//!
//! Containment is `parent_purl`. The emitters render it as CycloneDX nesting
//! and SPDX `CONTAINS`/`contains`, and reachability follows it
//! (`graph_completeness::add_containment_edges`, spec 1541). Before this, a
//! listing was no edge and spec 1705's file -> package edge pointed away from
//! the file, so on the ROCm SDK 1,758 owned binaries were unreachable and
//! called `unowned-binary` (`specs/1714-listed-binary-ownership`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::location::relative_to_root;
use super::resolve::{FilePackageOwners, EMBEDDED_PATH_BINARIES};
use crate::scan_fs::package_db::PackageDbEntry;

/// What [`contain_listed`] did, for its INFO line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContainCoverage {
    /// Contained only through a record's attribution (FR-018).
    pub(crate) by_record: usize,
    /// Contained only through a C227 listing (FR-002).
    pub(crate) by_listing: usize,
    /// Owned both ways.
    pub(crate) by_both: usize,
    /// Owned by more than one component: one copy under each (spec 1536).
    pub(crate) several_owners: usize,
    /// Already contained (a pip `RECORD` owner, or a vendored tree), so left.
    pub(crate) already_contained: usize,
}

/// A binary file component: what C227 lists and records attribute.
pub(super) fn is_binary_file(e: &PackageDbEntry) -> bool {
    e.binary_class.is_some() && e.purl.as_str().contains("?file-sha256=")
}

/// C227: root-relative path -> the components listing it. An item marked
/// `bundled` (`join_bundled`, spec 1705) is a listing too: the record lists
/// that container file, and its own tree is compiled into it. On the ROCm SDK
/// it is the only listing `re2@9.0.0` has of `libre2.a`, which `grpc` and
/// `re2` both export at different versions, so FR-018 finds no owner.
pub(super) fn listers(entries: &[PackageDbEntry]) -> BTreeMap<String, BTreeSet<String>> {
    let mut listers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in entries {
        let Some(items) = e.extra_annotations.get(EMBEDDED_PATH_BINARIES).and_then(|v| v.as_array()) else {
            continue;
        };
        for item in items {
            if let Some(path) = item.get("path").and_then(|p| p.as_str()) {
                listers.entry(path.to_string()).or_default().insert(e.purl.as_str().to_string());
            }
        }
    }
    listers
}

/// `p` relative to `root`, `/`-separated, as C227 writes paths.
pub(super) fn rel(p: &str, root: &Path) -> String {
    relative_to_root(Path::new(p), root)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| p.to_string())
}

/// Contains each owned binary in its owners. A binary with several owners
/// is cloned, one copy per owner after the first. A binary that already has
/// a container keeps it.
pub(crate) fn contain_listed(entries: &mut Vec<PackageDbEntry>, owners: &FilePackageOwners, root: &Path) -> ContainCoverage {
    let listers = listers(entries);

    let mut cov = ContainCoverage::default();
    let mut copies: Vec<PackageDbEntry> = Vec::new();
    for e in entries.iter_mut().filter(|e| is_binary_file(e)) {
        let by_record: BTreeSet<String> = owners
            .get(&(e.purl.as_str().to_string(), e.source_path.clone()))
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        let by_listing: BTreeSet<String> = std::iter::once(&e.source_path)
            .chain(&e.extra_source_paths)
            .filter_map(|p| listers.get(&rel(p, root)))
            .flatten()
            .filter(|l| l.as_str() != e.purl.as_str())
            .cloned()
            .collect();
        if by_record.is_empty() && by_listing.is_empty() {
            continue;
        }
        if e.parent_purl.is_some() {
            cov.already_contained += 1;
            continue;
        }
        match (by_record.is_empty(), by_listing.is_empty()) {
            (false, true) => cov.by_record += 1,
            (true, false) => cov.by_listing += 1,
            _ => cov.by_both += 1,
        }
        let all: BTreeSet<String> = by_record.into_iter().chain(by_listing).collect();
        if all.len() > 1 {
            cov.several_owners += 1;
        }
        let mut owners = all.into_iter();
        let Some(first) = owners.next() else { continue };
        for other in owners {
            let mut copy = e.clone();
            copy.parent_purl = Some(other);
            copies.push(copy);
        }
        e.parent_purl = Some(first);
    }
    entries.extend(copies);
    cov
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::types::purl::Purl;

    const ROOT: &str = "/r";

    /// Copied from `licence_files::attach`'s tests.
    fn entry(name: &str, purl: &str, source: &str) -> PackageDbEntry {
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl: Purl::new(purl).unwrap(),
            name: name.into(),
            version: String::new(),
            arch: None,
            source_path: source.into(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            raw_version: None,
            parent_purl: None,
            npm_role: None,
            co_owned_by: None,
            hashes: Vec::new(),
            sbom_tier: None,
            shade_relocation: None,
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }


    fn file(path: &str, purl: &str) -> PackageDbEntry {
        let mut e = entry("f", purl, path);
        e.binary_class = Some(waybill_common::types::vocab::BinaryClass::Elf);
        e
    }

    fn lister(purl: &str, paths: &[serde_json::Value]) -> PackageDbEntry {
        let mut e = entry("l", purl, "/r/lib/cmake/l/l-config-version.cmake");
        e.extra_annotations.insert(EMBEDDED_PATH_BINARIES.to_string(), serde_json::Value::Array(paths.to_vec()));
        e
    }

    fn parents(entries: &[PackageDbEntry], purl: &str) -> Vec<Option<String>> {
        let mut v: Vec<Option<String>> =
            entries.iter().filter(|e| e.purl.as_str() == purl).map(|e| e.parent_purl.clone()).collect();
        v.sort();
        v
    }

    #[test]
    fn listed_and_attributed_binaries_are_contained() {
        let a = "pkg:generic/a?file-sha256=01";
        let b = "pkg:generic/b?file-sha256=02";
        let c = "pkg:generic/c?file-sha256=03";
        let mut entries = vec![
            file("/r/bin/a", a),
            file("/r/lib/libb.so", b),
            file("/r/bin/c", c),
            lister("pkg:generic/pkg@1", &[serde_json::json!({"path": "bin/a"})]),
        ];
        let mut owners = FilePackageOwners::new();
        owners.insert((b.into(), "/r/lib/libb.so".into()), vec!["pkg:generic/rec@2".into()]);
        let cov = contain_listed(&mut entries, &owners, Path::new(ROOT));
        assert_eq!(parents(&entries, a), [Some("pkg:generic/pkg@1".to_string())]);
        assert_eq!(parents(&entries, b), [Some("pkg:generic/rec@2".to_string())]);
        assert_eq!(parents(&entries, c), [None], "owned by nothing");
        assert_eq!((cov.by_listing, cov.by_record, cov.by_both), (1, 1, 0));
        assert!(entries.iter().all(|e| e.depends.is_empty()), "no edges added");
    }

    #[test]
    fn several_owners_give_one_copy_each() {
        let a = "pkg:generic/a?file-sha256=01";
        let mut entries = vec![
            file("/r/share/t/a", a),
            lister("pkg:generic/x@1", &[serde_json::json!({"path": "share/t/a"})]),
            lister("pkg:generic/y@2", &[serde_json::json!({"path": "share/t/a"})]),
        ];
        let cov = contain_listed(&mut entries, &FilePackageOwners::new(), Path::new(ROOT));
        assert_eq!(parents(&entries, a), [Some("pkg:generic/x@1".to_string()), Some("pkg:generic/y@2".to_string())]);
        assert_eq!(cov.several_owners, 1);
    }

    #[test]
    fn an_already_contained_binary_is_left_and_a_bundled_item_contains() {
        let a = "pkg:generic/a?file-sha256=01";
        let b = "pkg:generic/b?file-sha256=02";
        let mut owned = file("/r/lib/liba.so", a);
        owned.parent_purl = Some("pkg:pypi/wheel@1".into());
        let mut entries = vec![
            owned,
            file("/r/lib/libb.so", b),
            lister("pkg:generic/pkg@1", &[
                serde_json::json!({"path": "lib/liba.so"}),
                serde_json::json!({"bundled": true, "path": "lib/libb.so"}),
            ]),
        ];
        let cov = contain_listed(&mut entries, &FilePackageOwners::new(), Path::new(ROOT));
        assert_eq!(parents(&entries, a), [Some("pkg:pypi/wheel@1".to_string())], "pip ownership wins");
        assert_eq!(parents(&entries, b), [Some("pkg:generic/pkg@1".to_string())], "a bundled item lists its container");
        assert_eq!((cov.already_contained, cov.by_listing), (1, 1));
    }

    #[test]
    fn an_alias_path_is_matched() {
        let a = "pkg:generic/a?file-sha256=01";
        let mut f = file("/r/lib/libx.so.1.2", a);
        f.extra_source_paths = vec!["/r/lib/libx.so".into()];
        let mut entries = vec![f, lister("pkg:generic/pkg@1", &[serde_json::json!({"path": "lib/libx.so"})])];
        contain_listed(&mut entries, &FilePackageOwners::new(), Path::new(ROOT));
        assert_eq!(parents(&entries, a), [Some("pkg:generic/pkg@1".to_string())]);
    }
}
