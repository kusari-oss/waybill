//! I15 (spec 1677) self-tests: a covered, honest document passes; an
//! uncovered component and each inventory-affecting reason under a `complete`
//! record fail; the analyzed-tier naming (Go BuildInfo) and an edges-only code
//! pass; the not-applicable cases.

use crate::corpus_harness_195::harness::EmittedSboms;
use crate::corpus_harness_195::invariants::checks::compositions_honesty::*;
use crate::corpus_harness_195::invariants::CellOutcome;
use serde_json::{json, Value};

const ROOT: &str = "pkg:pypi/waybill-fixture-app@0.1.0";

fn comp(purl: &str, tier: &str) -> Value {
    json!({"purl": purl, "bom-ref": purl, "properties": [{"name": "waybill:sbom-tier", "value": tier}]})
}

fn sboms(components: Vec<Value>, compositions: Value, reason: Option<&str>) -> EmittedSboms {
    let props: Vec<Value> =
        reason.map(|r| vec![json!({"name": "waybill:graph-completeness-reason", "value": r})]).unwrap_or_default();
    EmittedSboms {
        openvex: None,
        cdx: json!({
            "metadata": {"component": {"bom-ref": ROOT, "purl": ROOT}, "properties": props},
            "components": components,
            "compositions": compositions,
        }),
        spdx_2_3: json!({}),
        spdx_3: json!({"@graph": []}),
        paths: crate::corpus_harness_195::harness::EmittedPaths {
            openvex: None,
            cdx: std::path::PathBuf::new(),
            spdx_2_3: std::path::PathBuf::new(),
            spdx_3: std::path::PathBuf::new(),
        },
    }
}

fn kinds(o: &CellOutcome) -> Vec<&'static str> {
    match o {
        CellOutcome::Fail(v) => v.iter().map(|v| v.kind).collect(),
        _ => Vec::new(),
    }
}

fn complete(refs: &[&str]) -> Value {
    json!({"aggregate": "complete", "assemblies": refs})
}

#[test]
fn i15_a_covered_honest_document_passes() {
    let a = "pkg:pypi/a@1.0";
    let s = sboms(vec![comp(a, "source")], json!([complete(&[a, ROOT])]), None);
    assert!(matches!(check(&s), CellOutcome::Pass), "{:?}", check(&s));
}

#[test]
fn i15_a_component_in_no_composition_fails() {
    let (a, b) = ("pkg:pypi/a@1.0", "pkg:hackage/b@1.0");
    let s = sboms(vec![comp(a, "source"), comp(b, "source")], json!([complete(&[a])]), None);
    assert_eq!(kinds(&check(&s)), vec![KIND_UNCOVERED]);
}

/// A nested component counts (CycloneDX components nest).
#[test]
fn i15_a_nested_component_is_checked() {
    let (a, b) = ("pkg:generic/app@1", "pkg:cargo/b@1.0");
    let mut parent = comp(a, "analyzed");
    parent["components"] = json!([comp(b, "analyzed")]);
    let s = sboms(vec![parent], json!([{"aggregate": "incomplete", "assemblies": [a]}]), None);
    assert_eq!(kinds(&check(&s)), vec![KIND_UNCOVERED]);
}

/// #1766's shape: `complete` over unresolved design-tier declarations.
#[test]
fn i15_complete_over_an_unresolved_declaration_fails() {
    let a = "pkg:pypi/a";
    let s = sboms(vec![comp(a, "design")], json!([complete(&[a, ROOT])]), Some("transitive-edges-unresolvable: pypi"));
    assert_eq!(kinds(&check(&s)), vec![KIND_OVERCLAIM]);
    // The same naming with a resolved twin is no overclaim.
    let s = sboms(
        vec![comp(a, "design"), comp("pkg:pypi/a@1.0", "source")],
        json!([complete(&[a, "pkg:pypi/a@1.0", ROOT])]),
        Some("transitive-edges-unresolvable: pypi"),
    );
    assert!(matches!(check(&s), CellOutcome::Pass), "{:?}", check(&s));
}

/// D5: an analyzed-tier naming (Go BuildInfo) is about edges.
#[test]
fn i15_the_analyzed_cause_passes() {
    let g = "pkg:golang/example.com/m@v1.0.0";
    let s = sboms(vec![comp(g, "analyzed")], json!([complete(&[g])]), Some("transitive-edges-unresolvable: golang"));
    assert!(matches!(check(&s), CellOutcome::Pass), "{:?}", check(&s));
}

#[test]
fn i15_unread_and_dropped_manifests_fail() {
    let h = "pkg:hackage/a@1.0";
    for reason in [
        "manifest-unread: 1 hackage manifest(s) found but not read",
        "project-discovery-scope: 2 project(s) dropped from golang, hackage",
    ] {
        let s = sboms(vec![comp(h, "source")], json!([complete(&[h])]), Some(reason));
        assert_eq!(kinds(&check(&s)), vec![KIND_OVERCLAIM], "{reason}");
    }
}

/// Spec 1981: a `complete` composition over an ecosystem whose declarations
/// went unread overclaims; Gradle's gap is the `maven` ecosystem's.
#[test]
fn i15_unread_declarations_fail() {
    let m = "pkg:maven/org.waybill.fixture/a@1";
    for reason in ["declarations-unread: 2 gradle", "declarations-unread: 1 conan, 1 maven"] {
        let s = sboms(vec![comp(m, "source")], json!([complete(&[m])]), Some(reason));
        assert_eq!(kinds(&check(&s)), vec![KIND_OVERCLAIM], "{reason}");
    }
}

/// Spec 1995 (#2126): a pip gap is the `pypi` ecosystem's, as the producer
/// says; checked against `pip` it found no component and passed.
#[test]
fn s1995_a_pip_declaration_gap_is_a_pypi_gap() {
    let p = "pkg:pypi/waybill-fixture-a@1";
    let s = sboms(vec![comp(p, "source")], json!([complete(&[p])]), Some("declarations-unread: 1 pip"));
    assert_eq!(kinds(&check(&s)), vec![KIND_OVERCLAIM]);
}

/// T006: a closure read gap names every ecosystem.
#[test]
fn i15_a_closure_read_gap_names_every_ecosystem() {
    let g = "pkg:generic/a@1";
    for reason in [
        "closure-declarations-unconsulted: 3 declaration(s) in 1 derivation(s)",
        "orphaned-components-detected: 1 component(s) not reachable from root; closure-contents-unread: 1 of 2 member(s)",
    ] {
        let s = sboms(vec![comp(g, "build")], json!([complete(&[g])]), Some(reason));
        assert_eq!(kinds(&check(&s)), vec![KIND_OVERCLAIM], "{reason}");
    }
}

#[test]
fn i15_an_edges_only_code_passes() {
    let g = "pkg:golang/example.com/m@v1.0.0";
    let s = sboms(vec![comp(g, "source")], json!([complete(&[g])]), Some("go-transitive-coverage-degraded: 2 transitive edge(s) not populated"));
    assert!(matches!(check(&s), CellOutcome::Pass), "{:?}", check(&s));
}

#[test]
fn i15_not_applicable_cases() {
    let mut s = sboms(vec![], json!([]), None);
    assert!(matches!(check(&s), CellOutcome::NotApplicable { .. }), "root only");
    s.cdx.as_object_mut().unwrap().remove("compositions");
    assert!(matches!(check(&s), CellOutcome::NotApplicable { .. }), "no compositions");
}
