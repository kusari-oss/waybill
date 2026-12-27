//! I12 (spec 1671) self-tests: one marked document, one unmarked in every
//! format, and the project compiler's library outside the population.

use crate::corpus_harness_195::harness::EmittedSboms;
use crate::corpus_harness_195::invariants::checks::bootstrap_boot_scope::*;
use crate::corpus_harness_195::invariants::CellOutcome;
use serde_json::json;


fn sboms(scope: Option<&str>, spdx23_rel: &str, spdx3_rel: (&str, Option<&str>)) -> EmittedSboms {
    let mut c = json!({"purl": "pkg:hackage/waybill-fixture-base@1.0", "bom-ref": "pkg:hackage/waybill-fixture-base@1.0",
        "properties": [{"name": "waybill:boot-library-compiler", "value": "ghc-binary-9.8.4"}]});
    if let Some(s) = scope {
        c["scope"] = json!(s);
    }
    let mut rel3 = json!({"type": "LifecycleScopedRelationship", "relationshipType": spdx3_rel.0, "from": "r", "to": ["b"]});
    if let Some(s) = spdx3_rel.1 {
        rel3["scope"] = json!(s);
    }
    EmittedSboms {
        openvex: None,
        cdx: json!({"components": [c]}),
        spdx_2_3: json!({
            "packages": [
                {"SPDXID": "SPDXRef-b", "externalRefs": [{"referenceType": "purl", "referenceLocator": "pkg:hackage/waybill-fixture-base@1.0"}]},
                {"SPDXID": "SPDXRef-r", "externalRefs": [{"referenceType": "purl", "referenceLocator": "pkg:generic/waybill-fixture-root@1"}]}
            ],
            "relationships": [
                if spdx23_rel == "BUILD_TOOL_OF" {
                    json!({"spdxElementId": "SPDXRef-b", "relationshipType": "BUILD_TOOL_OF", "relatedSpdxElement": "SPDXRef-r"})
                } else {
                    json!({"spdxElementId": "SPDXRef-r", "relationshipType": spdx23_rel, "relatedSpdxElement": "SPDXRef-b"})
                }
            ]
        }),
        spdx_3: json!({"@graph": [
            {"spdxId": "b", "software_packageUrl": "pkg:hackage/waybill-fixture-base@1.0"},
            {"spdxId": "r", "software_packageUrl": "pkg:generic/waybill-fixture-root@1"},
            rel3
        ]}),
        paths: crate::corpus_harness_195::harness::EmittedPaths {
            openvex: None,
            cdx: std::path::PathBuf::new(),
            spdx_2_3: std::path::PathBuf::new(),
            spdx_3: std::path::PathBuf::new(),
        },
    }
}

/// The violation's kind and example, or `None` on a pass.
fn failure(o: CellOutcome) -> Option<(&'static str, String)> {
    match o {
        CellOutcome::Fail(v) => {
            assert_eq!(v.len(), 1, "{v:?}");
            Some((v[0].kind, v[0].example.clone().unwrap_or_default()))
        }
        CellOutcome::Pass => None,
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn marked_in_every_format_passes() {
    assert_eq!(failure(check(&sboms(Some("excluded"), "BUILD_TOOL_OF", ("usesTool", Some("build"))))), None);
}

#[test]
fn unmarked_in_every_format_fails_in_every_format() {
    let (kind, example) = failure(check(&sboms(None, "DEPENDS_ON", ("dependsOn", None)))).unwrap();
    assert_eq!(kind, KIND_RUNTIME);
    assert_eq!(example, "pkg:hackage/waybill-fixture-base@1.0 (cdx, spdx23, spdx3)");
}

/// One format left behind is enough to fail, and the example names it.
#[test]
fn one_format_left_unmarked_fails_and_says_which() {
    let (_, example) = failure(check(&sboms(Some("excluded"), "BUILD_TOOL_OF", ("dependsOn", None)))).unwrap();
    assert_eq!(example, "pkg:hackage/waybill-fixture-base@1.0 (spdx3)");
}

#[test]
fn a_project_compilers_library_is_not_applicable() {
    let mut s = sboms(None, "DEPENDS_ON", ("dependsOn", None));
    s.cdx["components"][0]["properties"][0]["value"] = json!("ghc-9.10.3");
    assert!(matches!(check(&s), CellOutcome::NotApplicable { .. }));
}
