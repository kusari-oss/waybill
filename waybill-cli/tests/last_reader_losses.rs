//! Spec 2009: the last of #2156's readers say what they skip (#2180, #2181):
//! scala's lock entries and declared dependencies, cmake's unread files and
//! opkg's unnamed stanzas. Trees built in code, as `measurements/probe.py`
//! builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// Bytes no `read_to_string` accepts.
const BAD: &[u8] = b"waybill-fixture\n\xff\xfe\n";

fn put(root: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

/// A tree built by `build`, scanned `--offline` with a fresh `HOME`.
fn scanned(build: impl FnOnce(&Path)) -> Value {
    let t = tempfile::tempdir().unwrap();
    build(t.path());
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(t.path())
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap()
}

fn prop(cdx: &Value, name: &str) -> Option<String> {
    cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str().map(str::to_string)
}

/// The C255 entries, as (cataloger, reason, file).
fn c255(cdx: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = prop(cdx, "waybill:cataloger-failures") else { return Vec::new() };
    let v: Vec<Value> = serde_json::from_str(&raw).unwrap();
    let s = |f: &Value, k: &str| f[k].as_str().unwrap_or_default().to_string();
    v.iter().map(|f| (s(f, "cataloger"), s(f, "reason"), s(f, "file"))).collect()
}

/// The C341 items, as (reason, declaration, file).
fn c341(cdx: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = prop(cdx, "waybill:unnamed-declarations") else { return Vec::new() };
    let v: Vec<Value> = serde_json::from_str(&raw).unwrap();
    let s = |f: &Value, k: &str| f[k].as_str().unwrap_or_default().to_string();
    let mut out: Vec<_> = v.iter().map(|f| (s(f, "reason"), s(f, "declaration"), s(f, "file"))).collect();
    out.sort();
    out
}

fn c104(cdx: &Value) -> String {
    prop(cdx, "waybill:graph-completeness").unwrap()
}

fn purls(cdx: &Value) -> Vec<String> {
    cdx["components"].as_array().into_iter().flatten().filter_map(|c| c["purl"].as_str().map(str::to_string)).collect()
}

fn t3(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.to_string(), b.to_string(), c.to_string())
}

/// One C255 entry and nothing in C341, and not `complete`.
fn assert_lost(cdx: &Value, cataloger: &str, file: &str) {
    assert_eq!(c255(cdx), [t3(cataloger, "unreadable-entry", file)], "C255");
    assert!(c341(cdx).is_empty(), "{:?}", c341(cdx));
    assert_ne!(c104(cdx), "complete");
}

/// One C341 `name-not-a-purl` item for scala, counted in C105.
fn assert_unnamed(cdx: &Value, declaration: &str, file: &str) {
    assert!(c255(cdx).is_empty(), "{:?}", c255(cdx));
    assert_eq!(c341(cdx), [t3("name-not-a-purl", declaration, file)], "C341");
    assert!(prop(cdx, "waybill:graph-completeness-reason").unwrap().contains("declarations-unread: 1 scala"));
}

// ---------------------------------------------------------------- scala (#2180)

const APP: &str = "name := \"waybill-fixture-app\"\nversion := \"1.0.0\"\n";

fn sbt_lock(version: &str) -> String {
    serde_json::json!({"lockVersion": 1, "modules": [
        {"org": "org.waybill.fixture", "name": "waybill-fixture-lib_2.13", "version": version, "configurations": ["compile"]},
        {"org": "org.waybill.fixture", "name": "waybill-fixture-ok_2.13", "version": "1.0.0", "configurations": ["compile"]}
    ]})
    .to_string()
}

#[test]
fn s2009_scala_drops_and_records_a_lock_entry_with_no_purl() {
    let d = scanned(|t| {
        put(t, "build.sbt", format!("{APP}scalaVersion := \"2.13.12\"\n"));
        put(t, "build.sbt.lock", sbt_lock("1.0.0%ff"));
    });
    assert_unnamed(&d, "org.waybill.fixture:waybill-fixture-lib_2.13:1.0.0%ff", "build.sbt.lock");
    assert_eq!(purls(&d), ["pkg:maven/org.waybill.fixture/waybill-fixture-ok_2.13@1.0.0"], "no `unknown` component");
    // Control: the same lock with a good version gives both entries.
    let d = scanned(|t| {
        put(t, "build.sbt", format!("{APP}scalaVersion := \"2.13.12\"\n"));
        put(t, "build.sbt.lock", sbt_lock("1.0.0"));
    });
    assert!(c341(&d).is_empty());
    assert_eq!(purls(&d).len(), 2, "{:?}", purls(&d));
}

