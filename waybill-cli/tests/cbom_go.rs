//! Spec 1961 (#1810): a cryptographic inventory for Go, with
//! `sbom scan --cbom`.
//!
//! Fixtures use `waybill-fixture-*` names. Scans run offline; test roots
//! are canonicalized (#1977). Tests that build Go binaries need `go` on
//! `PATH`; without it they print `S1961-GO-TOOLCHAIN-ABSENT` and return.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};

use common::cdx_schema::{cdx17_validation_errors, cdx_validation_errors};
use common::installed_lib::{scan_with, Docs};
use serde_json::Value;

const STDLIB: &str = "pkg:golang/stdlib@v1.27";
const X_CRYPTO: &str = "pkg:golang/golang.org/x/crypto@v0.31.0";

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cbom_go").join(rel)
}

/// A canonicalized copy of a fixture directory.
fn copy_of(rel: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap().join("waybill-fixture-root");
    copy_dir(&fixture(rel), &root);
    (dir, root)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            std::fs::copy(e.path(), &target).unwrap();
        }
    }
}

/// The cryptographic-asset components of a CycloneDX document, by name.
fn assets(cdx: &Value) -> Vec<&Value> {
    let mut v: Vec<&Value> = cdx["components"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"] == "cryptographic-asset")
        .collect();
    v.sort_by_key(|c| c["name"].as_str().unwrap_or_default().to_string());
    v
}

fn names(cdx: &Value) -> Vec<String> {
    assets(cdx).iter().map(|c| c["name"].as_str().unwrap().to_string()).collect()
}

fn asset<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    assets(cdx).into_iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no asset {name}"))
}

fn occurrences(a: &Value) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = a["evidence"]["occurrences"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| (o["location"].as_str().unwrap().to_string(), o["additionalContext"].as_str().unwrap().to_string()))
        .collect();
    v.sort();
    v
}

fn evidence(a: &Value) -> Option<&str> {
    a["properties"].as_array()?.iter().find(|p| p["name"] == "waybill:crypto-evidence")?["value"].as_str()
}

/// What `provider`'s dependency entry provides, as asset names.
fn provided_by(cdx: &Value, provider: &str) -> Vec<String> {
    let by_ref: std::collections::HashMap<&str, &str> = assets(cdx)
        .iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?, c["name"].as_str()?)))
        .collect();
    let mut v: Vec<String> = cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == provider)
        .flat_map(|d| d["provides"].as_array().into_iter().flatten().filter_map(|r| by_ref.get(r.as_str()?).map(|n| n.to_string())))
        .collect();
    v.sort();
    v
}

fn cbom(root: &Path, extra: &[&str]) -> Docs {
    let mut args = vec!["--cbom"];
    args.extend_from_slice(extra);
    scan_with("--path", root, &args)
}

// ---------------------------------------------------------------------
// US1: the cryptography a Go project's source uses
// ---------------------------------------------------------------------

/// One `--cbom` scan of a tree: what the tree is, the tree, and the documents.
struct CbomScan {
    what: &'static str,
    _d: tempfile::TempDir,
    root: PathBuf,
    docs: Docs,
}

fn cbom_scan(what: &'static str, (_d, root): (tempfile::TempDir, PathBuf)) -> CbomScan {
    let docs = cbom(&root, &[]);
    CbomScan { what, _d, root, docs }
}

#[test]
fn the_source_cbom_scan_passes_every_check() {
    common::checks::run(
        &cbom_scan("source", copy_of("source")),
        &[
            ("s1961_us1_source_imports_become_assets", s1961_us1_source_imports_become_assets),
            ("s1961_us1_valid_cyclonedx_1_6_and_1_7", s1961_us1_valid_cyclonedx_1_6_and_1_7),
            ("s1961_us5_the_three_formats_agree", s1961_us5_the_three_formats_agree),
        ],
    );
}

