//! Spec 1688 (#1814): symbol fingerprints count only symbols a file defines.
//!
//! A program that calls a library lists that library's functions as
//! undefined (imported) symbols; it does not contain the library. Synthetic
//! ELF, Mach-O and PE files are scanned in all three formats, and every scan
//! is checked with `assert_parity`. Each case that expects no identification
//! has a control in the same tree that is identified, so an absence cannot
//! come from a scan that read nothing.

#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::path::Path;

use common::installed_lib::{
    components, elf_program_importing, elf_shared_lib, elf_shared_lib_with_dynsym, macho_dylib_with_symbols,
    pe_dll_with_exports, prop, source_files, Docs,
};
use serde_json::Value;

// The built-in fingerprints' symbols (`symbol_fingerprint.rs`), 8 of 10 required.
const SQLITE: [&str; 10] = [
    "sqlite3_open", "sqlite3_close", "sqlite3_exec", "sqlite3_prepare_v2", "sqlite3_step", "sqlite3_finalize",
    "sqlite3_bind_int", "sqlite3_column_text", "sqlite3_errmsg", "sqlite3_libversion",
];
const ZLIB: [&str; 10] =
    ["deflate", "inflate", "deflateInit_", "inflateInit_", "deflateEnd", "inflateEnd", "crc32", "adler32", "compress", "uncompress"];
const LIBCURL: [&str; 10] = [
    "curl_easy_init", "curl_easy_setopt", "curl_easy_perform", "curl_easy_cleanup", "curl_easy_getinfo", "curl_multi_init",
    "curl_multi_add_handle", "curl_global_init", "curl_version", "curl_slist_append",
];
const OPENSSL: [&str; 10] = [
    "OPENSSL_init_ssl", "OPENSSL_init_crypto", "SSL_CTX_new", "SSL_library_init", "EVP_DigestInit_ex", "EVP_EncryptInit_ex",
    "RSA_new", "BN_new", "X509_new", "ERR_get_error",
];
const PCRE2: [&str; 10] = [
    "pcre2_compile_8", "pcre2_match_8", "pcre2_match_data_create_8", "pcre2_substring_get_byname_8",
    "pcre2_substring_get_bynumber_8", "pcre2_get_ovector_pointer_8", "pcre2_code_free_8", "pcre2_match_data_free_8",
    "pcre2_compile_context_create_8", "pcre2_set_compile_extra_options_8",
];

/// zlib's version banner, as the version-string scanner reads it
/// (`tests/merged_binary_evidence.rs`).
const ZLIB_BANNER: &[u8] = b"waybill-fixture-leading\0 deflate 1.3.1 Copyright 1995-2024 Jean-loup Gailly and Mark Adler \0";

fn unrelated(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("waybill_fixture_unrelated_{i}")).collect()
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// Write `files` under a fresh root and scan it in all three formats.
fn scan_tree(files: &[(&str, Vec<u8>)], args: &[&str], env: &[(&str, &Path)], env_str: &[(&str, &str)]) -> Docs {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("src");
    for (rel, bytes) in files {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let docs = [out.path().join("waybill.cdx.json"), out.path().join("waybill.spdx.json"), out.path().join("waybill.spdx3.json")];
    let mut cmd = std::process::Command::new(common::bin());
    cmd.env("HOME", home.path()).env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z");
    for (k, v) in env {
        cmd.env(k, v);
    }
    for (k, v) in env_str {
        cmd.env(k, v);
    }
    let run = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", docs[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", docs[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", docs[2].display()))
        .args(args)
        .output()
        .unwrap();
    assert!(run.status.success(), "scan failed: {}", String::from_utf8_lossy(&run.stderr));
    common::parity::assert_parity(out.path());
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Docs { cdx: read(&docs[0]), spdx23: read(&docs[1]), spdx3: read(&docs[2]), stderr: String::from_utf8_lossy(&run.stderr).into_owned() }
}

fn scan(files: &[(&str, Vec<u8>)]) -> Docs {
    scan_tree(files, &[], &[], &[])
}

/// The components whose purl starts with `pkg:generic/<name>` (any version or
/// qualifier) and that list a source file ending in `file`.
fn holders<'a>(docs: &'a Docs, purl_prefix: &str, file: &str) -> Vec<&'a Value> {
    components(&docs.cdx)
        .into_iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(purl_prefix)))
        .filter(|c| source_files(c).iter().any(|f| f.ends_with(file)))
        .collect()
}

