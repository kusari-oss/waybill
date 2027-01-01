//! Global per-PURL linkage-evidence dedup per FR-028a (Q5).
//! N binaries referencing the same soname produce ONE `pkg:generic/<soname>`
//! component with N occurrences merged into the evidence trail (via the
//! `source_path` field on PackageDbEntry — the scan_fs conversion
//! layer promotes that into CycloneDX `evidence.occurrences[]`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use waybill_common::types::purl::Purl;

use waybill_catalog::entry::PackageDbEntry;

/// Standard shared-library search paths, relative to rootfs. Used by
/// [`LinkageAggregator::add_with_claim_check`] to resolve a DT_NEEDED
/// soname to a probable on-disk path and skip the linkage emission
/// when that path is already claimed by a package-db reader.
///
/// Covers glibc multiarch (Debian/Ubuntu), classic layouts (RHEL
/// lib64), and common aarch64 variants. Order matches
/// ld.so's default search path precedence loosely — we don't
/// implement full ld.so resolution, just cheap probing.
const STANDARD_LIBRARY_DIRS: &[&str] = &[
    "lib/x86_64-linux-gnu",
    "lib/aarch64-linux-gnu",
    "usr/lib/x86_64-linux-gnu",
    "usr/lib/aarch64-linux-gnu",
    "lib64",
    "usr/lib64",
    "lib",
    "usr/lib",
];

/// Check whether `soname` resolves to a path claimed by a package-db
/// reader. Probes the standard library search paths; returns `true`
/// at the first claimed hit.
pub(super) fn soname_resolves_to_claimed(
    soname: &str,
    rootfs: &Path,
    claimed: &std::collections::HashSet<PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
) -> bool {
    for dir in STANDARD_LIBRARY_DIRS {
        let candidate = rootfs.join(dir).join(soname);
        if crate::binary::is_path_claimed(
            &candidate,
            claimed,
            #[cfg(unix)]
            claimed_inodes,
        ) {
            return true;
        }
    }
    false
}

/// How a soname resolved in the scanned tree (spec 1681).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    /// Through [`STANDARD_LIBRARY_DIRS`] under the root.
    Standard,
    /// Through the needing binary's `RUNPATH`/`RPATH`.
    Runpath,
}
// Spec 1709 (#1915): a third route, the one shipped content whose own
// `DT_SONAME` is the needed name, is tried only after these two, once
// every binary has been read (`SonameIndex`, `mod.rs::resolve_by_soname`).
// The loader finds such a library because an object already loaded
// declares that soname.

/// Spec 1709 (#1915): C-row `waybill:soname-resolution`, on a soname
/// component whose name several different shipped contents declare.
pub const SONAME_RESOLUTION_KEY: &str = "waybill:soname-resolution";

/// Spec 1709 (#1915): every emitted file-level binary's own `DT_SONAME`,
/// with its content and paths. Identical copies are one content
/// (clarification Q2).
#[derive(Default)]
pub(super) struct SonameIndex {
    by_soname: BTreeMap<String, BTreeMap<String, BTreeSet<PathBuf>>>,
}

/// What [`SonameIndex::resolve`] found for a needed soname.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum SonameResolution<'a> {
    /// No shipped file declares it: the soname component, as before.
    NotShipped,
    /// One content declares it; its lexically smallest path.
    Shipped(&'a Path),
    /// Several different contents declare it; every path, sorted.
    Ambiguous(Vec<&'a Path>),
}

impl SonameIndex {
    pub(super) fn insert(&mut self, soname: &str, sha256: &str, path: &Path) {
        self.by_soname.entry(soname.to_string()).or_default().entry(sha256.to_string()).or_default().insert(path.to_path_buf());
    }

    pub(super) fn resolve(&self, soname: &str) -> SonameResolution<'_> {
        let Some(contents) = self.by_soname.get(soname) else {
            return SonameResolution::NotShipped;
        };
        let mut paths = contents.values();
        match (paths.next(), contents.len()) {
            (Some(one), 1) => one.iter().next().map_or(SonameResolution::NotShipped, |p| SonameResolution::Shipped(p)),
            _ => {
                let mut all: Vec<&Path> = contents.values().flatten().map(PathBuf::as_path).collect();
                all.sort();
                SonameResolution::Ambiguous(all)
            }
        }
    }
}

