//! Spec 1673 (#1734): the five unreproduced #1717 review findings on CMake
//! compile edges (spec 1653 US3). Each story's fixture is a reduced real build
//! tree from `specs/1673-cmake-compile-edge-findings/measurements/probe/`
//! (CMake 4.4.5, Ninja), and its verdict is in that directory's `us<N>-*.md`.

#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;
#[path = "cmake_bt_harness/mod.rs"]
mod cmake_bt_harness;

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
