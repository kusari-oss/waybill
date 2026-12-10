//! Absolute source paths embedded in a binary (spec 1534, #1532).
//!
//! Unstripped and assertion-carrying builds keep `__FILE__` strings and the
//! like in their read-only data. Each absolute path to a source file says
//! which tree compiled the binary. This module reads them from the string
//! region the scan already collects (`scan::collect_string_region`, at most
//! 16 MiB; research R1 measured that cap and the absence of DWARF to lose
//! nothing) and reduces each binary to a small finding:
//!
//! - the versioned packages its **compiled-source** paths name, through the
//!   **outermost** directory equal to a package name (research R2);
//! - the bundled third-party trees its paths name under a vendoring
//!   convention (research R4).
//!
//! Header paths never attribute: they name what was `#include`d, not what
//! was built. Toolchain paths never name a file's source.

use std::collections::BTreeSet;

/// Package names that collide with unrelated source trees (research R2:
/// SuiteSparse's `amd` matched Mesa's and the Linux kernel's `amd/`
/// directories). Grows only with a measurement.
pub(crate) const STOPLIST: &[&str] = &["amd"];

/// C228: the document-scope count of bundled trees (spec 1534 FR-006).
pub(crate) const ANN_BUNDLED_SOURCE_TREES: &str = "waybill:bundled-source-trees";

/// Vendoring directory names that are not projects (research R4: TheRock's
/// own `third_party/sysdeps/`). Grows only with a measurement.
pub(crate) const BUNDLED_EXCLUSIONS: &[&str] = &["sysdeps"];

/// Spec 1687 (#1819): a bundled tree's directory name → the component name
/// it is reported under, when the directory is a packaging name rather than
/// the project's. Sorted by directory name. Grows only with a measurement,
/// cited per entry.
pub(crate) const BUNDLED_ALIASES: &[(&str, &str)] = &[
    // gRPC's vendored BoringSSL. `census-nested` run 47251519529 (ROCm SDK):
    // 607 paths under `…/third_party/grpc/…/third_party/boringssl-with-bazel/`
    // in `bin/rdcd` and `lib/librdc_client.so.1.3`, which also carry the
    // string `BoringSSL` (specs/1687-nested-vendored-trees/measurements/).
    ("boringssl-with-bazel", "boringssl"),
];

/// The component name for a bundled tree's (lowercased) directory name:
/// its [`BUNDLED_ALIASES`] entry, or the directory name itself.
pub(crate) fn component_name(dir: &str) -> &str {
    BUNDLED_ALIASES
        .iter()
        .find(|(d, _)| d.eq_ignore_ascii_case(dir))
        .map_or(dir, |(_, name)| name)
}

const VENDOR_MARKERS: &[&str] = &["third_party", "third-party", "thirdparty", "3rdparty", "external", "extern", "vendor"];
/// Case-sensitive: `.c` is C and `.C` is C++. Spec 1714 FR-010a added `C`,
/// `cp` and `CPP`, which clang compiles as C++ (`-x c++`, measured with Apple
/// clang 21); Dyninst names its sources `.C`.
const COMPILED: &[&str] = &["c", "cc", "cpp", "cxx", "c++", "hip", "cu", "C", "cp", "CPP"];
const HEADERS: &[&str] = &["h", "hh", "hpp", "hxx", "inl", "inc", "cuh", "ipp", "tcc"];
const TOOLCHAIN: &[&str] = &["/usr/", "/builddir/", "/opt/"];