/// Spec 1681 (#1805): the binary under the root that `soname`, needed by
/// `binary`, resolves to, and the route that found it.
///
/// `index` maps the absolute reported path of every discovered binary, and
/// of every link to one, to its target's reported path. The candidates are
/// tried in order: `<root>/<dir>/<soname>` for each of
/// [`STANDARD_LIBRARY_DIRS`], then each of `runpath` with `$ORIGIN` (or
/// `${ORIGIN}`) as `binary`'s directory, kept only when it is absolute and
/// under the root. The first candidate in `index` wins.
///
/// A soname containing `/` is never resolved: that is a Mach-O path load
/// (`@rpath/…`, `/usr/lib/…`), whose handling is unchanged.
pub(super) fn resolve_in_tree(
    soname: &str,
    binary: &Path,
    runpath: &[String],
    root: &Path,
    index: &std::collections::BTreeMap<PathBuf, PathBuf>,
) -> Option<(PathBuf, Route)> {
    if soname.is_empty() || soname.contains('/') {
        return None;
    }
    for dir in STANDARD_LIBRARY_DIRS {
        if let Some(t) = index.get(&root.join(dir).join(soname)) {
            return Some((t.clone(), Route::Standard));
        }
    }
    let origin = binary.parent()?.to_string_lossy().into_owned();
    for entry in runpath {
        let expanded = entry.replace("${ORIGIN}", &origin).replace("$ORIGIN", &origin);
        let dir = normalize(Path::new(&expanded));
        if !dir.is_absolute() || !dir.starts_with(root) {
            continue;
        }
        if let Some(t) = index.get(&dir.join(soname)) {
            return Some((t.clone(), Route::Runpath));
        }
    }
    None
}

/// Lexical `.`/`..` removal, without touching the filesystem: the index is
/// keyed by the walk's reported paths, which are already resolved.
fn normalize(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Accumulates linkage evidence across a scan. Each unique soname
/// emits one `PackageDbEntry`; multiple parent binaries referencing
/// the same soname merge their paths into the entry's `source_path`
/// field (semicolon-separated).
pub struct LinkageAggregator {
    by_soname: HashMap<String, LinkageRecord>,
}

struct LinkageRecord {
    purl: Purl,
    parents: Vec<String>,
    /// Spec 1709: the shipped paths declaring this soname, when several
    /// different contents do, relative to the root.
    ambiguous: Option<Vec<String>>,
}

impl LinkageAggregator {
    pub fn new() -> Self {
        Self {
            by_soname: HashMap::new(),
        }
    }

    /// Register a linkage observation. `soname` is the raw DT_NEEDED
    /// string; `parent_path` is the absolute path to the binary that
    /// referenced it; `_parent_bom_ref` reserved for future cross-link.
    /// Returns the linkage component's PURL.
    pub fn add(&mut self, soname: &str, parent_path: &Path, _parent_bom_ref: &str) -> String {
        let entry = self.by_soname.entry(soname.to_string()).or_insert_with(|| {
            // Sonames are a special case: they're bare `pkg:generic/`
            // identifiers where `/` INSIDE the name (e.g. macOS
            // `@rpath/libssl.48.dylib`) is NOT a structural PURL
            // separator — it's part of the identifier. The canonical
            // `encode_purl_segment` leaves `/` literal (correct for
            // Go module paths, Maven groupIds, etc. where `/` is
            // structural); linkage keeps a stricter local encoder
            // that also encodes `/` and `@` to preserve the soname
            // as a single-segment name.
            let purl_str = format!("pkg:generic/{}", percent_encode_soname(soname));
            // Malformed soname → skip this entire record. Defensive:
            // real DT_NEEDED strings should always yield a valid PURL.
            let purl = match Purl::new(&purl_str) {
                Ok(p) => p,
                Err(_) => Purl::new("pkg:generic/unknown")
                    .expect("bare pkg:generic must parse"),
            };
            LinkageRecord {
                purl,
                parents: Vec::new(),
                ambiguous: None,
            }
        });
        let parent_str = parent_path.to_string_lossy().into_owned();
        if !entry.parents.iter().any(|p| p == &parent_str) {
            entry.parents.push(parent_str);
        }
        entry.purl.as_str().to_string()
    }

    /// Spec 1709 (#1915): records that several different shipped contents
    /// declare `soname`, at `candidates` (relative to the root). Only for
    /// a soname already added.
    pub(super) fn mark_ambiguous(&mut self, soname: &str, candidates: Vec<String>) {
        if let Some(r) = self.by_soname.get_mut(soname) {
            r.ambiguous = Some(candidates);
        }
    }

    /// Like [`Self::add`], but first probes standard library search
    /// paths under `rootfs` and skips the linkage emission entirely
    /// when the soname resolves to a path already claimed by a
    /// package-db reader (dpkg/apk/rpm). Fixes conformance bug 6b
    /// where `libc.so.6` (owned by the libc6 deb) was double-emitting
    /// as `pkg:generic/libc.so.6`.
    pub fn add_with_claim_check(
        &mut self,
        soname: &str,
        parent_path: &Path,
        parent_bom_ref: &str,
        rootfs: &Path,
        claimed: &std::collections::HashSet<PathBuf>,
        #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
    ) -> Option<String> {
        if soname_resolves_to_claimed(
            soname,
            rootfs,
            claimed,
            #[cfg(unix)]
            claimed_inodes,
        ) {
            tracing::debug!(
                target: "waybill::scan_fs::binary::linkage",
                soname = %soname,
                parent = %parent_path.display(),
                "linkage evidence skipped: soname resolves to a claimed path"
            );
            return None;
        }
        Some(self.add(soname, parent_path, parent_bom_ref))
    }

    /// Emit one `PackageDbEntry` per unique soname. Both axes are
    /// sorted for deterministic output: the entries by PURL, and each
    /// entry's parent paths among themselves (#1291 — before that only
    /// the first was, and the docstring claimed both).
    pub fn into_entries(self) -> Vec<PackageDbEntry> {
        let mut records: Vec<_> = self.by_soname.into_iter().collect();
        records.sort_by(|a, b| a.0.cmp(&b.0));

        records
            .into_iter()
            .map(|(soname, rec)| {
                // #1060: every linking binary is a separate source path.
                // #1291: sorted, because `parents` is appended in the
                // order `add` was called — walk order, which m772's
                // parallel walker does not fix. The deduplicator's own
                // sort cannot cover this: it runs only when a merge grew
                // the list, and a linkage component reaches dedup already
                // carrying every parent, so nothing grows.
                let mut parents = rec.parents;
                parents.sort();
                let mut parents = parents.into_iter();
                let source_path = parents.next().unwrap_or_default();
                PackageDbEntry {
                extra_source_paths: parents.collect(),
                depends_ecosystem: None,
                build_inclusion: None,
                purl: rec.purl,
                name: soname,
                version: String::new(),
                arch: None,
                source_path,
                depends: Vec::new(),
                maintainer: None,
                licenses: vec![],
                lifecycle_scope: None,
                requirement_ranges: Vec::new(),
                source_type: None,
                sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
                shade_relocation: None,
                buildinfo_status: None,
                evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::DynamicLinkage),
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
                extra_annotations: rec
                    .ambiguous
                    .map(|candidates| {
                        std::collections::BTreeMap::from([(
                            SONAME_RESOLUTION_KEY.to_string(),
                            serde_json::json!({"reason": "ambiguous", "candidates": candidates}),
                        )])
                    })
                    .unwrap_or_default(),
                binary_role: None,
                }
            })
            .collect()
    }
}

