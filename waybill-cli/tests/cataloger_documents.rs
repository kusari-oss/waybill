//! Spec 1957 (#1485): `sbom scan --dump-catalogers` writes one document per
//! cataloger, as it returned its output, before any cross-reader pass.
//!
//! The tree is written here with `waybill-fixture-*` names: a cargo crate
//! with its lockfile (a lockfile reader), a `requirements.txt` (a manifest
//! reader), a dpkg database with `os-release` (an installed database) and
//! an ELF library (the binary tier). Scans run offline with an empty `PATH`
//! and a temporary `HOME`; test roots are canonicalized (#1977).
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, gzip, tar};
use common::installed_lib::elf_shared_lib;
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;
use waybill_common::types::annotation_keys::{key_kind, KeyKind};

// ---------------------------------------------------------------------
// The tree
// ---------------------------------------------------------------------

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

const CARGO_TOML: &str = "[package]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
[dependencies]\nwaybill-fixture-crate = \"0.3\"\n";

const CARGO_LOCK: &str = "version = 3\n\n[[package]]\nname = \"waybill-fixture-crate\"\nversion = \"0.3.1\"\n\
source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
checksum = \"0000000000000000000000000000000000000000000000000000000000000000\"\n\n\
[[package]]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\ndependencies = [\n \"waybill-fixture-crate\",\n]\n";

const DPKG_STATUS: &str = "Package: waybill-fixture-libalpha\nStatus: install ok installed\nArchitecture: amd64\n\
Version: 1.2.3-1\nMaintainer: Fixture <fixture@example.invalid>\nDepends: libc6 (>= 2.31), waybill-fixture-libbeta\n\
Description: fixture package\n\n";

fn mixed_tree(root: &Path) {
    put(root, "rs/Cargo.toml", CARGO_TOML.as_bytes());
    put(root, "rs/Cargo.lock", CARGO_LOCK.as_bytes());
    put(root, "rs/src/main.rs", b"fn main() {}\n");
    put(root, "py/requirements.txt", b"waybill-fixture-py==2.0.0\nwaybill-fixture-loose>=1\n");
    put(root, "var/lib/dpkg/status", DPKG_STATUS.as_bytes());
    put(root, "etc/os-release", b"ID=debian\nVERSION_ID=12\n");
    put(root, "lib/libwaybill-fixture-free.so.1", &elf_shared_lib(b"libwaybill-fixture-free.so.1"));
}

/// A canonicalized root holding the tree built by `build`.
fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    status: i32,
    stderr: String,
    /// The three SBOMs, masked; `None` when not written.
    sboms: Option<[String; 3]>,
    /// The documents, by cataloger, as written.
    texts: BTreeMap<String, String>,
    _out: tempfile::TempDir,
}

impl Run {
    fn doc(&self, id: &str) -> Value {
        serde_json::from_str(self.texts.get(id).unwrap_or_else(|| panic!("no document for {id}"))).unwrap()
    }
}

/// A scan of `target` (`--path` or `--image`), dumping into `dump` when
/// given, with `extra` flags.
fn scan(how: &str, target: &Path, extra: &[&str], dump: Option<&Path>) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [out.path().join("w.cdx.json"), out.path().join("w.spdx.json"), out.path().join("w.spdx3.json")];
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("WAYBILL_NO_BINARY_SCAN")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("WAYBILL_INCLUDE_TEST_BINARIES")
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .env("PATH", out.path())
        .arg("--offline")
        .args(["sbom", "scan", how])
        .arg(target)
        .arg("--no-deep-hash")
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(extra);
    if let Some(dir) = dump {
        cmd.arg("--dump-catalogers").arg(dir);
    }
    let o = cmd.output().unwrap();
    let masked = |p: &PathBuf| -> Option<String> {
        let v: Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
        Some(serde_json::to_string_pretty(&mask_nondeterministic(&v)).unwrap())
    };
    let sboms = match (masked(&files[0]), masked(&files[1]), masked(&files[2])) {
        (Some(a), Some(b), Some(c)) => Some([a, b, c]),
        _ => None,
    };
    let mut texts = BTreeMap::new();
    if let Some(dir) = dump {
        if let Ok(read) = std::fs::read_dir(dir) {
            for e in read.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if let Some(id) = name.strip_suffix(".json") {
                    texts.insert(id.to_string(), std::fs::read_to_string(e.path()).unwrap());
                }
            }
        }
    }
    Run {
        status: o.status.code().expect("killed by a signal"),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        sboms,
        texts,
        _out: out,
    }
}

fn dumped(root: &Path, extra: &[&str]) -> (tempfile::TempDir, Run) {
    let dir = tempfile::tempdir().unwrap();
    let run = scan("--path", root, extra, Some(dir.path()));
    assert_eq!(run.status, 0, "{}", run.stderr);
    (dir, run)
}

