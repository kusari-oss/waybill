//! Spec 1965 (#1999, slice 2): libraries identified by their own symbol
//! sets, read from the identity corpus (`symbols/`), not from tables in
//! waybill's code.
//!
//! Binaries are built at test time from the pinned snapshot's own sets
//! (`waybill-cli/src/scan_fs/binary/identity/snapshot/symbols/`), so the
//! tests follow the data. File names are synthetic.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::installed_lib::{
    components, elf_shared_lib, elf_shared_lib_with_dynsym, elf_with_local_symtab, elf_with_symtab, macho_dylib_with_symbols,
    pe_dll_with_exports, prop, scan_with, source_files, Docs,
};
use serde_json::{json, Value};

const ET_EXEC: u16 = 2;
/// The retired built-in `openssl` record's symbols: every fork's
/// `libcrypto` defines 7 of these 10 (spec 1963 `census.md` section 8).
const RETIRED_OPENSSL_SEVEN: [&str; 7] =
    ["OPENSSL_init_ssl", "OPENSSL_init_crypto", "SSL_CTX_new", "SSL_library_init", "EVP_DigestInit_ex", "EVP_EncryptInit_ex", "RSA_new"];

fn snapshot_symbols() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/scan_fs/binary/identity/snapshot/symbols")
}

/// One set from the snapshot: its symbols, `min_share`, and whether it was
/// carried over from a waybill record (`curated`).
struct Set {
    defined: Vec<String>,
    min_share: f64,
    curated: bool,
}

/// slug -> sets, in file order.
fn sets() -> BTreeMap<String, Vec<Set>> {
    let index: Value = serde_json::from_slice(&std::fs::read(snapshot_symbols().join("index.json")).unwrap()).unwrap();
    let mut out = BTreeMap::new();
    for e in index["entries"].as_array().unwrap() {
        let d: Value =
            serde_json::from_slice(&std::fs::read(snapshot_symbols().join(e["path"].as_str().unwrap())).unwrap()).unwrap();
        let v = d["symbols"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| Set {
                defined: s["defined"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect(),
                min_share: s["min_share"].as_f64().unwrap(),
                curated: s.get("curated").is_some(),
            })
            .collect();
        out.insert(d["slug"].as_str().unwrap().to_string(), v);
    }
    out
}

/// The set of `slug` whose library file is `file`.
fn set_of(slug: &str, file: &str) -> Vec<String> {
    let d: Value = serde_json::from_slice(&std::fs::read(snapshot_symbols().join(format!("{slug}.json"))).unwrap()).unwrap();
    let s = d["symbols"].as_array().unwrap().iter().find(|s| s["file"] == file).unwrap();
    s["defined"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

/// The smallest count that reaches a set (research R4).
fn required(set: &Set) -> usize {
    let need = (set.min_share * 10_000.0).round() as usize;
    (0..=set.defined.len()).find(|k| k * 10_000 >= need * set.defined.len()).unwrap()
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// Scans a tree of `(path, bytes)` files in all three formats.
fn scan(files: &[(&str, Vec<u8>)]) -> (tempfile::TempDir, Docs) {
    scan_args(files, &[])
}

fn scan_args(files: &[(&str, Vec<u8>)], extra: &[&str]) -> (tempfile::TempDir, Docs) {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    let docs = scan_with("--path", dir.path(), extra);
    (dir, docs)
}

/// The purl without version or qualifiers.
fn bare(purl: &str) -> &str {
    purl.split(['@', '?']).next().unwrap()
}

/// The components named exactly `pkg:generic/<slug>` (any version) that list
/// a source file ending in `file`.
fn holders<'a>(docs: &'a Docs, slug: &str, file: &str) -> Vec<&'a Value> {
    let want = format!("pkg:generic/{slug}");
    components(&docs.cdx)
        .into_iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| bare(p) == want))
        .filter(|c| source_files(c).iter().any(|f| f.ends_with(file)))
        .collect()
}

fn identified(docs: &Docs, slug: &str, file: &str) -> bool {
    !holders(docs, slug, file).is_empty()
}

/// Every fork slug identified on `file`.
fn forks_on(docs: &Docs, file: &str) -> Vec<&'static str> {
    ["boringssl", "libressl", "openssl"].into_iter().filter(|f| identified(docs, f, file)).collect()
}

/// A shared library defining `symbols` in `.dynsym`.
fn lib(symbols: &[String]) -> Vec<u8> {
    elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &refs(symbols), &[])
}