#[test]
fn s2009_scala_names_the_file_a_dependency_was_declared_in() {
    let deps = |g: &str| {
        format!(
            "object Dependencies {{\n  val a = \"{g}\" % \"waybill-fixture-a\" % \"1.0.0\"\n  val ok = \"org.waybill.fixture\" % \"waybill-fixture-ok\" % \"1.0.0\"\n}}\n"
        )
    };
    let d = scanned(|t| {
        put(t, "build.sbt", APP);
        put(t, "project/Dependencies.scala", deps("org.waybill%ff"));
    });
    assert_unnamed(&d, "org.waybill%ff:waybill-fixture-a:1.0.0", "project/Dependencies.scala");
    let d = scanned(|t| {
        put(
            t,
            "build.sbt",
            format!("{APP}libraryDependencies += \"org.waybill%ff\" % \"waybill-fixture-a\" % \"1.0.0\"\nlibraryDependencies += \"org.waybill.fixture\" % \"waybill-fixture-ok\" % \"1.0.0\"\n"),
        );
    });
    assert_unnamed(&d, "org.waybill%ff:waybill-fixture-a:1.0.0", "build.sbt");
}

// ---------------------------------------------------------------- cmake (#2181)

const TOP: &str = "cmake_minimum_required(VERSION 3.20)\nproject(waybill_fixture)\n";

#[test]
fn s2009_cmake_records_a_file_not_read() {
    // Read by the fetch pass (every walked file).
    let d = scanned(|t| {
        put(t, "CMakeLists.txt", format!("{TOP}add_subdirectory(sub)\n"));
        put(t, "sub/CMakeLists.txt", BAD);
    });
    assert_lost(&d, "cmake", "sub/CMakeLists.txt");
    // Read only by the package-search pass: `cmake/**/vendor/`, which the
    // walker skips.
    let d = scanned(|t| {
        put(t, "CMakeLists.txt", format!("{TOP}include(cmake/vendor/waybill-fixture.cmake)\n"));
        put(t, "cmake/vendor/waybill-fixture.cmake", BAD);
    });
    assert_lost(&d, "cmake", "cmake/vendor/waybill-fixture.cmake");
}

#[test]
fn s2009_cmake_records_a_file_that_ends_inside_a_command() {
    let d = scanned(|t| put(t, "CMakeLists.txt", format!("{TOP}find_package(WaybillFixtureA 1.0 REQUIRED)\nfind_package(WaybillFixtureB\n")));
    assert_lost(&d, "cmake", "CMakeLists.txt");
    let d = scanned(|t| put(t, "CMakeLists.txt", format!("{TOP}find_package(WaybillFixtureA 1.0 REQUIRED)\n")));
    assert!(c255(&d).is_empty(), "{:?}", c255(&d));
}

// ---------------------------------------------------------------- opkg (#2181)

const STATUS: &str = "var/lib/opkg/status";

fn stanza(package: Option<&str>) -> String {
    let p = package.map(|p| format!("Package: {p}\n")).unwrap_or_default();
    format!("{p}Version: 1.0.0\nArchitecture: all\nStatus: install ok installed\n\n")
}

#[test]
fn s2009_opkg_records_a_stanza_with_no_package_name() {
    for missing in [None, Some("")] {
        let d = scanned(|t| put(t, STATUS, format!("{}{}", stanza(Some("waybill-fixture-ok")), stanza(missing))));
        assert_lost(&d, "opkg", STATUS);
        assert_eq!(purls(&d).len(), 1, "{:?}", purls(&d));
    }
    let d = scanned(|t| put(t, STATUS, stanza(Some("waybill-fixture-ok"))));
    assert!(c255(&d).is_empty(), "{:?}", c255(&d));
    assert_eq!(c104(&d), "complete");
}