fn identified(docs: &Docs, library: &str, file: &str) -> bool {
    !holders(docs, &format!("pkg:generic/{library}"), file).is_empty()
}

fn matched(docs: &Docs, library: &str, file: &str) -> Option<String> {
    holders(docs, &format!("pkg:generic/{library}"), file)
        .first()
        .and_then(|c| prop(c, "waybill:fingerprint-symbols-matched").map(str::to_string))
}

// ---------------------------------------------------------------------
// Foundation (T005): the PE builder's exports are read
// ---------------------------------------------------------------------

#[test]
fn s1688_pe_builder_exports_are_read() {
    let docs = scan(&[("bin/waybill-fixture-z.dll", pe_dll_with_exports(&ZLIB))]);
    assert!(identified(&docs, "zlib", "waybill-fixture-z.dll"), "a DLL exporting zlib's API is identified as zlib");
}

// ---------------------------------------------------------------------
// US1: a program that calls a library is not reported as containing it
// ---------------------------------------------------------------------

#[test]
fn s1688_us1_elf_imports_only_are_not_identified() {
    let docs = scan(&[
        ("bin/waybill-fixture-prog", elf_program_importing(&["libwaybill-fixture-sql.so.0"], &SQLITE)),
        ("lib/libwaybill-fixture-sql.so.0", elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &SQLITE, &[])),
    ]);
    assert!(identified(&docs, "sqlite", "libwaybill-fixture-sql.so.0"), "control: the library defining sqlite's API");
    assert!(!identified(&docs, "sqlite", "waybill-fixture-prog"), "a program importing sqlite's API does not contain it");
    assert!(
        components(&docs.cdx).iter().any(|c| c["name"] == "waybill-fixture-prog"),
        "the program keeps its own component"
    );
}

#[test]
fn s1688_us1_macho_imports_only_are_not_identified() {
    let docs = scan(&[
        ("lib/libwaybill-fixture-user.dylib", macho_dylib_with_symbols(b"waybill-fixture\0", &[], &LIBCURL)),
        ("lib/libwaybill-fixture-curl.dylib", macho_dylib_with_symbols(b"waybill-fixture\0", &LIBCURL, &[])),
    ]);
    assert!(identified(&docs, "libcurl", "libwaybill-fixture-curl.dylib"), "control: the dylib defining libcurl's API");
    assert!(!identified(&docs, "libcurl", "libwaybill-fixture-user.dylib"), "a dylib importing libcurl's API does not contain it");
}

/// FR-005: losing the identification changes nothing else. A program that
/// imports sqlite's API and one that imports unrelated names, otherwise
/// identical, have the same dependency edges.
#[test]
fn s1688_us1_linkage_edges_are_unchanged() {
    fn edges(docs: &Docs) -> Vec<String> {
        let comps = components(&docs.cdx);
        let prog = comps.iter().find(|c| c["name"] == "waybill-fixture-prog").unwrap();
        let bom_ref = prog["bom-ref"].as_str().unwrap();
        let name_of = |r: &str| -> String {
            comps.iter().find(|c| c["bom-ref"] == r).map(|c| c["name"].as_str().unwrap_or_default().to_string()).unwrap_or(r.to_string())
        };
        let mut out: Vec<String> = docs.cdx["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["ref"] == bom_ref)
            .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten().filter_map(Value::as_str).map(name_of))
            .collect();
        out.sort();
        out
    }
    let lib = || elf_shared_lib(b"\0waybill-fixture-sql\0");
    let other = unrelated(10);
    let a = scan(&[
        ("bin/waybill-fixture-prog", elf_program_importing(&["libwaybill-fixture-sql.so.0"], &SQLITE)),
        ("lib/libwaybill-fixture-sql.so.0", lib()),
    ]);
    let b = scan(&[
        ("bin/waybill-fixture-prog", elf_program_importing(&["libwaybill-fixture-sql.so.0"], &refs(&other))),
        ("lib/libwaybill-fixture-sql.so.0", lib()),
    ]);
    assert!(!edges(&a).is_empty(), "control: the program's needed library is an edge");
    assert_eq!(edges(&a), edges(&b));
    assert!(!identified(&a, "sqlite", "waybill-fixture-prog"));
}

