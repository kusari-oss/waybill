//! Spec 1964 (#2000): a file-level component, named by its own file's hash
//! (`?file-sha256=`), says its identity came from `hash-comparison` at
//! confidence 1.0, as the file tier's components do. Components identified
//! from a file's contents keep their technique.
//!
//! The tree is built at test time with synthetic `waybill-fixture-*` names.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;

use common::archives::{file, gzip, tar};
use common::cdx_schema::{cdx17_validation_errors, cdx_validation_errors};
use common::installed_lib::{amdgpu_code_object, elf_shared_lib, macho_dylib, pe_dll_with_exports, scan_with, Docs};
use serde_json::{json, Value};

const P: &str = "opt/waybill-fixture";
const BANNER: &str = "pkg:generic/expat@2.7.5";

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// An `ar` archive. Copied from `tests/shipped_binaries_complete.rs`.
fn ar(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for (name, data) in members {
        let mut h = [b' '; 60];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[16..28].copy_from_slice(b"0           ");
        h[28..48].copy_from_slice(b"0     0     0       ");
        h[48..58].copy_from_slice(format!("{:<10}", data.len()).as_bytes());
        h[58..60].copy_from_slice(b"`\n");
        out.extend_from_slice(&h);
        out.extend_from_slice(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

/// One of each kind of file-level component, and the banner control.
fn tree(root: &Path) {
    put(root, &format!("{P}/lib/libwaybill-fixture-elf.so.1"), &elf_shared_lib(b"waybill-fixture-elf\0"));
    put(root, &format!("{P}/lib/libwaybill-fixture-mac.dylib"), &macho_dylib(&[], b"waybill-fixture-mac\0"));
    put(root, &format!("{P}/bin/waybill-fixture.dll"), &pe_dll_with_exports(&["waybill_fixture_fn"]));
    put(root, &format!("{P}/lib/waybill-fixture-k.co"), &amdgpu_code_object(0x43, 2));
    put(
        root,
        &format!("{P}/lib/libwaybill-fixture-static.a"),
        &ar(&[("/", b"\0\0\0\0"), ("waybill-fixture.o/", b"\x7fELF waybill-fixture static")]),
    );
    let member = elf_shared_lib(b"waybill-fixture-member\0");
    put(
        root,
        &format!("{P}/share/waybill-fixture-bundle.tar.gz"),
        &gzip(&tar(&[file("lib/libwaybill-fixture-member.so.1", &member)])),
    );
    // The control: expat's banner, the bytes `tests/version_string_boundary.rs`
    // uses, gives `pkg:generic/expat@2.7.5` by binary analysis.
    put(root, &format!("{P}/lib/libwaybill-fixture-bundle.so.1"), &elf_shared_lib(b"waybill-fixture-leading\0expat_2.7.5\0"));
}

fn scan(extra: &[&str]) -> (tempfile::TempDir, Docs) {
    let dir = tempfile::tempdir().unwrap();
    tree(dir.path());
    let docs = scan_with("--path", dir.path(), extra);
    (dir, docs)
}

fn walk<'a>(cs: &'a [Value], out: &mut Vec<&'a Value>) {
    for c in cs {
        out.push(c);
        if let Some(n) = c["components"].as_array() {
            walk(n, out);
        }
    }
}

fn cdx_components(cdx: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    walk(cdx["components"].as_array().unwrap(), &mut out);
    out
}

fn purl(c: &Value) -> &str {
    c["purl"].as_str().unwrap_or("")
}

fn is_file_level(p: &str) -> bool {
    p.contains("?file-sha256=")
}

fn hash_comparison() -> Value {
    json!([{"confidence": 1.0, "field": "purl", "methods": [{"technique": "hash-comparison", "confidence": 1.0}]}])
}

/// SPDX 2.3: every package's D1 value by package URL.
fn spdx23_d1(doc: &Value) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for p in doc["packages"].as_array().unwrap() {
        let Some(url) = p["externalRefs"]
            .as_array()
            .and_then(|r| r.iter().find(|r| r["referenceType"] == "purl"))
            .and_then(|r| r["referenceLocator"].as_str())
        else {
            continue;
        };
        for a in p["annotations"].as_array().into_iter().flatten() {
            let v: Value = serde_json::from_str(a["comment"].as_str().unwrap_or("")).unwrap_or(Value::Null);
            if v["field"] == "evidence.identity" {
                out.push((url.to_string(), v["value"].clone()));
            }
        }
    }
    out
}

/// SPDX 3: every package's D1 value by package URL.
fn spdx3_d1(doc: &Value) -> Vec<(String, Value)> {
    let g = doc["@graph"].as_array().unwrap();
    let url = |id: &str| {
        g.iter().find(|e| e["spdxId"] == id).and_then(|e| e["software_packageUrl"].as_str()).map(str::to_string)
    };
    g.iter()
        .filter(|e| e["type"] == "Annotation")
        .filter_map(|e| {
            let v: Value = serde_json::from_str(e["statement"].as_str()?).ok()?;
            if v["field"] != "evidence.identity" {
                return None;
            }
            Some((url(e["subject"].as_str()?)?, v["value"].clone()))
        })
        .collect()
}

/// US1: every file-level component, of every kind, is `hash-comparison` at
/// 1.0 in CycloneDX.
#[test]
fn s1964_file_level_components_are_hash_comparison() {
    let (_d, docs) = scan(&[]);
    let file_level: Vec<&Value> = cdx_components(&docs.cdx).into_iter().filter(|c| is_file_level(purl(c))).collect();
    let names: BTreeSet<&str> = file_level.iter().filter_map(|c| c["name"].as_str()).collect();
    for want in [
        "libwaybill-fixture-elf.so.1",
        "libwaybill-fixture-mac.dylib",
        "waybill-fixture.dll",
        "waybill-fixture-k.co",
        "libwaybill-fixture-static.a",
        "waybill-fixture-bundle.tar.gz",
        "libwaybill-fixture-member.so.1",
        "libwaybill-fixture-bundle.so.1",
    ] {
        assert!(names.contains(want), "CONTROL: {want} is a file-level component; got {names:?}\n{}", docs.stderr);
    }
    for c in &file_level {
        assert_eq!(c["evidence"]["identity"], hash_comparison(), "{}", purl(c));
    }
    assert!(cdx_validation_errors(&docs.cdx).is_empty(), "{:?}", cdx_validation_errors(&docs.cdx));
}

/// US1: in both SPDX formats the D1 annotation says `hash-match` at 1.0, the
/// SPDX name of the same technique.
#[test]
fn s1964_spdx_d1_is_hash_match() {
    let (_d, docs) = scan(&[]);
    for (format, d1) in [("SPDX 2.3", spdx23_d1(&docs.spdx23)), ("SPDX 3", spdx3_d1(&docs.spdx3))] {
        let file_level: Vec<_> = d1.iter().filter(|(u, _)| is_file_level(u)).collect();
        assert!(file_level.len() >= 8, "CONTROL: {format} has the file-level packages: {}", file_level.len());
        for (u, v) in file_level {
            assert_eq!(*v, json!({"confidence": 1.0, "technique": "hash-match"}), "{format} {u}");
        }
    }
}

/// US2: a component identified from a file's contents keeps its technique.
#[test]
fn s1964_contents_identified_components_keep_their_technique() {
    let (_d, docs) = scan(&[]);
    let c = cdx_components(&docs.cdx).into_iter().find(|c| purl(c) == BANNER);
    let c = c.unwrap_or_else(|| panic!("CONTROL: the banner gives {BANNER}\n{}", docs.stderr));
    let ident = &c["evidence"]["identity"][0];
    assert_eq!(ident["methods"][0]["technique"], "binary-analysis");
    assert_eq!(ident["confidence"], 0.85);
    let want = json!({"confidence": 0.85, "technique": "binary-analysis"});
    for (format, d1) in [("SPDX 2.3", spdx23_d1(&docs.spdx23)), ("SPDX 3", spdx3_d1(&docs.spdx3))] {
        let v = d1.iter().find(|(u, _)| u == BANNER).map(|(_, v)| v);
        assert_eq!(v, Some(&want), "{format}");
    }
}

/// US2: the file tier's components keep `hash-comparison` at 1.0 and have no
/// package URL. The file tier lists executable scripts, not plain text files.
#[cfg(unix)]
#[test]
fn s1964_file_tier_unchanged() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    tree(dir.path());
    let script = dir.path().join(P).join("bin/waybill-fixture-run");
    put(dir.path(), &format!("{P}/bin/waybill-fixture-run"), b"#!/bin/sh\necho waybill-fixture\n");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let docs = scan_with("--path", dir.path(), &[]);
    let c = cdx_components(&docs.cdx).into_iter().find(|c| c["name"] == "waybill-fixture-run");
    let c = c.unwrap_or_else(|| panic!("CONTROL: the script is a file-tier component\n{}", docs.stderr));
    let tier = c["properties"].as_array().unwrap().iter().find(|p| p["name"] == "waybill:component-tier");
    assert_eq!(tier.map(|p| &p["value"]), Some(&json!("file")));
    assert!(c.get("purl").is_none(), "{c}");
    let ident = &c["evidence"]["identity"][0];
    assert_eq!(ident["methods"][0]["technique"], "hash-comparison");
    assert_eq!(ident["confidence"], 1.0);
}

