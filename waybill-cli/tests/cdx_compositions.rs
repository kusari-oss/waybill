//! Spec 1677 (#1765, #1766) — CycloneDX `compositions` cover every ecosystem
//! and never claim more than the document knows.
//!
//! Each test writes a synthetic tree (or reuses a closure fixture), scans it
//! `--offline` in three formats, asserts parity and CycloneDX schema validity,
//! and checks the compositions shape:
//! - every non-root component is in exactly one record's `assemblies` and one
//!   record's `dependencies` (FR-003);
//! - an ecosystem's `assemblies` aggregate is what research R3 decides;
//! - the SPDX 2.3 and SPDX 3 E1 annotation lists exactly the ecosystems whose
//!   `assemblies` is `complete` (FR-008, research R5);
//! - the `transitive-edges-unresolvable` reason string is what main emits.
//!
//! The pyproject and hpack trees are the T004 positive controls of
//! `specs/1677-cdx-compositions/measurements/compositions.md`.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Docs {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
}

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, body) in files {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
}

fn read(p: PathBuf) -> Value {
    serde_json::from_slice(&std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap()
}

fn scan(root: &Path) -> Docs {
    scan_with_parity(root, None)
}

/// `rows`: `None` asserts full parity; `Some` only those catalog rows.
fn scan_with_parity(root: &Path, rows: Option<&[&str]>) -> Docs {
    let out = tempfile::tempdir().unwrap();
    let f = |n: &str| out.path().join(n);
    let o = Command::new(common::bin())
        .args(["--offline", "sbom", "scan", "--no-deep-hash", "--path"])
        .arg(root)
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", f("waybill.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", f("waybill.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", f("waybill.spdx3.json").display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    match rows {
        None => common::parity::assert_parity(out.path()),
        Some(rows) => common::parity::assert_rows_pass(out.path(), rows),
    }
    let docs = Docs { cdx: read(f("waybill.cdx.json")), spdx23: read(f("waybill.spdx.json")), spdx3: read(f("waybill.spdx3.json")) };
    check(&docs);
    docs
}

fn components(cdx: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = cdx["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn doc_prop<'a>(cdx: &'a Value, name: &str) -> Option<&'a str> {
    cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

/// `(ecosystem → aggregates its components' `assemblies` records carry)`.
/// File-tier components (`type: file`, no wire PURL) are keyed `file-tier`.
fn assemblies_by_ecosystem(cdx: &Value) -> BTreeMap<String, BTreeSet<String>> {
    // The root (`metadata.component`) is a member of its ecosystem's group too.
    let eco_of: BTreeMap<&str, String> = components(cdx)
        .into_iter()
        .chain(std::iter::once(&cdx["metadata"]["component"]))
        .filter_map(|c| {
            let r = c["bom-ref"].as_str()?;
            let eco = if c["type"] == "file" {
                "file-tier".to_string()
            } else {
                c["purl"].as_str()?.strip_prefix("pkg:")?.split('/').next()?.to_string()
            };
            Some((r, eco))
        })
        .collect();
    // The trailing target record (`assemblies: [root]`, its aggregate from trace
    // integrity) describes the scan target, not the root's ecosystem.
    let root = cdx["metadata"]["component"]["bom-ref"].clone();
    let recs = cdx["compositions"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let target = recs.iter().rposition(|r| r["assemblies"].as_array().is_some_and(|a| a.len() == 1 && a[0] == root));
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (i, rec) in recs.iter().enumerate() {
        if Some(i) == target {
            continue;
        }
        for r in rec["assemblies"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if let Some(eco) = eco_of.get(r) {
                out.entry(eco.clone()).or_default().insert(rec["aggregate"].as_str().unwrap().to_string());
            }
        }
    }
    out
}

fn e1(doc: &Value) -> Option<Vec<String>> {
    let texts: Vec<&str> = match doc.get("@graph") {
        Some(g) => g.as_array().unwrap().iter().filter(|e| e["type"] == "Annotation").filter_map(|e| e["statement"].as_str()).collect(),
        None => doc["annotations"].as_array().into_iter().flatten().filter_map(|a| a["comment"].as_str()).collect(),
    };
    let t = texts.into_iter().find(|t| t.contains("\"field\":\"compositions\""))?;
    let v: Value = serde_json::from_str(t).unwrap();
    Some(v["value"]["complete_ecosystems"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect())
}

/// The invariants every document here must hold (FR-003, FR-008, FR-009).
fn check(d: &Docs) {
    assert_eq!(common::cdx_schema::cdx_validation_errors(&d.cdx), Vec::<String>::new(), "CycloneDX schema");
    let root = d.cdx["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default();
    let recs = d.cdx["compositions"].as_array().unwrap();
    for c in components(&d.cdx) {
        let r = c["bom-ref"].as_str().unwrap();
        if r == root {
            continue;
        }
        let count = |key: &str| recs.iter().filter(|x| x[key].as_array().is_some_and(|a| a.iter().any(|v| v == r))).count();
        assert_eq!((count("assemblies"), count("dependencies")), (1, 1), "{r}: in exactly one assemblies and one dependencies list");
    }
    let complete: Vec<String> = assemblies_by_ecosystem(&d.cdx)
        .into_iter()
        .filter(|(_, aggs)| aggs.contains("complete"))
        .map(|(e, _)| e)
        .collect();
    let any_complete_record = recs.iter().any(|x| x["aggregate"] == "complete");
    for (label, doc) in [("spdx-2.3", &d.spdx23), ("spdx-3", &d.spdx3)] {
        match e1(doc) {
            Some(list) => {
                assert!(any_complete_record, "{label}: E1 present without a `complete` CycloneDX record");
                assert_eq!(list, complete, "{label}: E1 lists exactly the `assemblies: complete` ecosystems");
            }
            None => assert!(!any_complete_record, "{label}: E1 absent while CycloneDX has a `complete` record"),
        }
    }
}

fn pyproject(deps: &str) -> String {
    format!("[project]\nname = \"waybill-fixture-py\"\nversion = \"0.1.0\"\ndependencies = [{deps}]\n")
}

/// SC-002 (#1766): declarations only, no lockfile. A main module is not
/// evidence, and nothing besides it is resolved: pypi is `unknown`.
#[test]
fn s1677_pyproject_without_a_lockfile_is_not_complete() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), &[("pyproject.toml", &pyproject("\"waybill-fixture-a>=1\", \"waybill-fixture-b\""))]);
    let d = scan(t.path());
    assert_eq!(assemblies_by_ecosystem(&d.cdx)["pypi"], BTreeSet::from(["unknown".to_string()]));
    assert_eq!(e1(&d.spdx23), Some(vec![]));
    assert_eq!(doc_prop(&d.cdx, "waybill:graph-completeness-reason"), Some("transitive-edges-unresolvable: pypi"));
}

/// Edge case 1: a project with no declared dependencies is `complete`.
#[test]
fn s1677_pyproject_without_dependencies_is_complete() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), &[("pyproject.toml", &pyproject(""))]);
    // Full parity is not asserted: a document whose only component is the
    // root has a D1 (evidence identity) gap on main too, CycloneDX absent and
    // both SPDX formats present (checked on `281428cd`). E1 is the row this
    // spec moves.
    let d = scan_with_parity(t.path(), Some(&["E1"]));
    let recs = d.cdx["compositions"].as_array().unwrap();
    assert!(
        recs.iter().any(|r| r["aggregate"] == "complete"
            && r["assemblies"].as_array().is_some_and(|a| a.iter().any(|v| v == "pkg:pypi/waybill-fixture-py@0.1.0"))),
        "{recs:?}"
    );
    assert_eq!(e1(&d.spdx23), Some(vec!["pypi".to_string()]));
}

