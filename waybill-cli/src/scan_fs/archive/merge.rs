//! Spec 1683 (research R8): merge a sub-scan of an extracted archive into
//! its parent's `ScanResult`.
//!
//! Every path the sub-scan recorded is rewritten into the occurrence-path
//! form `<archive>!/<member>` (FR-006), and each document-scope field gets
//! one of R8's rules. `merge` destructures the sub-scan with no `..`, so a
//! field added to `ScanResult` later does not compile until it is given a
//! rule here.

use std::path::{Path, PathBuf};

use waybill_common::resolution::ResolvedComponent;

use super::MEMBER_SEPARATOR;
use crate::scan_fs::ScanResult;

/// The prefix of a main-module source marker (`path+file://<absolute dir>`).
const PATH_FILE_MARKER: &str = "path+file://";

/// Where a sub-scan's tree sits: its scratch directory, and the archive's
/// occurrence path in the parent's terms.
pub(crate) struct Mount<'a> {
    /// The parent scan's root.
    pub(crate) root: &'a Path,
    /// The archive's path relative to `root`, `/`-separated (already in
    /// occurrence-path form for a nested archive: `a.tar!/b.tar`).
    pub(crate) rel: &'a str,
    /// Where the archive was extracted.
    pub(crate) scratch: &'a Path,
}

impl Mount<'_> {
    /// A root-relative string from the sub-scan, in the parent's terms.
    /// An empty value (a sentinel some readers use) is kept as is.
    ///
    /// A `path+file://<absolute dir>` main-module marker (#1826) stays a
    /// marker: readers keep it absolute in memory and it is made
    /// root-relative only at emission (`sbom_path::relativize_path_file_marker`).
    /// One under the scratch directory is moved under the parent's root, as
    /// [`Mount::path`] moves a path, so emission gives `<archive>!/<…>`; any
    /// other marker is left as it is.
    pub(crate) fn rel_str(&self, value: &str) -> String {
        if value.is_empty() {
            return String::new();
        }
        if let Some(abs) = value.strip_prefix(PATH_FILE_MARKER) {
            let path = Path::new(abs);
            if path.is_absolute() && path.starts_with(self.scratch) {
                return format!("{PATH_FILE_MARKER}{}", self.path(path).display());
            }
            return value.to_string();
        }
        let path = Path::new(value);
        if path.is_absolute() {
            if let Ok(inner) = path.strip_prefix(self.scratch) {
                return format!("{}{}{}", self.rel, MEMBER_SEPARATOR, slash(inner));
            }
        }
        format!("{}{}{}", self.rel, MEMBER_SEPARATOR, value.trim_start_matches('/'))
    }

    /// A path from the sub-scan, in the parent's terms: an absolute path
    /// under the scratch directory becomes `<root>/<rel>!/<…>`, so that a
    /// later `strip_prefix(root)` gives the occurrence path; a relative one
    /// becomes `<rel>!/<…>`. An absolute path elsewhere is unchanged.
    pub(crate) fn path(&self, value: &Path) -> PathBuf {
        if value.is_absolute() {
            match value.strip_prefix(self.scratch) {
                Ok(inner) if inner.as_os_str().is_empty() => self.root.join(self.mounted()),
            Ok(inner) => self.root.join(self.mounted()).join(inner),
                Err(_) => value.to_path_buf(),
            }
        } else {
            self.mounted().join(value)
        }
    }

    fn mounted(&self) -> PathBuf {
        PathBuf::from(format!("{}!", self.rel))
    }

    fn component(&self, c: &mut ResolvedComponent) {
        for p in &mut c.evidence.source_file_paths {
            *p = self.rel_str(p);
        }
        for o in &mut c.occurrences {
            o.location = self.rel_str(&o.location);
        }
        if let Some(serde_json::Value::String(s)) = c.extra_annotations.get_mut("waybill:source-files") {
            *s = self.rel_str(s);
        }
        // Spec 1713: C263's paths, and the internal licence sources' paths.
        let lf = crate::scan_fs::package_db::licence_files::ANN_LICENCE_FILES;
        if let Some(serde_json::Value::Array(paths)) = c.extra_annotations.get_mut(lf) {
            for p in paths.iter_mut() {
                if let serde_json::Value::String(s) = p {
                    *s = self.rel_str(s);
                }
            }
        }
        let ls = crate::scan_fs::package_db::licence_files::LICENCE_SOURCES_KEY;
        if let Some(serde_json::Value::Object(sources)) = c.extra_annotations.get_mut(ls) {
            for v in sources.values_mut() {
                if let Some(serde_json::Value::String(s)) = v.get_mut("path") {
                    *s = self.rel_str(s);
                }
            }
        }
    }
}

