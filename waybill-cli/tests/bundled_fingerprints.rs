//! Spec 1685 (#1527): bundled-library fingerprints.
//!
//! Contract `specs/1685-bundled-lib-fingerprints/contracts/fingerprints.md`.
//! Each case writes synthetic ELF shared libraries (renamed sonames, a private
//! symbol version) into a fixed-name directory, scans it in all three
//! formats, and checks the components, `assert_parity` and unique `bom-ref`s.
//! File, soname and record names are `waybill-fixture-*` except where a
//! library's own record name is what is under test (`blkid.pc`). Symbol names
//! are each library's real public API: they are what a fingerprint matches.
//!
//! The fingerprints' symbols and required counts are read from the
//! measurement (`measurements/selection.json`), the same values the built-in
//! table was generated from, so a table that drifts from its measurement
//! fails here.

#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use common::installed_lib::{elf_bundled_lib, elf_shared_lib_with_dynsym, macho_dylib_with_symbols};
use serde_json::Value;

const ROOT: &str = "waybill-fixture-root";
const VERSION: &str = "WAYBILL_FIXTURE_PRIVATE_1.0";

struct Fingerprint {
    symbols: Vec<String>,
    required: usize,
}

fn selection() -> BTreeMap<String, Fingerprint> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../specs/1685-bundled-lib-fingerprints/measurements/selection.json");
    let v: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    v.as_object()
        .unwrap()
        .iter()
        .filter(|(_, e)| e.get("required").is_some())
        .map(|(k, e)| {
            let symbols = e["symbols"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
            (k.clone(), Fingerprint { symbols, required: e["required"].as_u64().unwrap() as usize })
        })
        .collect()
}

