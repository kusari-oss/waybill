//! Spec 1708: CycloneDX 1.7 on request (`--cyclonedx-version 1.7`,
//! `WAYBILL_CYCLONEDX_VERSION`), 1.6 by default, and 1.7 accepted wherever
//! waybill reads CycloneDX.
//!
//! The probe in `specs/1708-cyclonedx-1-7/measurements/probe.md` found every
//! committed document already valid as 1.7, so the contract here is: a 1.7
//! document is schema-valid and equals the 1.6 document of the same tree,
//! apart from `specVersion` and the per-scan random `serialNumber`.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use common::cdx_schema::{cdx17_validation_errors, cdx_validation_errors};
use common::normalize::{apply_fake_home_env, apply_placeholder_version};
use common::{case_fixture_path, CASES};
use serde_json::Value;

const FIXED: &str = "2026-01-01T00:00:00Z";

/// A scan of `path` with `extra` arguments; returns (status, stderr, output
/// directory). Hermetic: offline, fake home, fixed timestamp.
fn scan_raw(path: &Path, extra: &[&str], env: &[(&str, &str)]) -> (i32, String, tempfile::TempDir) {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
    apply_fake_home_env(&mut cmd, home.path());
    apply_placeholder_version(&mut cmd);
    cmd.env("WAYBILL_FIXED_TIMESTAMP", FIXED).env_remove("WAYBILL_CYCLONEDX_VERSION");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let o = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(path)
        .arg("--no-deep-hash")
        .args(extra)
        .current_dir(out.path())
        .output()
        .unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stderr).to_string(), out)
}

/// The CycloneDX, SPDX 2.3 and SPDX 3 documents of one scan.
struct Docs {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
}

fn scan(path: &Path, extra: &[&str], env: &[(&str, &str)]) -> Docs {
    let mut args = vec!["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"];
    args.extend_from_slice(extra);
    let (status, stderr, out) = scan_raw(path, &args, env);
    assert_eq!(status, 0, "{stderr}");
    let read = |f: &str| -> Value { serde_json::from_slice(&std::fs::read(out.path().join(f)).unwrap()).unwrap() };
    Docs { cdx: read("waybill.cdx.json"), spdx: read("waybill.spdx.json"), spdx3: read("waybill.spdx3.json") }
}

/// The document with its per-scan random `serialNumber` and `specVersion`
/// removed (FR-002). The timestamp is pinned and stays.
fn comparable(cdx: &Value) -> Value {
    let mut v = cdx.clone();
    let o = v.as_object_mut().unwrap();
    o.remove("serialNumber");
    o.remove("specVersion");
    v
}

/// SPDX documents carry the CycloneDX document's serial nowhere, but their
/// own per-scan identifiers may vary; the two runs are compared after the
/// same masking the SPDX goldens use.
fn spdx_comparable(doc: &Value) -> String {
    let s = serde_json::to_string(doc).unwrap();
    let re = regex::Regex::new(r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}").unwrap();
    re.replace_all(&s, "<uuid>").to_string()
}

fn skip(label: &str) -> bool {
    // As in tests/cdx_regression.rs: these three cases are Unix-only.
    cfg!(not(unix)) && ["apk", "deb", "rpm"].contains(&label)
}

/// US1 (FR-002, FR-005, FR-008, SC-001, SC-003): on every format-golden tree,
/// the 1.7 document is valid 1.7, equals the 1.6 one apart from `specVersion`
/// and the serial, and the SPDX documents do not change.
#[test]
fn s1708_us1_every_format_tree_at_1_7() {
    let mut checked = 0;
    for case in CASES.iter() {
        if skip(case.label) {
            continue;
        }
        let fx = case_fixture_path(case);
        let mut extra: Vec<&str> = Vec::new();
        if let Some(code) = case.deb_codename {
            extra.extend(["--deb-codename", code]);
        }
        let v16 = scan(&fx, &extra, &[]);
        let mut with17 = extra.clone();
        with17.extend(["--cyclonedx-version", "1.7"]);
        let v17 = scan(&fx, &with17, &[]);

        assert_eq!(v16.cdx["specVersion"], "1.6", "{}", case.label);
        assert_eq!(v17.cdx["specVersion"], "1.7", "{}", case.label);
        assert_eq!(cdx_validation_errors(&v16.cdx), Vec::<String>::new(), "{} as 1.6", case.label);
        assert_eq!(cdx17_validation_errors(&v17.cdx), Vec::<String>::new(), "{} as 1.7", case.label);
        assert_eq!(comparable(&v16.cdx), comparable(&v17.cdx), "{}: only specVersion may differ", case.label);
        assert_eq!(spdx_comparable(&v16.spdx), spdx_comparable(&v17.spdx), "{}: SPDX 2.3 changed", case.label);
        assert_eq!(spdx_comparable(&v16.spdx3), spdx_comparable(&v17.spdx3), "{}: SPDX 3 changed", case.label);
        checked += 1;
    }
    assert!(checked >= 8, "only {checked} trees checked");
}

