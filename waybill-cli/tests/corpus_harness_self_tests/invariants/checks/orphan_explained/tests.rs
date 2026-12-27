#[allow(unused_imports)]
use crate::corpus_harness_195::invariants::{CellOutcome, Violation};
#[allow(unused_imports)]
use std::collections::{HashSet, VecDeque};
#[allow(unused_imports)]
use crate::corpus_harness_195::invariants::checks::{cdx_adjacency, cdx_component_ref, cdx_components, cdx_prop, cdx_subject_ref};
#[allow(unused_imports)]
use crate::corpus_harness_195::invariants::checks::cdx_reachable;
use crate::corpus_harness_195::invariants::checks::orphan_explained::*;
use crate::corpus_harness_195::invariants::goldens;

fn versionless_edgeless(reference: &str, props: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "bom-ref": format!("pkg:generic/{reference}"),
        "name": reference,
        "version": "",
        "type": "library",
        "purl": format!("pkg:generic/{reference}"),
        "properties": props
    })
}

/// Milestone 1275 — a compiler-supplied boot library is explained by
/// C170, and nothing weaker counts.
///
/// Unlike the C197 arm below, this one **moves cells**:
/// `nix-closure-moat` gains three components of exactly this shape
/// (`directory`, `ghc-heap`, `pretty`), emitted for declared
/// dependencies the closure does not contain because GHC ships them
/// inside its own derivation. They are unreachable from the root by
/// construction — nothing depends on a boot library except closure
/// members that are themselves unreachable — and they carry no
/// `waybill:closure-role`, because they are not closure members.
#[test]
fn a_compiler_supplied_boot_library_is_explained() {
    let explained = versionless_edgeless(
        "waybill-fixture-bootlib",
        serde_json::json!([
            { "name": "waybill:haskell-version-unresolved-reason",
              "value": "compiler-supplied" }
        ]),
    );
    assert!(is_explained(&explained));

    // The negative control that matters: `sbom-tier` alone, which is
    // what these components carried before the C170 arm existed, is
    // NOT an explanation. Without this the test would pass for a
    // component carrying nothing of substance.
    let tier_only = versionless_edgeless(
        "waybill-fixture-bootlib-tier-only",
        serde_json::json!([
            { "name": "waybill:sbom-tier", "value": "build" }
        ]),
    );
    assert!(!is_explained(&tier_only));

    // And no properties at all is not an explanation either.
    let bare = versionless_edgeless("waybill-fixture-bare", serde_json::json!([]));
    assert!(!is_explained(&bare));
}

/// FR-007 — a versionless, edgeless component carrying C197 is
/// explained. No corpus target exhibits this shape (the seven anchors
/// are all reachable), so this is the arm's only coverage; the two
/// negative controls are what keep it from being a test that
/// `is_explained` returns true for everything.
#[test]
fn an_edgeless_component_with_the_version_absence_marker_is_explained() {
    let explained = versionless_edgeless(
        "mutation-anchor",
        serde_json::json!([
            { "name": "waybill:version-absence", "value": "by-construction" }
        ]),
    );
    assert!(is_explained(&explained));

    // The key alone is not an explanation.
    let unrecognised = versionless_edgeless(
        "mutation-anchor-bad-value",
        serde_json::json!([
            { "name": "waybill:version-absence", "value": "somebody-guessed" }
        ]),
    );
    assert!(!is_explained(&unrecognised));

    // And the co-present `component-kind` is not one either (FR-009).
    let kind_only = versionless_edgeless(
        "mutation-anchor-kind-only",
        serde_json::json!([
            { "name": "waybill:component-kind", "value": "lockfile-resolve" }
        ]),
    );
    assert!(!is_explained(&kind_only));
}

/// SC-007 — the arm adds acceptance without moving a cell. Measured
/// rather than asserted: for every committed golden, I7's outcome
/// must equal its outcome with the arm's contribution removed.
///
/// This is the shape that catches the failure the arm could cause and
/// that an "I7 is unchanged" comment could not — a component that was
/// reported before and is not now.
#[test]
fn the_version_absence_arm_moves_no_cell_on_any_corpus_target() {
    for (target, sboms) in goldens::load_all() {
        assert_eq!(
            check(&sboms),
            check_without_version_absence(&sboms),
            "{target}: accepting waybill:version-absence changed I7's outcome, so the \
             arm is not the forward-looking no-op it claims to be"
        );
    }
}