fn fp(library: &str) -> Fingerprint {
    selection().remove(library).unwrap_or_else(|| panic!("no fingerprint for {library}"))
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// A bundled copy: soname `libwaybill-fixture_<tag>.so.1`, `defined` and
/// `undefined` in `.dynsym`, the defined ones at a private version.
fn bundled(tag: &str, defined: &[&str], undefined: &[&str]) -> (String, Vec<u8>) {
    let soname = format!("libwaybill-fixture_{tag}.so.1");
    (format!("lib/{soname}"), elf_bundled_lib(&soname, defined, undefined, VERSION))
}

fn tree(files: &[(String, Vec<u8>)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files {
        let p = dir.path().join(ROOT).join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    dir
}

struct Scan {
    cdx: Value,
    stderr: String,
    _dir: tempfile::TempDir,
}

fn scan_env(dir: tempfile::TempDir, env: &[(&str, &std::path::Path)], extra_env: &[(&str, &str)]) -> Scan {
    let out_dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out_dir.path().join("waybill.cdx.json"),
        out_dir.path().join("waybill.spdx.json"),
        out_dir.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("RUST_LOG", "info")
        .env("NO_COLOR", "1");
    for (k, v) in env {
        cmd.env(k, v);
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let out = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(dir.path().join(ROOT))
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .output()
        .unwrap();
    assert!(out.status.success(), "scan failed: {}", String::from_utf8_lossy(&out.stderr));
    let cdx: Value = serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    common::parity::assert_parity(out_dir.path());
    unique_bom_refs(&cdx);
    Scan { cdx, stderr: String::from_utf8_lossy(&out.stderr).into_owned(), _dir: dir }
}

fn scan(dir: tempfile::TempDir) -> Scan {
    scan_env(dir, &[], &[])
}

fn cdx_components(cdx: &Value) -> Vec<&Value> {
    let mut out = vec![&cdx["metadata"]["component"]];
    let mut stack: Vec<&Value> = cdx["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn unique_bom_refs(cdx: &Value) {
    let mut seen = BTreeSet::new();
    let dups: Vec<&str> = cdx_components(cdx)
        .into_iter()
        .skip(1)
        .filter_map(|c| c["bom-ref"].as_str())
        .filter(|r| !seen.insert(*r))
        .collect();
    assert!(dups.is_empty(), "duplicate bom-refs: {dups:?}");
}

/// PURLs (qualifiers dropped) of every component whose purl starts `pkg:generic/<name>` exactly.
fn purls_named(s: &Scan, name: &str) -> Vec<String> {
    let mut v: Vec<String> = cdx_components(&s.cdx)
        .into_iter()
        .filter_map(|c| c["purl"].as_str())
        .map(|p| p.split('?').next().unwrap_or(p).to_string())
        .filter(|p| p == &format!("pkg:generic/{name}") || p.starts_with(&format!("pkg:generic/{name}@")))
        .collect();
    v.sort();
    v.dedup();
    v
}

fn component<'a>(s: &'a Scan, purl: &str) -> &'a Value {
    cdx_components(&s.cdx)
        .into_iter()
        .find(|c| c["purl"].as_str().map(|p| p.split('?').next().unwrap_or(p)) == Some(purl))
        .unwrap_or_else(|| panic!("no component {purl}"))
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn log_line<'a>(s: &'a Scan, message: &str) -> &'a str {
    s.stderr.lines().find(|l| l.contains(message)).unwrap_or_else(|| panic!("no log line {message:?}:\n{}", s.stderr))
}

// ---------------------------------------------------------------------
// US1: a renamed bundled library is identified
// ---------------------------------------------------------------------

/// Every selected library, renamed, at a private version, with no record:
/// one versionless `pkg:generic/<library>` each, with its match count.
#[test]
fn s1685_us1_every_selected_library_is_identified() {
    let sel = selection();
    assert_eq!(sel.len(), 15);
    let files: Vec<(String, Vec<u8>)> = sel.iter().map(|(lib, f)| bundled(lib, &refs(&f.symbols), &[])).collect();
    let s = scan(tree(&files));
    for (lib, f) in &sel {
        assert_eq!(purls_named(&s, lib), [format!("pkg:generic/{lib}")], "{lib}");
        let c = component(&s, &format!("pkg:generic/{lib}"));
        assert_eq!(c["version"].as_str().unwrap_or(""), "", "{lib}: no version from a fingerprint (FR-007)");
        let n = f.symbols.len();
        assert_eq!(prop(c, "waybill:fingerprint-symbols-matched"), Some(format!("{n}/{n}").as_str()), "{lib}");
        assert!(prop(c, "waybill:record-declared-name").is_none());
    }
    let line = log_line(&s, "binary tier bundled-library fingerprints (spec 1685)");
    assert!(line.contains("matched=15") && line.contains("corroborated=0"), "{line}");
}

/// A version string and its anchor on the same file: one versioned liblzma,
/// with the fingerprint as corroboration (research R6).
#[test]
fn s1685_us1_curated_version_absorbs_the_fingerprint() {
    let f = fp("liblzma");
    let mut rodata = b"waybill-fixture-leading\0".to_vec();
    rodata.extend_from_slice(b"5.4.5\0");
    let bytes = elf_shared_lib_with_dynsym(&rodata, &refs(&f.symbols), &[]);
    let s = scan(tree(&[("lib/libwaybill-fixture_lzma.so.5".to_string(), bytes)]));
    assert_eq!(purls_named(&s, "liblzma"), ["pkg:generic/liblzma@5.4.5"]);
    let c = component(&s, "pkg:generic/liblzma@5.4.5");
    let n = f.symbols.len();
    assert_eq!(prop(c, "waybill:fingerprint-symbols-matched"), Some(format!("{n}/{n}").as_str()));
    let line = log_line(&s, "binary tier bundled-library fingerprints (spec 1685)");
    assert!(line.contains("corroborated=1"), "{line}");
}

/// FR-005: with the external corpus opted in (offline, empty cache, so the
/// opt-in path falls back), the bundled-library table still applies.
#[test]
fn s1685_us1_applies_with_the_external_corpus_opted_in() {
    let f = fp("libnl");
    let cache = tempfile::tempdir().unwrap();
    let s = scan_env(
        tree(&[bundled("nl", &refs(&f.symbols), &[])]),
        &[("WAYBILL_FINGERPRINTS_CACHE_DIR", cache.path())],
        &[("WAYBILL_FINGERPRINTS_CORPUS", "true"), ("WAYBILL_OFFLINE", "true")],
    );
    assert_eq!(purls_named(&s, "libnl"), ["pkg:generic/libnl"]);
    let c = component(&s, "pkg:generic/libnl");
    assert!(prop(c, "waybill:fingerprint-corpus-sha").is_none(), "the bundled table carries no corpus annotation");
}

// ---------------------------------------------------------------------
// US3: fingerprints do not misidentify
// ---------------------------------------------------------------------

#[test]
fn s1685_us3_one_below_the_required_count_is_not_identified() {
    let f = fp("libcap");
    let s = scan(tree(&[bundled("cap", &refs(&f.symbols[..f.required - 1]), &[])]));
    assert!(purls_named(&s, "libcap").is_empty());
}

/// FR-012: a program importing every selected symbol defines none of them.
#[test]
fn s1685_us3_a_program_importing_the_api_is_not_identified() {
    let f = fp("libcap");
    let s = scan(tree(&[bundled("capuser", &[], &refs(&f.symbols))]));
    assert!(purls_named(&s, "libcap").is_empty());
}

/// Clarification Q1 kept the existing 7 matching on imports; spec 1688
/// (#1814) reversed that: they too count only symbols the file defines.
/// zlib's 10 fingerprint symbols, imported only, give no `pkg:generic/zlib`;
/// the same symbols defined (the control) still do.
#[test]
fn s1685_us3_the_existing_seven_count_defined_symbols_since_spec_1688() {
    let zlib = [
        "adler32", "compress", "crc32", "deflate", "deflateEnd", "deflateInit_", "inflate", "inflateEnd", "inflateInit_",
        "uncompress",
    ];
    let s = scan(tree(&[bundled("zuser", &[], &zlib)]));
    assert!(purls_named(&s, "zlib").is_empty());
    let s = scan(tree(&[bundled("zcopy", &zlib, &[])]));
    assert_eq!(purls_named(&s, "zlib"), ["pkg:generic/zlib"]);
}

#[test]
fn s1685_us3_two_libraries_in_one_file_are_both_identified() {
    let (z, e) = (fp("zstd"), fp("expat"));
    let mut both = z.symbols.clone();
    both.extend(e.symbols.clone());
    let s = scan(tree(&[bundled("zx", &refs(&both), &[])]));
    assert_eq!(purls_named(&s, "zstd"), ["pkg:generic/zstd"]);
    assert_eq!(purls_named(&s, "expat"), ["pkg:generic/expat"]);
    for lib in ["zstd", "expat"] {
        assert!(prop(component(&s, &format!("pkg:generic/{lib}")), "waybill:fingerprint-also-matched").is_none());
    }
}

/// FR-006: the symbol order in the file does not change the identification.
/// (The file's own component differs: its bytes, so its hash, differ.)
#[test]
fn s1685_us3_symbol_order_does_not_change_the_identification() {
    let f = fp("libmount");
    let mut reversed = f.symbols.clone();
    reversed.reverse();
    let a = scan(tree(&[bundled("mount", &refs(&f.symbols), &[])]));
    let b = scan(tree(&[bundled("mount", &refs(&reversed), &[])]));
    let ident = |s: &Scan| {
        let mut c = component(s, "pkg:generic/libmount").clone();
        c.as_object_mut().unwrap().remove("bom-ref");
        // The occurrence records the file's sha256, which its bytes change.
        c["evidence"].as_object_mut().unwrap().remove("occurrences");
        c
    };
    assert_eq!(ident(&a), ident(&b));
}

/// Research R3: the new table matches ELF only. A Mach-O dylib defining
/// libcap's API is not identified by it. Control: the same dylib defines
/// zlib's 10 fingerprint symbols, which the existing path reads from Mach-O,
/// so zlib's identification shows the file's symbols were read at all.
#[test]
fn s1685_us3_a_macho_dylib_is_not_matched() {
    let f = fp("libcap");
    let mut defined = refs(&f.symbols);
    defined.extend([
        "adler32", "compress", "crc32", "deflate", "deflateEnd", "deflateInit_", "inflate", "inflateEnd", "inflateInit_",
        "uncompress",
    ]);
    let s = scan(tree(&[(
        "lib/libwaybill-fixture_cap.dylib".to_string(),
        macho_dylib_with_symbols(b"waybill-fixture\0", &defined, &[]),
    )]));
    assert_eq!(purls_named(&s, "zlib"), ["pkg:generic/zlib"], "control: the dylib's symbols are read");
    assert!(purls_named(&s, "libcap").is_empty());
}

// ---------------------------------------------------------------------
// US2: a library already identified is not duplicated
// ---------------------------------------------------------------------

fn pc(version: &str) -> Vec<u8> {
    format!("Version: {version}\n").into_bytes()
}

/// A record named as the library and listing the file: one component, the
/// record's, carrying the fingerprint.
#[test]
fn s1685_us2_a_record_naming_the_library_absorbs_the_fingerprint() {
    let f = fp("libblkid");
    let s = scan(tree(&[
        ("lib/libblkid.so.1".to_string(), elf_bundled_lib("libblkid.so.1", &refs(&f.symbols), &[], VERSION)),
        ("lib/pkgconfig/blkid.pc".to_string(), pc("2.42.1")),
    ]));
    assert!(purls_named(&s, "libblkid").is_empty(), "no versionless duplicate");
    assert_eq!(purls_named(&s, "blkid"), ["pkg:generic/blkid@2.42.1"]);
    let c = component(&s, "pkg:generic/blkid@2.42.1");
    assert_eq!(prop(c, "waybill:source-mechanism"), Some("pkg-config"));
    assert!(prop(c, "waybill:fingerprint-symbols-matched").is_some());
    assert!(prop(c, "waybill:record-declared-name").is_none());
    let line = log_line(&s, "bundled-library fingerprint reconciliation (spec 1685)");
    assert!(line.contains("merged=1"), "{line}");
}

/// FR-013: a renamed record listing only the fingerprinted file takes the
/// library's name and keeps its own in C253.
#[test]
fn s1685_us2_a_renamed_record_takes_the_library_name() {
    let f = fp("libblkid");
    let s = scan(tree(&[
        bundled("blkid", &refs(&f.symbols), &[]),
        ("lib/pkgconfig/waybill-fixture_blkid.pc".to_string(), pc("2.42.1")),
    ]));
    assert!(purls_named(&s, "waybill-fixture_blkid").is_empty());
    assert_eq!(purls_named(&s, "libblkid"), ["pkg:generic/libblkid@2.42.1"]);
    let c = component(&s, "pkg:generic/libblkid@2.42.1");
    assert_eq!(c["name"], "libblkid");
    assert_eq!(prop(c, "waybill:record-declared-name"), Some("waybill-fixture_blkid"));
    assert_eq!(prop(c, "waybill:source-mechanism"), Some("pkg-config"));
    assert!(prop(c, "waybill:fingerprint-symbols-matched").is_some());
    let line = log_line(&s, "bundled-library fingerprint reconciliation (spec 1685)");
    assert!(line.contains("renamed=1"), "{line}");
}

// ---------------------------------------------------------------------
// The fixture helper (T010)
// ---------------------------------------------------------------------

/// `elf_bundled_lib` reads back as built: soname, defined and undefined
/// `.dynsym` entries, and a version definition naming the private version.
#[test]
fn s1685_helper_reads_back() {
    use object::{Object, ObjectSection, ObjectSymbol};
    let bytes = elf_bundled_lib("libwaybill-fixture_x.so.1", &["a_fn", "b_fn"], &["c_fn"], VERSION);
    let file = object::File::parse(&*bytes).unwrap();
    let defined: Vec<&str> =
        file.dynamic_symbols().filter(|s| !s.is_undefined()).map(|s| s.name().unwrap()).collect();
    let undefined: Vec<&str> =
        file.dynamic_symbols().filter(|s| s.is_undefined()).map(|s| s.name().unwrap()).collect();
    assert_eq!((defined, undefined), (vec!["a_fn", "b_fn"], vec!["c_fn"]));
    let verdef = file.section_by_name(".gnu.version_d").unwrap().data().unwrap();
    assert_eq!(verdef.len(), 2 * 28);
    let dynstr = file.section_by_name(".dynstr").unwrap().data().unwrap();
    for name in ["libwaybill-fixture_x.so.1", VERSION] {
        assert!(dynstr.windows(name.len()).any(|w| w == name.as_bytes()), "{name}");
    }
    let dynamic = file.section_by_name(".dynamic").unwrap().data().unwrap();
    assert_eq!(u64::from_le_bytes(dynamic[..8].try_into().unwrap()), 14, "DT_SONAME first");
}
