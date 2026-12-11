//! Spec 1674 (#1709) — when the project compiler's output ships, its whole
//! boot-library set is in the document.
//!
//! Measured shape (`specs/1674-whole-boot-set/measurements/whole-set.md`): on
//! the three library targets the project GHC's output is in the runtime
//! closure, so every library it ships is installed, and none of the libraries
//! nothing reaches is linked by a shipped file. They are added as installed
//! components: CycloneDX `required` (no `scope`), SPDX 2.3 and SPDX 3 with no
//! build marker, and C203 `compiler-output-present`, which says the files ship
//! and linkage was not established.
//!
//! The fixture (`fixtures/nix_closure_whole_boot_set/closure.json`) is spec
//! 1672's closure plus the derivation that produces `aaa-ghc-9.10.3`, the
//! path every build names in `nativeBuildInputs`; the project and package
//! set are spec 1672's. The runtime listing decides whether that output
//! ships. Every scan checks `waybill sbom parity-check`.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::nix_stub::{NixStub, Scan};
use serde_json::Value;

const BOOT_CONFIG: &str = "self: super: {\n  base = null;\n  process = null;\n  Win32 = null;\n  stm = null;\n  os-string = null;\n  ghc-prim = null;\n}\n";
const C203: &str = "waybill:scope-classification-source";
const C218: &str = "waybill:boot-library-compiler";
const PRESENT: &str = "compiler-output-present";
const GHC_MEMBER: &str = "pkg:generic/ghc@9.10.3";
const CABAL: &str = "pkg:hackage/Cabal@3.12.1.0";
const SHIPPED: &[&str] = &["h-app", "h-lib", "h-dep", "h-twin-p"];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(fixtures().join(path)).unwrap()
}

fn listing(basenames: &[&str]) -> String {
    basenames.iter().map(|b| format!("/nix/store/{b}")).collect::<Vec<_>>().join("\n")
}

/// Scan `closure` (a fixture path) with the runtime listing `runtime`.
fn scan(closure: &str, runtime: &[&str]) -> (Scan, tempfile::TempDir) {
    let packages = read("nix_closure_bootstrap_only/hackage-packages.nix");
    let closure = read(closure);
    let out = tempfile::tempdir().unwrap();
    let argv = ["--no-deps-dev", "--no-clearly-defined", "--root-name", "waybill-fixture-root", "--nix-closure"];
    let scan = NixStub {
        project: fixtures().join("nix_closure_bootstrap_only/project"),
        closure: &closure,
        package_set: Some((&packages, BOOT_CONFIG)),
        runtime: Some(listing(runtime)),
        ..Default::default()
    }
    .scan_to(out.path(), "waybill", &argv);
    common::parity::assert_parity(out.path());
    (scan, out)
}

fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(cs: &'a [Value], out: &mut Vec<&'a Value>) {
        for c in cs {
            out.push(c);
            walk(c.get("components").and_then(Value::as_array).map(|v| v.as_slice()).unwrap_or(&[]), out);
        }
    }
    let mut out = Vec::new();
    walk(cdx.get("components").and_then(Value::as_array).map(|v| v.as_slice()).unwrap_or(&[]), &mut out);
    out
}

fn component<'a>(cdx: &'a Value, purl: &str) -> Option<&'a Value> {
    components(cdx).into_iter().find(|c| c.get("purl").and_then(Value::as_str) == Some(purl))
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

fn purls_where(cdx: &Value, f: impl Fn(&Value) -> bool) -> BTreeSet<String> {
    components(cdx)
        .into_iter()
        .filter(|c| f(c))
        .filter_map(|c| c.get("purl")?.as_str().map(str::to_string))
        .collect()
}

/// GHC 9.10.3's whole set as the committed tables list it: every library
/// with a dependency row, at the version the version table gives on Linux.
/// Read from the tables, not from anything waybill computes.
fn table_set_910() -> BTreeSet<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/scan_fs/package_db/nix/haskell_packages");
    let rows = |f: &str| -> Vec<Vec<String>> {
        std::fs::read_to_string(src.join(f))
            .unwrap()
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("ghc\t") && !l.is_empty())
            .map(|l| l.split('\t').map(str::to_string).collect())
            .collect()
    };
    let versions: std::collections::BTreeMap<String, String> = rows("ghc_boot_libraries.tsv")
        .into_iter()
        .filter(|r| r[0] == "9.10.3" && matches!(r[4].as_str(), "all" | "linux" | "unix"))
        .map(|r| (r[1].clone(), r[2].clone()))
        .collect();
    rows("ghc_boot_dependencies.tsv")
        .into_iter()
        .filter(|r| r[0] == "9.10.3")
        .filter_map(|r| versions.get(&r[1]).map(|v| format!("pkg:hackage/{}@{v}", r[1])))
        .collect()
}

