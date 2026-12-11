//! #1786 — a Haskell project's own package is `source`-tier, with or without
//! a lockfile, as Cargo, pip and npm main modules are. The tier says how a
//! version was established, and the project's own manifest establishes it.
//! Its declared dependencies keep their own tier.
//!
//! Before the fix, on `d1c1380e`, the Haskell main module was `design` unless
//! a `cabal.project.freeze` or `stack.yaml.lock` governed it, with no
//! `waybill:unresolved-reason` to explain it.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, body) in files {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
}

fn scan(root: &Path) -> Value {
    let out = tempfile::tempdir().unwrap();
    let f = |n: &str| out.path().join(n);
    let o = Command::new(common::bin())
        .args(["--offline", "sbom", "scan", "--no-deep-hash", "--path"])
        .arg(root)
        .args(["--root-name", "waybill-fixture-mono"])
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
    common::parity::assert_parity(out.path());
    serde_json::from_slice(&std::fs::read(f("waybill.cdx.json")).unwrap()).unwrap()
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

fn component<'a>(cdx: &'a Value, purl: &str) -> &'a Value {
    components(cdx).into_iter().find(|c| c["purl"] == purl).unwrap_or_else(|| panic!("{purl} not a component"))
}

const HS: &str = "pkg:hackage/waybill-fixture-hs@0.1.0.0";
const CABAL: &str = "cabal-version: 2.4\nname: waybill-fixture-hs\nversion: 0.1.0.0\n\
library\n  exposed-modules: Lib\n  build-depends: base, waybill-fixture-dep\n  default-language: Haskell2010\n";
const HPACK: &str = "name: waybill-fixture-hs\nversion: 0.1.0.0\ndependencies:\n- base\n- waybill-fixture-dep\nlibrary:\n  source-dirs: src\n";

/// The issue's shape: Haskell, pip and Cargo projects with no lockfile. All
/// three main modules are `source`.
#[test]
fn i1786_a_haskell_main_module_without_a_lock_is_source() {
    let t = tempfile::tempdir().unwrap();
    write(
        t.path(),
        &[
            ("hs/package.yaml", HPACK),
            ("py/pyproject.toml", "[project]\nname = \"waybill-fixture-py\"\nversion = \"0.1.0\"\n"),
            ("rs/Cargo.toml", "[package]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
            ("rs/src/lib.rs", ""),
        ],
    );
    let cdx = scan(t.path());
    for purl in [HS, "pkg:pypi/waybill-fixture-py@0.1.0", "pkg:cargo/waybill-fixture-rs@0.1.0"] {
        assert_eq!(prop(component(&cdx, purl), "waybill:sbom-tier"), Some("source"), "{purl}");
    }
}

/// Only the main module moves: a dependency it declares, with nothing to pin
/// it, is still an unresolved declaration.
#[test]
fn i1786_its_dependencies_keep_their_tier() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), &[("waybill-fixture-hs.cabal", CABAL)]);
    let cdx = scan(t.path());
    let hs = component(&cdx, HS);
    assert_eq!(prop(hs, "waybill:sbom-tier"), Some("source"), "{hs}");
    let dep = component(&cdx, "pkg:hackage/waybill-fixture-dep");
    assert_eq!(prop(dep, "waybill:sbom-tier"), Some("design"), "{dep}");
    assert!(prop(dep, "waybill:unresolved-reason").is_some(), "{dep}");
}

/// Control: a freeze file governing the project, which made the main module
/// `source` before the fix, still does, and pins the dependency.
#[test]
fn i1786_a_governed_main_module_is_unchanged() {
    let t = tempfile::tempdir().unwrap();
    write(
        t.path(),
        &[
            ("waybill-fixture-hs.cabal", CABAL),
            ("cabal.project.freeze", "constraints: any.waybill-fixture-dep ==1.2.3\n"),
        ],
    );
    let cdx = scan(t.path());
    assert_eq!(prop(component(&cdx, HS), "waybill:sbom-tier"), Some("source"));
    let dep = component(&cdx, "pkg:hackage/waybill-fixture-dep@1.2.3");
    assert_eq!(prop(dep, "waybill:sbom-tier"), Some("source"), "{dep}");
}
