//! Spec 2017 (#1924, #1907): under `--profile bsi-tr-03183`, a versionless
//! file's modification time as its version (marked by C350), and the TR's
//! executable, archive and structured properties. Trees built in code;
//! synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const PINNED: &str = "2026-01-01T00:00:00Z";

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// The three documents of one scan, as (CycloneDX, SPDX 2.3, SPDX 3).
fn scan(root: &Path, profile: bool) -> (Value, Value, Value) {
    common::pin_mtimes(root);
    let d = tempfile::tempdir().unwrap();
    let (c, s2, s3) = (d.path().join("o.cdx.json"), d.path().join("o.spdx.json"), d.path().join("o.spdx3.json"));
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json", "--output"])
        .arg(format!("cyclonedx-json={}", c.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", s2.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", s3.display()));
    if profile {
        cmd.args(["--profile", "bsi-tr-03183"]);
    }
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |p: &Path| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap();
    (read(&c), read(&s2), read(&s3))
}

fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(cdx, &mut out);
    out
}

fn named<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    components(cdx).into_iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no {name}"))
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

/// `(executable, archive, structured)`.
fn bsi(c: &Value) -> (Option<&str>, Option<&str>, Option<&str>) {
    (prop(c, "bsi:component:executable"), prop(c, "bsi:component:archive"), prop(c, "bsi:component:structured"))
}

/// FR-001, FR-003: a versionless binary takes its file's time, marked by
/// C350, in all three formats; without the profile, none of it.
fn a_versionless_file_takes_its_modification_time(shared: &Lib) {
    let t = &shared.t;
    let (cdx, spdx, spdx3) = &shared.docs;
    let lib = named(cdx, "libwaybill-fixture.so.1");
    assert_eq!(lib["version"], PINNED);
    assert_eq!(prop(lib, "waybill:version-derivation"), Some("file-mtime"));
    let p = spdx["packages"].as_array().unwrap().iter().find(|p| p["name"] == "libwaybill-fixture.so.1").unwrap();
    assert_eq!(p["versionInfo"], PINNED);
    let p3 = spdx3["@graph"].as_array().unwrap().iter().find(|e| e["name"] == "libwaybill-fixture.so.1" && e["type"] == "software_Package").unwrap();
    assert_eq!(p3["software_packageVersion"], PINNED);

    let (plain, _, _) = scan(t.path(), false);
    let lib = named(&plain, "libwaybill-fixture.so.1");
    assert!(lib.get("version").is_none(), "{lib}");
    assert!(prop(lib, "waybill:version-derivation").is_none());
    assert!(bsi(lib) == (None, None, None));
}

/// D2: a component with a version keeps it.
#[test]
fn a_component_with_a_version_keeps_it() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "package.json", br#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dep":"1.2.3"}}"#);
    put(
        t.path(),
        "package-lock.json",
        br#"{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dep":"1.2.3"}},"node_modules/waybill-fixture-dep":{"version":"1.2.3"}}}"#,
    );
    let (cdx, _, _) = scan(t.path(), true);
    let dep = named(&cdx, "waybill-fixture-dep");
    assert_eq!(dep["version"], "1.2.3");
    assert!(prop(dep, "waybill:version-derivation").is_none());
    // D5: a package takes its ecosystem's distribution form.
    assert_eq!(bsi(dep), (Some("non-executable"), Some("archive"), Some("structured")));
}

/// D3: an archive member's time is not kept, so it takes none.
#[test]
fn an_archive_member_takes_no_time() {
    use common::archives::{file, tar};
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "dist/waybill-fixture-bundle.tar", &tar(&[file("lib/libwaybill-fixture.so.1", &common::archives::elf())]));
    let (cdx, _, _) = scan(t.path(), true);
    let archive = named(&cdx, "waybill-fixture-bundle.tar");
    assert_eq!(archive["version"], PINNED);
    assert_eq!(bsi(archive), (Some("non-executable"), Some("archive"), Some("structured")));
    let member = named(&cdx, "libwaybill-fixture.so.1");
    assert!(member.get("version").is_none(), "{member}");
    assert!(prop(member, "waybill:version-derivation").is_none());
}

