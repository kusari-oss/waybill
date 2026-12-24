//! Spec 1969 (#2005): a pkg-config module's `Name:` line is identity
//! evidence. LibreSSL ships `openssl.pc`, `libcrypto.pc` and `libssl.pc` for
//! compatibility; their `Name:` says `LibreSSL`, so they are LibreSSL's, not
//! OpenSSL's. The `.pc` texts below are the projects' own: LibreSSL portable
//! v4.4.1's templates and OpenSSL 3.6.5 as Homebrew installs it, with the
//! prefix made relative (`${pcfiledir}/../..`).

#![cfg(test)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::process::Command;

use common::installed_lib::elf_shared_lib;
use serde_json::Value;

const ROOT: &str = "waybill-fixture-root";

const HEAD: &str = "prefix=${pcfiledir}/../..\nexec_prefix=${prefix}\nlibdir=${exec_prefix}/lib\nincludedir=${prefix}/include\n\n";

fn libressl(module: &str, version: &str) -> String {
    let body = match module {
        "openssl" => "Name: LibreSSL\nDescription: Secure Sockets Layer and cryptography libraries and tools\nVersion: {v}\nRequires: libssl libcrypto\n",
        "libcrypto" => "Name: LibreSSL-libcrypto\nDescription: LibreSSL cryptography library\nVersion: {v}\nLibs: -L${libdir} -lcrypto\nCflags: -I${includedir}\n",
        "libssl" => "Name: LibreSSL-libssl\nDescription: Secure Sockets Layer and cryptography libraries\nVersion: {v}\nRequires.private: libcrypto\nLibs: -L${libdir} -lssl\nCflags: -I${includedir}\n",
        "libtls" => "Name: LibreSSL-libtls\nDescription: Secure communications using the TLS socket protocol.\nVersion: {v}\nLibs: -L${libdir} -ltls\nCflags: -I${includedir}\n",
        _ => unreachable!(),
    };
    format!("{HEAD}{}", body.replace("{v}", version))
}

fn openssl(module: &str, version: &str) -> String {
    let body = match module {
        "openssl" => "Name: OpenSSL\nDescription: Secure Sockets Layer and cryptography libraries and tools\nVersion: {v}\nRequires: libssl libcrypto\n",
        "libcrypto" => "Name: OpenSSL-libcrypto\nDescription: OpenSSL cryptography library\nVersion: {v}\nLibs: -L${libdir} -lcrypto\nLibs.private: \nCflags: -I${includedir}\n",
        "libssl" => "Name: OpenSSL-libssl\nDescription: Secure Sockets Layer and cryptography libraries\nVersion: {v}\nRequires.private: libcrypto\nLibs: -L${libdir} -lssl\nCflags: -I${includedir}\n",
        _ => unreachable!(),
    };
    format!("{HEAD}{}", body.replace("{v}", version))
}

/// `(path under ROOT, contents)` for every module of `fork` at `prefix`.
fn modules(fork: fn(&str, &str) -> String, prefix: &str, version: &str, names: &[&str]) -> Vec<(String, Vec<u8>)> {
    names
        .iter()
        .map(|m| (format!("{prefix}/lib/pkgconfig/{m}.pc"), fork(m, version).into_bytes()))
        .collect()
}

struct Scan {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
}

fn scan(files: &[(String, Vec<u8>)]) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files {
        let p = dir.path().join(ROOT).join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let names = ["waybill.cdx.json", "waybill.spdx.json", "waybill.spdx3.json"];
    let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(dir.path().join(ROOT))
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .current_dir(out.path())
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |n: &str| -> Value { serde_json::from_slice(&std::fs::read(out.path().join(n)).unwrap()).unwrap() };
    Scan { cdx: read(names[0]), spdx23: read(names[1]), spdx3: read(names[2]) }
}

/// Every CycloneDX component, `metadata.component` and nested ones included.
fn components(cdx: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = Vec::new();
    if cdx.pointer("/metadata/component/bom-ref").is_some() {
        stack.push(&cdx["metadata"]["component"]);
    }
    stack.extend(cdx["components"].as_array().into_iter().flatten());
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

/// The components whose purl, without qualifiers, is `purl`.
fn named<'a>(s: &'a Scan, purl: &str) -> Vec<&'a Value> {
    components(&s.cdx)
        .into_iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| p.split('?').next() == Some(purl)))
        .collect()
}

fn one<'a>(s: &'a Scan, purl: &str) -> &'a Value {
    let found = named(s, purl);
    assert_eq!(found.len(), 1, "exactly one {purl}; the document has {:?}", purls(s));
    found[0]
}

