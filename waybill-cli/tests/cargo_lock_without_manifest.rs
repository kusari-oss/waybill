//! #1778 — a `Cargo.lock` with no `Cargo.toml` beside it. Nix builds of Rust
//! tools vendor one next to a `default.nix` (`rustPlatform.buildRustPackage
//! { cargoLock.lockFile = ./Cargo.lock; }`) while the source comes from
//! elsewhere.
//!
//! The lock's sourceless (path) members that no other member depends on are
//! that lockfile's roots: the crates the lock was generated for. They become
//! main modules, as a manifest would have made them, and carry C248
//! `waybill:membership-source = cargo-lock-without-manifest`, so the document
//! says why they are first-party.
//!
//! Before the fix, on `39e83431`:
//! - with `--root-name`, the lock's tree was unreachable from the root with no
//!   orphan reason;
//! - without it, the scan-root project (which declares no dependencies)
//!   absorbed the tree through the root-edge fallback.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

const C248: &str = "waybill:membership-source";
const LOCK_ONLY: &str = "cargo-lock-without-manifest";

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, body) in files {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
}

const APP_TOML: &str = "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const APP_LOCK: &str = "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\n";
const HELPER_LOCK: &str = "version = 3

[[package]]
name = \"waybill-fixture-helper\"
version = \"0.1.0\"
dependencies = [
 \"waybill-fixture-lib\",
]

[[package]]
name = \"waybill-fixture-leaf\"
version = \"1.2.3\"
source = \"registry+https://github.com/rust-lang/crates.io-index\"
checksum = \"0000000000000000000000000000000000000000000000000000000000000000\"

[[package]]
name = \"waybill-fixture-lib\"
version = \"0.1.0\"
dependencies = [
 \"waybill-fixture-leaf\",
]
";

/// #1778's tree: a project at the scan root, and a manifest-less lock under
/// `tools/helper`.
fn issue_tree(root: &Path) {
    write(
        root,
        &[
            ("Cargo.toml", APP_TOML),
            ("src/main.rs", "fn main() {}\n"),
            ("Cargo.lock", APP_LOCK),
            ("tools/helper/Cargo.lock", HELPER_LOCK),
        ],
    );
}

struct Scan {
    cdx: Value,
}

fn scan(root: &Path, root_name: Option<&str>) -> Scan {
    scan_parity(root, root_name, None)
}

/// `rows`: `None` asserts full parity; `Some` only those catalog rows.
fn scan_parity(root: &Path, root_name: Option<&str>, rows: Option<&[&str]>) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let f = |n: &str| out.path().join(n);
    let mut cmd = Command::new(common::bin());
    cmd.args(["--offline", "sbom", "scan", "--no-deep-hash", "--path"]).arg(root);
    if let Some(n) = root_name {
        cmd.args(["--root-name", n]);
    }
    let o = cmd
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
    let cdx: Value = serde_json::from_slice(&std::fs::read(f("waybill.cdx.json")).unwrap()).unwrap();
    Scan { cdx }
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

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn doc_prop<'a>(cdx: &'a Value, name: &str) -> Option<&'a str> {
    prop(&cdx["metadata"], name)
}

/// `(from purl, to purl)`, with the root spelled by its PURL.
fn edges(cdx: &Value) -> BTreeSet<(String, String)> {
    let root = &cdx["metadata"]["component"];
    let mut purl: std::collections::BTreeMap<String, String> = components(cdx)
        .into_iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?.to_string(), c["purl"].as_str()?.to_string())))
        .collect();
    purl.insert(root["bom-ref"].as_str().unwrap().to_string(), root["purl"].as_str().unwrap_or("?").to_string());
    let mut out = BTreeSet::new();
    for e in cdx["dependencies"].as_array().into_iter().flatten() {
        for t in e["dependsOn"].as_array().into_iter().flatten() {
            out.insert((purl[e["ref"].as_str().unwrap()].clone(), purl[t.as_str().unwrap()].clone()));
        }
    }
    out
}

fn component<'a>(cdx: &'a Value, purl: &str) -> &'a Value {
    components(cdx).into_iter().find(|c| c["purl"] == purl).unwrap_or_else(|| panic!("{purl} not a component"))
}

fn e(a: &str, b: &str) -> (String, String) {
    (a.to_string(), b.to_string())
}

