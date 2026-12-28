//! Spec 1670 (#1707): C249 `waybill:compiler-advisory-identity`.
//!
//! OSV publishes GHC compiler advisories in its own `GHC` ecosystem, which no
//! purl type, CPE or property a probed scanner reads can reach (research R3).
//! A closure document therefore states that, for every compiler it names,
//! rather than staying silent. Nothing else in the document changes.
//!
//! The scans reuse milestone 966's fixture closure
//! (`fixtures/nix_closure_boot_versions/`), whose compilers are swapped by
//! store-path substitution. Every release used is a row of the boot table.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use common::nix_stub::{NixStub, Scan};
use serde_json::{json, Value};

const C219: &str = "waybill:ghc-boot-libraries";
const C249: &str = "waybill:compiler-advisory-identity";

const BOOT_CONFIG: &str = "self: super: {\n  base = null;\n  process = null;\n  Win32 = null;\n  stm = null;\n  os-string = null;\n}\n";
const CLOSURE_FLAGS: &[&str] = &["--nix-closure", "--no-deps-dev", "--no-clearly-defined"];
const NO_CLOSURE_FLAGS: &[&str] = &["--no-deps-dev", "--no-clearly-defined"];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nix_closure_boot_versions")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(fixtures().join(name)).unwrap()
}

/// The fixture closure with its project compiler and bootstrap compiler
/// replaced. `None` for the bootstrap removes the bootstrap path's GHC name.
fn closure(project: &str, bootstrap: &str) -> String {
    read("closure.json")
        .replace("aaa-ghc-9.10.3", &format!("aaa-{project}"))
        .replace("bbb-ghc-binary-9.8.4", &format!("bbb-{bootstrap}"))
}

fn scan(closure: &str, flags: &[&str]) -> Scan {
    let packages = read("hackage-packages.nix");
    NixStub {
        project: fixtures().join("project"),
        closure,
        package_set: Some((&packages, BOOT_CONFIG)),
        ..Default::default()
    }
    .scan(flags)
}

fn scan_942() -> Scan {
    scan(&closure("ghc-9.4.2", "ghc-binary-9.2.4"), CLOSURE_FLAGS)
}

fn envelope(raw: &str) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(raw).ok()?;
    Some((v.get("field")?.as_str()?.to_string(), v.get("value")?.as_str()?.to_string()))
}

/// Every document-scope row, per format: CDX `metadata.properties`, SPDX 2.3
/// document annotations, SPDX 3 annotations on the SpdxDocument.
fn doc_rows(s: &Scan) -> [BTreeMap<String, String>; 3] {
    let cdx = s.cdx["metadata"]["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["name"].as_str()?.to_string(), p["value"].as_str()?.to_string())))
        .collect();
    let doc23 = s.spdx23["SPDXID"].as_str().unwrap_or("SPDXRef-DOCUMENT");
    let spdx23 = s.spdx23["annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["spdxElementId"].as_str().is_none_or(|e| e == doc23))
        .filter_map(|a| envelope(a["comment"].as_str()?))
        .collect();
    let g = s.spdx3["@graph"].as_array().unwrap();
    let docs: BTreeSet<&str> =
        g.iter().filter(|e| e["type"] == "SpdxDocument").filter_map(|e| e["spdxId"].as_str()).collect();
    let spdx3 = g
        .iter()
        .filter(|e| e["type"] == "Annotation" && e["subject"].as_str().is_some_and(|x| docs.contains(x)))
        .filter_map(|e| envelope(e["statement"].as_str()?))
        .collect();
    // Spec 1962: the identity-corpus record (C332) is on every document a
    // scan without the placeholder switch writes; `identity_corpus.rs` pins
    // it, and the baseline predates it.
    let mut rows: [BTreeMap<String, String>; 3] = [cdx, spdx23, spdx3];
    for r in &mut rows {
        r.remove("waybill:identity-corpus");
    }
    rows
}

/// C249 in each format, asserted equal across the three.
fn c249(s: &Scan) -> Option<Value> {
    let [cdx, spdx23, spdx3] = doc_rows(s);
    let v = cdx.get(C249).cloned();
    assert_eq!(spdx23.get(C249).cloned(), v, "SPDX 2.3 vs CycloneDX");
    assert_eq!(spdx3.get(C249).cloned(), v, "SPDX 3 vs CycloneDX");
    v.map(|raw| serde_json::from_str(&raw).unwrap())
}

fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(cdx, &mut out);
    out
}

/// Every component's identity: purl, CPE and `waybill:*` properties, plus each
/// format's document-scope row names.
fn identity(s: &Scan) -> Value {
    let mut comps: Vec<Value> = components(&s.cdx)
        .into_iter()
        .chain(std::iter::once(&s.cdx["metadata"]["component"]).filter(|c| c.is_object()))
        .map(|c| {
            let props: BTreeMap<String, String> = c["properties"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| Some((p["name"].as_str()?.to_string(), p["value"].as_str()?.to_string())))
                .filter(|(n, _)| n.starts_with("waybill:"))
                .collect();
            json!({"purl": c["purl"], "cpe": c["cpe"], "properties": props})
        })
        .collect();
    comps.sort_by_key(|c| c.to_string());
    let purls = |vals: Vec<&str>| -> Vec<String> {
        let s: BTreeSet<String> = vals.into_iter().map(str::to_string).collect();
        s.into_iter().collect()
    };
    let spdx23: Vec<&str> = s.spdx23["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str())
        .collect();
    let spdx3: Vec<&str> = s.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str())
        .collect();
    let names = doc_rows(s).map(|m| m.into_keys().collect::<Vec<_>>());
    json!({
        "cdx_components": comps,
        "spdx23_purls": purls(spdx23),
        "spdx3_purls": purls(spdx3),
        "document_rows": {"cdx": names[0], "spdx23": names[1], "spdx3": names[2]},
    })
}

fn baseline_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compiler_advisory_identity/baseline-9.4.2.json")
}