/// `check`, with the C197 arm removed. Duplicated deliberately: the
/// point is to compare against the pre-feature behaviour, and
/// parameterising `check` would make the comparison vacuous by
/// construction.
fn check_without_version_absence(sboms: &crate::corpus_harness_195::invariants::checks::EmittedSboms) -> CellOutcome {
    // Every arm of `is_explained` EXCEPT the C197 one under test. The
    // name says "pre_1156" because C197 is what milestone 1156 added, not
    // because this stops at that milestone: an arm added later and omitted
    // here makes the two predicates differ for a reason the test does not
    // name, and the assertion then blames C197 for it.
    //
    // That is exactly what happened when milestone 1275 added the C170 arm
    // to `is_explained` and not to this copy. Nothing failed until
    // `nix-closure-moat`'s goldens were refreshed and gained three
    // versionless compiler-supplied components — `exceptions`, `ghc-heap`
    // and `pretty` — which `is_explained` accounts for and this did not.
    // The gap was invisible for as long as no golden held a component of
    // that shape.
    fn explained_pre_1156(component: &serde_json::Value) -> bool {
        cdx_prop(component, "waybill:orphan-reason").is_some()
            || cdx_prop(component, "waybill:component-tier") == Some("file")
            || cdx_prop(component, "waybill:unresolved-reason").is_some()
            || cdx_prop(component, "waybill:closure-role").is_some()
            || cdx_prop(component, "waybill:haskell-version-unresolved-reason").is_some()
            // Milestone 966's C218 arm, missing here until spec 1674 (#1709)
            // refreshed the closure goldens with boot libraries nothing
            // reaches (moat's `ghc-compact`, …): the same drift as the C170
            // arm above, invisible while no golden held the shape.
            || cdx_prop(component, "waybill:boot-library-compiler").is_some()
    }
    let cdx = &sboms.cdx;
    let components = cdx_components(cdx);
    let Some(root) = cdx_subject_ref(cdx) else {
        return CellOutcome::NotApplicable { reason: "no resolvable subject".to_string() };
    };
    if !components.iter().any(|c| cdx_component_ref(c) != Some(root)) {
        return CellOutcome::NotApplicable {
            reason: "document has no component other than the subject".to_string(),
        };
    }
    let reachable = cdx_reachable(cdx);
    let mut offenders: Vec<String> = components
        .iter()
        .filter(|c| {
            let Some(r) = cdx_component_ref(c) else { return false };
            r != root && !reachable.contains(r) && !explained_pre_1156(c)
        })
        .filter_map(cdx_component_ref)
        .map(|r| r.to_string())
        .collect();
    if offenders.is_empty() {
        return CellOutcome::Pass;
    }
    offenders.sort();
    let count = offenders.len();
    CellOutcome::Fail(vec![Violation {
        kind: KIND_UNREACHABLE_AND_UNEXPLAINED,
        count,
        example: offenders.into_iter().next(),
    }])
}

// -----------------------------------------------------------------
// Spec 1541 (#1593), FR-003 — nested components
// -----------------------------------------------------------------

fn sboms(cdx: serde_json::Value) -> crate::corpus_harness_195::invariants::checks::EmittedSboms {
    use std::path::PathBuf;
    crate::corpus_harness_195::invariants::checks::EmittedSboms {
        openvex: None,
        cdx,
        spdx_2_3: serde_json::json!({}),
        spdx_3: serde_json::json!({}),
        paths: crate::corpus_harness_195::harness::EmittedPaths {
            openvex: None,
            cdx: PathBuf::new(),
            spdx_2_3: PathBuf::new(),
            spdx_3: PathBuf::new(),
        },
    }
}

/// A subject depending on `bin`, which nests `lib`. `loose` is
/// top-level, unreachable and explained, and nests `stray`.
fn nested_doc(stray_props: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "metadata": { "component": { "bom-ref": "root@1" } },
        "components": [
            { "bom-ref": "pkg:generic/bin@1", "purl": "pkg:generic/bin@1",
              "components": [
                  { "bom-ref": "pkg:generic/lib@2", "purl": "pkg:generic/lib@2" }
              ] },
            { "bom-ref": "pkg:generic/loose@3", "purl": "pkg:generic/loose@3",
              "properties": [ { "name": "waybill:orphan-reason", "value": "unowned-binary" } ],
              "components": [
                  { "bom-ref": "pkg:generic/stray@4", "purl": "pkg:generic/stray@4",
                    "properties": stray_props }
              ] }
        ],
        "dependencies": [
            { "ref": "root@1", "dependsOn": ["pkg:generic/bin@1"] }
        ]
    })
}

/// A component nested in a reachable container is reachable.
#[test]
fn s1541_a_nested_child_of_a_reachable_container_is_not_an_offender() {
    let doc = nested_doc(serde_json::json!([
        { "name": "waybill:orphan-reason", "value": "unowned-binary" }
    ]));
    assert!(reachable_with_containment(&doc).contains("pkg:generic/lib@2"));
    assert_eq!(check(&sboms(doc)), CellOutcome::Pass);
}

/// A component nested in an unreachable container is in the population,
/// and an unexplained one is an offender.
#[test]
fn s1541_a_nested_child_of_an_unreachable_container_is_checked() {
    let doc = nested_doc(serde_json::json!([]));
    assert!(!reachable_with_containment(&doc).contains("pkg:generic/stray@4"));
    match check(&sboms(doc)) {
        CellOutcome::Fail(v) => {
            assert_eq!(v[0].count, 1);
            assert_eq!(v[0].example.as_deref(), Some("pkg:generic/stray@4"));
        }
        other => panic!("expected the nested stray to fail: {other:?}"),
    }
}

/// Dependencies of a component reached only through containment are
/// reachable too.
#[test]
fn s1541_a_nested_childs_dependencies_are_reachable() {
    let mut doc = nested_doc(serde_json::json!([
        { "name": "waybill:orphan-reason", "value": "unowned-binary" }
    ]));
    doc["components"].as_array_mut().unwrap().push(serde_json::json!(
        { "bom-ref": "pkg:generic/dep@5", "purl": "pkg:generic/dep@5" }
    ));
    doc["dependencies"].as_array_mut().unwrap().push(serde_json::json!(
        { "ref": "pkg:generic/lib@2", "dependsOn": ["pkg:generic/dep@5"] }
    ));
    assert!(reachable_with_containment(&doc).contains("pkg:generic/dep@5"));
    assert_eq!(check(&sboms(doc)), CellOutcome::Pass);
}