/// Every cataloger `waybill catalogers list` names.
fn catalogers() -> Vec<String> {
    let o = Command::new(common::bin()).args(["catalogers", "list", "--json"]).output().unwrap();
    let list: Vec<Value> = serde_json::from_slice(&o.stdout).unwrap();
    let mut ids: Vec<String> = list.iter().map(|c| c["id"].as_str().unwrap().to_string()).collect();
    ids.sort();
    ids
}

fn entries(doc: &Value) -> Vec<&Value> {
    doc["entries"].as_array().map(|a| a.iter().collect()).unwrap_or_default()
}

// ---------------------------------------------------------------------
// US1: see what each cataloger said
// ---------------------------------------------------------------------

/// The mixed tree, and its one scan dumping every cataloger's document.
struct Mixed {
    dir: tempfile::TempDir,
    root: PathBuf,
    _dump: tempfile::TempDir,
    run: Run,
}

/// The four reader goldens keep their own tests and scans (FR-008, SC-005:
/// `golden` scans and compares, and a change to one reader fails that
/// reader's test only); `s1957_us1_a_failed_write_leaves_no_sbom` dumps into
/// a read-only directory, and `s1957_us2_two_scans_give_identical_dumps`
/// compares two roots.
#[test]
fn the_mixed_tree_dump_passes_every_check() {
    let (dir, root) = tree(mixed_tree);
    let (_dump, run) = dumped(&root, &[]);
    common::checks::run(
        &Mixed { dir, root, _dump, run },
        &[
            ("s1957_us1_one_document_per_cataloger", s1957_us1_one_document_per_cataloger),
            ("s1957_us1_readers_say_what_they_found", s1957_us1_readers_say_what_they_found),
            ("s1957_us1_no_host_values", s1957_us1_no_host_values),
            ("s1957_us1_the_sboms_are_unchanged", s1957_us1_the_sboms_are_unchanged),
            ("s1957_us3_every_document_validates", s1957_us3_every_document_validates),
        ],
    );
}

fn s1957_us1_one_document_per_cataloger(m: &Mixed) {
    let run = &m.run;
    let ids: Vec<String> = run.texts.keys().cloned().collect();
    assert_eq!(ids, catalogers());
    for (id, text) in &run.texts {
        let doc: Value = serde_json::from_str(text).unwrap();
        assert_eq!(doc["cataloger"], id.as_str());
        assert_eq!(doc["schema"], "waybill-cataloger-document/v1");
        assert!(text.ends_with("}\n"), "{id}: no trailing newline");
    }
}

fn s1957_us1_readers_say_what_they_found(m: &Mixed) {
    let run = &m.run;
    let cargo = run.doc("cargo");
    let names: Vec<&str> = entries(&cargo).iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"waybill-fixture-crate") && names.contains(&"waybill-fixture-rs"), "{names:?}");
    let pip = run.doc("pip");
    assert_eq!(entries(&pip).len(), 2, "{pip}");
    let dpkg = run.doc("dpkg");
    let alpha = entries(&dpkg)[0].clone();
    assert_eq!(alpha["depends"], serde_json::json!(["libc6", "waybill-fixture-libbeta"]), "the raw names");
    assert_eq!(alpha["source_path"], "var/lib/dpkg/status");
    assert_eq!(run.doc("npm")["status"], "ran");
    assert!(entries(&run.doc("npm")).is_empty(), "ran and found nothing");
}

#[test]
fn s1957_us1_statuses() {
    let (_d, root) = tree(mixed_tree);
    let (_dump, deselected) = dumped(&root, &["--catalogers=-npm"]);
    let npm = deselected.doc("npm");
    assert_eq!(npm["status"], "deselected");
    assert_eq!(npm["records"], serde_json::json!([{"reason": "deselected"}]));
    assert!(npm.get("entries").is_none());
    let cargo = deselected.doc("cargo");
    assert_eq!(cargo["status"], "ran");
    assert!(cargo.get("records").is_none(), "npm's record is in cargo's document: {cargo}");

    // Research R1 (analyze U1): no tree-phase dispatch runs, and each
    // cataloger still has its document.
    let (_dump, no_db) = dumped(&root, &["--no-package-db"]);
    assert_eq!(no_db.texts.keys().cloned().collect::<Vec<_>>(), catalogers());
    for id in ["cargo", "dpkg", "pip", "binary"] {
        assert_eq!(no_db.doc(id)["status"], "kept-out", "{id}");
    }
}