/// What one binary's embedded paths say (data-model `EmbeddedPathFinding`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct EmbeddedPathFinding {
    /// Versioned packages named by compiled-source paths.
    pub(crate) packages: BTreeSet<String>,
    /// A package was named only through header paths.
    pub(crate) header_only: bool,
    /// Bundled third-party trees, minus [`BUNDLED_EXCLUSIONS`].
    pub(crate) bundled: BTreeSet<String>,
    /// Bundled-tree names dropped by [`BUNDLED_EXCLUSIONS`].
    pub(crate) bundled_excluded: BTreeSet<String>,
    /// At least one absolute source path was found.
    pub(crate) has_paths: bool,
    /// Every source path found was a toolchain path.
    pub(crate) toolchain_only: bool,
    /// Spec 1705 FR-008: the TheRock submodule (its `submodule_path`) the
    /// binary's compiled sources lie under, when one has more of them than
    /// any other. `None` without a manifest, and on a tie.
    pub(crate) submodule: Option<String>,
    /// Spec 1714 (FR-007): when every compiled, non-toolchain source path
    /// lies in a vendored tree and all share one chain, that chain: the
    /// vendoring project's directory (the one before the outermost marker),
    /// then each tree, outermost first, lowercase, before spec 1687's aliases.
    /// A path through a [`BUNDLED_EXCLUSIONS`] tree has no chain. Header paths
    /// neither count nor disqualify.
    pub(crate) sole_tree: Option<Vec<String>>,
    /// Spec 1714 (FR-011): the one `third-party/sysdeps/linux/<name>`
    /// directory among the compiled paths (TheRock's own build tree, which
    /// names the upstream project), lowercase. `None` for none or several.
    pub(crate) sysdeps_dir: Option<String>,
    /// Spec 1715 (FR-003): every directory segment of the compiled,
    /// non-toolchain source paths, as written. A file another directory
    /// holds counts as named by this binary only when that directory shares
    /// one of these segments (`test_scope::naming`).
    pub(crate) compiled_source_dirs: BTreeSet<String>,
}

/// What the extraction matches paths against: the versioned package names
/// (lowercase; may be empty: bundled detection needs none), and the TheRock
/// submodule paths (spec 1705; empty without a manifest).
#[derive(Clone, Copy)]
pub(crate) struct Lookup<'a> {
    pub(crate) names: &'a BTreeSet<String>,
    pub(crate) submodules: &'a BTreeSet<String>,
}

impl EmbeddedPathFinding {
    /// Spec 1687 (research R3): the bundled components this finding yields,
    /// one per component name ([`component_name`]), each with the sorted
    /// directory names it came from. C228's `components` counts these.
    pub(crate) fn bundled_components(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        let mut out: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
        for dir in &self.bundled {
            out.entry(component_name(dir).to_string()).or_default().push(dir.clone());
        }
        out
    }
}

/// What `binary::read` needs to run the extraction: the versioned package
/// names (possibly empty) and where to put each binary's finding, keyed by
/// the binary file component's `source_path`.
pub(crate) struct EmbeddedPathsCtx<'a> {
    pub(crate) lookup: Lookup<'a>,
    pub(crate) findings: &'a mut std::collections::BTreeMap<String, EmbeddedPathFinding>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Compiled,
    Header,
}

fn source_kind(path: &str) -> Option<Kind> {
    let ext = path.rsplit_once('.')?.1;
    if ext.contains('/') {
        return None;
    }
    if COMPILED.contains(&ext) {
        Some(Kind::Compiled)
    } else if HEADERS.contains(&ext) {
        Some(Kind::Header)
    } else {
        None
    }
}

fn path_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-' | b'+' | b'@' | b'~')
}

/// Absolute paths in one NUL-terminated string: each maximal run of path
/// bytes that starts with `/` and holds at least two components. A `:line`
/// suffix ends the run.
fn paths_in(s: &[u8], out: &mut Vec<String>) {
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'/' && (i == 0 || !path_byte(s[i - 1])) {
            let start = i;
            while i < s.len() && path_byte(s[i]) {
                i += 1;
            }
            let run = &s[start..i];
            if run.iter().filter(|b| **b == b'/').count() >= 2 {
                if let Ok(p) = std::str::from_utf8(run) {
                    out.push(p.to_string());
                }
            }
        } else {
            i += 1;
        }
    }
}

/// Spec 1705 FR-008: the longest submodule path whose segments occur, as a
/// run of whole segments, in `dirs`, with no vendored directory after it (a
/// tree vendored inside a submodule is that tree's, not the submodule's).
fn submodule_of<'s>(dirs: &[&str], submodules: &'s BTreeSet<String>) -> Option<&'s str> {
    let mut best: Option<(usize, &'s str)> = None;
    for sub in submodules {
        let segs: Vec<&str> = sub.split('/').filter(|s| !s.is_empty()).collect();
        if segs.is_empty() || segs.len() > dirs.len() {
            continue;
        }
        let Some(k) = (0..=dirs.len() - segs.len()).find(|&k| dirs[k..k + segs.len()] == segs[..]) else {
            continue;
        };
        let rest = &dirs[k + segs.len()..];
        let vendored = rest.iter().enumerate().any(|(i, d)| {
            VENDOR_MARKERS.contains(&d.to_ascii_lowercase().as_str()) || (i > 0 && rest[i - 1] == "_deps")
        });
        if !vendored && best.is_none_or(|(n, _)| segs.len() > n) {
            best = Some((segs.len(), sub.as_str()));
        }
    }
    best.map(|(_, s)| s)
}