/// An SPDX 2.3 package's annotation value for `field`, by package URL.
fn spdx23_annotation(doc: &Value, purl: &str, field: &str) -> Option<Value> {
    let p = doc["packages"].as_array()?.iter().find(|p| {
        p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceLocator"].as_str() == Some(purl))
    })?;
    p["annotations"].as_array()?.iter().find_map(|a| {
        let v: Value = serde_json::from_str(a["comment"].as_str()?).ok()?;
        (v["field"] == field).then(|| v["value"].clone())
    })
}

// ---------------------------------------------------------------------
// US1: OpenSSL, LibreSSL and BoringSSL are told apart
// ---------------------------------------------------------------------

#[test]
fn s1965_us1_each_fork_is_its_own() {
    let (_d, docs) = scan(&[
        ("lib/libwaybill-fixture-o.so", lib(&set_of("openssl", "libcrypto"))),
        ("lib/libwaybill-fixture-l.so", lib(&set_of("libressl", "libcrypto"))),
        ("lib/libwaybill-fixture-b.so", lib(&set_of("boringssl", "libssl"))),
    ]);
    assert_eq!(forks_on(&docs, "libwaybill-fixture-o.so"), ["openssl"], "{}", docs.stderr);
    assert_eq!(forks_on(&docs, "libwaybill-fixture-l.so"), ["libressl"]);
    assert_eq!(forks_on(&docs, "libwaybill-fixture-b.so"), ["boringssl"]);
    assert!(common::cdx_schema::cdx_validation_errors(&docs.cdx).is_empty());
}

#[test]
fn s1965_us1_libressl_tools_are_libressl() {
    // LibreSSL's own sets, plus 7 of the retired `openssl` record's 10, the
    // shape of LibreSSL's tools that today's record calls OpenSSL.
    let mut symbols: Vec<String> = ["libcrypto", "libssl", "libtls"].iter().flat_map(|f| set_of("libressl", f)).collect();
    symbols.extend(RETIRED_OPENSSL_SEVEN.iter().map(|s| s.to_string()));
    symbols.sort();
    symbols.dedup();
    let (_d, docs) = scan(&[("bin/waybill-fixture-tool", lib(&symbols))]);
    assert_eq!(forks_on(&docs, "waybill-fixture-tool"), ["libressl"], "{}", docs.stderr);
    assert!(!components(&docs.cdx).iter().any(|c| c["purl"].as_str().is_some_and(|p| bare(p) == "pkg:generic/openssl")));
}

#[test]
fn s1965_us1_static_program() {
    let set = set_of("openssl", "libcrypto");
    let (_d, docs) = scan(&[("bin/waybill-fixture-static", elf_with_symtab(ET_EXEC, b"\0waybill-fixture\0", &refs(&set), &[]))]);
    assert_eq!(forks_on(&docs, "waybill-fixture-static"), ["openssl"], "{}", docs.stderr);
}

#[test]
fn s1965_us1_too_few_symbols() {
    let set = set_of("openssl", "libcrypto");
    let (_d, docs) = scan(&[
        ("lib/libwaybill-fixture-stripped.so", elf_shared_lib(b"\0waybill-fixture\0")),
        ("lib/libwaybill-fixture-light.so", lib(&set[..10])),
    ]);
    assert!(forks_on(&docs, "libwaybill-fixture-stripped.so").is_empty());
    assert!(forks_on(&docs, "libwaybill-fixture-light.so").is_empty());
    assert!(
        components(&docs.cdx).iter().any(|c| c["name"] == "libwaybill-fixture-light.so"),
        "CONTROL: the light file is still a component of its own"
    );
}

#[test]
fn s1965_us1_two_libraries() {
    let mut symbols = set_of("openssl", "libcrypto");
    symbols.extend(set_of("zlib", "libz"));
    symbols.sort();
    let (_d, docs) = scan(&[("lib/libwaybill-fixture-both.so", lib(&symbols))]);
    assert!(identified(&docs, "openssl", "libwaybill-fixture-both.so"), "{}", docs.stderr);
    assert!(identified(&docs, "zlib", "libwaybill-fixture-both.so"));
}

// ---------------------------------------------------------------------
// US2: the other libraries keep being found, and in more places
// ---------------------------------------------------------------------