/// SC-002: no document holds the root, an inode number, a timestamp, or an
/// internal key in an annotation map.
fn s1957_us1_no_host_values(m: &Mixed) {
    let Mixed { dir, root, run, .. } = m;
    let timestamp = regex::Regex::new(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}").unwrap();
    for (id, text) in &run.texts {
        for spelling in [root.to_string_lossy().to_string(), dir.path().to_string_lossy().to_string()] {
            assert!(!text.contains(&spelling), "{id} holds the root {spelling}");
        }
        assert!(!text.contains("inode"), "{id}");
        assert!(!timestamp.is_match(text), "{id} holds a timestamp");
        let doc: Value = serde_json::from_str(text).unwrap();
        for e in entries(&doc) {
            for key in e["annotations"].as_object().into_iter().flatten().map(|(k, _)| k) {
                assert_ne!(key_kind(key), Some(KeyKind::Internal), "{id}: {key} in annotations");
            }
            for key in e["process_state"].as_object().into_iter().flatten().map(|(k, _)| k) {
                assert_eq!(key_kind(key), Some(KeyKind::Internal), "{id}: {key} in process_state");
            }
        }
    }
}

/// FR-009: the SBOMs are the same with and without the option.
fn s1957_us1_the_sboms_are_unchanged(m: &Mixed) {
    let without = scan("--path", &m.root, &[], None);
    let with = &m.run;
    assert_eq!(without.status, 0, "{}", without.stderr);
    assert_eq!(with.sboms, without.sboms);
}

#[test]
fn s1957_us1_a_path_that_is_not_a_directory_is_refused() {
    let (_d, root) = tree(mixed_tree);
    let holder = tempfile::tempdir().unwrap();
    let not_dir = holder.path().join("a-file");
    std::fs::write(&not_dir, b"").unwrap();
    let run = scan("--path", &root, &[], Some(&not_dir));
    assert_eq!(run.status, 1, "{}", run.stderr);
    assert!(run.stderr.contains("--dump-catalogers:") && run.stderr.contains("is not a directory"), "{}", run.stderr);
    assert!(run.sboms.is_none(), "an SBOM was written");
}

/// Edge case: a document that cannot be written ends the scan before any
/// SBOM is written. Skipped where permissions do not bind (root).
#[test]
fn s1957_us1_a_failed_write_leaves_no_sbom() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, root) = tree(mixed_tree);
    let holder = tempfile::tempdir().unwrap();
    let dump = holder.path().join("read-only");
    std::fs::create_dir(&dump).unwrap();
    std::fs::set_permissions(&dump, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::write(dump.join("probe"), b"").is_ok() {
        eprintln!("S1957-READ-ONLY-SKIPPED: permissions do not bind here");
        return;
    }
    let run = scan("--path", &root, &[], Some(&dump));
    std::fs::set_permissions(&dump, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(run.status, 1, "{}", run.stderr);
    assert!(run.stderr.contains("writing cataloger document"), "{}", run.stderr);
    assert!(run.sboms.is_none(), "an SBOM was written");
}

/// An image scan: paths are relative to the image's root filesystem, and
/// the temporary directory it was extracted to appears nowhere.
#[test]
fn s1957_us1_an_image_scan() {
    let (_img, image) = common::synthetic_image::build_synthetic_image(&[
        common::synthetic_image::ImageFile {
            path: "usr/lib/libwaybill-fixture-image.so.1",
            content: elf_shared_lib(b"libwaybill-fixture-image.so.1"),
        },
        common::synthetic_image::ImageFile { path: "var/lib/dpkg/status", content: DPKG_STATUS.as_bytes().to_vec() },
        common::synthetic_image::ImageFile { path: "etc/os-release", content: b"ID=debian\nVERSION_ID=12\n".to_vec() },
    ]);
    let dump = tempfile::tempdir().unwrap();
    let run = scan("--image", &image, &[], Some(dump.path()));
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert_eq!(entries(&run.doc("dpkg"))[0]["source_path"], "var/lib/dpkg/status");
    let tmp = std::env::temp_dir();
    let tmp_real = std::fs::canonicalize(&tmp).unwrap_or(tmp.clone());
    for (id, text) in &run.texts {
        for spelling in [tmp.to_string_lossy().to_string(), tmp_real.to_string_lossy().to_string()] {
            assert!(!text.contains(spelling.trim_end_matches('/')), "{id} holds a temporary path");
        }
    }
}

/// FR-001: a cataloger's path claims are in its document, relative, and the
/// OS claims apart from the others.
#[test]
fn s1957_us1_claims_are_dumped() {
    let (_d, root) = tree(|root| {
        mixed_tree(root);
        put(root, "var/lib/dpkg/info/waybill-fixture-libalpha.list", b"/lib/libwaybill-fixture-free.so.1\n");
    });
    let (_dump, run) = dumped(&root, &[]);
    let dpkg = run.doc("dpkg");
    assert_eq!(dpkg["claims"]["os"], serde_json::json!(["lib/libwaybill-fixture-free.so.1"]), "{dpkg}");
    assert!(dpkg["claims"].get("other").is_none(), "{dpkg}");
}

/// Only the scan's own cataloger runs are dumped: an opened archive's
/// member scan is not.
#[test]
fn s1957_us1_archive_members_are_not_dumped() {
    let (_d, root) = tree(|root| {
        mixed_tree(root);
        let members = vec![
            file("inner/Cargo.toml", b"[package]\nname = \"waybill-fixture-inner\"\nversion = \"0.9.0\"\n"),
            file(
                "inner/Cargo.lock",
                b"version = 3\n\n[[package]]\nname = \"waybill-fixture-inner\"\nversion = \"0.9.0\"\n",
            ),
        ];
        put(root, "waybill-fixture-bundle.tar.gz", &gzip(&tar(&members)));
    });
    let (_dump, run) = dumped(&root, &[]);
    let sbom = &run.sboms.as_ref().unwrap()[0];
    assert!(sbom.contains("waybill-fixture-inner"), "control: the member was not opened");
    let cargo = &run.texts["cargo"];
    assert!(!cargo.contains("waybill-fixture-inner"), "a member's cargo entries were dumped");
}

// ---------------------------------------------------------------------
// US2: a reader change shows in its own golden
// ---------------------------------------------------------------------

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cataloger_documents")
}