/// SC-001's control: the 1.7 validator rejects documents broken on purpose,
/// so a pass above is a pass.
fn s1708_the_1_7_validator_rejects_broken_documents(cargo17: &Docs) {
    let doc = &cargo17.cdx;
    let breakers: [fn(&mut Value); 3] = [
        |d| d["components"][0]["type"] = Value::from("not-a-type"),
        |d| d["components"][0]["hashes"] = serde_json::json!([{"alg": "SHA-513", "content": "00"}]),
        |d| d["metadata"]["lifecycles"] = serde_json::json!([{"phase": "not-a-phase"}]),
    ];
    for b in breakers {
        let mut bad = doc.clone();
        b(&mut bad);
        assert!(!cdx17_validation_errors(&bad).is_empty());
    }
}

fn cargo_tree() -> std::path::PathBuf {
    case_fixture_path(CASES.iter().find(|c| c.label == "cargo").unwrap())
}

/// US1 scenario 5: the environment variable, and the flag winning over it.
fn s1708_us1_the_environment_variable_and_precedence(cargo17: &Docs) {
    let fx = cargo_tree();
    let env17 = scan(&fx, &[], &[("WAYBILL_CYCLONEDX_VERSION", "1.7")]).cdx;
    assert_eq!(env17["specVersion"], "1.7");
    let flag17 = &cargo17.cdx;
    assert_eq!(comparable(&env17), comparable(flag17));
    let flag_wins = scan(&fx, &["--cyclonedx-version", "1.6"], &[("WAYBILL_CYCLONEDX_VERSION", "1.7")]).cdx;
    assert_eq!(flag_wins["specVersion"], "1.6");
}

/// Spec 2022: the two checks above, each formerly its own test scanning the
/// cargo tree with `--cyclonedx-version 1.7`, run against one scan; a
/// failure names every check that failed. `s1708_us1_every_format_tree_at_1_7`
/// scans that tree too, in its loop over every format tree, and keeps its own.
#[test]
fn the_cargo_tree_at_1_7_passes_every_check() {
    let cargo17 = scan(&cargo_tree(), &["--cyclonedx-version", "1.7"], &[]);
    crate::common::checks::run(
        &cargo17,
        &[
            ("s1708_the_1_7_validator_rejects_broken_documents", s1708_the_1_7_validator_rejects_broken_documents),
            ("s1708_us1_the_environment_variable_and_precedence", s1708_us1_the_environment_variable_and_precedence),
        ],
    );
}

/// US1 scenario 6: any other value is refused before scanning.
#[test]
fn s1708_us1_other_values_are_refused() {
    for bad in ["1.5", "1.8", "latest"] {
        let (status, stderr, out) = scan_raw(&cargo_tree(), &["--cyclonedx-version", bad], &[]);
        assert_ne!(status, 0, "{bad}");
        assert!(stderr.contains("1.6") && stderr.contains("1.7"), "{bad}: {stderr}");
        assert!(!out.path().join("waybill.cdx.json").exists(), "{bad}: a document was written");
    }
}