fn purls(s: &Scan) -> BTreeSet<String> {
    components(&s.cdx).into_iter().filter_map(|c| c["purl"].as_str().map(str::to_string)).collect()
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn source_files(c: &Value) -> Vec<String> {
    prop(c, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

/// The package purls of the SPDX 2.3 and SPDX 3 documents.
fn spdx_purls(s: &Scan) -> (BTreeSet<String>, BTreeSet<String>) {
    let s23 = s.spdx23["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str().map(str::to_string))
        .collect();
    let s3 = s.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .collect();
    (s23, s3)
}

const LIBRESSL_MODULES: &[&str] = &["openssl", "libcrypto", "libssl", "libtls"];

/// US1: LibreSSL's modules are LibreSSL's. Before spec 1969 the scan reported
/// `pkg:generic/openssl@4.4.1` with OpenSSL's CPE (#2005).
#[test]
fn s1969_libressl_is_libressl() {
    let s = scan(&modules(libressl, "libressl/4.4.1", "4.4.1", LIBRESSL_MODULES));
    for c in components(&s.cdx) {
        assert!(
            !c["cpe"].as_str().is_some_and(|x| x.starts_with("cpe:2.3:a:openssl:openssl")),
            "{} carries OpenSSL's CPE",
            c["purl"]
        );
    }
    let lib = one(&s, "pkg:generic/libressl@4.4.1");
    assert_eq!(lib["cpe"], "cpe:2.3:a:openbsd:libressl:4.4.1:*:*:*:*:*:*:*");
    let files = source_files(lib);
    for m in ["openssl.pc", "libcrypto.pc", "libssl.pc"] {
        assert!(files.iter().any(|f| f.ends_with(m)), "{m} in {files:?}");
    }
    let tls = one(&s, "pkg:generic/libtls@4.4.1");
    assert_eq!(tls["cpe"], "cpe:2.3:a:openbsd:libressl:4.4.1:*:*:*:*:*:*:*", "libtls is unchanged");
    for gone in ["pkg:generic/openssl@4.4.1", "pkg:generic/libcrypto@4.4.1", "pkg:generic/libssl@4.4.1"] {
        assert!(named(&s, gone).is_empty(), "{gone} remains: {:?}", purls(&s));
    }
    let (s23, s3) = spdx_purls(&s);
    let cdx: BTreeSet<String> = purls(&s).into_iter().filter(|p| p.starts_with("pkg:generic/lib")).collect();
    assert_eq!(cdx, s23.iter().filter(|p| p.starts_with("pkg:generic/lib")).cloned().collect());
    assert_eq!(cdx, s3.iter().filter(|p| p.starts_with("pkg:generic/lib")).cloned().collect());
    let errors = common::cdx_schema::cdx_validation_errors(&s.cdx);
    assert!(errors.is_empty(), "{errors:?}");
}

/// FR-003: the renamed records and LibreSSL's own banner identification are
/// one component.
#[test]
fn s1969_libressl_merges_with_its_banner() {
    let mut files = modules(libressl, "libressl/4.4.1", "4.4.1", LIBRESSL_MODULES);
    files.push((
        "libressl/4.4.1/lib/libcrypto.so.56".to_string(),
        elf_shared_lib(b"waybill-fixture-leading\0LibreSSL 4.4.1\0"),
    ));
    let s = scan(&files);
    let lib = one(&s, "pkg:generic/libressl@4.4.1");
    let techniques: BTreeSet<&str> = lib["evidence"]["identity"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|i| i["methods"].as_array().into_iter().flatten())
        .filter_map(|m| m["technique"].as_str())
        .collect();
    assert!(techniques.contains("manifest-analysis"), "{techniques:?}");
    assert!(techniques.contains("binary-analysis"), "the banner merged: {techniques:?}");
}

/// US1 scenario 2: OpenSSL's own `openssl.pc` is unchanged.
#[test]
fn s1969_openssl_is_unchanged() {
    let s = scan(&modules(openssl, "openssl/3.6.5", "3.6.5", &["openssl"]));
    let c = one(&s, "pkg:generic/openssl@3.6.5");
    assert_eq!(c["cpe"], "cpe:2.3:a:openssl:openssl:3.6.5:*:*:*:*:*:*:*");
    assert_eq!(prop(c, "waybill:pkg-config-name"), None);
}

/// FR-005: a `Name:` naming no corpus library, the library the file name
/// already resolves to, or no `Name:` at all: the component main writes.
#[test]
fn s1969_controls_change_nothing() {
    let pc = |name: Option<&str>, version: &str| -> Vec<u8> {
        let mut t = HEAD.to_string();
        if let Some(n) = name {
            t.push_str(&format!("Name: {n}\n"));
        }
        t.push_str(&format!("Version: {version}\n"));
        t.into_bytes()
    };
    let s = scan(&[
        ("x/lib/pkgconfig/glib-2.0.pc".into(), pc(Some("GLib"), "2.84.0")),
        ("x/lib/pkgconfig/sqlite3.pc".into(), pc(Some("SQLite"), "3.51.3")),
        ("x/lib/pkgconfig/waybill-fixture-noname.pc".into(), pc(None, "1.0")),
    ]);
    assert_eq!(one(&s, "pkg:generic/glib-2.0@2.84.0")["cpe"], Value::Null);
    assert_eq!(one(&s, "pkg:generic/sqlite3@3.51.3")["cpe"], "cpe:2.3:a:sqlite:sqlite:3.51.3:*:*:*:*:*:*:*");
    one(&s, "pkg:generic/waybill-fixture-noname@1.0");
    for c in components(&s.cdx) {
        assert_eq!(prop(c, "waybill:pkg-config-name"), None, "{}", c["purl"]);
    }
}

/// US2: OpenSSL's `libcrypto.pc` and `libssl.pc` are OpenSSL's.
#[test]
fn s1969_openssl_shared_names_join_openssl() {
    let s = scan(&modules(openssl, "openssl/3.6.5", "3.6.5", &["openssl", "libcrypto", "libssl"]));
    let c = one(&s, "pkg:generic/openssl@3.6.5");
    assert_eq!(c["cpe"], "cpe:2.3:a:openssl:openssl:3.6.5:*:*:*:*:*:*:*");
    let files = source_files(c);
    for m in ["openssl.pc", "libcrypto.pc", "libssl.pc"] {
        assert!(files.iter().any(|f| f.ends_with(m)), "{m} in {files:?}");
    }
    assert!(named(&s, "pkg:generic/libcrypto@3.6.5").is_empty(), "{:?}", purls(&s));
    assert!(named(&s, "pkg:generic/libssl@3.6.5").is_empty(), "{:?}", purls(&s));
}

/// US2 edge case: both forks installed side by side.
#[test]
fn s1969_two_forks_side_by_side() {
    let mut files = modules(openssl, "openssl/3.6.5", "3.6.5", &["openssl", "libcrypto", "libssl"]);
    files.extend(modules(libressl, "libressl/4.4.1", "4.4.1", LIBRESSL_MODULES));
    let s = scan(&files);
    assert_eq!(one(&s, "pkg:generic/openssl@3.6.5")["cpe"], "cpe:2.3:a:openssl:openssl:3.6.5:*:*:*:*:*:*:*");
    assert_eq!(one(&s, "pkg:generic/libressl@4.4.1")["cpe"], "cpe:2.3:a:openbsd:libressl:4.4.1:*:*:*:*:*:*:*");
    for c in components(&s.cdx) {
        let p = c["purl"].as_str().unwrap_or_default();
        let cpe = c["cpe"].as_str().unwrap_or_default();
        assert!(!(p.contains("@4.4.1") && cpe.contains("openssl:openssl")), "{p} {cpe}");
        assert!(!(p.contains("@3.6.5") && cpe.contains("libressl")), "{p} {cpe}");
    }
}

/// FR-002 / FR-004: a `Name:` naming no library, or naming a shared name,
/// names nothing; the record stays as it is today.
#[test]
fn s1969_a_shared_name_naming_nothing_stays() {
    let pc = |name: &str| format!("{HEAD}Name: {name}\nVersion: 1.0.0\nLibs: -L${{libdir}} -lcrypto\n").into_bytes();
    let s = scan(&[
        ("a/lib/pkgconfig/libcrypto.pc".into(), pc("waybill-fixture-crypto")),
        ("b/lib/pkgconfig/libcrypto.pc".into(), format!("{HEAD}Name: libcrypto\nVersion: 2.0.0\n").into_bytes()),
    ]);
    for v in ["1.0.0", "2.0.0"] {
        let c = one(&s, &format!("pkg:generic/libcrypto@{v}"));
        assert_eq!(c["cpe"], Value::Null, "{v}");
        assert_eq!(prop(c, "waybill:pkg-config-name"), None, "{v}");
    }
}

/// Contract: another module's `Requires:` on a renamed module reaches the
/// merged component.
#[test]
fn s1969_requires_reaches_the_merged_component() {
    let mut files = modules(openssl, "openssl/3.6.5", "3.6.5", &["openssl", "libcrypto", "libssl"]);
    files.push((
        "openssl/3.6.5/lib/pkgconfig/waybill-fixture-app.pc".into(),
        format!("{HEAD}Name: waybill-fixture-app\nVersion: 1.0\nRequires: libcrypto\n").into_bytes(),
    ));
    let s = scan(&files);
    let app = one(&s, "pkg:generic/waybill-fixture-app@1.0")["bom-ref"].as_str().unwrap().to_string();
    let openssl_ref = one(&s, "pkg:generic/openssl@3.6.5")["bom-ref"].as_str().unwrap().to_string();
    let deps = s.cdx["dependencies"].as_array().unwrap();
    let app_deps: Vec<&str> = deps
        .iter()
        .find(|d| d["ref"] == app.as_str())
        .and_then(|d| d["dependsOn"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    assert!(app_deps.contains(&openssl_ref.as_str()), "{app_deps:?}");
    assert!(!app_deps.iter().any(|d| d.contains("libcrypto")), "{app_deps:?}");
}

/// C336: the `Name:` lines that decided the identity, the same in all three
/// formats: natively in CycloneDX (the `manifest-analysis` method's `value`),
/// as an annotation in SPDX 2.3 and 3. CycloneDX 1.6 and 1.7 both validate.
#[test]
fn s1969_c336_in_three_formats() {
    let files = modules(libressl, "libressl/4.4.1", "4.4.1", LIBRESSL_MODULES);
    let s = scan(&files);
    let row = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == "C336").expect("C336 registered");
    let (a, b, c) = ((row.cdx)(&s.cdx), (row.spdx23)(&s.spdx23), (row.spdx3)(&s.spdx3));
    assert_eq!(a.len(), 3, "three Name: lines: {a:?}");
    assert_eq!(a, b, "CycloneDX and SPDX 2.3");
    assert_eq!(a, c, "CycloneDX and SPDX 3");

    let lib = one(&s, "pkg:generic/libressl@4.4.1");
    assert_eq!(prop(lib, "waybill:pkg-config-name"), None, "not a CycloneDX property");
    let value = lib["evidence"]["identity"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["field"] == "purl")
        .flat_map(|i| i["methods"].as_array().into_iter().flatten())
        .find(|m| m["technique"] == "manifest-analysis")
        .and_then(|m| m["value"].as_str())
        .unwrap();
    assert_eq!(
        value,
        "Name: LibreSSL-libcrypto (libressl/4.4.1/lib/pkgconfig/libcrypto.pc); \
         Name: LibreSSL-libssl (libressl/4.4.1/lib/pkgconfig/libssl.pc); \
         Name: LibreSSL (libressl/4.4.1/lib/pkgconfig/openssl.pc)"
    );
    let errors = common::cdx_schema::cdx_validation_errors(&s.cdx);
    assert!(errors.is_empty(), "{errors:?}");

    // CycloneDX 1.7: the same evidence, valid against its own schema.
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in &files {
        let p = dir.path().join(ROOT).join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(dir.path().join(ROOT))
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--cyclonedx-version", "1.7"])
        .current_dir(out.path())
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let cdx17: Value = serde_json::from_slice(&std::fs::read(out.path().join("waybill.cdx.json")).unwrap()).unwrap();
    let errors = common::cdx_schema::cdx17_validation_errors(&cdx17);
    assert!(errors.is_empty(), "{errors:?}");
}

/// Clarification 4: a file name the corpus does not list decides nothing,
/// even when its `Name:` prefix names a library. libnl's sub-library
/// modules (`libnl-genl-3.0.pc`, `Name: libnl-genl`) stay as they are; the
/// ROCm SDK's census found five such modules merging into `libnl` before the
/// rule was narrowed.
#[test]
fn s1969_an_unlisted_file_name_is_unchanged() {
    let pc = |name: &str| format!("{HEAD}Name: {name}\nVersion: 3.12.0\nLibs: -L${{libdir}} -lnl-genl-3\n").into_bytes();
    let s = scan(&[("x/lib/pkgconfig/libnl-genl-3.0.pc".into(), pc("libnl-genl"))]);
    let c = one(&s, "pkg:generic/libnl-genl-3.0@3.12.0");
    assert_eq!(c["cpe"], Value::Null);
    assert_eq!(prop(c, "waybill:pkg-config-name"), None);
    assert!(named(&s, "pkg:generic/libnl@3.12.0").is_empty(), "{:?}", purls(&s));
}
