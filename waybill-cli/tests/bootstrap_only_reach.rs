//! Spec 1672 (#1751) — a declared relation lands only on the target build its
//! source's own compiler compiled, so static linking does not pull in what
//! only a bootstrap build propagates.
//!
//! Measured shape (`specs/1672-bootstrap-edge-merge/measurements/os-string-builds.md`):
//! on nix-closure-moat and -shellcheck, `hashable-1.5.1.0` is built once per
//! GHC, and only the `ghc-binary-9.8.4` build propagates `os-string-2.0.10`,
//! which only that compiler built. Confirmed packages' declared edges to
//! `hashable` were lifted onto both builds, so the static-link set reached it. The fixture (`fixtures/nix_closure_bootstrap_only/`)
//! reproduces it with `waybill-fixture-twin` and `waybill-fixture-bonly`.
//! Every scan checks `waybill sbom parity-check`.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::path::{Path, PathBuf};

use common::nix_stub::{NixStub, Scan};
use serde_json::Value;

const BOOT_CONFIG: &str = "self: super: {\n  base = null;\n  process = null;\n  Win32 = null;\n  stm = null;\n  os-string = null;\n  ghc-prim = null;\n}\n";
const C203: &str = "waybill:scope-classification-source";
const BONLY: &str = "pkg:hackage/waybill-fixture-bonly@2.0.10";
const TWIN: &str = "pkg:hackage/waybill-fixture-twin@1.5.0";

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nix_closure_bootstrap_only")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(dir().join(name)).unwrap()
}

fn scan(flags: &[&str]) -> (Scan, tempfile::TempDir) {
    let packages = read("hackage-packages.nix");
    let closure = read("closure.json");
    let out = tempfile::tempdir().unwrap();
    let mut argv = vec!["--no-deps-dev", "--no-clearly-defined", "--root-name", "waybill-fixture-root"];
    argv.extend_from_slice(flags);
    let scan = NixStub {
        project: dir().join("project"),
        closure: &closure,
        package_set: Some((&packages, BOOT_CONFIG)),
        ..Default::default()
    }
    .scan_to(out.path(), "waybill", &argv);
    common::parity::assert_parity(out.path());
    (scan, out)
}

fn component<'a>(cdx: &'a Value, purl: &str) -> Option<&'a Value> {
    fn walk<'a>(cs: &'a [Value], purl: &str) -> Option<&'a Value> {
        cs.iter().find_map(|c| {
            if c.get("purl").and_then(Value::as_str) == Some(purl) {
                return Some(c);
            }
            walk(c.get("components").and_then(Value::as_array).map(|v| v.as_slice()).unwrap_or(&[]), purl)
        })
    }
    walk(cdx.get("components").and_then(Value::as_array).map(|v| v.as_slice()).unwrap_or(&[]), purl)
}

fn prop(c: &Value, name: &str) -> Option<String> {
    c.get("properties")?
        .as_array()?
        .iter()
        .find(|p| p.get("name").and_then(Value::as_str) == Some(name))?
        .get("value")?
        .as_str()
        .map(str::to_string)
}

fn spdx23_rels_into(doc: &Value, purl: &str) -> Vec<String> {
    let id = doc["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| {
            p.get("externalRefs").and_then(Value::as_array).into_iter().flatten().any(|r| r.get("referenceLocator").and_then(Value::as_str) == Some(purl))
        })
        .and_then(|p| p.get("SPDXID")?.as_str())
        .unwrap()
        .to_string();
    doc["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| {
            let t = r["relationshipType"].as_str().unwrap_or("");
            (t == "DEPENDS_ON" && r["relatedSpdxElement"].as_str() == Some(&id))
                || (t == "BUILD_DEPENDENCY_OF" && r["spdxElementId"].as_str() == Some(&id))
        })
        .map(|r| r["relationshipType"].as_str().unwrap().to_string())
        .collect()
}

fn cdx_depends_on(cdx: &Value, from: &str, to: &str) -> bool {
    cdx["dependencies"].as_array().unwrap().iter().any(|d| {
        d["ref"].as_str() == Some(from) && d["dependsOn"].as_array().into_iter().flatten().any(|t| t.as_str() == Some(to))
    })
}

#[test]
fn m1672_a_build_only_the_bootstrap_compiler_built_is_not_statically_linked() {
    let (s, _out) = scan(&["--nix-closure"]);
    let bonly = component(&s.cdx, BONLY).expect("CONTROL: the bootstrap-only member is in the document");
    // CONTROL: the shape under test exists, a twin reaching it.
    assert!(cdx_depends_on(&s.cdx, TWIN, BONLY), "CONTROL: no edge {TWIN} -> {BONLY}");
    assert_eq!(bonly.get("scope").and_then(Value::as_str), Some("excluded"), "{bonly}");
    // Decided by the walk: nothing the artifact links reaches it.
    assert_eq!(prop(bonly, C203).as_deref(), Some("reachability-walk"));
    let rels = spdx23_rels_into(&s.spdx23, BONLY);
    assert!(!rels.is_empty(), "CONTROL: no SPDX 2.3 edge into {BONLY}");
    assert!(rels.iter().all(|t| t == "BUILD_DEPENDENCY_OF"), "{rels:?}");
}

/// The twin's project build is linked, so it keeps its scope (milestone
/// 966's per-compiler edges stay).
#[test]
fn m1672_a_package_the_project_compiler_also_built_is_unchanged() {
    let (s, _out) = scan(&["--nix-closure"]);
    let twin = component(&s.cdx, TWIN).expect("twin present");
    assert_ne!(twin.get("scope").and_then(Value::as_str), Some("excluded"), "{twin}");
    assert!(cdx_depends_on(&s.cdx, TWIN, BONLY), "the bootstrap build's edge is kept");
}