/// SC-001: every crypto import is an asset and nothing else is: no DES from
/// a comment or a string, nothing from `crypto/rand` or internals.
fn s1961_us1_source_imports_become_assets(s: &CbomScan) {
    let docs = &s.docs;
    assert_eq!(names(&docs.cdx), ["AES", "Argon2", "MD5", "SHA-224", "SHA-256", "TLS"]);

    let sha = asset(&docs.cdx, "SHA-256");
    assert_eq!(
        occurrences(sha),
        [
            ("main.go".to_string(), "imported".to_string()),
            ("util/hash.go".to_string(), "imported".to_string()),
            ("util/hash_test.go".to_string(), "imported, test".to_string()),
        ],
        "one asset, one occurrence per file"
    );
    assert!(sha.get("scope").is_none(), "imported from production code too, so not test-only");
    let md5 = asset(&docs.cdx, "MD5");
    assert_eq!(md5["scope"], "excluded", "test-only (analysis U1)");
    assert_eq!(occurrences(md5), [("util/hash_test.go".to_string(), "imported, test".to_string())]);
    for a in assets(&docs.cdx) {
        assert_eq!(evidence(a), Some("imported"), "{}", a["name"]);
        assert!(a["bom-ref"].as_str().unwrap().starts_with("crypto/"), "{}", a["bom-ref"]);
    }
    assert_eq!(asset(&docs.cdx, "TLS")["cryptoProperties"], serde_json::json!({"assetType": "protocol", "protocolProperties": {"type": "tls"}}));

    assert_eq!(provided_by(&docs.cdx, STDLIB), ["AES", "MD5", "SHA-224", "SHA-256", "TLS"]);
    assert_eq!(provided_by(&docs.cdx, X_CRYPTO), ["Argon2"]);
    let composition = docs.cdx["compositions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["assemblies"].as_array().is_some_and(|a| a.iter().any(|r| r.as_str().is_some_and(|r| r.starts_with("crypto/")))))
        .expect("the crypto composition");
    assert_eq!(composition["aggregate"], "incomplete");
    assert_eq!(composition["assemblies"].as_array().unwrap().len(), 6);
}

/// SC-005: the documents validate against CycloneDX 1.6 and 1.7; 1.7's
/// `algorithmFamily` appears only in 1.7.
fn s1961_us1_valid_cyclonedx_1_6_and_1_7(s: &CbomScan) {
    let v16 = &s.docs;
    assert_eq!(cdx_validation_errors(&v16.cdx), Vec::<String>::new());
    assert!(asset(&v16.cdx, "SHA-256")["cryptoProperties"]["algorithmProperties"].get("algorithmFamily").is_none());
    let v17 = cbom(&s.root, &["--cyclonedx-version", "1.7"]);
    assert_eq!(cdx17_validation_errors(&v17.cdx), Vec::<String>::new());
    assert_eq!(asset(&v17.cdx, "SHA-256")["cryptoProperties"]["algorithmProperties"]["algorithmFamily"], "SHA-2");
}

/// FR-014, FR-016: without `--cbom` nothing crypto appears.
#[test]
fn s1961_us1_without_cbom_nothing_changes() {
    let (_d, root) = copy_of("source");
    let docs = scan_with("--path", &root, &[]);
    assert!(assets(&docs.cdx).is_empty());
    for (format, text) in [("CycloneDX", docs.cdx.to_string()), ("SPDX 2.3", docs.spdx23.to_string()), ("SPDX 3", docs.spdx3.to_string())] {
        assert!(!text.contains("waybill:crypto") && !text.contains("crypto/algorithm/") && !text.contains("cryptographic-asset"), "{format}");
    }
}

/// Contract `cli.md`: `--cbom` is refused with `--no-package-db`, before a
/// document is written.
#[test]
fn s1961_us1_cbom_is_refused_without_the_package_readers() {
    let (dir, root) = copy_of("source");
    let out = dir.path().join("out.cdx.json");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_waybill"))
        .args(["--offline", "sbom", "scan", "--cbom", "--no-package-db", "--path"])
        .arg(&root)
        .arg("--output")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("--cbom cannot be used with --no-package-db"));
    assert!(!out.exists());
}

// ---------------------------------------------------------------------
// US2: the cryptography a Go binary contains
// ---------------------------------------------------------------------

/// A canonicalized root holding `files` (name → bytes).
fn root_with(files: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap().join("waybill-fixture-root");
    for (name, bytes) in files {
        let p = root.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    (dir, root)
}

fn fixture_binary(name: &str) -> Vec<u8> {
    std::fs::read(common::fixture_path(&format!("go/binaries/{name}"))).unwrap()
}

/// Every asset's occurrences, as (location, context), and its level.
fn locations(cdx: &Value) -> std::collections::BTreeSet<(String, String)> {
    assets(cdx).iter().flat_map(|a| occurrences(a)).collect()
}

fn stdlib_provides(cdx: &Value) -> Vec<String> {
    let stdlib: Vec<String> = cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["ref"].as_str())
        .filter(|r| r.starts_with("pkg:golang/stdlib@"))
        .map(String::from)
        .collect();
    stdlib.iter().flat_map(|s| provided_by(cdx, s)).collect()
}

/// SC-002: a stripped binary gives the same assets as the unstripped one,
/// ML-KEM among them; the darwin build is read too. Every occurrence is
/// `linked`, at the binary, and the binary's stdlib component provides
/// every asset.
#[test]
fn s1961_us2_fixture_binaries_stripped_or_not() {
    let mut seen = Vec::new();
    for name in ["hello-linux-amd64", "stripped-hello-linux-amd64", "hello-darwin-arm64"] {
        let (_d, root) = root_with(&[(name, &fixture_binary(name))]);
        let docs = cbom(&root, &[]);
        let found = names(&docs.cdx);
        assert!(found.contains(&"ML-KEM".to_string()) && found.contains(&"TLS".to_string()), "{name}: {found:?}");
        assert!(locations(&docs.cdx).iter().all(|(l, c)| l == name && c == "linked"), "{name}");
        for a in assets(&docs.cdx) {
            assert_eq!(evidence(a), Some("linked"));
        }
        assert_eq!(stdlib_provides(&docs.cdx), found, "{name}: the stdlib component provides every asset");
        seen.push(found);
    }
    assert_eq!(seen[0], seen[1], "stripping changes nothing");
}