/// Spec 1714: a compiled path's chain, or `None` when it lies outside every
/// vendored tree, under a marker with no directory before it, or through an
/// excluded tree.
fn chain_of(dirs: &[&str]) -> Option<Vec<String>> {
    let mut chain: Vec<String> = Vec::new();
    for (i, seg) in dirs.iter().enumerate() {
        let low = seg.to_ascii_lowercase();
        let (tree, marker_at) = if VENDOR_MARKERS.contains(&low.as_str()) {
            match dirs.get(i + 1) {
                Some(n) => (n.to_ascii_lowercase(), i),
                None => continue,
            }
        } else if i > 0 && dirs[i - 1] == "_deps" {
            match low.strip_suffix("-src") {
                Some(n) => (n.to_string(), i - 1),
                None => continue,
            }
        } else {
            continue;
        };
        if chain.is_empty() {
            chain.push(dirs.get(marker_at.checked_sub(1)?)?.to_ascii_lowercase());
        }
        if tree.is_empty() || BUNDLED_EXCLUSIONS.contains(&tree.as_str()) {
            return None;
        }
        if chain.last() != Some(&tree) {
            chain.push(tree);
        }
    }
    (chain.len() >= 2).then_some(chain)
}

/// Spec 1714: the `<name>` of a `third-party/sysdeps/linux/<name>/` run in
/// `dirs` (TheRock's layout, measured: `output/build/third-party/sysdeps/
/// linux/libnl/source`).
fn sysdeps_dir_of(dirs: &[&str]) -> Option<String> {
    dirs.windows(4)
        .find(|w| w[0] == "third-party" && w[1] == "sysdeps" && w[2] == "linux")
        .map(|w| w[3].to_ascii_lowercase())
        .filter(|n| !n.is_empty())
}

/// Read `region` against `names` alone (no submodule paths).
#[cfg(test)]
pub(crate) fn extract(region: &[u8], names: &BTreeSet<String>) -> EmbeddedPathFinding {
    extract_with(region, Lookup { names, submodules: &BTreeSet::new() })
}

