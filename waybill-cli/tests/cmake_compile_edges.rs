//! Spec 1673 (#1734): the five unreproduced #1717 review findings on CMake
//! compile edges (spec 1653 US3). Each story's fixture is a reduced real build
//! tree from `specs/1673-cmake-compile-edge-findings/measurements/probe/`
//! (CMake 4.4.5, Ninja), and its verdict is in that directory's `us<N>-*.md`.

#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;
#[allow(unused_imports)]
use crate::cmake_bt_harness;

use std::collections::BTreeSet;

use cmake_bt_harness::*;
use common::cmake_fetch::cdx_components;
use serde_json::Value;

/// CycloneDX `dependsOn` targets that are neither a component nor the
/// document's root component.
fn cdx_dangling_targets(cdx: &Value) -> BTreeSet<String> {
    let mut known: BTreeSet<&str> = cdx_components(cdx).into_iter().filter_map(|c| c["bom-ref"].as_str()).collect();
    known.extend(cdx["metadata"]["component"]["bom-ref"].as_str());
    cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .filter(|t| !known.contains(t))
        .map(str::to_string)
        .collect()
}

/// Parity row B1 (runtime dependency edges) across the three formats.
fn edge_parity(s: &Scan) {
    let e = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == "B1").unwrap();
    let (a, b, c) = ((e.cdx)(&s.cdx), (e.spdx23)(&s.spdx23), (e.spdx3)(&s.spdx3));
    assert_eq!(a, b, "B1 dependency edges: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(a, c, "B1 dependency edges: CycloneDX and SPDX 3 disagree");
}

/// Scan a fixture with its build tree, then check schema/refs and edge parity.
fn scan_checked(config: &str) -> (Fixture, Scan) {
    let f = materialise(config);
    let s = scan_bt(&f, &[&f.build]);
    parity(&s);
    edge_parity(&s);
    (f, s)
}

// ---------------------------------------------------------------------
// US1 (FR-004, contract C1): measurements/us1-stale-targets.md
// ---------------------------------------------------------------------

/// A package search the installed-library record of the same name absorbs
/// (spec 1614 pairing case 1) must not leave a compile edge to the search's
/// removed PURL. On main it did: CycloneDX `paired -> pkg:generic/foo`, a
/// non-component, which both SPDX formats dropped.
#[test]
fn us1_every_compile_edge_target_is_a_component() {
    let (_f, s) = scan_checked("c1673-paired-search");
    let dangling = cdx_dangling_targets(&s.cdx);
    assert!(dangling.is_empty(), "dependsOn targets that are not components: {dangling:?}");
    // The edge lands on the record that absorbed the search.
    let foo = cdx_components(&s.cdx).into_iter().find(|c| c["name"] == "foo").unwrap();
    assert_eq!(foo["purl"], "pkg:generic/foo@1.2.3");
    let paired = cdx_components(&s.cdx).into_iter().find(|c| c["name"] == "paired").unwrap();
    let deps: Vec<&str> = s.cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ref"] == paired["bom-ref"])
        .and_then(|d| d["dependsOn"].as_array())
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    assert!(deps.contains(&foo["bom-ref"].as_str().unwrap()), "paired depends on foo@1.2.3: {deps:?}");
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["compile-edges"], 1, "the compile edge is supported once, on foo@1.2.3: {cov}");
}

// ---------------------------------------------------------------------
// US2 (FR-005, contract C2): measurements/us2-build-root-prefix.md
// ---------------------------------------------------------------------

/// #1734's shape: `Sub_DIR=<build>/lib/cmake/Sub`, so rule 3's prefix walk
/// reached `<build>` and claimed the project's generated `<build>/include`.
/// A build root is never an install prefix; the skip is counted (Principle X).
#[test]
fn us2_generated_headers_under_the_build_root_are_not_a_dependency() {
    let (_f, s) = scan_checked("c1673-build-root-prefix");
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["compile-edges"], 0, "the generated header is the project's own: {cov}");
    assert_eq!(cov["build-root-prefixes-skipped"], 1, "the skipped build-root match is counted: {cov}");
    assert_eq!(cov["include-dirs-unresolved"], 0, "{cov}");
    assert!(cdx_dangling_targets(&s.cdx).is_empty());
}