/// Builds `program` from `tests/fixtures/cbom_go/programs/` into `out`,
/// stripped. `false` (and the marker) when there is no Go toolchain.
fn go_build(program: &str, out: &Path) -> bool {
    match std::process::Command::new("go").arg("version").output() {
        Ok(o) if o.status.success() => {}
        _ => {
            println!("S1961-GO-TOOLCHAIN-ABSENT");
            return false;
        }
    }
    let src = tempfile::tempdir().unwrap();
    copy_dir(&fixture("programs"), src.path());
    let o = std::process::Command::new("go")
        .args(["build", "-trimpath", "-ldflags=-s -w", "-o"])
        .arg(out)
        .arg(format!("./{program}"))
        .current_dir(src.path())
        .env("CGO_ENABLED", "0")
        .env("GOTOOLCHAIN", "local")
        .env("GOFLAGS", "-mod=mod")
        .output()
        .unwrap();
    assert!(o.status.success(), "go build {program}: {}", String::from_utf8_lossy(&o.stderr));
    true
}

/// A program with no crypto gives no asset; one using SHA-256 gives the
/// assets its package provides, and nothing from `crypto/internal`.
#[test]
fn s1961_us2_built_programs() {
    let (_d, root) = root_with(&[]);
    std::fs::create_dir_all(&root).unwrap();
    if !go_build("none", &root.join("none")) {
        return;
    }
    let docs = cbom(&root, &[]);
    assert!(assets(&docs.cdx).is_empty(), "{:?}", names(&docs.cdx));

    let (_d2, root2) = root_with(&[]);
    std::fs::create_dir_all(&root2).unwrap();
    assert!(go_build("sha", &root2.join("sha")));
    let docs = cbom(&root2, &[]);
    assert_eq!(names(&docs.cdx), ["SHA-224", "SHA-256"]);
    assert!(!docs.cdx.to_string().contains("crypto/internal"));
}

/// A Go binary inside a tar archive: its occurrences are located at
/// `<archive>!/<member>`, and its own stdlib component provides them.
#[test]
fn s1961_us2_a_binary_inside_an_archive() {
    let binary = fixture_binary("stripped-hello-linux-amd64");
    let archive = common::archives::tar(&[common::archives::file("bin/hello", &binary)]);
    let (_d, root) = root_with(&[("dist/app.tar", &archive)]);
    let docs = cbom(&root, &[]);
    assert!(names(&docs.cdx).contains(&"ML-KEM".to_string()));
    let at: std::collections::BTreeSet<String> = locations(&docs.cdx).into_iter().map(|(l, _)| l).collect();
    assert_eq!(at.into_iter().collect::<Vec<_>>(), ["dist/app.tar!/bin/hello"]);
    assert_eq!(stdlib_provides(&docs.cdx), names(&docs.cdx));
}

/// A non-Go ELF under `--cbom` gives nothing.
#[test]
fn s1961_us2_a_non_go_binary_gives_nothing() {
    let elf = common::installed_lib::elf_shared_lib(b"crypto/sha256.Sum256\0");
    let (_d, root) = root_with(&[("lib/libwaybill-fixture.so", &elf)]);
    let docs = cbom(&root, &[]);
    assert!(assets(&docs.cdx).is_empty());
}

/// An image: the same assets as the binary on its own, located relative to
/// the image's root.
#[test]
fn s1961_us2_a_binary_in_an_image() {
    let binary = fixture_binary("stripped-hello-linux-amd64");
    let (_d, root) = root_with(&[("hello", &binary)]);
    let alone = names(&cbom(&root, &[]).cdx);
    let (_i, image) = common::synthetic_image::build_synthetic_image(&[common::synthetic_image::ImageFile {
        path: "usr/local/bin/hello",
        content: binary,
    }]);
    let docs = scan_with("--image", &image, &["--cbom"]);
    assert_eq!(names(&docs.cdx), alone);
    let at: std::collections::BTreeSet<String> = locations(&docs.cdx).into_iter().map(|(l, _)| l).collect();
    assert_eq!(at.into_iter().collect::<Vec<_>>(), ["usr/local/bin/hello"]);
}

// ---------------------------------------------------------------------
// US4: secrets never reach a document
// ---------------------------------------------------------------------