// ---------------------------------------------------------------------
// US2: a file that contains one of the 7 is still identified
// ---------------------------------------------------------------------

#[test]
fn s1688_us2_defined_copies_are_identified_in_every_format() {
    let docs = scan(&[
        ("lib/libwaybill-fixture-z.so.1", elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &ZLIB, &[])),
        ("lib/libwaybill-fixture-ssl.dylib", macho_dylib_with_symbols(b"waybill-fixture\0", &OPENSSL, &[])),
        ("bin/waybill-fixture-pcre2.dll", pe_dll_with_exports(&PCRE2)),
    ]);
    assert_eq!(matched(&docs, "zlib", "libwaybill-fixture-z.so.1").as_deref(), Some("10/10"));
    assert_eq!(matched(&docs, "openssl", "libwaybill-fixture-ssl.dylib").as_deref(), Some("10/10"));
    assert_eq!(matched(&docs, "pcre2", "waybill-fixture-pcre2.dll").as_deref(), Some("10/10"));
}

/// Only defined symbols count: 8 defined and 2 imported reaches the required
/// count; 7 defined and 3 imported does not.
#[test]
fn s1688_us2_mixed_files_count_defined_symbols_only() {
    let docs = scan(&[
        ("lib/libwaybill-fixture-eight.so", elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &SQLITE[..8], &SQLITE[8..])),
        ("lib/libwaybill-fixture-seven.so", elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &SQLITE[..7], &SQLITE[7..])),
    ]);
    assert_eq!(matched(&docs, "sqlite", "libwaybill-fixture-eight.so").as_deref(), Some("8/10"));
    assert!(!identified(&docs, "sqlite", "libwaybill-fixture-seven.so"));
}

/// FR-004: a version-string identification keeps its identity; its
/// fingerprint corroboration counts defined symbols, and is absent below the
/// required count.
#[test]
fn s1688_us2_corroboration_counts_defined_symbols() {
    let annotation = |defined: usize| -> Vec<Option<String>> {
        let docs = scan(&[("lib/libz.so.1", elf_shared_lib_with_dynsym(ZLIB_BANNER, &ZLIB[..defined], &ZLIB[defined..]))]);
        let cs = holders(&docs, "pkg:generic/zlib@1.3.1", "libz.so.1");
        assert_eq!(cs.len(), 1, "the version-string identification stays (defined = {defined})");
        cs.iter().map(|c| prop(c, "waybill:fingerprint-symbols-matched").map(str::to_string)).collect()
    };
    assert_eq!(annotation(9), [Some("9/10".to_string())]);
    assert_eq!(annotation(7), [None]);
}

// ---------------------------------------------------------------------
// US2, FR-006: the external corpus follows the same rule
// ---------------------------------------------------------------------

const FIXTURE_REV: &str = "1688168816881688168816881688168816881688";

fn fixture_symbols() -> Vec<String> {
    (0..10).map(|i| format!("waybill_fixture_fp_{i}")).collect()
}

/// A cache holding the given records at `FIXTURE_REV`, as
/// `fingerprints_v2_e2e.rs` lays it out: `<cache>/<rev>/corpus/index.json`
/// plus one file per record.
fn corpus_cache(records: &[(&str, String)]) -> tempfile::TempDir {
    let cache = tempfile::tempdir().unwrap();
    let dir = cache.path().join(FIXTURE_REV).join("corpus");
    std::fs::create_dir_all(&dir).unwrap();
    let mut entries = Vec::new();
    for (library, body) in records {
        let file = format!("{library}.json");
        std::fs::write(dir.join(&file), body).unwrap();
        entries.push(serde_json::json!({"library": library, "path": file}));
    }
    std::fs::write(dir.join("index.json"), serde_json::json!({"version": 1, "entries": entries}).to_string()).unwrap();
    cache
}