/// FR-001: CycloneDX 1.7 carries the same identity entries, and validates.
#[test]
fn s1964_cyclonedx_1_7_matches() {
    let (_d, v16) = scan(&[]);
    let (_e, v17) = scan(&["--cyclonedx-version", "1.7"]);
    let identities = |cdx: &Value| -> Vec<(String, Value)> {
        let mut v: Vec<_> = cdx_components(cdx)
            .into_iter()
            .map(|c| (purl(c).to_string(), c["evidence"]["identity"].clone()))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    };
    assert_eq!(identities(&v16.cdx), identities(&v17.cdx));
    assert!(identities(&v17.cdx).iter().any(|(p, i)| is_file_level(p) && *i == hash_comparison()));
    assert!(cdx17_validation_errors(&v17.cdx).is_empty(), "{:?}", cdx17_validation_errors(&v17.cdx));
}

/// Spec Edge Cases: an imported cataloger document carries no technique, so
/// an imported entry named by its file hash follows the same rule.
#[test]
fn s1964_imported_file_level_entry_follows_the_rule() {
    const IMPORTED: &str = "pkg:generic/waybill-fixture-imported?file-sha256=\
        0000000000000000000000000000000000000000000000000000000000000001";
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "waybill-fixture.txt", b"waybill-fixture\n");
    let doc = json!({
        "schema": "waybill-cataloger-document/v1", "waybill_version": "0.0.0",
        "cataloger": "waybill-fixture-importer", "status": "ran",
        "entries": [{"purl": IMPORTED, "name": "waybill-fixture-imported", "version": "",
                     "source_path": "waybill-fixture.txt", "sbom_tier": "analyzed"}],
    });
    let out = tempfile::tempdir().unwrap();
    let path = out.path().join("imported.json");
    std::fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    let docs = scan_with("--path", dir.path(), &["--import-catalogers", path.to_str().unwrap()]);
    let c = cdx_components(&docs.cdx).into_iter().find(|c| purl(c) == IMPORTED);
    let c = c.unwrap_or_else(|| panic!("CONTROL: the imported entry is a component\n{}", docs.stderr));
    assert_eq!(c["evidence"]["identity"], hash_comparison());
}