/// D5: a binary is unstructured unless a package record was read from it.
#[test]
fn a_binary_is_structured_only_with_an_embedded_record() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "bin/waybill-fixture-plain", &common::archives::elf());
    put(t.path(), "bin/waybill-fixture-audited", &common::cargo_auditable::elf(&[("waybill-fixture-audited", "0.1.0", "local"), ("waybill-fixture-crate", "1.0.0", "crates.io")]));
    let (cdx, _, _) = scan(t.path(), true);
    assert_eq!(bsi(named(&cdx, "waybill-fixture-plain")), (Some("executable"), Some("no archive"), Some("unstructured")));
    assert_eq!(bsi(named(&cdx, "waybill-fixture-audited")), (Some("executable"), Some("no archive"), Some("structured")));
}

/// D5: a file-tier file is executable only when it is interpreted code.
#[test]
fn a_file_is_executable_only_when_interpreted() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "tools/waybill-fixture-run", b"#!/bin/sh\necho hi\n");
    std::fs::set_permissions(t.path().join("tools/waybill-fixture-run"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let (cdx, _, spdx3) = scan(t.path(), true);
    let script = named(&cdx, "waybill-fixture-run");
    assert_eq!(bsi(script), (Some("executable"), Some("no archive"), Some("unstructured")));
    assert_eq!(script["version"], PINNED);
    // D4a: a file-tier `software_File` has no version property in SPDX 3;
    // D6: it carries the purposes itself.
    let f = spdx3["@graph"].as_array().unwrap().iter().find(|e| e["name"] == "waybill-fixture-run").unwrap();
    assert_eq!(f["type"], "software_File");
    assert!(f.get("software_packageVersion").is_none(), "{f}");
    assert_eq!(f["software_additionalPurpose"], serde_json::json!(["executable", "firmware"]));
}

/// D6: a binary's distribution file carries the purposes, with §8.2's comment.
fn spdx3_purposes_are_on_the_distribution_file(shared: &Lib) {
    let (_, _, spdx3) = &shared.docs;
    let graph = spdx3["@graph"].as_array().unwrap();
    let dist = graph.iter().find(|e| e["type"] == "software_File" && e["spdxId"].as_str().unwrap_or("").contains("/dist-")).unwrap();
    assert_eq!(dist["software_additionalPurpose"], serde_json::json!(["executable", "firmware"]));
    assert_eq!(dist["comment"], "software_additionalPurpose field is used to indicate the properties of BSI TR-03183-2");
}

/// A tree holding one versionless shared library, and its scan under the
/// profile.
struct Lib {
    t: tempfile::TempDir,
    docs: (Value, Value, Value),
}

/// Spec 2022: the checks reading that scan, each formerly its own test
/// running it, run against one scan; a failure names every check that
/// failed.
#[test]
fn the_versionless_library_scan_passes_every_check() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "lib/libwaybill-fixture.so.1", &common::archives::elf());
    let docs = scan(t.path(), true);
    common::checks::run(
        &Lib { t, docs },
        &[
            ("a_versionless_file_takes_its_modification_time", a_versionless_file_takes_its_modification_time),
            ("spdx3_purposes_are_on_the_distribution_file", spdx3_purposes_are_on_the_distribution_file),
        ],
    );
}

/// D5: the subject, a logical component, gets none.
#[test]
fn the_subject_gets_no_properties() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "Cargo.toml", b"[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    put(t.path(), "Cargo.lock", b"version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\n");
    let (cdx, _, _) = scan(t.path(), true);
    assert_eq!(cdx["metadata"]["component"]["purl"], "pkg:cargo/waybill-fixture-app@0.1.0");
    assert!(cdx["metadata"]["component"]["properties"].as_array().into_iter().flatten().all(|p| !p["name"].as_str().unwrap_or("").starts_with("bsi:")));
}

/// D2: a package with a version and a deployable file (a wheel the scan
/// identified) keeps its version.
#[test]
fn a_versioned_package_file_keeps_its_version() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "dist/waybill_fixture_py-1.0.0-py3-none-any.whl", &common::archives::zip(&[("waybill_fixture_py/__init__.py", b"")]));
    let (cdx, _, _) = scan(t.path(), true);
    let wheel = components(&cdx).into_iter().find(|c| c["purl"].as_str().unwrap_or("").starts_with("pkg:pypi/waybill-fixture-py")).unwrap_or_else(|| panic!("no wheel: {}", cdx["components"]));
    assert_eq!(wheel["version"], "1.0.0");
    assert!(prop(wheel, "waybill:version-derivation").is_none());
    assert!(prop(wheel, "bsi:component:filename").is_some(), "the wheel has a deployable file: {wheel}");
}