fn slash(p: &Path) -> String {
    p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

fn union(parent: &mut Vec<String>, child: Vec<String>) {
    parent.extend(child);
    parent.sort();
    parent.dedup();
}

/// Add every number in two JSON objects of the same shape. `None` when the
/// shapes differ or a leaf is not a non-negative integer: the caller then
/// keeps the parent's value (R8).
pub(crate) fn sum_counts(a: &str, b: &str) -> Option<String> {
    fn add(a: &serde_json::Value, b: &serde_json::Value) -> Option<serde_json::Value> {
        match (a, b) {
            (serde_json::Value::Object(x), serde_json::Value::Object(y)) => {
                if x.len() != y.len() || x.keys().any(|k| !y.contains_key(k)) {
                    return None;
                }
                let mut out = serde_json::Map::new();
                for (k, v) in x {
                    out.insert(k.clone(), add(v, y.get(k)?)?);
                }
                Some(serde_json::Value::Object(out))
            }
            (serde_json::Value::Number(x), serde_json::Value::Number(y)) => {
                Some(serde_json::Value::from(x.as_u64()?.checked_add(y.as_u64()?)?))
            }
            _ => None,
        }
    }
    let a: serde_json::Value = serde_json::from_str(a).ok()?;
    let b: serde_json::Value = serde_json::from_str(b).ok()?;
    if !a.is_object() {
        return None;
    }
    add(&a, &b).map(|v| v.to_string())
}

/// R8's count-object rule for one field.
fn counts(parent: &mut Option<String>, child: Option<String>, not_merged: &mut usize) {
    match (parent.as_deref(), child) {
        (_, None) => {}
        (None, Some(c)) => *parent = Some(c),
        (Some(p), Some(c)) => match sum_counts(p, &c) {
            Some(sum) => *parent = Some(sum),
            None => *not_merged += 1,
        },
    }
}

/// R8's parent-only rule: the sub-scan's value is dropped, and counted.
fn parent_only<T>(field: &str, child: Option<T>, not_merged: &mut usize) {
    if child.is_some() {
        tracing::debug!(field, "archive sub-scan value not merged (parent only)");
        *not_merged += 1;
    }
}

/// Merge `child`, the scan of the archive at `mount`, into `parent`.
pub(crate) fn merge(parent: &mut ScanResult, child: ScanResult, mount: &Mount<'_>) {
    let ScanResult {
        mut components,
        unresolved_declared_dep_count,
        relationships,
        inventory_evidence,
        os_release_missing_fields,
        go_transitive_coverage,
        go_transitive_fallback_count,
        go_cache_warming,
        go_mod_why,
        git_submodule_coverage,
        declared_root_anchors,
        non_runtime_declared_anchors,
        declared_downloads,
        cmake_fetch_coverage,
        cmake_build_tree_coverage,
        cmake_find_coverage,
        python_owned_binaries,
        installed_library_coverage,
        mut licence_coverage,
        test_scope_inputs,
        bundled_source_trees,
        go_workspace_mode,
        go_toolchains_detected,
        cross_ecosystem_edges_report,
        helm_extraction_mode,
        pants_resolve_summary,
        haskell_parse_summary,
        gradle_scan_summary,
        scan_target_coord,
        divergence_records,
        cataloger_failures,
        no_binary_scan_mode,
        binary_test_inputs_skipped,
        archives,
        nix_closure,
        // A member's closure read is always switched off, so its status is
        // `Ran` and says nothing; the parent's stands, and it is not counted
        // as a value not merged (spec 1721).
        nix_closure_status: _,
        document_facts,
    } = child;
    let mut not_merged = 0usize;
    // Spec 1701: a member's scan does not read the closure
    // (`ScanRequest::for_member`), so this is always `None`; were it not, it
    // would be counted, not merged: the parent's is the scan's.
    parent_only("nix_closure", nix_closure.map(|_| ()), &mut not_merged);
    // Spec 1722: each document fact by its declared rule.
    not_merged += parent.document_facts.merge_member(document_facts);

    // Append, paths rewritten.
    for c in &mut components {
        mount.component(c);
    }
    parent.components.extend(components);
    parent.relationships.extend(relationships);
    parent
        .binary_test_inputs_skipped
        .extend(binary_test_inputs_skipped.iter().map(|p| mount.path(p)));
    if let Some(found) = go_toolchains_detected {
        let all = parent.go_toolchains_detected.get_or_insert_with(Vec::new);
        all.extend(found.iter().map(|p| mount.path(p)));
        all.sort();
        all.dedup();
    }
    {
        let into = &mut parent.test_scope_inputs;
        for (path, rule) in test_scope_inputs.declarations.paths {
            into.declarations.declare(mount.path(&path), rule);
        }
        into.declarations.package_purls.extend(test_scope_inputs.declarations.package_purls);
        let (pc, cc) = (&mut into.declarations.coverage, test_scope_inputs.declarations.coverage);
        pc.ctest += cc.ctest;
        pc.exported_targets += cc.exported_targets;
        pc.owned_by_os_package += cc.owned_by_os_package;
        pc.resolved += cc.resolved;
        pc.not_shipped += cc.not_shipped;
        pc.unresolved += cc.unresolved;
        pc.outside_root += cc.outside_root;
        into.os_claimed_paths.extend(test_scope_inputs.os_claimed_paths.iter().map(|p| mount.path(p)));
        // The sub-scan's inodes are of scratch files, removed after this
        // merge; a later inode on the same device could reuse one. Paths
        // are kept, inodes are not. `installed_tree` and
        // `include_test_binaries` describe the scan, not a subtree: parent only.
    }

    // Union, sorted.
    union(&mut parent.inventory_evidence, inventory_evidence);
    union(&mut parent.declared_root_anchors, declared_root_anchors);
    union(&mut parent.non_runtime_declared_anchors, non_runtime_declared_anchors);

    // Sum.
    parent.unresolved_declared_dep_count += unresolved_declared_dep_count;

    // Count objects.
    counts(&mut parent.git_submodule_coverage, git_submodule_coverage, &mut not_merged);
    counts(&mut parent.declared_downloads, declared_downloads, &mut not_merged);
    counts(&mut parent.cmake_fetch_coverage, cmake_fetch_coverage, &mut not_merged);
    counts(&mut parent.cmake_build_tree_coverage, cmake_build_tree_coverage, &mut not_merged);
    counts(&mut parent.cmake_find_coverage, cmake_find_coverage, &mut not_merged);
    counts(&mut parent.python_owned_binaries, python_owned_binaries, &mut not_merged);
    counts(&mut parent.installed_library_coverage, installed_library_coverage, &mut not_merged);
    // Spec 1713: counts add; a member's licence-file paths are moved.
    for (path, _) in &mut licence_coverage.unattributed {
        *path = mount.rel_str(path);
    }
    parent.licence_coverage.merge(licence_coverage);
    counts(&mut parent.bundled_source_trees, bundled_source_trees, &mut not_merged);

    // Parent only: these describe the scan or its root.
    parent_only("go_transitive_coverage", go_transitive_coverage, &mut not_merged);
    parent_only("go_transitive_fallback_count", go_transitive_fallback_count, &mut not_merged);
    parent_only("go_cache_warming", go_cache_warming, &mut not_merged);
    parent_only("go_mod_why", go_mod_why, &mut not_merged);
    parent_only("go_workspace_mode", go_workspace_mode, &mut not_merged);
    parent_only("cross_ecosystem_edges_report", cross_ecosystem_edges_report, &mut not_merged);
    parent_only("helm_extraction_mode", helm_extraction_mode, &mut not_merged);
    parent_only("pants_resolve_summary", pants_resolve_summary, &mut not_merged);
    parent_only("haskell_parse_summary", haskell_parse_summary, &mut not_merged);
    parent_only("gradle_scan_summary", gradle_scan_summary, &mut not_merged);
    parent_only("scan_target_coord", scan_target_coord, &mut not_merged);
    parent_only("divergence_records", (!divergence_records.is_empty()).then_some(()), &mut not_merged);
    // Not losses, so not counted: the operator's flag, echoed by every scan
    // alike; and `/etc/os-release`, which a scan reads at its root only, so
    // a scan of the tree with the archive extracted would never read one
    // inside it (every directory scan without one reports its fields missing).
    let _ = (no_binary_scan_mode, os_release_missing_fields);

    // Spec 1692: a cataloger that failed inside the archive, with its file
    // in the parent's terms.
    parent.cataloger_failures.extend(cataloger_failures.into_iter().map(|mut f| {
        f.file = f.file.map(|file| mount.rel_str(&file));
        f
    }));

    // The sub-scan's own archive findings, already descended into.
    let into = &mut parent.archives;
    into.not_opened.extend(archives.not_opened.into_iter().map(|mut n| {
        n.path = mount.rel_str(&n.path);
        n
    }));
    let c = archives.counters;
    let pc = &mut into.counters;
    pc.seen += c.seen;
    pc.opened += c.opened;
    pc.members_scanned += c.members_scanned;
    pc.bytes_read += c.bytes_read;
    pc.unsafe_name += c.unsafe_name;
    pc.special += c.special;
    pc.link_outside += c.link_outside;
    pc.test_input_skipped += c.test_input_skipped;
    pc.summaries_not_merged += c.summaries_not_merged + not_merged;
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn empty_scan() -> (tempfile::TempDir, ScanResult) {
        let dir = tempfile::tempdir().unwrap();
        let result = crate::scan_fs::scan_path(
            dir.path(),
            None,
            1024,
            false,
            true,
            false,
            crate::scan_fs::ScanMode::Path,
            true,
            None,
            None,
            None,
            &Default::default(),
            None,
        )
        .unwrap();
        (dir, result)
    }

    fn mount<'a>(root: &'a Path, scratch: &'a Path) -> Mount<'a> {
        Mount { root, rel: "pkg/a.tar", scratch }
    }

    #[test]
    fn rewrites_strings() {
        let (root, scratch) = (Path::new("/r"), Path::new("/s/1"));
        let m = mount(root, scratch);
        assert_eq!(m.rel_str("lib/x.pc"), "pkg/a.tar!/lib/x.pc");
        assert_eq!(m.rel_str("/usr/bin/jq"), "pkg/a.tar!/usr/bin/jq");
        assert_eq!(m.rel_str("/s/1/lib/x"), "pkg/a.tar!/lib/x");
        assert_eq!(m.rel_str(""), "");
    }

    /// #1826: a main-module marker under the scratch directory moves under
    /// the parent's root, staying a marker; any other marker is unchanged.
    #[test]
    fn rewrites_path_file_markers() {
        let (root, scratch) = (Path::new("/r"), Path::new("/s/1"));
        let m = mount(root, scratch);
        let moved = |inner: &str| format!("path+file://{}", Path::new("/r").join("pkg/a.tar!").join(inner).display());
        assert_eq!(m.rel_str("path+file:///s/1"), format!("path+file://{}", Path::new("/r/pkg/a.tar!").display()));
        assert_eq!(m.rel_str("path+file:///s/1/app"), moved("app"));
        assert_eq!(m.rel_str("path+file:///elsewhere/x"), "path+file:///elsewhere/x");
        assert_eq!(m.rel_str("path+file:///s/10"), "path+file:///s/10", "a sibling scratch is not this one");
    }

    #[test]
    fn rewrites_paths() {
        let (root, scratch) = (Path::new("/r"), Path::new("/s/1"));
        let m = mount(root, scratch);
        assert_eq!(m.path(Path::new("/s/1/lib/x")), PathBuf::from("/r/pkg/a.tar!/lib/x"));
        assert_eq!(m.path(Path::new("lib/x")), PathBuf::from("pkg/a.tar!/lib/x"));
        assert_eq!(m.path(Path::new("/elsewhere")), PathBuf::from("/elsewhere"));
    }

    #[test]
    fn count_objects_sum() {
        assert_eq!(
            sum_counts(r#"{"a":1,"b":{"c":2}}"#, r#"{"b":{"c":3},"a":4}"#).as_deref(),
            Some(r#"{"a":5,"b":{"c":5}}"#)
        );
        assert_eq!(sum_counts(r#"{"a":1}"#, r#"{"b":1}"#), None, "different keys");
        assert_eq!(sum_counts(r#"{"a":"x"}"#, r#"{"a":"x"}"#), None, "a non-number leaf");
        assert_eq!(sum_counts("3", "4"), None, "not an object");
    }

    #[test]
    fn count_fallback_keeps_parent_and_counts() {
        let mut lost = 0;
        let mut parent = Some(r#"{"a":1}"#.to_string());
        counts(&mut parent, Some(r#"{"b":1}"#.to_string()), &mut lost);
        assert_eq!(parent.as_deref(), Some(r#"{"a":1}"#));
        assert_eq!(lost, 1);
        let mut none = None;
        counts(&mut none, Some(r#"{"b":1}"#.to_string()), &mut lost);
        assert_eq!(none.as_deref(), Some(r#"{"b":1}"#), "taken when the parent has none");
        assert_eq!(lost, 1);
    }

    #[test]
    fn merge_applies_each_rule() {
        let (_p, mut parent) = empty_scan();
        let (_c, mut child) = empty_scan();
        parent.inventory_evidence = vec!["npm".into()];
        child.inventory_evidence = vec!["generic".into(), "npm".into()];
        parent.unresolved_declared_dep_count = 2;
        child.unresolved_declared_dep_count = 3;
        child.binary_test_inputs_skipped = vec![PathBuf::from("tests/x")];
        child.installed_library_coverage = Some(r#"{"read":2}"#.into());
        parent.installed_library_coverage = Some(r#"{"read":1}"#.into());
        child.archives.not_opened.push(crate::scan_fs::archive::NotOpened {
            path: "b.zip".into(),
            reason: crate::scan_fs::archive::NotOpenedReason::NotSupportedFormat,
            kind: crate::scan_fs::archive::ArchiveKind::Zip,
        });
        child.archives.counters.seen = 1;
        // Spec 1692: a cataloger that failed inside the archive.
        let failure = |cataloger, file: Option<&str>| crate::scan_fs::catalog::failures::CatalogFailure {
            cataloger,
            reason: crate::scan_fs::catalog::Reason::UnsupportedLockfileVersion,
            file: file.map(str::to_string),
            input: None,
            ecosystems: vec!["npm"],
        };
        parent.cataloger_failures.push(failure("waybill-fixture-outer", Some("package-lock.json")));
        child.cataloger_failures.push(failure("waybill-fixture-inner", Some("web/package-lock.json")));
        child.cataloger_failures.push(failure("waybill-fixture-inner-2", None));
        let (root, scratch) = (Path::new("/r"), Path::new("/s/1"));
        merge(&mut parent, child, &mount(root, scratch));
        let files: Vec<(&str, Option<&str>)> =
            parent.cataloger_failures.iter().map(|f| (f.cataloger, f.file.as_deref())).collect();
        assert_eq!(
            files,
            [
                ("waybill-fixture-outer", Some("package-lock.json")),
                ("waybill-fixture-inner", Some("pkg/a.tar!/web/package-lock.json")),
                ("waybill-fixture-inner-2", None),
            ]
        );
        assert_eq!(parent.inventory_evidence, vec!["generic".to_string(), "npm".to_string()]);
        assert_eq!(parent.unresolved_declared_dep_count, 5);
        assert_eq!(parent.binary_test_inputs_skipped, vec![PathBuf::from("pkg/a.tar!/tests/x")]);
        assert_eq!(parent.installed_library_coverage.as_deref(), Some(r#"{"read":3}"#));
        assert_eq!(parent.archives.not_opened[0].path, "pkg/a.tar!/b.zip");
        assert_eq!(parent.archives.counters.seen, 1);
        assert_eq!(parent.archives.counters.summaries_not_merged, 0, "an empty sub-scan loses nothing");
    }
}