/// Edge case 2: one pin plus one declaration is `incomplete`.
#[test]
fn s1677_a_pin_and_a_declaration_are_incomplete() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), &[("requirements.txt", "waybill-fixture-a==1.0.0\nwaybill-fixture-b>=1\n")]);
    let d = scan(t.path());
    assert_eq!(assemblies_by_ecosystem(&d.cdx)["pypi"], BTreeSet::from(["incomplete".to_string()]));
    assert_eq!(doc_prop(&d.cdx, "waybill:graph-completeness-reason"), Some("transitive-edges-unresolvable: pypi"));
}

/// #1765: an hpack project's Hackage dependencies are covered (`unknown`:
/// declared, nothing resolved offline).
#[test]
fn s1677_hpack_dependencies_are_covered() {
    let t = tempfile::tempdir().unwrap();
    write(
        t.path(),
        &[(
            "package.yaml",
            "name: waybill-fixture-hs\nversion: 0.1.0\nlibrary:\n  source-dirs: src\n  dependencies:\n    - waybill-fixture-a\n    - waybill-fixture-b\n",
        )],
    );
    let d = scan(t.path());
    let hackage: Vec<&Value> = components(&d.cdx)
        .into_iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:hackage/waybill-fixture-")))
        .collect();
    assert!(hackage.len() >= 2, "CONTROL: the dependencies are components: {hackage:?}");
    assert_eq!(assemblies_by_ecosystem(&d.cdx)["hackage"], BTreeSet::from(["unknown".to_string()]));
    assert_eq!(doc_prop(&d.cdx, "waybill:graph-completeness-reason"), Some("transitive-edges-unresolvable: hackage"));
}