/// Read `region` (NUL-separated strings) against `lookup`.
pub(crate) fn extract_with(region: &[u8], lookup: Lookup<'_>) -> EmbeddedPathFinding {
    let names = lookup.names;
    let mut submodule_hits: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let mut f = EmbeddedPathFinding::default();
    let mut header_names: BTreeSet<String> = BTreeSet::new();
    let mut any_source = false;
    let mut any_non_toolchain = false;
    // Spec 1714: the distinct chains of compiled paths, and whether a
    // compiled path had none.
    let mut chains: BTreeSet<Vec<String>> = BTreeSet::new();
    let mut unchained = false;
    let mut sysdeps_dirs: BTreeSet<String> = BTreeSet::new();
    let mut found = Vec::new();
    for s in region.split(|b| *b == 0) {
        found.clear();
        paths_in(s, &mut found);
        for p in &found {
            let Some(kind) = source_kind(p) else { continue };
            any_source = true;
            if TOOLCHAIN.iter().any(|t| p.starts_with(t)) {
                continue;
            }
            any_non_toolchain = true;
            let parts: Vec<&str> = p.trim_start_matches('/').split('/').collect();
            let dirs = &parts[..parts.len().saturating_sub(1)];
            if kind == Kind::Compiled {
                f.compiled_source_dirs.extend(dirs.iter().filter(|d| !d.is_empty()).map(|d| d.to_string()));
                sysdeps_dirs.extend(sysdeps_dir_of(dirs));
                match chain_of(dirs) {
                    Some(c) => {
                        chains.insert(c);
                    }
                    None => unchained = true,
                }
            }
            if kind == Kind::Compiled && !lookup.submodules.is_empty() {
                if let Some(sub) = submodule_of(dirs, lookup.submodules) {
                    *submodule_hits.entry(sub).or_default() += 1;
                }
            }
            let mut matched: Option<String> = None;
            // Spec 1687 (#1819): every vendored directory in the path, outermost
            // first, so a tree vendored inside another is its own bundled tree.
            let mut bundled: Vec<String> = Vec::new();
            for (i, seg) in dirs.iter().enumerate() {
                let low = seg.to_ascii_lowercase();
                if VENDOR_MARKERS.contains(&low.as_str()) {
                    if let Some(n) = dirs.get(i + 1) {
                        bundled.push(n.to_ascii_lowercase());
                    }
                    continue;
                }
                if i > 0 && dirs[i - 1] == "_deps" {
                    if let Some(name) = low.strip_suffix("-src") {
                        bundled.push(name.to_string());
                        continue;
                    }
                }
                // Attribution stops at the first tree: a path under any
                // vendored directory is bundled, not attributed (spec 1534).
                if bundled.is_empty() && matched.is_none() && names.contains(&low) && !STOPLIST.contains(&low.as_str()) {
                    matched = Some(low);
                }
            }
            if !bundled.is_empty() {
                for b in bundled {
                    if BUNDLED_EXCLUSIONS.contains(&b.as_str()) {
                        f.bundled_excluded.insert(b);
                    } else if !b.is_empty() {
                        f.bundled.insert(b);
                    }
                }
                continue;
            }
            if let Some(m) = matched {
                match kind {
                    Kind::Compiled => {
                        f.packages.insert(m);
                    }
                    Kind::Header => {
                        header_names.insert(m);
                    }
                }
            }
        }
    }
    f.has_paths = any_source;
    f.toolchain_only = any_source && !any_non_toolchain;
    let most = submodule_hits.values().copied().max().unwrap_or(0);
    let leaders: Vec<&&str> = submodule_hits.iter().filter(|(_, n)| **n == most).map(|(s, _)| s).collect();
    if let [only] = leaders[..] {
        f.submodule = Some((*only).to_string());
    }
    f.header_only = f.packages.is_empty() && !header_names.is_empty();
    if !unchained && chains.len() == 1 {
        f.sole_tree = chains.into_iter().next();
    }
    if sysdeps_dirs.len() == 1 {
        f.sysdeps_dir = sysdeps_dirs.into_iter().next();
    }
    f
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn region(paths: &[&str]) -> Vec<u8> {
        let mut r = Vec::new();
        for p in paths {
            r.extend_from_slice(p.as_bytes());
            r.push(0);
        }
        r
    }

    fn set(v: &[&str]) -> BTreeSet<String> {
        names(v)
    }

    fn sole(paths: &[&str]) -> Option<Vec<String>> {
        extract(&region(paths), &names(&[])).sole_tree
    }

    fn chain(v: &[&str]) -> Option<Vec<String>> {
        Some(v.iter().map(|s| s.to_string()).collect())
    }

    /// Spec 1714 FR-010a: `.C`, `.cp` and `.CPP` are compiled C++; `.c`
    /// stays C; matching is case-sensitive (`.Cc` is neither).
    #[test]
    fn s1714_cxx_suffixes_are_compiled() {
        for ext in ["C", "cp", "CPP", "c"] {
            assert!(matches!(source_kind(&format!("/s/x.{ext}")), Some(Kind::Compiled)), "{ext}");
        }
        for ext in ["Cc", "CP", "Cpp", "H"] {
            assert!(source_kind(&format!("/s/x.{ext}")).is_none(), "{ext}");
        }
    }

    #[test]
    fn s1714_a_dyninst_shaped_chain() {
        let p = "/b/rocm-systems/projects/waybill-fixture-proj/external/waybill-fixture-dyn";
        let paths = [format!("{p}/dyninstAPI/src/a.C"), format!("{p}/common/src/c.C"), format!("{p}/elf/src/e.cpp")];
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        assert_eq!(sole(&refs), chain(&["waybill-fixture-proj", "waybill-fixture-dyn"]));
    }

    #[test]
    fn s1714_a_nested_chain_and_deps() {
        assert_eq!(
            sole(&["/b/Proj/External/Timemory/external/Gotcha/src/g.c"]),
            chain(&["proj", "timemory", "gotcha"])
        );
        assert_eq!(sole(&["/b/proj/_deps/zlib-src/z.c"]), chain(&["proj", "zlib"]));
    }

    #[test]
    fn s1714_no_sole_tree() {
        // One compiled path outside the tree.
        assert_eq!(sole(&["/b/p/external/t/a.c", "/b/p/src/b.c"]), None);
        // Two trees.
        assert_eq!(sole(&["/b/p/external/t/a.c", "/b/p/external/u/b.c"]), None);
        // No compiled path at all.
        assert_eq!(sole(&["/b/p/external/t/a.h"]), None);
        // A marker with nothing before it, and an excluded tree.
        assert_eq!(sole(&["/third_party/t/a.c"]), None);
        assert_eq!(sole(&["/b/out/third-party/sysdeps/linux/libnl/a.c"]), None);
    }

    #[test]
    fn s1714_sysdeps_dir() {
        let d = |paths: &[&str]| extract(&region(paths), &names(&[])).sysdeps_dir;
        let b = "/b/output/build/third-party/sysdeps/linux";
        assert_eq!(d(&[&format!("{b}/libnl/source/lib/a.c"), &format!("{b}/libnl/source/lib/b.c")]), Some("libnl".into()));
        assert_eq!(d(&[&format!("{b}/libnl/source/a.c"), &format!("{b}/elfutils/build/b.c")]), None, "two");
        assert_eq!(d(&["/b/src/a.c"]), None, "none");
        assert_eq!(d(&[&format!("{b}/libnl/include/a.h")]), None, "headers do not count");
    }

    #[test]
    fn s1714_headers_and_toolchain_paths_are_ignored() {
        assert_eq!(
            sole(&["/b/p/external/t/a.c", "/b/other/include/x.h", "/b/p/external/u/y.hpp", "/usr/include/c++/v.cpp"]),
            chain(&["p", "t"])
        );
    }

    #[test]
    fn a_compiled_source_names_its_package() {
        let f = extract(&region(&["/src/waybill-fixture-p/lib/x.cc"]), &names(&["waybill-fixture-p"]));
        assert_eq!(f.packages, set(&["waybill-fixture-p"]));
        assert!(f.has_paths && !f.toolchain_only && !f.header_only);
    }

    #[test]
    fn a_header_never_attributes() {
        let f = extract(&region(&["/src/waybill-fixture-p/include/x.hpp"]), &names(&["waybill-fixture-p"]));
        assert!(f.packages.is_empty());
        assert!(f.header_only);
        // A compiled source elsewhere still attributes; then it is not header-only.
        let f = extract(
            &region(&["/src/waybill-fixture-q/include/q.h", "/src/waybill-fixture-p/a.cpp"]),
            &names(&["waybill-fixture-p", "waybill-fixture-q"]),
        );
        assert_eq!(f.packages, set(&["waybill-fixture-p"]));
        assert!(!f.header_only);
    }

    /// Research R2: `hip/` inside `rocthrust/` names rocthrust, not hip.
    #[test]
    fn the_outermost_directory_wins() {
        let n = names(&["hip", "waybill-fixture-thrust"]);
        let f = extract(&region(&["/w/projects/waybill-fixture-thrust/testing/unittest/hip/t.cu"]), &n);
        assert_eq!(f.packages, set(&["waybill-fixture-thrust"]));
        let f = extract(&region(&["/w/projects/hip/src/a.cpp", "/w/projects/waybill-fixture-thrust/b.cu"]), &n);
        assert_eq!(f.packages, set(&["hip", "waybill-fixture-thrust"]));
    }

    #[test]
    fn the_stoplist_and_the_toolchain() {
        let f = extract(&region(&["/patch_source/src/amd/common/x.c"]), &names(&["amd"]));
        assert!(f.packages.is_empty());
        let f = extract(
            &region(&["/builddir/build/BUILD/gcc-13/libstdc++-v3/src/a.cc", "/usr/include/c++/13/x.h", "/opt/rh/x/y.c"]),
            &names(&["gcc-13", "libstdc++-v3"]),
        );
        assert!(f.packages.is_empty());
        assert!(f.has_paths && f.toolchain_only);
    }

    #[test]
    fn vendoring_markers_name_bundled_trees() {
        let f = extract(
            &region(&[
                "/src/p/third_party/waybill-fixture-fmt/src/format.cc",
                "/src/p/external/waybill-fixture-json/x.cpp",
                "/src/p/3rdparty/Waybill-Fixture-Abseil/a.cc",
                "/b/_deps/waybill-fixture-gtest-src/src/gtest.cc",
                "/src/p/third_party/sysdeps/zlib/inflate.c",
            ]),
            &names(&["p"]),
        );
        assert_eq!(f.bundled, set(&["waybill-fixture-fmt", "waybill-fixture-json", "waybill-fixture-abseil", "waybill-fixture-gtest"]));
        assert_eq!(f.bundled_excluded, set(&["sysdeps"]));
        // A path inside a bundled tree never attributes, even though `p` is above it.
        assert!(f.packages.is_empty());
    }

    #[test]
    fn a_vendored_copy_of_a_named_package_is_bundled_not_attributed() {
        let f = extract(&region(&["/src/app/third_party/waybill-fixture-p/x.cc"]), &names(&["waybill-fixture-p"]));
        assert!(f.packages.is_empty());
        assert_eq!(f.bundled, set(&["waybill-fixture-p"]));
    }

    /// Spec 1715 (FR-003): compiled paths give their directory segments;
    /// header and toolchain paths give none, and a file name is never one.
    #[test]
    fn s1715_compiled_source_dirs() {
        let n = names(&[]);
        let f = extract(
            &region(&["/b/proj/rocrtst/suites/main.cpp", "/b/proj/inc/x.h", "/usr/include/c++/v.cc", "/b//proj/k.c"]),
            &n,
        );
        assert_eq!(f.compiled_source_dirs, set(&["b", "proj", "rocrtst", "suites"]));
        assert!(!f.compiled_source_dirs.contains("main.cpp") && !f.compiled_source_dirs.contains("inc"));
        assert!(extract(&region(&["/b/proj/x.h"]), &n).compiled_source_dirs.is_empty());
    }

    #[test]
    fn path_shapes() {
        let n = names(&["waybill-fixture-p"]);
        // A `:line` suffix, surrounding text, an assertion message.
        let f = extract(b"Assertion failed at /src/waybill-fixture-p/a.cpp:123: x != 0\0", &n);
        assert_eq!(f.packages, set(&["waybill-fixture-p"]));
        // Not a source extension; a relative path; a bare word.
        let f = extract(&region(&["/src/waybill-fixture-p/a.txt", "waybill-fixture-p/a.cpp", "a.cpp"]), &n);
        assert!(f.packages.is_empty() && !f.has_paths);
        // Non-UTF-8 bytes and an empty region.
        let mut r = b"\xff\xfe/src/waybill-fixture-p/b.c\0".to_vec();
        r.extend_from_slice(b"\0\0");
        assert_eq!(extract(&r, &n).packages, set(&["waybill-fixture-p"]));
        assert_eq!(extract(&[], &n), EmbeddedPathFinding::default());
    }

    #[test]
    fn no_names_still_finds_bundled_trees() {
        let f = extract(&region(&["/src/p/third_party/waybill-fixture-fmt/f.cc"]), &BTreeSet::new());
        assert_eq!(f.bundled, set(&["waybill-fixture-fmt"]));
        assert!(f.packages.is_empty());
    }

    // ------------------------------------------------------------ spec 1687

    #[test]
    fn s1687_extract_two_and_three_levels() {
        let f = extract(
            &region(&["/b/third-party/waybill-fixture-outer/source/third_party/waybill-fixture-inner/src/x.cc"]),
            &BTreeSet::new(),
        );
        assert_eq!(f.bundled, set(&["waybill-fixture-inner", "waybill-fixture-outer"]));
        let f = extract(&region(&["/b/third_party/a1/third_party/b2/vendor/c3/x.cc"]), &BTreeSet::new());
        assert_eq!(f.bundled, set(&["a1", "b2", "c3"]));
    }

    #[test]
    fn s1687_extract_mixed_markers_and_deps() {
        let f = extract(&region(&["/b/external/waybill-fixture-x/_deps/waybill-fixture-y-src/y.c"]), &BTreeSet::new());
        assert_eq!(f.bundled, set(&["waybill-fixture-x", "waybill-fixture-y"]));
        let f = extract(&region(&["/b/third_party/waybill-fixture-x/vendor/waybill-fixture-y/y.c"]), &BTreeSet::new());
        assert_eq!(f.bundled, set(&["waybill-fixture-x", "waybill-fixture-y"]));
    }

    #[test]
    fn s1687_extract_exclusions_at_every_position() {
        let f = extract(&region(&["/b/third_party/waybill-fixture-outer/third_party/sysdeps/x.cc"]), &BTreeSet::new());
        assert_eq!(f.bundled, set(&["waybill-fixture-outer"]));
        assert_eq!(f.bundled_excluded, set(&["sysdeps"]));
        let f = extract(&region(&["/b/third_party/sysdeps/third_party/waybill-fixture-inner/x.cc"]), &BTreeSet::new());
        assert_eq!(f.bundled, set(&["waybill-fixture-inner"]));
        assert_eq!(f.bundled_excluded, set(&["sysdeps"]));
    }

    #[test]
    fn s1687_extract_single_level_and_repeats_unchanged() {
        let f = extract(&region(&["/b/third_party/waybill-fixture-fmt/f.cc"]), &BTreeSet::new());
        assert_eq!(f.bundled, set(&["waybill-fixture-fmt"]));
        let f = extract(
            &region(&[
                "/b/third_party/waybill-fixture-outer/third_party/waybill-fixture-inner/a.cc",
                "/b/third_party/waybill-fixture-outer/third_party/waybill-fixture-inner/b.cc",
                "/b/third_party/waybill-fixture-outer/c.cc",
            ]),
            &BTreeSet::new(),
        );
        assert_eq!(f.bundled, set(&["waybill-fixture-inner", "waybill-fixture-outer"]));
    }

    /// A marker with no name after it (the file sits directly under it)
    /// names nothing more.
    #[test]
    fn s1687_extract_marker_without_a_name() {
        let f = extract(&region(&["/b/third_party/waybill-fixture-outer/third_party/x.cc"]), &BTreeSet::new());
        assert_eq!(f.bundled, set(&["waybill-fixture-outer"]));
    }

    /// A nested tree whose name is a versioned package is still bundled, not
    /// attributed (spec 1534's rule), at any depth.
    #[test]
    fn s1687_extract_nested_package_name_is_bundled() {
        let f = extract(
            &region(&["/src/app/third_party/waybill-fixture-o/third_party/waybill-fixture-p/x.cc"]),
            &names(&["waybill-fixture-p"]),
        );
        assert!(f.packages.is_empty());
        assert_eq!(f.bundled, set(&["waybill-fixture-o", "waybill-fixture-p"]));
    }

    /// Header paths under nested trees name bundled trees as header paths do
    /// at the top level: bundling does not depend on the source kind.
    #[test]
    fn s1687_extract_header_only_nested_paths() {
        let top = extract(&region(&["/b/third_party/waybill-fixture-outer/x.h"]), &BTreeSet::new());
        let nested =
            extract(&region(&["/b/third_party/waybill-fixture-outer/third_party/waybill-fixture-inner/x.h"]), &BTreeSet::new());
        assert_eq!(top.bundled, set(&["waybill-fixture-outer"]));
        assert_eq!(nested.bundled, set(&["waybill-fixture-inner", "waybill-fixture-outer"]));
        assert!(nested.packages.is_empty());
    }

    #[test]
    fn s1687_alias_table_is_sorted_unique_and_renames() {
        assert!(BUNDLED_ALIASES.windows(2).all(|w| w[0].0 < w[1].0));
        for (dir, name) in BUNDLED_ALIASES {
            assert_ne!(dir, name);
            assert_eq!(*dir, dir.to_ascii_lowercase());
        }
    }

    #[test]
    fn s1687_alias_lookup() {
        assert_eq!(component_name("boringssl-with-bazel"), "boringssl");
        assert_eq!(component_name("BoringSSL-With-Bazel"), "boringssl");
        assert_eq!(component_name("waybill-fixture-fmt"), "waybill-fixture-fmt");
    }
}