/// One golden per reader kind (FR-008): a lockfile (cargo), a manifest
/// (pip), an installed database (dpkg) and the binary tier, each its own
/// test so a change to one reader fails that reader's only (SC-005).
/// Regenerate with `WAYBILL_UPDATE_CATALOGER_DOCUMENTS=1`.
fn golden(id: &str) {
    let (_d, root) = tree(mixed_tree);
    let (_dump, run) = dumped(&root, &[]);
    let path = fixtures().join(format!("{id}.json"));
    let actual = &run.texts[id];
    if std::env::var_os("WAYBILL_UPDATE_CATALOGER_DOCUMENTS").is_some() {
        std::fs::create_dir_all(fixtures()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        &expected == actual,
        "{id}'s document changed (WAYBILL_UPDATE_CATALOGER_DOCUMENTS=1 to accept): {}",
        path.display()
    );
}

#[test]
fn s1957_us2_golden_cargo() {
    golden("cargo");
}

#[test]
fn s1957_us2_golden_pip() {
    golden("pip");
}

#[test]
fn s1957_us2_golden_dpkg() {
    golden("dpkg");
}

#[test]
fn s1957_us2_golden_binary() {
    golden("binary");
}

/// FR-007, SC-003: two scans of the same content, under different roots,
/// give byte-identical dumps.
#[test]
fn s1957_us2_two_scans_give_identical_dumps() {
    let (_d1, root1) = tree(mixed_tree);
    let (_d2, root2) = tree(mixed_tree);
    let (_x, first) = dumped(&root1, &[]);
    let (_y, second) = dumped(&root2, &[]);
    assert_eq!(first.texts.len(), catalogers().len());
    assert_eq!(first.texts, second.texts);
}

// ---------------------------------------------------------------------
// US3: a format external tools can target
// ---------------------------------------------------------------------

fn validator() -> jsonschema::Validator {
    let raw = std::fs::read_to_string(common::workspace_root().join("docs/reference/cataloger-document.schema.json")).unwrap();
    jsonschema::validator_for(&serde_json::from_str::<Value>(&raw).unwrap()).unwrap()
}

/// FR-005, SC-001: every document a scan writes, and every reader golden,
/// validates against the committed schema; a document with an unknown
/// status does not.
fn s1957_us3_every_document_validates(m: &Mixed) {
    let v = validator();
    let run = &m.run;
    let mut checked = 0;
    for (id, text) in &run.texts {
        let doc: Value = serde_json::from_str(text).unwrap();
        let errors: Vec<String> = v.iter_errors(&doc).map(|e| format!("{}: {e}", e.instance_path())).collect();
        assert!(errors.is_empty(), "{id}: {errors:?}");
        checked += 1;
    }
    for id in ["cargo", "pip", "dpkg", "binary"] {
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join(format!("{id}.json"))).unwrap()).unwrap();
        assert!(v.is_valid(&doc), "golden {id}");
        checked += 1;
    }
    assert_eq!(checked, catalogers().len() + 4);
    let mut bad: Value = serde_json::from_str(&run.texts["cargo"]).unwrap();
    bad["status"] = Value::from("waybill-fixture-unknown");
    assert!(!v.is_valid(&bad), "control: an unknown status validated");
    let mut absolute: Value = serde_json::from_str(&run.texts["dpkg"]).unwrap();
    absolute["entries"][0]["source_path"] = Value::from("/var/lib/dpkg/status");
    assert!(!v.is_valid(&absolute), "control: an absolute path validated");
}
