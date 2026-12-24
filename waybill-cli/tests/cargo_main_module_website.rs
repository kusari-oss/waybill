//! A cargo crate's crates.io website, carried by all three formats (parity
//! A9).
//!
//! #1748 gave a cargo main module a crates.io page unless its manifest ruled
//! publishing out. Spec 1971 (#2013) replaces that rule: a workspace crate gets
//! no crates.io page whatever `publish` says, because waybill cannot tell
//! offline whether it is published, and the page it would invent was a 404 for
//! 64 of caliptra-sw's 66 workspace crates and another project's crate for the
//! other 2. The cross-format check now runs on the crates.io dependency.

#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const APP: &str = "waybill-fixture-app";
const DEP: &str = "waybill-fixture-dep";

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A two-crate project, the dependency from crates.io; `package_extra` is
/// appended to `[package]`.
fn project(dir: &Path, package_extra: &str, workspace: &str) {
    write(
        &dir.join("Cargo.toml"),
        &format!(
            "[package]\nname = \"{APP}\"\nversion = \"0.1.0\"\n{package_extra}\n{workspace}\n\
             [dependencies]\n{DEP} = \"1\"\n"
        ),
    );
    write(
        &dir.join("Cargo.lock"),
        &format!(
            "version = 3\n\n[[package]]\nname = \"{APP}\"\nversion = \"0.1.0\"\n\
             dependencies = [\"{DEP}\"]\n\n\
             [[package]]\nname = \"{DEP}\"\nversion = \"1.0.0\"\n\
             source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
             checksum = \"3c2f6d0bf1d2e5a3c4b5a6978877665544332211ffeeddccbbaa998877665544\"\n"
        ),
    );
}

/// Scan in all three formats and assert parity. Returns, per format,
/// CycloneDX first, the website URLs of the main module and of the dependency.
fn websites(dir: &Path) -> [(Vec<String>, Vec<String>); 3] {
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
    assert_eq!(cdx["metadata"]["component"]["name"], APP, "the main module is the subject");
    let cdx_of = |c: &Value| -> Vec<String> {
        c["externalReferences"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["type"] == "website")
            .map(|r| r["url"].as_str().unwrap().to_string())
            .collect()
    };
    let dep = cdx["components"].as_array().unwrap().iter().find(|c| c["name"] == DEP).unwrap();
    let c = (cdx_of(&cdx["metadata"]["component"]), cdx_of(dep));

    let spdx = read("waybill.spdx.json");
    let s2_of = |name: &str| -> Vec<String> {
        spdx["packages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"] == name)
            .flat_map(|p| p["externalRefs"].as_array().cloned().unwrap_or_default())
            .filter(|r| r["referenceType"] == "website")
            .map(|r| r["referenceLocator"].as_str().unwrap().to_string())
            .collect()
    };
    let s2 = (s2_of(APP), s2_of(DEP));

    let spdx3 = read("waybill.spdx3.json");
    let s3_of = |name: &str| -> Vec<String> {
        spdx3["@graph"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["name"] == name)
            .filter_map(|e| e["software_homePage"].as_str().map(str::to_string))
            .collect()
    };
    let s3 = (s3_of(APP), s3_of(DEP));
    [c, s2, s3]
}

fn dep_page() -> Vec<String> {
    vec![format!("https://crates.io/crates/{DEP}/1.0.0")]
}

#[test]
fn crates_io_dependency_website_in_every_format() {
    let t = tempfile::tempdir().unwrap();
    project(t.path(), "", "");
    for (format, (app, dep)) in ["cdx", "spdx-2.3", "spdx-3"].iter().zip(websites(t.path())) {
        assert_eq!(dep, dep_page(), "{format}: the crates.io dependency keeps its page");
        assert!(app.is_empty(), "{format}: the main module has no crates.io page: {app:?}");
    }
}

/// Whatever `publish` says, the main module has no crates.io page.
#[test]
fn publish_does_not_decide_the_main_module_website() {
    for (extra, workspace) in [
        ("publish = false", ""),
        ("publish = []", ""),
        ("publish = [\"crates-io\"]", ""),
        ("publish.workspace = true", "[workspace]\n[workspace.package]\npublish = false\n"),
    ] {
        let t = tempfile::tempdir().unwrap();
        project(t.path(), extra, workspace);
        for (format, (app, dep)) in ["cdx", "spdx-2.3", "spdx-3"].iter().zip(websites(t.path())) {
            assert!(app.is_empty(), "{format} with {extra:?}: {app:?}");
            assert_eq!(dep, dep_page(), "{format} with {extra:?}");
        }
    }
}
