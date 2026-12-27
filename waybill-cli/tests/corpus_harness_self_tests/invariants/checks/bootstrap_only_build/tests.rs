//! I13 (spec 1672) self-tests: a package only the bootstrap compiler built,
//! marked and unmarked; a package built by both compilers; and a document
//! with no such package.

use crate::corpus_harness_195::harness::EmittedSboms;
use crate::corpus_harness_195::invariants::checks::bootstrap_only_build::*;
use crate::corpus_harness_195::invariants::CellOutcome;
use serde_json::{json, Value};

const ONLY: &str = "pkg:hackage/waybill-fixture-bonly@2.0";
const BOOT_B: &str = "pkg:hackage/waybill-fixture-base@1.0";
const BOOT_P: &str = "pkg:hackage/waybill-fixture-base@2.0";
const USER: &str = "pkg:hackage/waybill-fixture-user@1.0";

fn boot(purl: &str, label: &str) -> Value {
    json!({"purl": purl, "bom-ref": purl, "scope": "excluded",
           "properties": [{"name": "waybill:boot-library-compiler", "value": label}]})
}

/// `deps` are the subject's CycloneDX targets; `runtime` says whether the
/// SPDX edges from USER into the subject are runtime-typed.
fn sboms(subject_scope: Option<&str>, deps: &[&str], runtime: bool) -> EmittedSboms {
    let mut subject = json!({"purl": ONLY, "bom-ref": ONLY});
    if let Some(s) = subject_scope {
        subject["scope"] = json!(s);
    }
    let rel23 = if runtime {
        json!({"spdxElementId": "SPDXRef-u", "relationshipType": "DEPENDS_ON", "relatedSpdxElement": "SPDXRef-o"})
    } else {
        json!({"spdxElementId": "SPDXRef-o", "relationshipType": "BUILD_DEPENDENCY_OF", "relatedSpdxElement": "SPDXRef-u"})
    };
    let mut rel3 = json!({"type": "LifecycleScopedRelationship", "relationshipType": "dependsOn", "from": "u", "to": ["o"]});
    if !runtime {
        rel3["scope"] = json!("build");
    }
    EmittedSboms {
        openvex: None,
        cdx: json!({
            "components": [subject, boot(BOOT_B, "ghc-binary-9.8.4"), boot(BOOT_P, "ghc-9.10.3"), {"purl": USER, "bom-ref": USER}],
            "dependencies": [{"ref": ONLY, "dependsOn": deps}, {"ref": USER, "dependsOn": [ONLY, BOOT_P]}]
        }),
        spdx_2_3: json!({
            "packages": [
                {"SPDXID": "SPDXRef-o", "externalRefs": [{"referenceType": "purl", "referenceLocator": ONLY}]},
                {"SPDXID": "SPDXRef-u", "externalRefs": [{"referenceType": "purl", "referenceLocator": USER}]}
            ],
            "relationships": [rel23]
        }),
        spdx_3: json!({"@graph": [
            {"spdxId": "o", "software_packageUrl": ONLY},
            {"spdxId": "u", "software_packageUrl": USER},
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

#[test]
fn m1672_an_unmarked_bootstrap_only_build_fails_in_every_format() {
    match check(&sboms(None, &[BOOT_B], true)) {
        CellOutcome::Fail(v) => {
            assert_eq!(v.len(), 1);
            assert_eq!(v[0].kind, KIND_RUNTIME);
            assert_eq!(v[0].example.as_deref(), Some(&*format!("{ONLY} (cdx, spdx23, spdx3)")));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn m1672_a_marked_bootstrap_only_build_passes() {
    assert!(matches!(check(&sboms(Some("excluded"), &[BOOT_B], false)), CellOutcome::Pass));
}

/// One format left behind is still a failure, and names that format.
#[test]
fn m1672_one_format_reading_it_as_runtime_fails() {
    match check(&sboms(Some("excluded"), &[BOOT_B], true)) {
        CellOutcome::Fail(v) => assert_eq!(v[0].example.as_deref(), Some(&*format!("{ONLY} (spdx23, spdx3)"))),
        other => panic!("{other:?}"),
    }
}

/// Milestone 966: a package both compilers built reaches both compilers'
/// boot libraries, and is not a subject.
#[test]
fn m1672_a_package_both_compilers_built_is_not_a_subject() {
    assert!(matches!(check(&sboms(None, &[BOOT_B, BOOT_P], true)), CellOutcome::NotApplicable { .. }));
}

#[test]
fn m1672_without_a_bootstrap_dependency_the_row_does_not_apply() {
    assert!(matches!(check(&sboms(None, &[BOOT_P], true)), CellOutcome::NotApplicable { .. }));
}