#[test]
fn c249_compilers_match_c219() {
    let s = scan_942();
    let rows = &doc_rows(&s)[0];
    let c219: Value = serde_json::from_str(rows.get(C219).unwrap()).unwrap();
    let c219: BTreeSet<String> = c219["compilers"].as_object().unwrap().keys().cloned().collect();
    let c249_names: BTreeSet<String> = c249(&s).unwrap()["compilers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(c219, c249_names);
    // Spec 2022: formerly `c249_names_every_compiler_in_all_formats`, which ran the same scan.
    {
        let s = &s;
        assert_eq!(
            c249(s),
            Some(json!({"compilers": ["ghc-9.4.2", "ghc-binary-9.2.4"], "ecosystem": "GHC", "reason": "no-purl-type", "schema": 1}))
        );
    }
}

#[test]
fn each_compiler_keeps_its_own_version() {
    for (project, bootstrap) in [("ghc-9.12.1", "ghc-binary-9.4.2"), ("ghc-9.6.6", "ghc-binary-9.2.4")] {
        let s = scan(&closure(project, bootstrap), CLOSURE_FLAGS);
        assert_eq!(c249(&s).unwrap()["compilers"], json!([project, bootstrap]), "{project}");
    }
}

#[test]
fn no_ghc_no_c249() {
    let s = scan(
        &read("closure.json").replace("aaa-ghc-9.10.3", "aaa-gcc-13.2.0").replace("bbb-ghc-binary-9.8.4", "bbb-gcc-12.3.0"),
        CLOSURE_FLAGS,
    );
    assert_eq!(c249(&s), None);
}

#[test]
fn non_closure_scan_has_no_c249() {
    let s = scan(&closure("ghc-9.4.2", "ghc-binary-9.2.4"), NO_CLOSURE_FLAGS);
    assert_eq!(c249(&s), None);
}

/// Spec 1679 (#1759): the components its step adds on this fixture
/// (`ghc-binary-9.2.4`'s set less what the closure already holds), measured
/// in `specs/1679-bootstrap-boot-set/measurements/affected-tests.md`.
const SPEC_1679_ADDED_942: usize = 26;

/// C249 is the only difference from the baseline recorded on main before it
/// was emitted. Regenerate with `WAYBILL_UPDATE_C249_BASELINE=1` only from a
/// tree that does not emit C249.
#[test]
fn component_identities_unchanged() {
    let got = identity(&scan_942());
    if std::env::var_os("WAYBILL_UPDATE_C249_BASELINE").is_some() {
        std::fs::create_dir_all(baseline_path().parent().unwrap()).unwrap();
        std::fs::write(baseline_path(), serde_json::to_string_pretty(&got).unwrap() + "\n").unwrap();
        return;
    }
    let mut want: Value = serde_json::from_str(&std::fs::read_to_string(baseline_path()).unwrap()).unwrap();
    for f in ["cdx", "spdx23", "spdx3"] {
        let names = want["document_rows"][f].as_array_mut().unwrap();
        assert!(!names.iter().any(|n| n == C249), "the baseline must predate C249");
        names.push(json!(C249));
        names.sort_by_key(|n| n.as_str().unwrap().to_string());
    }
    // Spec 1671 (#1708): the bootstrap compiler's boot libraries gain C203
    // `bootstrap-compiler`, the baseline's only other expected difference.
    let mut bootstrap = 0usize;
    for c in want["cdx_components"].as_array_mut().unwrap() {
        let props = c["properties"].as_object_mut().unwrap();
        if props.get("waybill:boot-library-compiler").and_then(Value::as_str).is_some_and(|l| l.starts_with("ghc-binary-")) {
            props.insert("waybill:scope-classification-source".to_string(), json!("bootstrap-compiler"));
            bootstrap += 1;
        }
    }
    assert!(bootstrap > 0, "CONTROL: the baseline holds no bootstrap boot library");
    // Spec 1679 (#1759): the bootstrap compiler's whole set is added, each a
    // bootstrap-labelled, build-only boot library. A present component that
    // changed instead would leave its baseline entry unmatched below.
    let had: BTreeSet<String> = want["cdx_components"].as_array().unwrap().iter().map(|c| c.to_string()).collect();
    let extras: Vec<Value> =
        got["cdx_components"].as_array().unwrap().iter().filter(|c| !had.contains(&c.to_string())).cloned().collect();
    for e in &extras {
        let p = &e["properties"];
        assert!(p["waybill:boot-library-compiler"].as_str().is_some_and(|l| l == "ghc-binary-9.2.4"), "{e}");
        assert_eq!(p["waybill:scope-classification-source"], "bootstrap-compiler", "{e}");
        assert_eq!(p["waybill:sbom-tier"], "build", "{e}");
    }
    assert_eq!(extras.len(), SPEC_1679_ADDED_942, "{extras:#?}");
    for e in &extras {
        let purl = e["purl"].clone();
        want["cdx_components"].as_array_mut().unwrap().push(e.clone());
        for f in ["spdx23_purls", "spdx3_purls"] {
            want[f].as_array_mut().unwrap().push(purl.clone());
        }
    }
    for f in ["spdx23_purls", "spdx3_purls"] {
        want[f].as_array_mut().unwrap().sort_by_key(|p| p.as_str().unwrap_or("").to_string());
    }
    want["cdx_components"].as_array_mut().unwrap().sort_by_key(|c| c.to_string());
    assert_eq!(got, want);
}