/// Deterministic test bytes (a 64-bit LCG): secrets made at test time, so
/// nothing key-shaped is committed.
fn secret_bytes(seed: u64, n: usize) -> Vec<u8> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 56) as u8
        })
        .collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn base64(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in b.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, x)| n | (u32::from(*x) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// SC-003: no key material reaches any format. The tree holds a PEM private
/// key, a Go source file with a key literal (importing `crypto/rsa`, so it
/// is scanned) and a keystore of random bytes.
#[test]
fn s1961_us4_no_key_material() {
    let pem_key = secret_bytes(1, 96);
    let literal = secret_bytes(2, 32);
    let keystore = secret_bytes(3, 256);
    let pem = format!("-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n", base64(&pem_key));
    let source = format!(
        "package main\n\nimport \"crypto/rsa\"\n\nconst waybillFixtureKey = \"{}\"\n\nvar _ = rsa.GenerateKey\n\nfunc main() {{}}\n",
        hex(&literal)
    );
    let (_d, root) = root_with(&[
        ("go.mod", b"module example.invalid/waybill-fixture-secrets\n\ngo 1.27\n"),
        ("main.go", source.as_bytes()),
        ("keys/waybill-fixture.pem", pem.as_bytes()),
        ("keys/waybill-fixture.keystore", &keystore),
    ]);
    let docs = cbom(&root, &[]);
    assert!(names(&docs.cdx).contains(&"RSASSA-PSS".to_string()), "the source file was read");
    let mut needles: Vec<String> = Vec::new();
    for secret in [&pem_key, &literal, &keystore] {
        for encoded in [hex(secret), hex(secret).to_uppercase(), base64(secret)] {
            needles.push(encoded[..32].to_string());
            needles.push(encoded);
        }
    }
    for (format, doc) in [("CycloneDX", &docs.cdx), ("SPDX 2.3", &docs.spdx23), ("SPDX 3", &docs.spdx3)] {
        let text = doc.to_string();
        for n in &needles {
            assert!(!text.contains(n.as_str()), "{format} contains key material {n}");
        }
    }
    // Control: the same search finds the literal's hex where waybill does
    // write it, in a module path.
    let leak = format!("module example.invalid/waybill-fixture-{}\n\ngo 1.27\n", &hex(&literal)[..32]);
    let (_c, control) = root_with(&[("go.mod", leak.as_bytes())]);
    let control = cbom(&control, &[]);
    assert!(control.cdx.to_string().contains(&hex(&literal)[..32]), "the control leaks nothing: the search proves nothing");
}

// ---------------------------------------------------------------------
// US3: what a finding established, and what the scan did not look for
// ---------------------------------------------------------------------

/// C331 from the three formats, which must agree. CycloneDX holds it as a
/// JSON string; SPDX annotations as the object itself.
fn crypto_coverage(docs: &Docs) -> Option<Value> {
    let key = "waybill:crypto-coverage";
    let c = common::installed_lib::cdx_doc_field(&docs.cdx, key);
    let spdx = |doc: &Value| -> Option<Value> {
        doc["annotations"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(doc["@graph"].as_array().into_iter().flatten().filter(|e| e["type"] == "Annotation"))
            .find_map(|a| {
                let env: Value = serde_json::from_str(a["comment"].as_str().or_else(|| a["statement"].as_str())?).ok()?;
                (env["field"] == key).then(|| env["value"].clone())
            })
    };
    assert_eq!(c, spdx(&docs.spdx23), "C331: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(c, spdx(&docs.spdx3), "C331: CycloneDX and SPDX 3 disagree");
    c
}

/// A tree with no Go code: the record says what was looked for, and no
/// asset says anything about cryptography the project does not use.
#[test]
fn s1961_us3_no_go_code_says_what_was_looked_for() {
    let (_d, root) = root_with(&[("README.md", b"waybill-fixture\n")]);
    let docs = cbom(&root, &[]);
    assert!(assets(&docs.cdx).is_empty());
    assert_eq!(
        crypto_coverage(&docs),
        Some(serde_json::json!({
            "binaries_unread": [], "detectors": ["go_crypto"], "evidence": ["imported", "linked"],
            "packages_unmapped": [], "providers_unresolved": 0,
        }))
    );
    assert!(!docs.cdx["compositions"].to_string().contains("crypto/"), "no crypto composition without assets");
    // Without --cbom there is no record.
    assert_eq!(crypto_coverage(&scan_with("--path", &root, &[])), None);
}

/// A crypto package the table does not map is listed, not dropped.
#[test]
fn s1961_us3_an_unmapped_package_is_listed() {
    let (_d, root) = root_with(&[
        ("go.mod", b"module example.invalid/waybill-fixture-unmapped\n\ngo 1.27\n"),
        ("main.go", b"package main\n\nimport _ \"golang.org/x/crypto/waybillfixturenew\"\n\nfunc main() {}\n"),
    ]);
    let docs = cbom(&root, &[]);
    assert!(assets(&docs.cdx).is_empty());
    assert_eq!(crypto_coverage(&docs).unwrap()["packages_unmapped"], serde_json::json!(["golang.org/x/crypto/waybillfixturenew"]));
}

/// An asset imported in source and linked into a binary: its strongest
/// level is `linked`, and each occurrence keeps its own.
#[test]
fn s1961_us3_the_strongest_level_and_each_occurrences_own() {
    let binary = fixture_binary("stripped-hello-linux-amd64");
    let (_d, root) = root_with(&[
        ("go.mod", b"module example.invalid/waybill-fixture-both\n\ngo 1.27\n"),
        ("main.go", b"package main\n\nimport \"crypto/sha256\"\n\nvar _ = sha256.Sum256\n\nfunc main() {}\n"),
        ("bin/hello", &binary),
    ]);
    let docs = cbom(&root, &[]);
    let sha = asset(&docs.cdx, "SHA-256");
    assert_eq!(evidence(sha), Some("linked"));
    assert_eq!(
        occurrences(sha),
        [("bin/hello".to_string(), "linked".to_string()), ("main.go".to_string(), "imported".to_string())]
    );
    // An asset only the binary links stays `linked` alone.
    assert_eq!(occurrences(asset(&docs.cdx, "ML-KEM")), [("bin/hello".to_string(), "linked".to_string())]);
}

/// Go source outside any Go module: nothing provides its assets, and C331
/// counts each occurrence.
#[test]
fn s1961_us3_unresolved_providers_are_counted() {
    let (_d, root) = root_with(&[("gen.go", b"package gen\n\nimport \"crypto/sha256\"\n\nvar _ = sha256.Sum256\n")]);
    let docs = cbom(&root, &[]);
    assert_eq!(names(&docs.cdx), ["SHA-224", "SHA-256"]);
    assert!(docs.cdx["dependencies"].as_array().unwrap().iter().all(|d| d.get("provides").is_none()));
    assert_eq!(crypto_coverage(&docs).unwrap()["providers_unresolved"], 2);
}

/// `--cbom` with `go_crypto` deselected: the record says no detector ran.
#[test]
fn s1961_us3_a_deselected_detector_is_said() {
    let (_d, root) = copy_of("source");
    let docs = cbom(&root, &["--catalogers", "-go_crypto"]);
    assert!(assets(&docs.cdx).is_empty());
    assert_eq!(
        crypto_coverage(&docs),
        Some(serde_json::json!({
            "binaries_unread": [], "detectors": [], "evidence": [], "packages_unmapped": [], "providers_unresolved": 0,
        }))
    );
}

/// A Go binary whose function table cannot be found is listed unread; a
/// non-Go binary is not.
#[test]
fn s1961_us3_unread_binaries_are_listed() {
    let mut binary = fixture_binary("stripped-hello-linux-amd64");
    let magic = [0xf1u8, 0xff, 0xff, 0xff, 0, 0];
    let mut hits = 0;
    for i in 0..binary.len().saturating_sub(magic.len()) {
        if binary[i..i + magic.len()] == magic {
            binary[i..i + 4].copy_from_slice(&[0, 0, 0, 0]);
            hits += 1;
        }
    }
    assert!(hits > 0, "the fixture binary has no Go 1.20+ table to remove");
    let elf = common::installed_lib::elf_shared_lib(b"crypto/sha256.Sum256\0");
    let (_d, root) = root_with(&[("bin/hello", &binary), ("lib/libwaybill-fixture.so", &elf)]);
    let docs = cbom(&root, &[]);
    assert!(assets(&docs.cdx).is_empty());
    assert_eq!(
        crypto_coverage(&docs).unwrap()["binaries_unread"],
        serde_json::json!([{"path": "bin/hello", "reason": "no-table"}])
    );
}

// ---------------------------------------------------------------------
// US5: SPDX documents say what they can
// ---------------------------------------------------------------------

/// The source fixture with the stripped fixture binary beside it: assets
/// at both levels, from the stdlib and from x/crypto.
fn source_and_binary() -> (tempfile::TempDir, PathBuf) {
    let (d, root) = copy_of("source");
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(root.join("bin/hello"), fixture_binary("stripped-hello-linux-amd64")).unwrap();
    (d, root)
}

/// The three documents written as `sbom parity-check` expects them.
fn write_docs(docs: &Docs) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, doc) in [("waybill.cdx.json", &docs.cdx), ("waybill.spdx.json", &docs.spdx23), ("waybill.spdx3.json", &docs.spdx3)] {
        std::fs::write(dir.path().join(name), serde_json::to_vec_pretty(doc).unwrap()).unwrap();
    }
    dir
}

#[test]
fn the_source_and_binary_cbom_scan_passes_every_check() {
    common::checks::run(
        &cbom_scan("source and binary", source_and_binary()),
        &[
            ("s1961_us5_the_three_formats_agree", s1961_us5_the_three_formats_agree),
            ("s1961_us5_agreement_is_per_asset", s1961_us5_agreement_is_per_asset),
        ],
    );
}

/// SC-006: every catalog row agrees across the three formats, and the crypto
/// rows carry the assets, keyed by asset id. Run on the source tree and on
/// the source and binary tree, each by its own shared scan.
fn s1961_us5_the_three_formats_agree(s: &CbomScan) {
    let (what, docs) = (s.what, &s.docs);
    common::parity::assert_parity(write_docs(docs).path());
    let n = assets(&docs.cdx).len();
    assert_eq!(common::installed_lib::row_all_formats(docs, "C329").len(), n, "{what}");
    assert_eq!(common::installed_lib::row_all_formats(docs, "C330").len(), n, "{what}");
    let b6 = common::installed_lib::row_all_formats(docs, "B6");
    assert!(b6.iter().any(|e| e.starts_with("pkg:golang/stdlib@v1.27->crypto/algorithm/sha-256")), "{what}: {b6:?}");
    assert!(b6.iter().any(|e| e.starts_with("pkg:golang/golang.org/x/crypto@v0.31.0->crypto/algorithm/argon2")), "{what}: {b6:?}");
    assert_eq!(common::installed_lib::row_all_formats(docs, "C331").len(), 1, "{what}");
}

/// Analysis U2: agreement is per asset. Two assets with their levels
/// swapped in one format hold the same set of levels, and still disagree.
fn s1961_us5_agreement_is_per_asset(s: &CbomScan) {
    let docs = &s.docs;
    let c330 = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == "C330").unwrap();
    assert_eq!((c330.cdx)(&docs.cdx), (c330.spdx23)(&docs.spdx23));
    // Swap Argon2 (imported) and ML-KEM (linked) in SPDX 2.3.
    let mut swapped = docs.spdx23.clone();
    let level_of = |p: &Value| -> Option<(usize, String)> {
        p["annotations"].as_array()?.iter().enumerate().find_map(|(i, a)| {
            let env: Value = serde_json::from_str(a["comment"].as_str()?).ok()?;
            (env["field"] == "waybill:crypto-evidence").then(|| (i, env["value"].as_str().unwrap().to_string()))
        })
    };
    let index = |name: &str| swapped["packages"].as_array().unwrap().iter().position(|p| p["name"] == name).unwrap();
    let (argon, mlkem) = (index("Argon2"), index("ML-KEM"));
    let (ai, al) = level_of(&swapped["packages"][argon]).unwrap();
    let (mi, ml) = level_of(&swapped["packages"][mlkem]).unwrap();
    assert_ne!(al, ml);
    let set = |p: &str, level: &str| {
        let env = serde_json::json!({"schema": "waybill-annotation/v1", "field": "waybill:crypto-evidence", "value": level});
        (p.to_string(), env.to_string())
    };
    let (_, a_env) = set("a", &ml);
    let (_, m_env) = set("m", &al);
    swapped["packages"][argon]["annotations"][ai]["comment"] = Value::String(a_env);
    swapped["packages"][mlkem]["annotations"][mi]["comment"] = Value::String(m_env);
    let levels = |v: std::collections::BTreeSet<String>| -> std::collections::BTreeSet<String> {
        v.into_iter().map(|e| e.rsplit_once('=').unwrap().1.to_string()).collect()
    };
    assert_eq!(levels((c330.cdx)(&docs.cdx)), levels((c330.spdx23)(&swapped)), "the same levels overall");
    assert_ne!((c330.cdx)(&docs.cdx), (c330.spdx23)(&swapped), "and still a disagreement, per asset");
    // Spec 2022: formerly `s1961_us5_spdx3_validates`, which ran the same scan:
    // the SPDX 3 document passes spdx3-validate.
    let validator = common::workspace_root().join(".venv/spdx3-validate/bin/spdx3-validate");
    if validator.exists() {
        let out = tempfile::tempdir().unwrap();
        let doc = out.path().join("d.spdx3.json");
        std::fs::write(&doc, serde_json::to_vec(&docs.spdx3).unwrap()).unwrap();
        let o = common::spdx3_validate::command(&validator).arg("--quiet").arg("-j").arg(&doc).output().unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success() && !text.contains("Violation of type"), "spdx3-validate:\n{text}");
    } else {
        assert!(
            std::env::var("WAYBILL_REQUIRE_SPDX3_VALIDATOR").ok().as_deref() != Some("1"),
            "spdx3-validate not found at {} and WAYBILL_REQUIRE_SPDX3_VALIDATOR=1",
            validator.display()
        );
        eprintln!("[cbom_go] S1961-SPDX3-VALIDATOR-SKIPPED");
    }
}

