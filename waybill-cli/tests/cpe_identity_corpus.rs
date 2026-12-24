//! Spec 1967 (#1667): CPE mappings in the identity corpus.
//!
//! US1: a `pkg:generic` component's CPE follows what it was identified as,
//! its own name or the one library that lists its name. US2: the CPE pairs
//! are the identity corpus's `cpe/`, layered like its other directories
//! (`specs/1967-cpe-identity-corpus/contracts/cpe-data.md`).
//!
//! Records are pkg-config files written at test time; the one binary is
//! built from the pinned snapshot's own symbol set. File names are synthetic
//! where the library's own name is not what is under test.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;

use common::installed_lib::{cdx_doc_field, components, elf_shared_lib_with_dynsym, prop, scan_with, spdx_doc_field, Docs};
use serde_json::{json, Value};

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

/// A pkg-config file stating `version`.
fn pc(version: &str) -> Vec<u8> {
    format!("Version: {version}\n").into_bytes()
}

/// The one component whose purl is exactly `purl`.
fn comp<'a>(docs: &'a Docs, purl: &str) -> &'a Value {
    let hits: Vec<&Value> = components(&docs.cdx).into_iter().filter(|c| c["purl"] == purl).collect();
    assert_eq!(hits.len(), 1, "{purl}: {hits:?}\n{}", docs.stderr);
    hits[0]
}

fn cpe(c: &Value) -> Option<&str> {
    c["cpe"].as_str()
}

