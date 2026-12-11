//! A cargo main module's crates.io website: kept unless the manifest rules
//! publishing out, and carried by all three formats (parity A9).

#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const APP: &str = "waybill-fixture-app";

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A two-crate project; `package_extra` is appended to `[package]`.
fn project(dir: &Path, package_extra: &str, workspace: &str) {
    write(
        &dir.join("Cargo.toml"),
        &format!(
            "[package]\nname = \"{APP}\"\nversion = \"0.1.0\"\n{package_extra}\n{workspace}\n\
             [dependencies]\nwaybill-fixture-dep = \"1\"\n"
        ),
    );
    write(
        &dir.join("Cargo.lock"),
        &format!(
            "version = 3\n\n[[package]]\nname = \"{APP}\"\nversion = \"0.1.0\"\n\
             dependencies = [\"waybill-fixture-dep\"]\n\n\
             [[package]]\nname = \"waybill-fixture-dep\"\nversion = \"1.0.0\"\n"
        ),
    );
}

/// Scan in all three formats and assert parity. Returns the main module's
/// website URLs from each format, CycloneDX first.
fn websites(dir: &Path) -> [Vec<String>; 3] {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let f = |n: &str| out.path().join(n);
    let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(dir)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", f("waybill.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", f("waybill.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", f("waybill.spdx3.json").display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    common::parity::assert_parity(out.path());
    let read = |n: &str| -> Value { serde_json::from_slice(&std::fs::read(f(n)).unwrap()).unwrap() };

    let cdx = read("waybill.cdx.json");
    let subject = &cdx["metadata"]["component"];
    assert_eq!(subject["name"], APP, "the main module is the subject");
    let c: Vec<String> = subject["externalReferences"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["type"] == "website")
        .map(|r| r["url"].as_str().unwrap().to_string())
        .collect();

    let s2: Vec<String> = read("waybill.spdx.json")["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["name"] == APP)
        .flat_map(|p| p["externalRefs"].as_array().cloned().unwrap_or_default())
        .filter(|r| r["referenceType"] == "website")
        .map(|r| r["referenceLocator"].as_str().unwrap().to_string())
        .collect();

    let s3: Vec<String> = read("waybill.spdx3.json")["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["name"] == APP)
        .filter_map(|e| e["software_homePage"].as_str().map(str::to_string))
        .collect();
    [c, s2, s3]
}

#[test]
fn main_module_website_in_every_format() {
    let t = tempfile::tempdir().unwrap();
    project(t.path(), "", "");
    let url = format!("https://crates.io/crates/{APP}/0.1.0");
    for (format, got) in ["cdx", "spdx-2.3", "spdx-3"].iter().zip(websites(t.path())) {
        assert_eq!(got, vec![url.clone()], "{format}");
    }
}

#[test]
fn publish_ruled_out_drops_the_website() {
    for extra in ["publish = false", "publish = []"] {
        let t = tempfile::tempdir().unwrap();
        project(t.path(), extra, "");
        assert!(websites(t.path()).iter().all(Vec::is_empty), "{extra}");
    }
}

#[test]
fn inherited_publish_false_drops_the_website() {
    let t = tempfile::tempdir().unwrap();
    project(t.path(), "publish.workspace = true", "[workspace]\n[workspace.package]\npublish = false\n");
    assert!(websites(t.path()).iter().all(Vec::is_empty));
}

/// Negative control: a registry list names where it is published.
#[test]
fn publish_to_a_registry_keeps_the_website() {
    let t = tempfile::tempdir().unwrap();
    project(t.path(), "publish = [\"crates-io\"]", "");
    assert!(websites(t.path()).iter().all(|w| w.len() == 1));
}
