//! #2086: every declaration of a Maven coordinate keeps its file, and a
//! module's own component keeps its own directory.
//!
//! The fixture (`tests/fixtures/maven_declaring_files/`) is a reactor of
//! three modules. `app` depends on `core` (through `${project.groupId}`, the
//! shape #2084 made common) and on an external `ext`; `app2` depends on both
//! with a literal group.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn scan() -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/maven_declaring_files");
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let cdx = out.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", cdx.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&std::fs::read(&cdx).unwrap()).unwrap()
}

fn component<'a>(cdx: &'a Value, purl: &str) -> &'a Value {
    let mut all = vec![&cdx["metadata"]["component"]];
    fn walk<'a>(cs: &'a Value, out: &mut Vec<&'a Value>) {
        for c in cs.as_array().into_iter().flatten() {
            out.push(c);
            walk(&c["components"], out);
        }
    }
    walk(&cdx["components"], &mut all);
    let found: Vec<&Value> = all.into_iter().filter(|c| c["purl"] == purl).collect();
    assert_eq!(found.len(), 1, "{purl}: {} components", found.len());
    found[0]
}

fn files(c: &Value) -> Vec<String> {
    c["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "waybill:source-files")
        .and_then(|p| p["value"].as_str())
        .map(|v| serde_json::from_str(v).unwrap())
        .unwrap_or_default()
}

/// The module's own directory survives its merge with the dependencies on
/// it, and each dependent's pom is cited.
fn a_module_keeps_its_directory_and_every_dependents_pom(cdx: &Value) {
    let core = component(cdx, "pkg:maven/org.waybill.fixture/waybill-fixture-core@2.0.0");
    let f = files(core);
    for want in ["waybill-fixture-core", "waybill-fixture-app/pom.xml", "waybill-fixture-app2/pom.xml"] {
        assert!(f.iter().any(|x| x == want), "core cites {f:?}, not {want}");
    }
}

/// A coordinate two modules declare cites both poms.
fn a_coordinate_declared_twice_cites_both_poms(cdx: &Value) {
    let ext = component(cdx, "pkg:maven/org.waybill.fixture.ext/waybill-fixture-ext@1.0.0");
    let f = files(ext);
    for want in ["waybill-fixture-app/pom.xml", "waybill-fixture-app2/pom.xml"] {
        assert!(f.iter().any(|x| x == want), "ext cites {f:?}, not {want}");
    }
}

/// Spec 1982 (#2095): `app` declares `ext` at test scope and `app2` at compile
/// scope. The merged scope is runtime, whichever pom is read first.
fn a_coordinate_declared_twice_takes_the_merged_scope(cdx: &Value) {
    let ext = component(cdx, "pkg:maven/org.waybill.fixture.ext/waybill-fixture-ext@1.0.0");
    assert!(ext["scope"].is_null(), "ext: {ext}");
    let lifecycle = ext["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "waybill:lifecycle-scope");
    assert!(lifecycle.is_none(), "ext: {ext}");
}

/// Spec 2022: the checks above, each formerly its own test running `scan()`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_shared_scan_passes_every_check() {
    let scan = scan();
    crate::common::checks::run(
        &scan,
        &[
            ("a_module_keeps_its_directory_and_every_dependents_pom", a_module_keeps_its_directory_and_every_dependents_pom),
            ("a_coordinate_declared_twice_cites_both_poms", a_coordinate_declared_twice_cites_both_poms),
            ("a_coordinate_declared_twice_takes_the_merged_scope", a_coordinate_declared_twice_takes_the_merged_scope),
        ],
    );
}