const APP: &str = "pkg:cargo/waybill-fixture-app@0.1.0";
const HELPER: &str = "pkg:cargo/waybill-fixture-helper@0.1.0";
const LIB: &str = "pkg:cargo/waybill-fixture-lib@0.1.0";
const LEAF: &str = "pkg:cargo/waybill-fixture-leaf@1.2.3";

/// #1778 shape 1: with `--root-name`, the lock's root is anchored to the
/// document root like a manifest's main module, so its tree is reachable.
#[test]
fn i1778_with_a_root_name_the_lock_root_is_anchored() {
    let t = tempfile::tempdir().unwrap();
    issue_tree(t.path());
    let s = scan(t.path(), Some("waybill-fixture-mono"));
    let mono = s.cdx["metadata"]["component"]["purl"].as_str().unwrap().to_string();
    let got = edges(&s.cdx);
    for want in [e(&mono, APP), e(&mono, HELPER), e(HELPER, LIB), e(LIB, LEAF)] {
        assert!(got.contains(&want), "missing {want:?} in {got:?}");
    }
    assert_eq!(doc_prop(&s.cdx, "waybill:graph-completeness"), Some("complete"), "{got:?}");
    assert_eq!(prop(component(&s.cdx, HELPER), C248), Some(LOCK_ONLY));
}

/// #1778 shape 2: without `--root-name`, the lock root is a main module, so
/// it behaves as the manifest control does (a workspace peer of the selected
/// root) and says why it is first-party.
#[test]
fn i1778_without_a_root_name_the_lock_root_is_a_main_module() {
    let t = tempfile::tempdir().unwrap();
    issue_tree(t.path());
    let s = scan(t.path(), None);
    let helper = component(&s.cdx, HELPER);
    assert_eq!(prop(helper, "waybill:component-role"), Some("main-module"), "{helper}");
    assert_eq!(prop(helper, C248), Some(LOCK_ONLY));
    let got = edges(&s.cdx);
    for want in [e(HELPER, LIB), e(LIB, LEAF)] {
        assert!(got.contains(&want), "missing {want:?} in {got:?}");
    }
}

/// Only the lock's tops are its roots: a sourceless member another member
/// depends on (`lib`, a path dependency) is not a main module, and neither is
/// a registry crate.
#[test]
fn i1778_only_tops_are_roots() {
    let t = tempfile::tempdir().unwrap();
    issue_tree(t.path());
    let s = scan(t.path(), Some("waybill-fixture-mono"));
    for purl in [LIB, LEAF] {
        let c = component(&s.cdx, purl);
        assert_eq!(prop(c, C248), None, "{purl}");
        assert_eq!(prop(c, "waybill:demoted-from-main-module"), None, "{purl}");
    }
}

/// A manifest-less lock alone: its root is the document's root.
#[test]
fn i1778_a_lock_alone_has_its_root() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), &[("Cargo.lock", HELPER_LOCK)]);
    let s = scan(t.path(), None);
    assert_eq!(s.cdx["metadata"]["component"]["purl"], HELPER);
    assert_eq!(doc_prop(&s.cdx, "waybill:graph-completeness"), Some("complete"));
    let got = edges(&s.cdx);
    for want in [e(HELPER, LIB), e(LIB, LEAF)] {
        assert!(got.contains(&want), "missing {want:?} in {got:?}");
    }
}

/// Control: a lock with its manifest beside it carries no C248, and its main
/// module comes from the manifest exactly as before.
#[test]
fn i1778_a_lock_with_its_manifest_is_unchanged() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), &[("Cargo.toml", APP_TOML), ("src/main.rs", "fn main() {}\n"), ("Cargo.lock", APP_LOCK)]);
    // Parity is not asserted on this one. A root-only document trips #1775's
    // D1 extractor gap (the CycloneDX side never reads the root), on main as
    // well, and C248, the row this change touches, is absent from all three
    // formats here, which the parity check reports as `not-checked`. Its
    // absence is asserted below.
    let s = scan_parity(t.path(), None, Some(&[]));
    assert_eq!(s.cdx["metadata"]["component"]["purl"], APP);
    // The project's own crate is the root, so check it as well as the
    // components: a lock with its manifest has no lock-only roots.
    for c in components(&s.cdx).into_iter().chain(std::iter::once(&s.cdx["metadata"]["component"])) {
        assert_eq!(prop(c, C248), None, "{c}");
    }
    assert!(components(&s.cdx).is_empty(), "the project alone: {:?}", components(&s.cdx));
}