/// US1 scenario 3 (FR-004): every `--split` document is written at 1.7.
#[test]
fn s1708_us1_every_split_document() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    for name in ["waybill-fixture-one", "waybill-fixture-two"] {
        let d = root.join(name);
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("Cargo.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n")).unwrap();
        std::fs::write(d.join("src/lib.rs"), "").unwrap();
    }
    let split = tempfile::tempdir().unwrap();
    let split_dir = split.path().to_str().unwrap();
    let (status, stderr, _out) =
        scan_raw(&root, &["--split", "--format", "cyclonedx-json", "--cyclonedx-version", "1.7", "--output-dir", split_dir], &[]);
    assert_eq!(status, 0, "{stderr}");
    let mut docs = 0;
    for entry in std::fs::read_dir(split.path()).unwrap() {
        let p = entry.unwrap().path();
        let Ok(v) = serde_json::from_slice::<Value>(&std::fs::read(&p).unwrap()) else { continue };
        if v["bomFormat"] == "CycloneDX" {
            assert_eq!(v["specVersion"], "1.7", "{}", p.display());
            assert_eq!(cdx17_validation_errors(&v), Vec::<String>::new(), "{}", p.display());
            docs += 1;
        }
    }
    assert!(docs >= 2, "{docs} split documents: the test would prove nothing");
}

/// US1 scenario 4: `sbom generate` writes 1.7 when asked.
#[test]
fn s1708_us1_sbom_generate() {
    let att = common::workspace_root().join("tests/fixtures/sample-attestation.json");
    for (flag, want) in [(None, "1.6"), (Some("1.7"), "1.7")] {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("g.cdx.json");
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
        cmd.env_remove("WAYBILL_CYCLONEDX_VERSION")
            .args(["sbom", "generate"])
            .arg(&att)
            .arg("--skip-purl-validation")
            .arg("--output")
            .arg(&out);
        if let Some(v) = flag {
            cmd.args(["--cyclonedx-version", v]);
        }
        let o = cmd.output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        assert_eq!(doc["specVersion"], want);
        if want == "1.7" {
            assert_eq!(cdx17_validation_errors(&doc), Vec::<String>::new());
        }
    }
}

// ---------------------------------------------------------------------
// US3: 1.7 documents are accepted as input
// ---------------------------------------------------------------------

/// A cargo-tree scan at 1.7, written to `<dir>/waybill.cdx.json`.
fn scan_17_to(dir: &Path, extra: &[&str]) -> std::path::PathBuf {
    let out = dir.join("waybill.cdx.json");
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
    apply_fake_home_env(&mut cmd, home.path());
    apply_placeholder_version(&mut cmd);
    let o = cmd
        .env("WAYBILL_FIXED_TIMESTAMP", FIXED)
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(cargo_tree())
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--cyclonedx-version", "1.7", "--output"])
        .arg(&out)
        .args(extra)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    out
}

/// US3 scenario 1 and the mixed-inputs edge case: a 1.7 supplement in a scan
/// at the default 1.6 is accepted, and the output stays 1.6.
#[test]
fn s1708_us3_a_1_7_supplement_in_a_1_6_scan() {
    let dir = tempfile::tempdir().unwrap();
    let supplement = dir.path().join("supplement.cdx.json");
    std::fs::write(
        &supplement,
        r#"{"bomFormat":"CycloneDX","specVersion":"1.7","components":[{"type":"library","bom-ref":"waybill-fixture-supplied-1.2.3","purl":"pkg:generic/waybill-fixture-supplied@1.2.3","name":"waybill-fixture-supplied","version":"1.2.3"}]}"#,
    )
    .unwrap();
    let docs = scan(&cargo_tree(), &["--supplement-cdx", supplement.to_str().unwrap()], &[]);
    assert_eq!(docs.cdx["specVersion"], "1.6");
    assert!(docs.cdx.to_string().contains("pkg:generic/waybill-fixture-supplied@1.2.3"), "the supplement was used");
}

/// US3 scenarios 2-3: `sbom edit` edits a 1.7 document, keeps it 1.7, and
/// records `cyclonedx-1.7`.
#[test]
fn s1708_us3_sbom_edit_keeps_1_7() {
    let dir = tempfile::tempdir().unwrap();
    let input = scan_17_to(dir.path(), &[]);
    let doc: Value = serde_json::from_slice(&std::fs::read(&input).unwrap()).unwrap();
    let victim = doc["components"][0]["name"].as_str().unwrap().to_string();
    let edited = dir.path().join("edited.cdx.json");
    let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .args(["sbom", "edit", "--drop", &format!("name={victim}"), "-o"])
        .arg(&edited)
        .arg(&input)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out: Value = serde_json::from_slice(&std::fs::read(&edited).unwrap()).unwrap();
    assert_eq!(out["specVersion"], "1.7");
    assert!(out.to_string().contains("cyclonedx-1.7"), "the derivation record names the input's format");
    assert!(!out.to_string().contains("cyclonedx-1.6"));
    assert_ne!(out["components"].as_array().unwrap().len(), doc["components"].as_array().unwrap().len(), "the edit did something");
    assert_eq!(cdx17_validation_errors(&out), Vec::<String>::new());
}