/// `--split`: an asset goes into the document holding what provides it.
#[test]
fn s1961_us5_split_follows_providers() {
    let (_d, root) = root_with(&[
        ("a/go.mod", b"module example.invalid/waybill-fixture-a\n\ngo 1.27\n"),
        ("a/main.go", b"package main\n\nimport \"crypto/sha256\"\n\nvar _ = sha256.Sum256\n\nfunc main() {}\n"),
        ("b/go.mod", b"module example.invalid/waybill-fixture-b\n\ngo 1.26\n"),
        ("b/main.go", b"package main\n\nimport \"crypto/md5\"\n\nvar _ = md5.Sum\n\nfunc main() {}\n"),
        ("tools/gen.go", b"package tools\n\nimport \"crypto/sha1\"\n\nvar _ = sha1.Sum\n"),
    ]);
    let out = tempfile::tempdir().unwrap();
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_waybill"))
        .env("HOME", out.path())
        .args(["--offline", "sbom", "scan", "--cbom", "--split", "--no-deep-hash", "--format", "cyclonedx-json", "--path"])
        .arg(&root)
        .arg("--output-dir")
        .arg(out.path().join("docs"))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let read = |name: &str| -> Value {
        serde_json::from_slice(&std::fs::read(out.path().join("docs").join(name)).unwrap()).unwrap()
    };
    // SHA-1 is imported outside both modules, so nothing provides it: it
    // goes into every document.
    assert_eq!(names(&read("example.invalid-waybill-fixture-a.golang.cdx.json")), ["SHA-1", "SHA-224", "SHA-256"]);
    assert_eq!(names(&read("example.invalid-waybill-fixture-b.golang.cdx.json")), ["MD5", "SHA-1"]);
}