/// SPDX 2.3 relationship types that put `purl` in a build or optional role.
fn spdx23_non_runtime(doc: &Value, purl: &str) -> Vec<String> {
    let id = doc["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| {
            p.get("externalRefs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .any(|r| r.get("referenceLocator").and_then(Value::as_str) == Some(purl))
        })
        .and_then(|p| p.get("SPDXID")?.as_str())
        .unwrap_or_else(|| panic!("{purl} is not an SPDX 2.3 package"))
        .to_string();
    doc["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["spdxElementId"].as_str() == Some(&id) || r["relatedSpdxElement"].as_str() == Some(&id))
        .map(|r| r["relationshipType"].as_str().unwrap().to_string())
        .filter(|t| t.starts_with("BUILD_") || t.starts_with("OPTIONAL_") || t.starts_with("DEV_") || t.starts_with("TEST_"))
        .collect()
}

/// SPDX 3 relationships to `purl` scoped other than runtime, or `usesTool`.
fn spdx3_non_runtime(doc: &Value, purl: &str) -> Vec<String> {
    let graph = doc["@graph"].as_array().unwrap();
    let iri = graph
        .iter()
        .find(|e| e.get("software_packageUrl").and_then(Value::as_str) == Some(purl))
        .and_then(|e| e.get("spdxId")?.as_str())
        .unwrap_or_else(|| panic!("{purl} is not an SPDX 3 package"));
    graph
        .iter()
        .filter(|e| e.get("to").and_then(Value::as_array).into_iter().flatten().any(|t| t.as_str() == Some(iri)))
        .filter_map(|e| {
            let ty = e.get("relationshipType")?.as_str()?;
            let scope = e.get("scope").and_then(Value::as_str);
            (ty == "usesTool" || scope.is_some_and(|s| s != "runtime")).then(|| format!("{ty}/{scope:?}"))
        })
        .collect()
}

#[test]
fn m1674_a_shipping_project_compiler_brings_its_whole_set() {
    let mut runtime = SHIPPED.to_vec();
    runtime.push("aaa-ghc-9.10.3");
    let (s, _out) = scan("nix_closure_whole_boot_set/closure.json", &runtime);
    // CONTROL: the compiler's member is in the document and ships.
    let ghc = component(&s.cdx, GHC_MEMBER).expect("CONTROL: the project compiler's member is a component");
    assert_eq!(ghc.get("scope"), None, "CONTROL: the compiler's output ships: {ghc}");
    assert_eq!(prop(ghc, C203).as_deref(), Some("runtime-closure"));

    // The whole set, read from the tables, is exactly the project compiler's
    // components.
    let want = table_set_910();
    assert!(want.len() > 30, "the 9.10.3 set: {}", want.len());
    let got = purls_where(&s.cdx, |c| prop(c, C218).as_deref() == Some("ghc-9.10.3"));
    assert_eq!(got, want, "missing {:?}, extra {:?}", want.difference(&got).collect::<Vec<_>>(), got.difference(&want).collect::<Vec<_>>());

    // Each library this spec added: installed, so runtime in every format,
    // with the low-confidence reason.
    let added = purls_where(&s.cdx, |c| prop(c, C203).as_deref() == Some(PRESENT));
    assert!(added.contains(CABAL), "{added:?}");
    assert!(added.is_subset(&want));
    for p in &added {
        let c = component(&s.cdx, p).unwrap();
        assert_eq!(c.get("scope"), None, "{p}: CycloneDX `required`");
        assert_eq!(prop(c, C218).as_deref(), Some("ghc-9.10.3"), "{p}");
        assert_eq!(spdx23_non_runtime(&s.spdx23, p), Vec::<String>::new(), "{p}: SPDX 2.3");
        assert_eq!(spdx3_non_runtime(&s.spdx3, p), Vec::<String>::new(), "{p}: SPDX 3");
    }
    // A library a present one reaches is spec 1655's, not this spec's.
    let base = purls_where(&s.cdx, |c| c.get("name").and_then(Value::as_str) == Some("base") && prop(c, C218).as_deref() == Some("ghc-9.10.3"));
    assert!(base.is_disjoint(&added), "CONTROL: base is declared, never added here");
    // The bootstrap compiler's set is not widened.
    assert!(purls_where(&s.cdx, |c| prop(c, C218).as_deref() == Some("ghc-binary-9.8.4")).is_disjoint(&added));
}

#[test]
fn m1674_a_compiler_outside_the_runtime_closure_adds_nothing() {
    let (s, _out) = scan("nix_closure_whole_boot_set/closure.json", SHIPPED);
    let ghc = component(&s.cdx, GHC_MEMBER).expect("CONTROL: the project compiler's member is a component");
    assert_eq!(ghc.get("scope").and_then(Value::as_str), Some("excluded"), "CONTROL: not shipped: {ghc}");
    assert!(purls_where(&s.cdx, |c| prop(c, C203).as_deref() == Some(PRESENT)).is_empty());
    assert!(component(&s.cdx, CABAL).is_none(), "nothing reaches Cabal, and the compiler does not ship");
}

/// Negative control: a closure with no compiler derivation, as spec 1672's,
/// gives the compiler's path no member, so nothing is selected even though
/// the runtime listing names the path. The components are those of the same
/// closure scanned without the path in the listing.
#[test]
fn m1674_a_closure_without_the_compiler_member_is_unchanged() {
    let mut runtime = SHIPPED.to_vec();
    runtime.push("aaa-ghc-9.10.3");
    let (with_path, _a) = scan("nix_closure_bootstrap_only/closure.json", &runtime);
    let (without, _b) = scan("nix_closure_bootstrap_only/closure.json", SHIPPED);
    assert!(component(&with_path.cdx, GHC_MEMBER).is_none(), "CONTROL: no compiler member");
    assert!(purls_where(&with_path.cdx, |c| prop(c, C203).as_deref() == Some(PRESENT)).is_empty());
    let all = |s: &Scan| purls_where(&s.cdx, |_| true);
    assert_eq!(all(&with_path), all(&without));
}