/// CycloneDX `waybill:cpe-candidates`, parsed.
fn candidates(c: &Value) -> Vec<String> {
    prop(c, "waybill:cpe-candidates").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

/// SPDX 2.3 `cpe23Type` locators of the package named `name` at `version`.
fn spdx23_cpes(docs: &Docs, name: &str, version: &str) -> Vec<String> {
    docs.spdx23["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["name"] == name && p["versionInfo"] == version)
        .flat_map(|p| p["externalRefs"].as_array().cloned().unwrap_or_default())
        .filter(|r| r["referenceType"] == "cpe23Type")
        .filter_map(|r| r["referenceLocator"].as_str().map(str::to_string))
        .collect()
}

/// SPDX 3 `cpe23` identifiers of the package named `name` at `version`.
fn spdx3_cpes(docs: &Docs, name: &str, version: &str) -> Vec<String> {
    docs.spdx3["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "software_Package" && e["name"] == name && e["software_packageVersion"] == version)
        .flat_map(|e| e["externalIdentifier"].as_array().cloned().unwrap_or_default())
        .filter(|id| id["externalIdentifierType"] == "cpe23")
        .filter_map(|id| id["identifier"].as_str().map(str::to_string))
        .collect()
}

fn full(vendor_product: &str, version: &str) -> String {
    format!("cpe:2.3:a:{vendor_product}:{version}:*:*:*:*:*:*:*")
}

// --- US1 -------------------------------------------------------------------

/// Scenario 1: a record under another of the library's names gets the
/// library's CPE, keeping its own name and package URL.
#[test]
fn us1_a_pc_record_under_another_name() {
    let (_d, docs) = scan(&[("lib/pkgconfig/sqlite3.pc", pc("3.54.1"))], &[]);
    let c = comp(&docs, "pkg:generic/sqlite3@3.54.1");
    assert_eq!(c["name"], "sqlite3");
    assert_eq!(cpe(c), Some(full("sqlite:sqlite", "3.54.1").as_str()));
}

/// Scenario 2: a record a symbol match joined (spec 1965) gets the CPE of
/// the library the symbols concluded, which is the one library that lists
/// the record's name (research R2).
#[test]
fn us1_a_joined_record_takes_its_librarys_cpe() {
    let set: Value = serde_json::from_slice(
        &std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/scan_fs/binary/identity/snapshot/symbols/sqlite.json"))
            .unwrap(),
    )
    .unwrap();
    let defined: Vec<String> = set["symbols"].as_array().unwrap().iter().find(|s| s["file"] == "libsqlite3").unwrap()["defined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect();
    let refs: Vec<&str> = defined.iter().map(String::as_str).collect();
    let lib = elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &refs, &[]);
    let pc = b"Version: 3.54.1\nLibs: -L${pcfiledir}/.. -lsqlite3\n".to_vec();
    let (_d, docs) = scan(&[("lib/libsqlite3.so.0", lib), ("lib/pkgconfig/sqlite3.pc", pc)], &[]);
    let c = comp(&docs, "pkg:generic/sqlite3@3.54.1");
    let joined = c["evidence"]["identity"][0]["methods"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["value"].as_str().is_some_and(|v| v.ends_with("set of pkg:generic/sqlite")));
    assert!(joined, "the record was not joined: {c}");
    assert_eq!(cpe(c), Some(full("sqlite:sqlite", "3.54.1").as_str()));
}

/// A name with no symbol evidence, listed by one library.
#[test]
fn us1_a_unique_name_without_symbols() {
    let (_d, docs) = scan(&[("lib/pkgconfig/libpcre2-16.pc", pc("10.49"))], &[]);
    assert_eq!(cpe(comp(&docs, "pkg:generic/libpcre2-16@10.49")), Some(full("pcre:pcre2", "10.49").as_str()));
}

/// Scenario 3: a name two libraries list (OpenSSL's and LibreSSL's
/// `libcrypto`) gets none; CONTROL: the library's own name does.
#[test]
fn us1_a_shared_name_gets_none() {
    let (_d, docs) = scan(
        &[("a/lib/pkgconfig/libcrypto.pc", pc("3.5.10")), ("b/lib/pkgconfig/openssl.pc", pc("3.5.10"))],
        &[],
    );
    assert_eq!(cpe(comp(&docs, "pkg:generic/libcrypto@3.5.10")), None);
    assert_eq!(cpe(comp(&docs, "pkg:generic/openssl@3.5.10")), Some(full("openssl:openssl", "3.5.10").as_str()));
}

#[test]
fn us1_an_unknown_name_gets_none() {
    let (_d, docs) = scan(&[("lib/pkgconfig/waybill-fixture-unknown.pc", pc("1.0.0"))], &[]);
    assert_eq!(cpe(comp(&docs, "pkg:generic/waybill-fixture-unknown@1.0.0")), None);
}

/// Scenario 4: a slug with a row keeps exactly its pairs.
#[test]
fn us1_a_slug_with_a_row_is_unchanged() {
    let (_d, docs) = scan(&[("lib/pkgconfig/zlib.pc", pc("1.3.2"))], &[]);
    let c = comp(&docs, "pkg:generic/zlib@1.3.2");
    assert_eq!(cpe(c), Some(full("zlib:zlib", "1.3.2").as_str()));
    // One pair: CycloneDX writes the candidates list only for several.
    assert!(candidates(c).is_empty());
    // CONTROL: a row with three pairs lists them all, primary first.
    let (_d2, docs) = scan(&[("lib/pkgconfig/ncursesw.pc", pc("6.6"))], &[]);
    let n = comp(&docs, "pkg:generic/ncursesw@6.6");
    assert_eq!(
        candidates(n),
        ["invisible-island:ncurses", "ncurses_project:ncurses", "gnu:ncurses"].map(|p| full(p, "6.6")).to_vec()
    );
    assert_eq!(cpe(n), Some(full("invisible-island:ncurses", "6.6").as_str()));
}

/// Scenario 5 and FR-008: ncurses' split form under its slug and under
/// another of its names; OpenJDK's build suffix dropped.
#[test]
fn us1_the_version_rules_hold() {
    let (_d, docs) = scan(
        &[
            ("a/lib/pkgconfig/ncurses.pc", pc("6.4.20221231")),
            ("b/lib/pkgconfig/ncursesw.pc", pc("6.6.20251230")),
            ("c/lib/pkgconfig/openjdk.pc", pc("21.0.5+11")),
        ],
        &[],
    );
    let split = |v: &str, d: &str| format!("cpe:2.3:a:invisible-island:ncurses:{v}:{d}:*:*:*:*:*:*");
    assert_eq!(cpe(comp(&docs, "pkg:generic/ncurses@6.4.20221231")), Some(split("6.4", "20221231").as_str()));
    assert_eq!(cpe(comp(&docs, "pkg:generic/ncursesw@6.6.20251230")), Some(split("6.6", "20251230").as_str()));
    let jdk = components(&docs.cdx).into_iter().find(|c| c["name"] == "openjdk").unwrap();
    assert_eq!(cpe(jdk), Some("cpe:2.3:a:oracle:openjdk:21.0.5:*:*:*:*:*:*:*"));
}

/// SC-002 and FR-012: every format carries the CPE, the candidates list
/// equals it, and C209 counts the component as carrying one.
#[test]
fn us1_all_three_formats() {
    let (_d, docs) = scan(&[("lib/pkgconfig/libtls.pc", pc("4.4.1"))], &[]);
    let want = full("openbsd:libressl", "4.4.1");
    let c = comp(&docs, "pkg:generic/libtls@4.4.1");
    assert_eq!(cpe(c), Some(want.as_str()));
    assert!(candidates(c).is_empty(), "one pair: no candidates list");
    assert_eq!(spdx23_cpes(&docs, "libtls", "4.4.1"), vec![want.clone()]);
    assert_eq!(spdx3_cpes(&docs, "libtls", "4.4.1"), vec![want]);
    let coverage = cdx_doc_field(&docs.cdx, "waybill:cpe-coverage").unwrap();
    assert!(coverage["with_candidates"].as_u64().unwrap() >= 1, "{coverage}");
    assert_eq!(spdx_doc_field(&docs.spdx23, "waybill:cpe-coverage"), Some(coverage.clone()));
    assert_eq!(spdx_doc_field(&docs.spdx3, "waybill:cpe-coverage"), Some(coverage));
}

// --- US2 -------------------------------------------------------------------

fn entry(slug: &str, vendor: &str, product: &str) -> Value {
    json!({"slug": slug, "pairs": [{"vendor": vendor, "product": product, "dictionary_entries": 1, "observed": "2026-12-16",
        "dictionary_evidence": "measurements/cpe/waybill-fixture/counts.tsv", "title_evidence": "measurements/cpe/waybill-fixture/titles.txt"}]})
}

/// A `--corpus-source` directory: an empty library index and a `cpe/`.
fn local_source(entries: &[Value]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("index.json"), br#"{"version": 1, "entries": []}"#).unwrap();
    let cpe = dir.path().join("cpe");
    std::fs::create_dir_all(&cpe).unwrap();
    let index: Vec<Value> = entries.iter().map(|e| json!({"slug": e["slug"], "path": format!("{}.json", e["slug"].as_str().unwrap())})).collect();
    std::fs::write(cpe.join("index.json"), serde_json::to_vec(&json!({"version": 1, "entries": index})).unwrap()).unwrap();
    for e in entries {
        std::fs::write(cpe.join(format!("{}.json", e["slug"].as_str().unwrap())), serde_json::to_vec(e).unwrap()).unwrap();
    }
    dir
}

fn path_arg(p: &Path) -> String {
    p.display().to_string()
}

/// The C332 record of a scan's identity corpus.
fn corpus_record(docs: &Docs) -> Value {
    cdx_doc_field(&docs.cdx, "waybill:identity-corpus").unwrap_or_else(|| panic!("no C332\n{}", docs.stderr))
}

/// Scenario 4: a local source's `cpe/` replaces one slug's pairs, and C332
/// lists it as overriding that slug.
#[test]
fn us2_a_local_source_overrides_one_slug() {
    let src = local_source(&[entry("zlib", "waybill-fixture-vendor", "zlib")]);
    let (_d, docs) = scan(&[("lib/pkgconfig/zlib.pc", pc("1.3.2"))], &["--corpus-source", &path_arg(src.path())]);
    assert_eq!(cpe(comp(&docs, "pkg:generic/zlib@1.3.2")), Some(full("waybill-fixture-vendor:zlib", "1.3.2").as_str()));
    let sources = corpus_record(&docs)["sources"].clone();
    assert_eq!(sources[0]["overrides"], json!(["zlib"]), "{sources}");
}

/// A local source adds a slug, which reaches a record of that name.
#[test]
fn us2_a_local_source_adds_a_slug() {
    let src = local_source(&[entry("waybill-fixture-lib", "waybill-fixture-vendor", "waybill-fixture-lib")]);
    let (_d, docs) = scan(&[("lib/pkgconfig/waybill-fixture-lib.pc", pc("2.0.0"))], &["--corpus-source", &path_arg(src.path())]);
    assert_eq!(
        cpe(comp(&docs, "pkg:generic/waybill-fixture-lib@2.0.0")),
        Some(full("waybill-fixture-vendor:waybill-fixture-lib", "2.0.0").as_str())
    );
    assert_eq!(corpus_record(&docs)["sources"][0]["added"], json!(["waybill-fixture-lib"]));
}

/// Scenario 5: an operator's `--cpe-map` row still wins over the corpus.
#[test]
fn us2_cpe_map_still_wins() {
    let map = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(map.path(), "[[row]]\nkey = \"pkg:generic/zlib\"\npair = [{ vendor = \"waybill-fixture-operator\", product = \"zlib\" }]\n").unwrap();
    let (_d, docs) = scan(&[("lib/pkgconfig/zlib.pc", pc("1.3.2"))], &["--cpe-map", &path_arg(map.path())]);
    assert_eq!(cpe(comp(&docs, "pkg:generic/zlib@1.3.2")), Some(full("waybill-fixture-operator:zlib", "1.3.2").as_str()));
}

/// A malformed local `cpe/` file ends the scan before any document, naming
/// the file and the reason.
#[test]
fn us2_a_malformed_local_cpe_file_is_refused() {
    let mut bad = entry("zlib", "waybill-fixture-vendor", "zlib");
    bad["pairs"][0]["dictionary_entries"] = json!(0);
    let src = local_source(&[bad]);
    let dir = tree(&[("lib/pkgconfig/zlib.pc", pc("1.3.2"))]);
    let out_dir = tempfile::tempdir().unwrap();
    let out = std::process::Command::new(common::bin())
        .env("HOME", out_dir.path())
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(dir.path())
        .args(["--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out_dir.path().join("o.cdx.json").display()))
        .args(["--corpus-source", &path_arg(src.path())])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("cpe/zlib.json") && stderr.contains("dictionary_entries is 0"), "{stderr}");
    assert!(!out_dir.path().join("o.cdx.json").exists());
}

/// Changing only a local source's `cpe/` changes the source's digest.
#[test]
fn us2_the_digest_counts_cpe_files() {
    let digest = |vendor: &str| -> String {
        let src = local_source(&[entry("zlib", vendor, "zlib")]);
        let (_d, docs) = scan(&[("lib/pkgconfig/zlib.pc", pc("1.3.2"))], &["--corpus-source", &path_arg(src.path())]);
        corpus_record(&docs)["sources"][0]["digest"].as_str().unwrap().to_string()
    };
    let (a, b) = (digest("waybill-fixture-a"), digest("waybill-fixture-b"));
    assert!(a.len() == 12 && a.bytes().all(|c| c.is_ascii_hexdigit()), "C332 names a source by its 12-hex digest: {a}");
    assert_ne!(a, b);
}
