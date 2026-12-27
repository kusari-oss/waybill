//! I16 (spec 1679) self-tests: a complete set, a missing library, a library
//! held under the project compiler's label, and the not-applicable cases.

use crate::corpus_harness_195::harness::EmittedSboms;
use crate::corpus_harness_195::invariants::checks::bootstrap_boot_set::*;
use crate::corpus_harness_195::invariants::checks::whole_boot_set::table_set;
use crate::corpus_harness_195::invariants::CellOutcome;
use serde_json::{json, Value};

const CABAL_98: &str = "pkg:hackage/Cabal@3.10.3.0";
const MTL: &str = "pkg:hackage/mtl@2.3.1";

fn c219(extra: Value) -> Value {
    let mut v = json!({
        "compilers": {"ghc-9.10.3": "in-table", "ghc-binary-9.8.4": "in-table"},
        "project": "ghc-9.10.3", "schema": 1, "system": "x86_64-linux", "table": "2026-11-12"
    });
    if let (Some(m), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        for (k, val) in e {
            m.insert(k.clone(), val.clone());
        }
    }
    json!({"name": "waybill:ghc-boot-libraries", "value": v.to_string()})
}

fn paths() -> crate::corpus_harness_195::harness::EmittedPaths {
    crate::corpus_harness_195::harness::EmittedPaths {
        openvex: None,
        cdx: "cdx.json".into(),
        spdx_2_3: "spdx-2.3.json".into(),
        spdx_3: "spdx-3.json".into(),
    }
}

fn lib(purl: &str, label: &str) -> Value {
    json!({"purl": purl, "bom-ref": purl,
        "properties": [{"name": "waybill:boot-library-compiler", "value": label}]})
}

/// 9.8.4's whole set, less `drop`; `mtl@2.3.1`, which 9.10.3 ships too, is
/// held under the project compiler's label.
fn sboms(c219_extra: Value, drop: Option<&str>) -> EmittedSboms {
    let comps: Vec<Value> = table_set("9.8.4", "x86_64-linux")
        .into_iter()
        .filter(|p| Some(p.as_str()) != drop)
        .map(|p| lib(&p, if p == MTL { "ghc-9.10.3" } else { "ghc-binary-9.8.4" }))
        .collect();
    EmittedSboms {
        openvex: None,
        cdx: json!({"metadata": {"properties": [c219(c219_extra)]}, "components": comps}),
        spdx_2_3: json!({}),
        spdx_3: json!({}),
        paths: paths(),
    }
}

#[test]
fn a_complete_set_passes_whatever_label_holds_a_shared_version() {
    assert!(table_set("9.8.4", "x86_64-linux").contains(MTL), "CONTROL: 9.8.4 ships mtl@2.3.1");
    assert!(matches!(check(&sboms(json!({}), None)), CellOutcome::Pass));
}

#[test]
fn a_missing_library_fails() {
    match check(&sboms(json!({}), Some(CABAL_98))) {
        CellOutcome::Fail(v) => {
            assert_eq!(v.len(), 1);
            assert_eq!(v[0].kind, KIND_INCOMPLETE);
            assert_eq!(v[0].count, 1);
            assert_eq!(v[0].example.as_deref(), Some("pkg:hackage/Cabal@3.10.3.0 (ghc-binary-9.8.4)"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn not_applicable_cases() {
    for (extra, why) in [
        (json!({"source": "nix-eval"}), "non-closure"),
        (json!({"compilers": {"ghc-9.10.3": "in-table"}}), "no bootstrap compiler"),
        (json!({"compilers": {"ghc-9.10.3": "in-table", "ghc-binary-9.8.4": "absent-from-table"}}), "absent from table"),
        (json!({"project": "ghc-binary-9.8.4"}), "the bootstrap release is the project's"),
    ] {
        assert!(matches!(check(&sboms(extra, Some(CABAL_98))), CellOutcome::NotApplicable { .. }), "{why}");
    }
    let none = EmittedSboms {
        openvex: None,
        cdx: json!({"metadata": {"properties": []}, "components": []}),
        spdx_2_3: json!({}),
        spdx_3: json!({}),
        paths: paths(),
    };
    assert!(matches!(check(&none), CellOutcome::NotApplicable { .. }), "no C219");
}