/// A binary on disk and the same binary inside an archive: one asset each,
/// both occurrences on it.
#[test]
fn s1961_us5_an_archive_member_merges_by_identity() {
    let binary = fixture_binary("stripped-hello-linux-amd64");
    let archive = common::archives::tar(&[common::archives::file("bin/hello", &binary)]);
    let (_d, root) = root_with(&[("bin/hello", &binary), ("dist/app.tar", &archive)]);
    let docs = cbom(&root, &[]);
    assert_eq!(
        occurrences(asset(&docs.cdx, "ML-KEM")),
        [("bin/hello".to_string(), "linked".to_string()), ("dist/app.tar!/bin/hello".to_string(), "linked".to_string())]
    );
    assert_eq!(names(&docs.cdx).iter().filter(|n| *n == "ML-KEM").count(), 1);
}

// ---------------------------------------------------------------------
// US6: a plugin or import supplies cryptographic assets
// ---------------------------------------------------------------------

const SHA256_OID: &str = "2.16.840.1.101.3.4.2.1";

/// A cataloger document with one entry (the crypto library) and `assets`.
fn crypto_document(assets: Value) -> Value {
    serde_json::json!({
        "schema": "waybill-cataloger-document/v1", "waybill_version": "0.0.0",
        "cataloger": "waybill-fixture-crypto", "status": "ran",
        "entries": [{
            "purl": "pkg:generic/waybill-fixture-cryptolib@1.0.0", "name": "waybill-fixture-cryptolib",
            "version": "1.0.0", "source_path": "lib/waybill-fixture-cryptolib.txt", "sbom_tier": "source",
        }],
        "crypto_assets": assets,
    })
}