fn v1_record(library: &str) -> String {
    serde_json::json!({
        "library": library,
        "target_purl": format!("pkg:generic/{library}"),
        "symbols": fixture_symbols(),
        "min_symbols": 8,
        "version_hint": null,
        "notes": "spec 1688 fixture"
    })
    .to_string()
}

fn v2_record(name: &str) -> String {
    serde_json::json!({
        "id": format!("{name}-test-fixture"),
        "purl": format!("pkg:test/waybill-fixture/{name}@v2-0.1.0"),
        "version_range": "v2-0.1.0",
        "indicators": {"exported_symbols": {
            "type": "symbol-set", "required": fixture_symbols(), "min_match": 8, "confidence_baseline": 0.70
        }},
        "provenance": {
            "tier": "manual-curation",
            "extracted_from": "https://example.com/waybill-1688-fixture",
            "extracted_from_sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "extraction_toolchain": "waybill-1688-fixture-test",
            "extracted_at": "2026-12-04T00:00:00Z"
        },
        "schema_version": 2
    })
    .to_string()
}

fn scan_with_corpus(files: &[(&str, Vec<u8>)], cache: &Path) -> Docs {
    scan_tree(
        files,
        &["--fingerprints-corpus"],
        &[("WAYBILL_FINGERPRINTS_CACHE_DIR", cache)],
        &[("WAYBILL_FINGERPRINTS_REV", FIXTURE_REV)],
    )
}

fn corpus_files() -> Vec<(&'static str, Vec<u8>)> {
    let syms = fixture_symbols();
    vec![
        ("lib/libwaybill-fixture-defines.so", elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &refs(&syms), &[])),
        ("lib/libwaybill-fixture-imports.so", elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &[], &refs(&syms))),
    ]
}

#[test]
fn s1688_us2_corpus_v1_records_count_defined_symbols() {
    let cache = corpus_cache(&[("waybill-fixture-fplib", v1_record("waybill-fixture-fplib"))]);
    let docs = scan_with_corpus(&corpus_files(), cache.path());
    let defines = holders(&docs, "pkg:generic/waybill-fixture-fplib", "libwaybill-fixture-defines.so");
    assert!(!defines.is_empty(), "control: the file defining the record's symbols. stderr: {}", docs.stderr);
    assert!(prop(defines[0], "waybill:fingerprint-corpus-sha").is_some());
    assert!(holders(&docs, "pkg:generic/waybill-fixture-fplib", "libwaybill-fixture-imports.so").is_empty());
}

/// Two v1 records sharing their symbols (the also-matched path): both are
/// evaluated on defined symbols, so the importing file matches neither.
#[test]
fn s1688_us2_corpus_also_matched_counts_defined_symbols() {
    let cache = corpus_cache(&[
        ("waybill-fixture-fpa", v1_record("waybill-fixture-fpa")),
        ("waybill-fixture-fpb", v1_record("waybill-fixture-fpb")),
    ]);
    let docs = scan_with_corpus(&corpus_files(), cache.path());
    let either = |file: &str| {
        holders(&docs, "pkg:generic/waybill-fixture-fpa", file).len() + holders(&docs, "pkg:generic/waybill-fixture-fpb", file).len()
    };
    assert!(either("libwaybill-fixture-defines.so") > 0, "control. stderr: {}", docs.stderr);
    assert_eq!(either("libwaybill-fixture-imports.so"), 0);
}

#[test]
fn s1688_us2_corpus_v2_records_count_defined_symbols() {
    let cache = corpus_cache(&[("waybill-fixture-fpv2", v2_record("waybill-fixture-fpv2"))]);
    let docs = scan_with_corpus(&corpus_files(), cache.path());
    let v2 = |file: &str| -> usize {
        components(&docs.cdx)
            .into_iter()
            .filter(|c| c["purl"].as_str().is_some_and(|p| p.contains("waybill-fixture-fpv2")))
            .filter(|c| source_files(c).iter().any(|f| f.ends_with(file)))
            .count()
    };
    assert!(v2("libwaybill-fixture-defines.so") > 0, "control: the v2 record matches the defining file. stderr: {}", docs.stderr);
    assert_eq!(v2("libwaybill-fixture-imports.so"), 0);
}
