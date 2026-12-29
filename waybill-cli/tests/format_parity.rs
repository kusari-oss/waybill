//! Spec 2002: cross-format parity (#1653, #1854, #1984). Trees built in code,
//! as the spec's probe builds them. Synthetic names only.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::common;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn scan(root: &Path, extra: &[&str]) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let f = |n: &str| out.path().join(n);
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output").arg(format!("cyclonedx-json={}", f("o.cdx.json").display()))
        .arg("--output").arg(format!("spdx-2.3-json={}", f("o.spdx.json").display()))
        .arg("--output").arg(format!("spdx-3-json={}", f("o.spdx3.json").display()))
        .args(extra)
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |n: &str| -> Value { serde_json::from_slice(&std::fs::read(f(n)).unwrap()).unwrap() };
    Scan { cdx: read("o.cdx.json"), spdx2: read("o.spdx.json"), spdx3: read("o.spdx3.json") }
}

fn row(id: &str, s: &Scan) -> [BTreeSet<String>; 3] {
    let e = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == id).unwrap();
    [(e.cdx)(&s.cdx), (e.spdx23)(&s.spdx2), (e.spdx3)(&s.spdx3)]
}

const MATRICES: &str = "set(TEST_MATRICES\n  WaybillFixtureA/waybill-fixture-m1\n  waybill-fixture-m3\n)\nset(TEST_MD5HASH\n  aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  cccccccccccccccccccccccccccccccc\n)\nlist(LENGTH TEST_MATRICES len)\nmath(EXPR len1 \"${len} - 1\")\nforeach(i RANGE 0 ${len1})\n  list(GET TEST_MATRICES ${i} m)\n  list(GET TEST_MD5HASH ${i} md5)\n  file(DOWNLOAD https://example.invalid/MM/${m}.tar.gz ${CMAKE_MATRICES_DIR}/m.tar.gz STATUS DL)\n  file(MD5 ${CMAKE_MATRICES_DIR}/m.tar.gz hash)\nendforeach()\n";

fn cmake_tree(t: &Path) {
    put(t, "CMakeLists.txt", "cmake_minimum_required(VERSION 3.25)\nproject(waybill_fixture_app)\ninclude(FetchContent)\ninclude(cmake/ClientMatrices.cmake)\nFetchContent_Declare(waybill-fixture-fetched URL https://example.invalid/waybill-fixture-fetched-1.0.tar.gz)\nadd_subdirectory(sub)\n");
    put(t, "sub/CMakeLists.txt", "if(NOT TARGET waybill-fixture-dep)\nFetchContent_Declare(waybill-fixture-dep GIT_REPOSITORY https://github.com/waybill-org/waybill-fixture-dep.git GIT_TAG v9.0)\nendif()\n");
    put(t, "cmake/ClientMatrices.cmake", MATRICES);
}

/// US1 (#1653, #1854): a declared dataset is counted in SPDX 3, so the
/// identity rows agree in all three formats, datasets included.
fn datasets_are_counted_in_spdx3(s: &Scan) {
    for id in ["A1", "A2", "A6"] {
        let [cdx, spdx2, spdx3] = row(id, s);
        assert_eq!(cdx, spdx2, "{id}");
        assert_eq!(cdx, spdx3, "{id}");
    }
    let [a1, _, _] = row("A1", s);
    assert!(a1.iter().any(|p| p.contains("waybill-fixture-m1")), "the dataset is not in A1: {a1:?}");
}

/// US2 (#1854): a guarded fetch is an optional dependency. It is a
/// non-runtime edge (B2) in all three formats, and in no format a runtime one.
fn an_optional_edge_is_b2_everywhere(s: &Scan) {
    let [b1c, b1s2, b1s3] = row("B1", s);
    assert_eq!(b1c, b1s2, "B1");
    assert_eq!(b1c, b1s3, "B1");
    let [b2c, b2s2, b2s3] = row("B2", s);
    assert!(b2c.iter().any(|e| e.contains("waybill-fixture-dep")), "{b2c:?}");
    assert_eq!(b2c, b2s2, "B2");
    assert_eq!(b2c, b2s3, "B2");
}

/// Spec 2022: the checks above, each formerly its own test scanning the CMake tree,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_cmake_tree_scan_passes_every_check() {
    let dir = tempfile::tempdir().unwrap();
    cmake_tree(dir.path());
    let s = scan(dir.path(), &[]);
    crate::common::checks::run(
        &s,
        &[
            ("datasets_are_counted_in_spdx3", datasets_are_counted_in_spdx3),
            ("an_optional_edge_is_b2_everywhere", an_optional_edge_is_b2_everywhere),
        ],
    );
}

/// US3 (#1984): a supplement service's endpoints and description reach SPDX
/// 3, as they reach SPDX 2.3: the endpoints as `waybill:service-endpoints`,
/// the description in SPDX 3's native `description` and not again as
/// `waybill:description` (Principle V).
#[test]
fn a_supplement_service_keeps_its_endpoints_and_description_in_spdx3() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "Cargo.toml", "[package]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    let supp = dir.path().join("supplement.cdx.json");
    std::fs::write(
        &supp,
        r#"{"bomFormat":"CycloneDX","specVersion":"1.6","services":[{"bom-ref":"waybill-fixture-svc","name":"waybill-fixture-service","description":"a fixture service","endpoints":["https://a.waybill-fixture.invalid","https://b.waybill-fixture.invalid"]}]}"#,
    )
    .unwrap();
    let s = scan(dir.path(), &["--supplement-cdx", supp.to_str().unwrap()]);
    let spdx2 = serde_json::to_string(&s.spdx2).unwrap();
    for key in ["waybill:service-endpoints", "waybill:description"] {
        assert!(spdx2.contains(key), "SPDX 2.3 lacks {key}");
    }
    let graph = s.spdx3["@graph"].as_array().unwrap();
    let statements: Vec<Value> = graph
        .iter()
        .filter(|e| e["type"] == "Annotation")
        .filter_map(|e| serde_json::from_str::<Value>(e["statement"].as_str()?).ok())
        .collect();
    let value = |f: &str| statements.iter().find(|s| s["field"] == f).map(|s| s["value"].clone());
    assert_eq!(value("waybill:service-endpoints"), Some(serde_json::json!(["https://a.waybill-fixture.invalid", "https://b.waybill-fixture.invalid"])));
    assert_eq!(value("waybill:description"), None, "SPDX 3 repeats its native description");
    let service = graph.iter().find(|e| e["name"] == "waybill-fixture-service").unwrap();
    assert_eq!(service["description"], "a fixture service");
}