/// TheRock's shape, the positive control: a sub-package staged in a dedicated
/// directory beneath the build root keeps its compile edge.
#[test]
fn us2_a_staged_sub_package_keeps_its_edge() {
    let (_f, s) = scan_checked("c1673-staged-subpackage");
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["compile-edges"], 1, "<build>/stage/sub/include is Sub's: {cov}");
    assert_eq!(cov["build-root-prefixes-skipped"], 0, "{cov}");
    let comps = cdx_components(&s.cdx);
    let top = comps.iter().find(|c| c["name"] == "top").unwrap();
    let sub = comps.iter().find(|c| c["name"] == "sub").unwrap();
    let deps = s.cdx["dependencies"].as_array().unwrap().iter().find(|d| d["ref"] == top["bom-ref"]).unwrap();
    assert!(deps["dependsOn"].as_array().unwrap().contains(&sub["bom-ref"]), "top depends on sub: {deps}");
}

// ---------------------------------------------------------------------
// US3 (FR-006, contract C3): measurements/us3-ranking.md. Not reproduced:
// these fixtures are kept as regression tests of what the output shows.
// ---------------------------------------------------------------------

fn names(s: &Scan, name: &str) -> BTreeSet<String> {
    cdx_components(&s.cdx)
        .into_iter()
        .filter(|c| c["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)))
        .filter_map(|c| c["purl"].as_str().map(str::to_string))
        .collect()
}

/// An ExternalProject whose component takes the GitHub repository's name
/// (`zlib`) beside `find_package(ZLIB)`: both survive, the tie is the
/// one #1734 asked about, and every edge resolves.
#[test]
fn us3_a_fetch_and_a_search_of_one_name_both_survive_and_resolve() {
    let (_f, s) = scan_checked("c1673-github-named");
    assert_eq!(
        names(&s, "zlib"),
        BTreeSet::from(["pkg:generic/zlib".to_string(), "pkg:github/madler/zlib@v1.3".to_string()])
    );
    assert!(cdx_dangling_targets(&s.cdx).is_empty());
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["compile-edges"], 2, "{cov}");
    assert_eq!(cov["include-dirs-unresolved"], 0, "{cov}");
}

/// The control: `ExternalProject_Add(zlib …)` beside `find_package(ZLIB)` is
/// one component (spec 1614 R7.1), and a differently named one stays apart.
#[test]
fn us3_same_named_declarations_pair_and_different_names_do_not() {
    let (_f, s) = scan_checked("c1673-plain-named");
    assert_eq!(names(&s, "zlib"), BTreeSet::from(["pkg:generic/zlib@1.3".to_string()]));
    assert!(cdx_dangling_targets(&s.cdx).is_empty());
    let (_f, s) = scan_checked("c1673-archive-named-ep");
    assert_eq!(names(&s, "foo_ep"), BTreeSet::from(["pkg:generic/foo_ep@1.3".to_string()]));
    assert_eq!(names(&s, "zlib"), BTreeSet::from(["pkg:generic/zlib".to_string()]));
    assert!(cdx_dangling_targets(&s.cdx).is_empty());
}

// ---------------------------------------------------------------------
// Spec 1680 (#1757, contract C6): specs/1680-compile-edge-rule-rank/
// measurements/us1-tie.md. A wrapper-named fetch survives beside a search
// of the same name (R7.1 pairs by declared name); `b.c` includes only the
// installed ZLIB prefix (rule 3), so its edge and C245 `compile-include`
// belong to the search. Before 1680 they went to the fetch: FetchContent
// ranks 0, and `pkg:generic/ZLib@1.3` sorts before `pkg:generic/zlib`.
// ---------------------------------------------------------------------

/// The PURLs component `name` depends on, in CycloneDX.
fn depends_on(s: &Scan, name: &str) -> BTreeSet<String> {
    let comps = cdx_components(&s.cdx);
    let by_ref: std::collections::BTreeMap<&str, &str> =
        comps.iter().filter_map(|c| Some((c["bom-ref"].as_str()?, c["purl"].as_str()?))).collect();
    let me = comps.iter().find(|c| c["name"] == name).unwrap()["bom-ref"].as_str().unwrap();
    s.cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["ref"] == me)
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten())
        .filter_map(|t| by_ref.get(t.as_str()?).map(|p| p.to_string()))
        .collect()
}