/// SHA-256 as an import states it: another spelling of its name, level
/// `used`, provided by the document's own entry.
fn imported_sha256() -> Value {
    serde_json::json!({
        "id": format!("crypto/algorithm/sha-256@{SHA256_OID}"), "asset_type": "algorithm", "name": "Sha-256",
        "crypto_properties": {"assetType": "algorithm", "algorithmProperties": {"primitive": "hash"}, "oid": SHA256_OID},
        "providers": ["pkg:generic/waybill-fixture-cryptolib@1.0.0"],
        "occurrences": [{"path": "lib/waybill-fixture-cryptolib.txt", "symbol": "waybill_fixture_sha256", "level": "used"}],
    })
}

fn write_document(dir: &Path, doc: &Value) -> PathBuf {
    let p = dir.join("waybill-fixture-crypto.json");
    std::fs::write(&p, serde_json::to_vec_pretty(doc).unwrap()).unwrap();
    p
}

/// US6 acceptance 1: an imported asset and its `provides` edge appear in
/// all three formats, merged by identity with the same asset `go_crypto`
/// found. The built-in finding's name and properties win; occurrences and
/// providers are unioned, and the strongest level is `used`. C331 names
/// the import as a detector.
#[test]
fn s1961_us6_an_imported_asset_merges_with_a_found_one() {
    let (d, root) = copy_of("source");
    std::fs::create_dir_all(root.join("lib")).unwrap();
    std::fs::write(root.join("lib/waybill-fixture-cryptolib.txt"), b"waybill-fixture\n").unwrap();
    let doc = write_document(d.path(), &crypto_document(serde_json::json!([imported_sha256()])));
    let docs = cbom(&root, &["--import-catalogers", doc.to_str().unwrap()]);
    let sha = asset(&docs.cdx, "SHA-256");
    assert!(assets(&docs.cdx).iter().all(|a| a["name"] != "Sha-256"), "the built-in name wins");
    assert_eq!(sha["cryptoProperties"]["algorithmProperties"]["primitive"], "hash");
    assert!(sha["cryptoProperties"]["algorithmProperties"].get("cryptoFunctions").is_some(), "the built-in properties win");
    assert_eq!(evidence(sha), Some("used"));
    assert!(occurrences(sha).contains(&("lib/waybill-fixture-cryptolib.txt".to_string(), "used".to_string())));
    assert!(occurrences(sha).contains(&("main.go".to_string(), "imported".to_string())));
    assert_eq!(provided_by(&docs.cdx, "pkg:generic/waybill-fixture-cryptolib@1.0.0"), ["SHA-256"]);
    assert!(provided_by(&docs.cdx, STDLIB).contains(&"SHA-256".to_string()));
    let b6 = common::installed_lib::row_all_formats(&docs, "B6");
    assert!(b6.contains(&format!("pkg:generic/waybill-fixture-cryptolib@1.0.0->crypto/algorithm/sha-256@{SHA256_OID}")), "{b6:?}");
    common::parity::assert_parity(write_docs(&docs).path());
    assert_eq!(crypto_coverage(&docs).unwrap()["detectors"], serde_json::json!(["go_crypto", "waybill-fixture-crypto"]));
}