/// Control: a `Cargo.lock` project keeps today's records exactly.
#[test]
fn s1677_a_cargo_lockfile_is_unchanged() {
    let t = tempfile::tempdir().unwrap();
    write(
        t.path(),
        &[
            ("Cargo.toml", "[package]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nwaybill-fixture-a = \"1\"\n"),
            ("src/main.rs", "fn main() {}\n"),
            (
                "Cargo.lock",
                "version = 3\n\n[[package]]\nname = \"waybill-fixture-a\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"0000000000000000000000000000000000000000000000000000000000000000\"\n\n[[package]]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\ndependencies = [\n \"waybill-fixture-a\",\n]\n",
            ),
        ],
    );
    let d = scan(t.path());
    let both = serde_json::json!(["pkg:cargo/waybill-fixture-a@1.0.0", "pkg:cargo/waybill-fixture-rs@0.1.0"]);
    assert_eq!(
        d.cdx["compositions"],
        serde_json::json!([
            {"aggregate": "complete", "assemblies": both, "dependencies": both},
            {"aggregate": "incomplete_first_party_only", "assemblies": ["pkg:cargo/waybill-fixture-rs@0.1.0"]},
            {"aggregate": "complete", "dependencies": ["pkg:cargo/waybill-fixture-rs@0.1.0"]},
        ])
    );
    assert_eq!(e1(&d.spdx23), Some(vec!["cargo".to_string()]));
}

/// SC-001 (#1765): a Haskell project resolved through a Nix closure has every
/// non-root Hackage component in a composition. The closure is the
/// `closure_haskell_overlay` stub (a `.cabal` project; what is under test is
/// closure-resolved Hackage components, not the manifest format).
#[test]
fn s1677_closure_resolved_hackage_is_covered() {
    use common::nix_stub::NixStub;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/closure_haskell_overlay");
    let closure = std::fs::read_to_string(dir.join("closure.json")).unwrap();
    let packages = std::fs::read_to_string(dir.join("hackage-packages.nix")).unwrap();
    let s = NixStub { project: dir.join("project"), closure: &closure, package_set: Some((&packages, "{ }\n")), ..Default::default() }
        .scan(&["--nix-closure", "--no-deps-dev", "--no-clearly-defined"]);
    let d = Docs { cdx: s.cdx, spdx23: s.spdx23, spdx3: s.spdx3 };
    check(&d);
    let root = d.cdx["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default().to_string();
    let hackage: Vec<&Value> = components(&d.cdx)
        .into_iter()
        .filter(|c| c["bom-ref"] != root.as_str() && c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:hackage/")))
        .collect();
    assert!(!hackage.is_empty(), "CONTROL: the closure yields Hackage components");
    let by_eco = assemblies_by_ecosystem(&d.cdx);
    assert!(by_eco.contains_key("hackage"), "hackage is covered: {by_eco:?}");
    // A closure read gap withholds `complete` from every ecosystem (T006).
    let reason = doc_prop(&d.cdx, "waybill:graph-completeness-reason").unwrap_or_default();
    if reason.contains("closure-declarations-unconsulted") || reason.contains("closure-contents-unread") {
        for (eco, aggs) in &by_eco {
            assert!(!aggs.contains("complete"), "{eco}: `complete` despite a closure read gap ({reason})");
        }
    }
}

/// Edge case: with `--split`, each document's compositions cover exactly that
/// document's own non-root components.
#[test]
fn s1677_split_documents_cover_their_own_components() {
    let t = tempfile::tempdir().unwrap();
    write(
        t.path(),
        &[
            ("py/pyproject.toml", &pyproject("\"waybill-fixture-a>=1\"")),
            ("hs/package.yaml", "name: waybill-fixture-hs\nversion: 0.1.0\nlibrary:\n  dependencies:\n    - waybill-fixture-b\n"),
        ],
    );
    let out = tempfile::tempdir().unwrap();
    let o = Command::new(common::bin())
        .args(["--offline", "sbom", "scan", "--no-deep-hash", "--path"])
        .arg(t.path())
        .args(["--split", "--format", "cyclonedx-json", "--output-dir"])
        .arg(out.path())
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let mut docs = 0;
    for entry in std::fs::read_dir(out.path()).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().is_none_or(|e| e != "json") || p.file_name().is_some_and(|n| n == "split-manifest.json") {
            continue;
        }
        docs += 1;
        let cdx = read(p.clone());
        assert_eq!(common::cdx_schema::cdx_validation_errors(&cdx), Vec::<String>::new(), "{}", p.display());
        let root = cdx["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default().to_string();
        let own: BTreeSet<String> = components(&cdx)
            .into_iter()
            .filter_map(|c| c["bom-ref"].as_str().map(str::to_string))
            .filter(|r| *r != root)
            .collect();
        let mut listed: BTreeSet<String> = BTreeSet::new();
        for rec in cdx["compositions"].as_array().into_iter().flatten() {
            if rec["assemblies"].as_array().is_some_and(|a| a.iter().any(|v| v == root.as_str())) && rec["aggregate"] != "complete" && rec["aggregate"] != "unknown" && rec["aggregate"] != "incomplete" {
                continue; // the target record
            }
            listed.extend(rec["assemblies"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)));
        }
        listed.remove(&root);
        assert_eq!(listed, own, "{}: compositions cover exactly this document's components", p.display());
    }
    assert!(docs >= 2, "CONTROL: the split produced one document per project, saw {docs}");
}