/// C245's `basis` on the component with this PURL.
fn settlement_basis(s: &Scan, purl: &str) -> BTreeSet<String> {
    let c = cdx_components(&s.cdx).into_iter().find(|c| c["purl"] == purl).unwrap();
    let v = c["properties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "waybill:cmake-build-settlement")
        .and_then(|p| p["value"].as_str())
        .unwrap();
    let v: Value = serde_json::from_str(v).unwrap();
    v["basis"].as_array().unwrap().iter().filter_map(|b| b.as_str().map(str::to_string)).collect()
}

/// The top project declares only the search and compiles only the installed
/// prefix: it has no edge to the fetch its sub-project declares.
#[test]
fn us1680_an_installed_prefix_include_is_not_a_same_named_fetch() {
    for (config, fetch) in [("c1680-fc-wrapper-split", "pkg:generic/zlib@1.3"), ("c1680-ep-case-split", "pkg:generic/ZLib@1.3")] {
        let (_f, s) = scan_checked(config);
        assert!(cdx_dangling_targets(&s.cdx).is_empty(), "{config}");
        assert_eq!(names(&s, "zlib"), BTreeSet::from([fetch.to_string(), "pkg:generic/zlib".to_string()]), "{config}");
        let top = depends_on(&s, "us1");
        assert!(top.contains("pkg:generic/zlib"), "{config}: us1 depends on the search: {top:?}");
        assert!(!top.contains(fetch), "{config}: us1 compiles no file of the fetch: {top:?}");
        assert!(depends_on(&s, "sub").contains(fetch), "{config}: the sub-project declares the fetch");
        assert!(!settlement_basis(&s, fetch).contains("compile-include"), "{config}");
        let cov = coverage_bt(&s).unwrap();
        assert_eq!(cov["compile-edges"], 1, "{config}: {cov}");
        assert_eq!(cov["compile-edges-dropped"], 0, "{config}: {cov}");
    }
}

/// One owner declares both: the edge set is the declarations', and the fetch
/// carries no `compile-include` that only the installed prefix's include gave.
/// In `fc-wrapper-same` deduplication merges the search into the fetch, and the
/// edge to the merged component is kept.
#[test]
fn us1680_same_owner_compile_include_stays_off_the_fetch() {
    let (_f, s) = scan_checked("c1680-fc-wrapper-same");
    assert!(cdx_dangling_targets(&s.cdx).is_empty());
    assert_eq!(names(&s, "zlib"), BTreeSet::from(["pkg:generic/zlib@1.3".to_string()]));
    assert!(depends_on(&s, "us1").contains("pkg:generic/zlib@1.3"));
    assert!(!settlement_basis(&s, "pkg:generic/zlib@1.3").contains("compile-include"));
    let cov = coverage_bt(&s).unwrap();
    assert_eq!((cov["compile-edges"].clone(), cov["compile-edges-dropped"].clone()), (1.into(), 0.into()), "{cov}");

    let (_f, s) = scan_checked("c1680-ep-case-same");
    assert!(cdx_dangling_targets(&s.cdx).is_empty());
    assert_eq!(
        names(&s, "zlib"),
        BTreeSet::from(["pkg:generic/ZLib@1.3".to_string(), "pkg:generic/zlib".to_string()])
    );
    assert!(!settlement_basis(&s, "pkg:generic/ZLib@1.3").contains("compile-include"));
    let cov = coverage_bt(&s).unwrap();
    assert_eq!((cov["compile-edges"].clone(), cov["compile-edges-dropped"].clone()), (1.into(), 0.into()), "{cov}");
}