/// US3 scenario 4 (FR-006): signing a 1.7 document keeps it 1.7, and the
/// signed document validates against 1.7, the signature included.
#[test]
fn s1708_us3_signing_keeps_1_7() {
    use sigstore::crypto::signing_key::SigStoreKeyPair;
    use sigstore::crypto::SigningScheme;
    let signer = SigningScheme::ECDSA_P256_SHA256_ASN1.create_signer().unwrap();
    let keypair: SigStoreKeyPair = signer.to_sigstore_keypair().unwrap();
    let key = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(key.path(), keypair.private_key_to_pem().unwrap()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let signed = scan_17_to(dir.path(), &[&format!("--sign-key={}", key.path().display())]);
    let doc: Value = serde_json::from_slice(&std::fs::read(&signed).unwrap()).unwrap();
    assert_eq!(doc["specVersion"], "1.7");
    assert!(doc.get("signature").is_some() || doc["metadata"].get("signature").is_some(), "the document is signed");
    assert_eq!(cdx17_validation_errors(&doc), Vec::<String>::new());
}

fn bound_doc(version: &str, purl: &str, hash: &str, source_sha: &str, bom_ref: &str) -> Value {
    let binding = serde_json::json!({"algo": "v1", "hash": hash, "source_doc_id": {"sha256": source_sha}, "strength": "verified"});
    serde_json::json!({
        "bomFormat": "CycloneDX", "specVersion": version,
        "components": [{"type": "library", "name": "foo", "version": "1.0.0", "purl": purl, "bom-ref": bom_ref,
            "properties": [{"name": "waybill:source-document-binding", "value": binding.to_string()}]}]
    })
}

/// US3 scenario 5: binding verification and trace binding read 1.7 documents
/// as they read 1.6 (the flows of tests/binding_verify.rs and
/// tests/binding_trace.rs).
#[test]
fn s1708_us3_binding_reads_1_7() {
    let purl = "pkg:cargo/foo@1.0.0";
    let hash = "deadbeef".repeat(8);
    for version in ["1.6", "1.7"] {
        let dir = tempfile::tempdir().unwrap();
        let (image, source) = (dir.path().join("image.cdx.json"), dir.path().join("source.cdx.json"));
        std::fs::write(&image, bound_doc(version, purl, &hash, &"0".repeat(64), "img").to_string()).unwrap();
        std::fs::write(&source, bound_doc(version, purl, &hash, &"0".repeat(64), "src").to_string()).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
            .args(["sbom", "verify-binding", "--image-sbom"])
            .arg(&image)
            .arg("--source-sbom")
            .arg(&source)
            .args(["--format", "json"])
            .output()
            .unwrap();
        assert!(o.status.success(), "{version}: {}", String::from_utf8_lossy(&o.stderr));
        let report: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(report["summary"]["verified"], 1, "{version}");

        // Trace binding: the image points at the candidate source by its sha256.
        let candidates = dir.path().join("candidates");
        std::fs::create_dir_all(&candidates).unwrap();
        let cand = candidates.join("foo-source.cdx.json");
        std::fs::write(&cand, bound_doc(version, purl, &"a".repeat(64), &"0".repeat(64), "foo-source").to_string()).unwrap();
        let sha = {
            use sha2::Digest;
            data_encoding::HEXLOWER.encode(&sha2::Sha256::digest(std::fs::read(&cand).unwrap()))
        };
        let traced = dir.path().join("traced.cdx.json");
        std::fs::write(&traced, bound_doc(version, purl, &"a".repeat(64), &sha, "foo-image-instance").to_string()).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
            .args(["sbom", "trace-binding", "--component-purl", purl, "--image-sbom"])
            .arg(&traced)
            .args(["--format", "json", "--candidate-sources-dir"])
            .arg(&candidates)
            .output()
            .unwrap();
        assert!(o.status.success(), "{version}: {}", String::from_utf8_lossy(&o.stderr));
        let report: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(report["instances"][0]["binding"]["strength"], "verified", "{version}: {report}");
    }
}
