//! I14 (spec 1674) self-tests: a complete set, a missing library, an added
//! library marked non-runtime in each format, a compiler that does not ship,
//! and the two not-applicable cases.

use crate::corpus_harness_195::harness::EmittedSboms;
use crate::corpus_harness_195::invariants::checks::whole_boot_set::*;
use crate::corpus_harness_195::invariants::CellOutcome;
use serde_json::{json, Value};

const MEMBER: &str = "pkg:generic/ghc@9.10.3";
const CABAL: &str = "pkg:hackage/Cabal@3.12.1.0";

fn c219() -> Value {
    json!({"name": "waybill:ghc-boot-libraries", "value": json!({
        "compilers": {"ghc-9.10.3": "in-table", "ghc-binary-9.8.4": "in-table"},
        "project": "ghc-9.10.3", "schema": 1, "system": "x86_64-linux", "table": "2026-11-12"
    }).to_string()})
}

fn lib(purl: &str, added: bool) -> Value {
    let mut props = vec![json!({"name": "waybill:boot-library-compiler", "value": "ghc-9.10.3"})];
    if added {
        props.push(json!({"name": "waybill:scope-classification-source", "value": "compiler-output-present"}));
    }
    json!({"purl": purl, "bom-ref": purl, "properties": props})
}

/// The whole 9.10.3 set, Cabal marked as added; `member_scope` is the
/// compiler member's CycloneDX scope; `rel23` an extra SPDX 2.3 relationship
/// type from Cabal.
fn sboms(member_scope: Option<&str>, drop: Option<&str>, cabal_scope: Option<&str>, rel23: Option<&str>) -> EmittedSboms {
    let mut member = json!({"purl": MEMBER, "bom-ref": MEMBER,
        "properties": [{"name": "waybill:closure-role", "value": "both"}]});
    if let Some(s) = member_scope {
        member["scope"] = json!(s);
    }
    let mut comps = vec![member];
    for p in table_set("9.10.3", "x86_64-linux") {
        if Some(p.as_str()) == drop {
            continue;
        }
        let mut c = lib(&p, p == CABAL);
        if p == CABAL {
            if let Some(s) = cabal_scope {
                c["scope"] = json!(s);
            }
        }
        comps.push(c);
    }
    let rels: Vec<Value> = rel23
        .map(|t| vec![json!({"spdxElementId": "SPDXRef-cabal", "relationshipType": t, "relatedSpdxElement": "SPDXRef-ghc"})])
        .unwrap_or_default();
    EmittedSboms {
        openvex: None,
        cdx: json!({"metadata": {"properties": [c219()]}, "components": comps}),
        spdx_2_3: json!({
            "packages": [
                {"SPDXID": "SPDXRef-cabal", "externalRefs": [{"referenceType": "purl", "referenceLocator": CABAL}]},
                {"SPDXID": "SPDXRef-ghc", "externalRefs": [{"referenceType": "purl", "referenceLocator": MEMBER}]}
            ],
            "relationships": rels
        }),
        spdx_3: json!({"@graph": [{"spdxId": "cabal", "software_packageUrl": CABAL}]}),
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

#[test]
fn i14_the_table_set_is_the_whole_release() {
    let set = table_set("9.10.3", "x86_64-linux");
    assert!(set.len() > 30, "{}", set.len());
    assert!(set.contains(CABAL));
    assert!(table_set("0.0.1", "x86_64-linux").is_empty());
}

#[test]
fn i14_a_complete_installed_set_passes() {
    assert!(matches!(check(&sboms(None, None, None, None)), CellOutcome::Pass));
}

#[test]
fn i14_a_missing_library_fails() {
    let o = check(&sboms(None, Some("pkg:hackage/haskeline@0.8.2.1"), None, None));
    assert_eq!(kinds(&o), vec![KIND_INCOMPLETE], "{o:?}");
}

#[test]
fn i14_an_added_library_marked_non_runtime_fails_per_format() {
    for scope in ["excluded", "optional"] {
        let o = check(&sboms(None, None, Some(scope), None));
        assert_eq!(kinds(&o), vec![KIND_MISPLACED], "{scope}: {o:?}");
    }
    for t in ["BUILD_TOOL_OF", "OPTIONAL_DEPENDENCY_OF"] {
        let o = check(&sboms(None, None, None, Some(t)));
        assert_eq!(kinds(&o), vec![KIND_MISPLACED], "{t}: {o:?}");
    }
    let mut s = sboms(None, None, None, None);
    s.spdx_3["@graph"].as_array_mut().unwrap().push(json!({"type": "LifecycleScopedRelationship",
        "relationshipType": "usesTool", "scope": "build", "from": "x", "to": ["cabal"]}));
    assert_eq!(kinds(&check(&s)), vec![KIND_MISPLACED]);
}

/// A compiler that does not ship owes no set, and anything claiming to be
/// added for it is misplaced.
#[test]
fn i14_a_compiler_that_does_not_ship() {
    let o = check(&sboms(Some("excluded"), Some("pkg:hackage/haskeline@0.8.2.1"), None, None));
    assert_eq!(kinds(&o), vec![KIND_MISPLACED], "{o:?}");
}

#[test]
fn i14_is_not_applicable_without_a_project_compiler_member() {
    let mut s = sboms(None, None, None, None);
    s.cdx["components"].as_array_mut().unwrap().remove(0);
    assert!(matches!(check(&s), CellOutcome::NotApplicable { .. }));
    let mut s = sboms(None, None, None, None);
    s.cdx["metadata"]["properties"] = json!([]);
    assert!(matches!(check(&s), CellOutcome::NotApplicable { .. }));
}
