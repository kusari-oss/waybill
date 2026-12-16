//! Spec 1966 (#1999, slice 3): what a symbol identification writes.
//!
//! US1: CycloneDX's identity entry concludes the component's package URL,
//! and its `binary-analysis` method states the observed evidence; symbol-only
//! evidence is 0.8; C283 leaves CycloneDX's properties (contract
//! `specs/1966-fingerprint-identity-output/contracts/output.md`).
//!
//! Binaries are built at test time from the pinned snapshot's own sets, so
//! the tests follow the data. File names are synthetic.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::installed_lib::{components, elf_shared_lib_with_dynsym, prop, scan_with, source_files, Docs};
use serde_json::Value;

fn snapshot_symbols() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/scan_fs/binary/identity/snapshot/symbols")
}

/// The set of `slug` whose library file is `file`.
fn set_of(slug: &str, file: &str) -> Vec<String> {
    let d: Value = serde_json::from_slice(&std::fs::read(snapshot_symbols().join(format!("{slug}.json"))).unwrap()).unwrap();
    let s = d["symbols"].as_array().unwrap().iter().find(|s| s["file"] == file).unwrap();
    s["defined"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// A shared library defining `symbols` in `.dynsym`, with `rodata`.
fn lib_with(rodata: &[u8], symbols: &[String]) -> Vec<u8> {
    elf_shared_lib_with_dynsym(rodata, &refs(symbols), &[])
}

fn lib(symbols: &[String]) -> Vec<u8> {
    lib_with(b"\0waybill-fixture\0", symbols)
}

fn tree(files: &[(&str, Vec<u8>)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    dir
}

fn scan(files: &[(&str, Vec<u8>)], extra: &[&str]) -> (tempfile::TempDir, Docs) {
    let dir = tree(files);
    let docs = scan_with("--path", dir.path(), extra);
    (dir, docs)
}

/// The one non-file component whose purl is `purl` (with any version) and
/// that lists a source file ending in `file`.
fn on_file<'a>(docs: &'a Docs, bare: &str, file: &str) -> &'a Value {
    let hits: Vec<&Value> = components(&docs.cdx)
        .into_iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| !p.contains("file-sha256=") && p.split(['@', '?']).next() == Some(bare)))
        .filter(|c| source_files(c).iter().any(|f| f.ends_with(file)))
        .collect();
    assert_eq!(hits.len(), 1, "{bare} on {file}: {hits:?}\n{}", docs.stderr);
    hits[0]
}

/// The component's purl identity entry.
fn identity(c: &Value) -> &Value {
    c["evidence"]["identity"].as_array().unwrap().iter().find(|e| e["field"] == "purl").unwrap()
}