/// Today's thresholds kept (SC-002): for each carried-over library, a file
/// defining exactly the required count is identified, one fewer is not.
#[test]
fn s1965_us2_curated_boundaries() {
    let all = sets();
    let curated: Vec<(&String, &Set)> =
        all.iter().filter_map(|(slug, v)| v.iter().find(|s| s.curated).map(|s| (slug, s))).collect();
    assert_eq!(curated.len(), 21, "the 21 carried-over records (measurements/curated_parity.md)");
    let at: Vec<(String, Vec<u8>)> = curated
        .iter()
        .map(|(slug, s)| (format!("lib/libwaybill-fixture-{slug}-at.so"), lib(&s.defined[..required(s)])))
        .collect();
    let below: Vec<(String, Vec<u8>)> = curated
        .iter()
        .map(|(slug, s)| (format!("lib/libwaybill-fixture-{slug}-below.so"), lib(&s.defined[..required(s) - 1])))
        .collect();
    let files: Vec<(&str, Vec<u8>)> = at.iter().chain(&below).map(|(p, b)| (p.as_str(), b.clone())).collect();
    let (_d, docs) = scan(&files);
    for (slug, _) in &curated {
        assert!(identified(&docs, slug, &format!("libwaybill-fixture-{slug}-at.so")), "{slug} at its threshold\n{}", docs.stderr);
        assert!(!identified(&docs, slug, &format!("libwaybill-fixture-{slug}-below.so")), "{slug} one below");
    }
}

#[test]
fn s1965_us2_bundled_in_macho_and_pe() {
    let set = set_of("expat", "libexpat");
    let (_d, docs) = scan(&[
        ("lib/libwaybill-fixture-x.dylib", macho_dylib_with_symbols(b"waybill-fixture\0", &refs(&set), &[])),
        ("bin/waybill-fixture-x.dll", pe_dll_with_exports(&refs(&set))),
    ]);
    assert!(identified(&docs, "expat", "libwaybill-fixture-x.dylib"), "{}", docs.stderr);
    assert!(identified(&docs, "expat", "waybill-fixture-x.dll"));
}

#[test]
fn s1965_us2_static_zlib() {
    let set = set_of("zlib", "libz");
    let (_d, docs) = scan(&[("bin/waybill-fixture-z", elf_with_symtab(ET_EXEC, b"\0waybill-fixture\0", &refs(&set), &[]))]);
    assert!(identified(&docs, "zlib", "waybill-fixture-z"), "{}", docs.stderr);
}

#[test]
fn s1965_us2_curl() {
    let set = set_of("curl", "libcurl");
    let (_d, docs) = scan(&[
        ("lib/libwaybill-fixture-c.so", lib(&set)),
        ("lib/libwaybill-fixture-cb.so", elf_shared_lib_with_dynsym(b"\0libcurl/8.5.0\0", &refs(&set), &[])),
    ]);
    let all: Vec<&str> = components(&docs.cdx).iter().filter_map(|c| c["purl"].as_str()).collect();
    assert!(!all.iter().any(|p| bare(p) == "pkg:generic/libcurl"), "{all:?}");
    assert!(identified(&docs, "curl", "libwaybill-fixture-c.so"), "{}", docs.stderr);
    // With the banner on the same file: one component, the versioned one,
    // carrying the fingerprint's count (Decision 8).
    let on_banner = holders(&docs, "curl", "libwaybill-fixture-cb.so");
    assert_eq!(on_banner.len(), 1, "{on_banner:?}");
    assert_eq!(on_banner[0]["purl"], "pkg:generic/curl@8.5.0");
    assert_eq!(prop(on_banner[0], "waybill:fingerprint-symbols-matched"), Some("10/10"));
}

/// FR-016: a fingerprint-only component keeps today's shape in all three
/// formats, and writes none of the retired corpus keys.
#[test]
fn s1965_us2_output_unchanged() {
    let (_d, docs) = scan(&[("lib/libwaybill-fixture-z.so", lib(&set_of("zlib", "libz")))]);
    let c = holders(&docs, "zlib", "libwaybill-fixture-z.so");
    assert_eq!(c.len(), 1, "{}", docs.stderr);
    let c = c[0];
    assert_eq!(c["purl"], "pkg:generic/zlib");
    assert_eq!(prop(c, "waybill:evidence-kind"), Some("symbol-fingerprint"));
    assert_eq!(prop(c, "waybill:fingerprint-symbols-matched"), Some("10/10"));
    for retired in ["waybill:fingerprint-corpus-sha", "waybill:fingerprint-confidence", "waybill:fingerprint-also-matched"] {
        assert_eq!(prop(c, retired), None, "{retired}");
    }
    let ident = &c["evidence"]["identity"][0];
    assert_eq!(ident["methods"][0]["technique"], "binary-analysis");
    assert_eq!(ident["confidence"], 0.85);
    assert_eq!(
        spdx23_annotation(&docs.spdx23, "pkg:generic/zlib", "evidence.identity"),
        Some(json!({"confidence": 0.85, "technique": "binary-analysis"}))
    );
}