/// An imported asset is emitted without `--cbom` too: the import is the
/// request. No coverage record is written without `--cbom`.
#[test]
fn s1961_us6_an_import_needs_no_cbom() {
    let (d, root) = root_with(&[("lib/waybill-fixture-cryptolib.txt", b"waybill-fixture\n")]);
    let doc = write_document(d.path(), &crypto_document(serde_json::json!([imported_sha256()])));
    let docs = scan_with("--path", &root, &["--import-catalogers", doc.to_str().unwrap()]);
    assert_eq!(names(&docs.cdx), ["Sha-256"]);
    assert_eq!(crypto_coverage(&docs), None);
}

/// US6 acceptance 2: key material is refused, naming the item, before a
/// document is written.
#[test]
fn s1961_us6_key_material_is_refused() {
    let material = serde_json::json!({
        "id": "crypto/related-crypto-material/waybill-fixture-key", "asset_type": "related-crypto-material", "name": "waybill-fixture-key",
        "crypto_properties": {"assetType": "related-crypto-material", "relatedCryptoMaterialProperties": {"type": "secret-key"}},
    });
    let mut valued = imported_sha256();
    valued["crypto_properties"]["algorithmProperties"]["value"] = serde_json::json!("AAAA");
    for (asset, reason) in [(material, "is not algorithm or protocol"), (valued, "holds a \"value\" field")] {
        let (d, root) = root_with(&[("lib/waybill-fixture-cryptolib.txt", b"waybill-fixture\n")]);
        let doc = write_document(d.path(), &crypto_document(serde_json::json!([imported_sha256(), asset])));
        let out = d.path().join("out.cdx.json");
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_waybill"))
            .args(["--offline", "sbom", "scan", "--cbom", "--import-catalogers"])
            .arg(&doc)
            .arg("--path")
            .arg(&root)
            .arg("--output")
            .arg(&out)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(1), "{err}");
        assert!(err.contains("crypto_assets[1]") && err.contains(reason), "{reason}: {err}");
        assert!(!out.exists());
    }
}

/// T025: the dump writes `go_crypto`'s assets, and the document validates
/// against the committed schema; the schema refuses key material.
#[test]
fn s1961_us6_the_dump_writes_the_section() {
    let (d, root) = copy_of("source");
    let dump = d.path().join("dump");
    std::fs::create_dir_all(&dump).unwrap();
    cbom(&root, &["--dump-catalogers", dump.to_str().unwrap()]);
    let doc: Value = serde_json::from_slice(&std::fs::read(dump.join("go_crypto.json")).unwrap()).unwrap();
    let ids: Vec<&str> = doc["crypto_assets"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 6);
    assert!(ids.contains(&"crypto/algorithm/argon2") && ids.contains(&"crypto/protocol/tls"), "{ids:?}");
    let md5 = doc["crypto_assets"].as_array().unwrap().iter().find(|a| a["name"] == "MD5").unwrap();
    assert_eq!(md5["occurrences"], serde_json::json!([{"path": "util/hash_test.go", "symbol": "crypto/md5", "level": "imported", "test_only": true}]));
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(common::workspace_root().join("docs/reference/cataloger-document.schema.json")).unwrap(),
    )
    .unwrap();
    let v = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = v.iter_errors(&doc).map(|e| format!("{}: {e}", e.instance_path())).collect();
    assert!(errors.is_empty(), "{errors:?}");
    // Control: the schema refuses related material.
    let mut bad = doc.clone();
    bad["crypto_assets"][0]["crypto_properties"]["relatedCryptoMaterialProperties"] = serde_json::json!({"type": "secret-key"});
    assert!(!v.is_valid(&bad));
}