/// `(technique, confidence)` of the identity entry's methods, in order.
fn methods(c: &Value) -> Vec<(String, f64)> {
    identity(c)["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["technique"].as_str().unwrap().to_string(), m["confidence"].as_f64().unwrap()))
        .collect()
}

fn binary_value(c: &Value) -> Option<&str> {
    identity(c)["methods"].as_array().unwrap().iter().find(|m| m["technique"] == "binary-analysis")?["value"].as_str()
}

/// An SPDX 2.3 package's waybill annotation value for `field`, by purl.
fn spdx23_annotation(doc: &Value, purl: &str, field: &str) -> Option<Value> {
    let p = doc["packages"].as_array()?.iter().find(|p| {
        p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceLocator"].as_str() == Some(purl))
    })?;
    p["annotations"].as_array()?.iter().find_map(|a| {
        let v: Value = serde_json::from_str(a["comment"].as_str()?).ok()?;
        (v["field"] == field).then(|| v["value"].clone())
    })
}

/// An SPDX 3 element's waybill annotation value for `field`, by purl.
fn spdx3_annotation(doc: &Value, purl: &str, field: &str) -> Option<Value> {
    let graph = doc["@graph"].as_array()?;
    let id = graph.iter().find(|e| e["software_packageUrl"].as_str() == Some(purl))?["spdxId"].as_str()?;
    graph.iter().filter(|e| e["type"] == "Annotation" && e["subject"].as_str() == Some(id)).find_map(|a| {
        let v: Value = serde_json::from_str(a["statement"].as_str()?).ok()?;
        (v["field"] == field).then(|| v["value"].clone())
    })
}

fn no_c283_property(docs: &Docs) {
    for c in components(&docs.cdx) {
        assert_eq!(prop(c, "waybill:fingerprint-symbols-matched"), None, "C283 left in CycloneDX: {}", c["purl"]);
    }
}

fn valid_cdx(docs: &Docs) {
    let errors = common::cdx_schema::cdx_validation_errors(&docs.cdx);
    assert!(errors.is_empty(), "CycloneDX 1.6: {errors:?}");
}

// ---------------------------------------------------------------------
// US1: a reader can see what the symbols concluded, and why
// ---------------------------------------------------------------------

/// Scenario 1: symbols only. The entry concludes the purl at 0.8, through a
/// `binary-analysis` method at 0.8 stating the set and the counts; SPDX
/// keeps C283 and its D1 annotation says 0.8.
#[test]
fn s1966_us1_symbols_only() {
    let (_d, docs) = scan(&[("lib/libwaybill-fixture-crypto.so", lib(&set_of("openssl", "libcrypto")))], &[]);
    let c = on_file(&docs, "pkg:generic/openssl", "libwaybill-fixture-crypto.so");
    assert_eq!(c["purl"], "pkg:generic/openssl");
    let e = identity(c);
    assert_eq!(e["concludedValue"], "pkg:generic/openssl");
    assert_eq!(e["confidence"].as_f64(), Some(0.8));
    assert_eq!(methods(c), [("binary-analysis".to_string(), 0.8)]);
    assert_eq!(binary_value(c), Some("defines 534 of the 534 symbols in the libcrypto set of pkg:generic/openssl"));
    no_c283_property(&docs);
    assert_eq!(spdx23_annotation(&docs.spdx23, "pkg:generic/openssl", "waybill:fingerprint-symbols-matched"), Some(Value::from("534/534")));
    assert_eq!(spdx3_annotation(&docs.spdx3, "pkg:generic/openssl", "waybill:fingerprint-symbols-matched"), Some(Value::from("534/534")));
    let d1 = spdx23_annotation(&docs.spdx23, "pkg:generic/openssl", "evidence.identity").unwrap();
    assert!(d1.to_string().contains("0.8") && !d1.to_string().contains("0.85"), "D1: {d1}");
    valid_cdx(&docs);
}

/// Scenario 2: a banner on the same file. One `binary-analysis` method, at
/// the banner's 0.85, carrying the symbols' value (one method per technique).
#[test]
fn s1966_us1_banner_keeps_its_confidence_and_gains_the_value() {
    let set = set_of("curl", "libcurl");
    let (_d, docs) = scan(&[("lib/libwaybill-fixture-cb.so", lib_with(b"\0libcurl/8.5.0\0", &set))], &[]);
    let c = on_file(&docs, "pkg:generic/curl", "libwaybill-fixture-cb.so");
    assert_eq!(c["purl"], "pkg:generic/curl@8.5.0");
    assert_eq!(identity(c)["concludedValue"], "pkg:generic/curl@8.5.0");
    assert_eq!(methods(c), [("binary-analysis".to_string(), 0.85)]);
    assert_eq!(binary_value(c), Some("defines 10 of the 10 symbols in the libcurl set of pkg:generic/curl"));
    no_c283_property(&docs);
    assert_eq!(spdx23_annotation(&docs.spdx23, "pkg:generic/curl@8.5.0", "waybill:fingerprint-symbols-matched"), Some(Value::from("10/10")));
    valid_cdx(&docs);
}

/// Scenario 3: joined to an installed-library record. The record's
/// `manifest-analysis` comes first; the symbols' `binary-analysis` at 0.8
/// names the library they concluded.
#[test]
fn s1966_us1_joined_record_names_the_library() {
    let pc = b"Version: 3.54.1\nLibs: -L${pcfiledir}/.. -lsqlite3\n".to_vec();
    let (_d, docs) = scan(&[
        ("lib/libsqlite3.so.0", lib(&set_of("sqlite", "libsqlite3"))),
        ("lib/pkgconfig/sqlite3.pc", pc),
    ], &[]);
    let c = on_file(&docs, "pkg:generic/sqlite3", "libsqlite3.so.0");
    assert_eq!(c["purl"], "pkg:generic/sqlite3@3.54.1");
    assert_eq!(identity(c)["concludedValue"], "pkg:generic/sqlite3@3.54.1");
    assert_eq!(methods(c), [("manifest-analysis".to_string(), 0.85), ("binary-analysis".to_string(), 0.8)]);
    assert_eq!(binary_value(c), Some("defines 10 of the 10 symbols in the libsqlite3 set of pkg:generic/sqlite"));
    no_c283_property(&docs);
    valid_cdx(&docs);
}

/// Scenario 4: two libraries in one file, each with its own value.
#[test]
fn s1966_us1_two_libraries_each_state_their_own() {
    let mut symbols = set_of("openssl", "libcrypto");
    symbols.extend(set_of("zlib", "libz"));
    symbols.sort();
    let (_d, docs) = scan(&[("lib/libwaybill-fixture-both.so", lib(&symbols))], &[]);
    let o = on_file(&docs, "pkg:generic/openssl", "libwaybill-fixture-both.so");
    let z = on_file(&docs, "pkg:generic/zlib", "libwaybill-fixture-both.so");
    assert_eq!(binary_value(o), Some("defines 534 of the 534 symbols in the libcrypto set of pkg:generic/openssl"));
    assert_eq!(binary_value(z), Some("defines 10 of the 10 symbols in the libz set of pkg:generic/zlib"));
    no_c283_property(&docs);
}

/// Validation and parity: the same scan as CycloneDX 1.7 validates, and
/// C283's three extractors agree (the CycloneDX one reads the method value).
#[test]
fn s1966_us1_cyclonedx_17_and_c283_parity() {
    let files = [("lib/libwaybill-fixture-z.so", lib(&set_of("zlib", "libz")))];
    let (_d, docs) = scan(&files, &["--cyclonedx-version", "1.7"]);
    assert_eq!(docs.cdx["specVersion"], "1.7");
    let errors = common::cdx_schema::cdx17_validation_errors(&docs.cdx);
    assert!(errors.is_empty(), "CycloneDX 1.7: {errors:?}");
    let row = common::installed_lib::row_all_formats(&docs, "C283");
    assert_eq!(row.into_iter().collect::<Vec<_>>(), ["\"10/10\"".to_string()]);
}