// ---------------------------------------------------------------------
// The census finding (T039): records under a library's installed names
// ---------------------------------------------------------------------

/// A pkg-config record under a library's own installed name joins the
/// fingerprint match; it is not renamed. The census found the Homebrew
/// Cellar's `sqlite3.pc` renamed `pkg:generic/sqlite@3.54.1` (C253) while
/// sqlite's names lacked `sqlite3`; the others are the measured records that
/// stayed unmerged (`measurements/census.md`). A name two libraries list
/// (`libssl`: OpenSSL and LibreSSL) joins neither, so the match keeps the
/// library's name.
#[test]
fn s1965_census_records_under_installed_names_join() {
    // (slug, set file, record name, -l name, library file, version, joins)
    let cases = [
        ("sqlite", "libsqlite3", "sqlite3", "sqlite3", "libsqlite3.so.0", "3.54.1", true),
        ("pcre2", "libpcre2", "libpcre2-8", "pcre2-8", "libpcre2-8.so.0", "10.49", true),
        ("libressl", "libtls", "libtls", "tls", "libtls.so.33", "4.4.1", true),
        ("openssl", "libssl", "libssl", "ssl", "libssl.so.3", "3.5.10", false),
    ];
    for (slug, set_file, record, l, file, version, joins) in cases {
        let pc = format!("Version: {version}\nLibs: -L${{pcfiledir}}/.. -l{l}\n").into_bytes();
        let (_dir, docs) = scan(&[
            (&format!("lib/{file}"), lib(&set_of(slug, set_file))),
            (&format!("lib/pkgconfig/{record}.pc"), pc),
        ]);
        let rec = format!("pkg:generic/{record}@{version}");
        let fp = format!("pkg:generic/{slug}");
        let on_file: Vec<&Value> = components(&docs.cdx)
            .into_iter()
            .filter(|c| c["purl"].as_str().is_some_and(|p| !p.contains("file-sha256=")))
            .filter(|c| source_files(c).iter().any(|f| f.ends_with(file)))
            .collect();
        let mut purls: Vec<&str> = on_file.iter().filter_map(|c| c["purl"].as_str()).collect();
        purls.sort_unstable();
        let by = |purl: &str| *on_file.iter().find(|c| c["purl"] == purl).unwrap();
        if joins {
            assert_eq!(purls, [rec.as_str()], "{slug}: one component on {file}, the record's");
            assert!(prop(by(&rec), "waybill:fingerprint-symbols-matched").is_some(), "{slug}: the match joins the record");
        } else {
            let mut want = [fp.as_str(), rec.as_str()];
            want.sort_unstable();
            assert_eq!(purls, want, "{slug}: the record and the match stay apart");
            assert!(prop(by(&fp), "waybill:fingerprint-symbols-matched").is_some(), "{slug}: the match keeps its library");
            assert!(prop(by(&rec), "waybill:fingerprint-symbols-matched").is_none());
        }
        assert_eq!(prop(by(&rec), "waybill:record-declared-name"), None, "{slug}: not renamed");
    }
}

/// `.symtab` counts global and weak definitions only (FR-007): a static
/// function (local) or an import (undefined) of a library's API is not the
/// library. The control is the same set as global definitions.
#[test]
fn s1965_us1_symtab_counts_only_global_definitions() {
    let set = set_of("zlib", "libz");
    let rodata = b"\0waybill-fixture\0";
    let (_a, global) = scan(&[("bin/waybill-fixture-z", elf_with_symtab(ET_EXEC, rodata, &refs(&set), &[]))]);
    assert!(identified(&global, "zlib", "waybill-fixture-z"), "CONTROL: global definitions identify zlib");
    let (_b, local) = scan(&[("bin/waybill-fixture-z", elf_with_local_symtab(ET_EXEC, rodata, &refs(&set)))]);
    assert!(!identified(&local, "zlib", "waybill-fixture-z"), "local symbols are not counted");
    let (_c, undefined) = scan(&[("bin/waybill-fixture-z", elf_with_symtab(ET_EXEC, rodata, &[], &refs(&set)))]);
    assert!(!identified(&undefined, "zlib", "waybill-fixture-z"), "undefined symbols are not counted");
}