impl Default for LinkageAggregator {
    fn default() -> Self {
        Self::new()
    }
}

/// Soname-specific percent-encoder. Stricter than
/// `encode_purl_segment` — also encodes `/`, `@`, `:`, `~` — because
/// sonames flow into `pkg:generic/<soname>` where the name slot is a
/// single segment and `/` must not be interpreted as a PURL
/// namespace/name separator.
fn percent_encode_soname(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1709 (data-model): none, one content, several contents.
    #[test]
    fn s1709_soname_index_rows() {
        let mut i = SonameIndex::default();
        assert_eq!(i.resolve("libwaybill-fixture.so.1"), SonameResolution::NotShipped);
        i.insert("libwaybill-fixture.so.1", "aa", Path::new("/r/lib/b/libwaybill-fixture.so.1.0"));
        i.insert("libwaybill-fixture.so.1", "aa", Path::new("/r/lib/a/libwaybill-fixture.so.1.0"));
        assert_eq!(
            i.resolve("libwaybill-fixture.so.1"),
            SonameResolution::Shipped(Path::new("/r/lib/a/libwaybill-fixture.so.1.0")),
            "identical copies are one content; the smallest path"
        );
        i.insert("libwaybill-fixture.so.1", "bb", Path::new("/r/lib/c/libwaybill-fixture.so.1.0"));
        assert_eq!(
            i.resolve("libwaybill-fixture.so.1"),
            SonameResolution::Ambiguous(vec![
                Path::new("/r/lib/a/libwaybill-fixture.so.1.0"),
                Path::new("/r/lib/b/libwaybill-fixture.so.1.0"),
                Path::new("/r/lib/c/libwaybill-fixture.so.1.0"),
            ])
        );
        assert_eq!(i.resolve("libwaybill-fixture-other.so.1"), SonameResolution::NotShipped);
    }

    #[test]
    fn s1709_an_ambiguous_soname_component_says_so() {
        let mut agg = LinkageAggregator::new();
        agg.add("libwaybill-fixture.so.1", Path::new("/r/bin/tool"), "");
        agg.add("libc.so.6", Path::new("/r/bin/tool"), "");
        agg.mark_ambiguous("libwaybill-fixture.so.1", vec!["lib/a/x".into(), "lib/b/x".into()]);
        agg.mark_ambiguous("libwaybill-fixture-never-added.so.1", vec![]);
        let entries = agg.into_entries();
        assert_eq!(entries.len(), 2);
        let get = |n: &str| entries.iter().find(|e| e.name == n).unwrap();
        assert_eq!(
            get("libwaybill-fixture.so.1").extra_annotations.get(SONAME_RESOLUTION_KEY),
            Some(&serde_json::json!({"reason": "ambiguous", "candidates": ["lib/a/x", "lib/b/x"]}))
        );
        assert!(get("libc.so.6").extra_annotations.is_empty(), "not shipped: today's form");
    }

    #[test]
    fn same_soname_across_binaries_dedups_to_one_component() {
        let mut agg = LinkageAggregator::new();
        agg.add("libssl.so.3", Path::new("/bin/app1"), "bom-ref-1");
        agg.add("libssl.so.3", Path::new("/bin/app2"), "bom-ref-2");
        agg.add("libssl.so.3", Path::new("/bin/app3"), "bom-ref-3");
        agg.add("libc.so.6", Path::new("/bin/app1"), "bom-ref-1");

        let entries = agg.into_entries();
        assert_eq!(entries.len(), 2, "two unique sonames → two components");

        let libssl = entries
            .iter()
            .find(|e| e.name == "libssl.so.3")
            .expect("libssl.so.3 component missing");
        assert_eq!(libssl.purl.as_str(), "pkg:generic/libssl.so.3");
        assert_eq!(libssl.evidence_kind, Some(waybill_common::types::vocab::EvidenceKind::DynamicLinkage));
        assert_eq!(libssl.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Analyzed));
        // All three parent paths preserved, each as its own path (#1060).
        assert_eq!(libssl.source_path, "/bin/app1");
        assert_eq!(libssl.extra_source_paths, vec!["/bin/app2", "/bin/app3"]);
    }

    /// #1291 — `parents` is appended in walk order, and since m772 the
    /// walker does not fix the order in which sibling subtrees are
    /// reached, so the emitted `evidence.occurrences` order was a
    /// scheduling outcome. The end-to-end test in
    /// `waybill-cli/tests/binary_source_paths.rs` cannot force that
    /// order — it observed this as an intermittent failure on main
    /// (CI run 40533529284), not as a gate. This is the level at which
    /// the order is forceable, so this is where it is asserted.
    #[test]
    fn parents_are_sorted_whatever_order_the_walker_reached_them() {
        let mut agg = LinkageAggregator::new();
        for parent in ["/scan/b/bin/tool", "/scan/a/bin/tool", "/scan/c/bin/tool"] {
            agg.add("libc.so.6", Path::new(parent), "r1");
        }
        let entries = agg.into_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source_path, "/scan/a/bin/tool");
        assert_eq!(
            entries[0].extra_source_paths,
            vec!["/scan/b/bin/tool", "/scan/c/bin/tool"]
        );
    }

    #[test]
    fn duplicate_parent_not_listed_twice() {
        let mut agg = LinkageAggregator::new();
        agg.add("libc.so.6", Path::new("/bin/app"), "r1");
        agg.add("libc.so.6", Path::new("/bin/app"), "r1"); // duplicate
        let entries = agg.into_entries();
        assert_eq!(entries.len(), 1);
        // Single parent in source_path.
        assert_eq!(entries[0].source_path, "/bin/app");
        assert!(entries[0].extra_source_paths.is_empty());
    }

    #[test]
    fn soname_with_special_chars_percent_encoded() {
        let mut agg = LinkageAggregator::new();
        agg.add(
            "@rpath/libssl.48.dylib",
            Path::new("/bin/macho"),
            "r1",
        );
        let entries = agg.into_entries();
        assert_eq!(entries.len(), 1);
        // `@`, `/` percent-encoded
        let purl = entries[0].purl.as_str();
        assert!(purl.starts_with("pkg:generic/%40rpath%2Flibssl.48.dylib"));
    }

    #[test]
    fn add_with_claim_check_skips_claimed_soname() {
        // Simulate: /lib/x86_64-linux-gnu/libc.so.6 is dpkg-owned
        // (path is in claim set). The linkage aggregator must NOT emit
        // pkg:generic/libc.so.6 for a binary that links it.
        let tmp = tempfile::tempdir().unwrap();
        let rootfs = tmp.path();
        let libc_path = rootfs.join("lib/x86_64-linux-gnu/libc.so.6");
        std::fs::create_dir_all(libc_path.parent().unwrap()).unwrap();
        std::fs::write(&libc_path, b"\x7fELF").unwrap();

        let mut claimed = std::collections::HashSet::new();
        claimed.insert(libc_path.clone());
        #[cfg(unix)]
        let claimed_inodes = std::collections::HashSet::new();

        let mut agg = LinkageAggregator::new();
        agg.add_with_claim_check(
            "libc.so.6",
            Path::new("/bin/app"),
            "r1",
            rootfs,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
        );

        let entries = agg.into_entries();
        assert_eq!(entries.len(), 0, "claimed soname must not emit linkage");
    }

    #[test]
    fn add_with_claim_check_emits_unclaimed_soname() {
        // Soname that doesn't resolve to any standard library dir
        // must still emit (no claim → no skip).
        let tmp = tempfile::tempdir().unwrap();
        let rootfs = tmp.path();

        let claimed = std::collections::HashSet::new();
        #[cfg(unix)]
        let claimed_inodes = std::collections::HashSet::new();

        let mut agg = LinkageAggregator::new();
        agg.add_with_claim_check(
            "libmycustom.so.1",
            Path::new("/bin/app"),
            "r1",
            rootfs,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
        );

        let entries = agg.into_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "libmycustom.so.1");
    }

    // ---- spec 1681: resolve_in_tree ----

    fn index(root: &Path, pairs: &[(&str, &str)]) -> std::collections::BTreeMap<PathBuf, PathBuf> {
        pairs.iter().map(|(k, v)| (root.join(k), root.join(v))).collect()
    }

    #[test]
    fn s1681_standard_dirs_come_first_and_resolve_a_link_to_its_target() {
        let root = Path::new("/r");
        let idx = index(root, &[("lib/libx.so.1", "lib/libx.so.1.2.3"), ("opt/app/lib/libx.so.1", "opt/app/lib/libx.so.1")]);
        let got = resolve_in_tree("libx.so.1", &root.join("opt/app/bin/tool"), &["$ORIGIN/../lib".into()], root, &idx);
        assert_eq!(got, Some((root.join("lib/libx.so.1.2.3"), Route::Standard)));
    }

    #[test]
    fn s1681_runpath_expands_origin_and_stays_under_the_root() {
        let root = Path::new("/r");
        let idx = index(root, &[("opt/app/lib/liby.so.2", "opt/app/lib/liby.so.2")]);
        let tool = root.join("opt/app/bin/tool");
        assert_eq!(
            resolve_in_tree("liby.so.2", &tool, &["$ORIGIN/../lib".into()], root, &idx),
            Some((root.join("opt/app/lib/liby.so.2"), Route::Runpath))
        );
        assert_eq!(
            resolve_in_tree("liby.so.2", &tool, &["${ORIGIN}/../lib".into()], root, &idx),
            Some((root.join("opt/app/lib/liby.so.2"), Route::Runpath))
        );
        assert_eq!(resolve_in_tree("liby.so.2", &tool, &["$ORIGIN/../../../../elsewhere".into()], root, &idx), None);
        assert_eq!(resolve_in_tree("liby.so.2", &tool, &["relative/lib".into()], root, &idx), None);
    }

    #[test]
    fn s1681_absent_and_path_shaped_sonames_do_not_resolve() {
        let root = Path::new("/r");
        let idx = index(root, &[("lib/libz.so", "lib/libz.so")]);
        let b = root.join("bin/b");
        assert_eq!(resolve_in_tree("libc.so.6", &b, &[], root, &idx), None);
        assert_eq!(resolve_in_tree("/usr/lib/libz.so", &b, &[], root, &idx), None);
        assert_eq!(resolve_in_tree("@rpath/libz.so", &b, &["/r/lib".into()], root, &idx), None);
    }
}
