//! Spec 1712 (#1905, #1906): BSI TR-03183-2's hash of the deployable
//! component.
//!
//! - every component that is a file waybill hashes carries its SHA-512 beside
//!   its SHA-256, in every format, from the same read;
//! - with `--profile bsi-tr-03183`, each such component carries the TR's
//!   placement: CycloneDX `distribution` reference and `bsi:component:filename`,
//!   SPDX 3 `hasDistributionArtifact` file, and C262 `waybill:profile`.
//!
//! Every expected file under `tests/fixtures/bsi_sha512_deployable_hash/`
//! was first written at the base commit `df5ecc20`, before any production
//! change (`WAYBILL_UPDATE_BSI_SHA512_DEPLOYABLE_HASH=1`). The base binary
//! refuses `--profile`, so the profile runs' base files hold that refusal.
//! Fixtures are synthetic.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{amdgpu_code_object, elf_with_dynamic, llvm_bitcode, offload_bundle};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;
use sha2::{Digest, Sha256, Sha512};

const P: &str = "opt/waybill-fixture";
const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;
const PROFILE: &[&str] = &["--profile", "bsi-tr-03183"];

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn text(root: &Path, rel: &str, s: &str) {
    put(root, rel, s.as_bytes());
}

fn hex256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn hex512(bytes: &[u8]) -> String {
    format!("{:x}", Sha512::digest(bytes))
}

// ---------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------

fn strings(tag: &str) -> Vec<u8> {
    format!("\0waybill-fixture {tag}\0").into_bytes()
}

fn shared_lib(tag: &str, soname: &str) -> Vec<u8> {
    elf_with_dynamic(ET_DYN, Some(soname), &[], &[], &strings(tag))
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

/// A ustar archive of the given members. Copied from
/// `tests/binary_hashes_version_files.rs`, extended to several members.
fn tar(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in members {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..108].copy_from_slice(b"0000644\0");
        h[108..116].copy_from_slice(b"0000000\0");
        h[116..124].copy_from_slice(b"0000000\0");
        h[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
        h[136..148].copy_from_slice(b"00000000000\0");
        h[156] = b'0';
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        h[148..156].copy_from_slice(b"        ");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        out.extend_from_slice(&h);
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(512) * 512, 0);
    }
    out.extend_from_slice(&[0u8; 1024]);
    out
}

// ---------------------------------------------------------------------
// Trees (tasks.md T004)
// ---------------------------------------------------------------------

/// The bytes of each file the tree writes, by root-relative path.
type Files = Vec<(String, Vec<u8>)>;

fn files_all_kinds() -> Files {
    let member = elf_with_dynamic(1, None, &[], &[], &strings("member"));
    let mut bc = llvm_bitcode("amdgcn-amd-amdhsa");
    bc.extend_from_slice(b"waybill-fixture bitcode");
    vec![
        (format!("{P}/lib/libwaybill-fixture-a.so.1"), shared_lib("a", "libwaybill-fixture-a.so.1")),
        (format!("{P}/bin/waybill-fixture-prog"), elf_with_dynamic(ET_EXEC, None, &[], &[], &strings("prog"))),
        (format!("{P}/lib/libwaybill-fixture-s.a"), ar(&[("waybill-fixture.o/", &member)])),
        (format!("{P}/share/waybill-fixture-data.tar"), tar(&[("waybill-fixture.txt", b"waybill-fixture data\n")])),
        (format!("{P}/lib/waybill-fixture-k.co"), amdgpu_code_object(0x43, 2)),
        (format!("{P}/lib/waybill-fixture-b.co"), offload_bundle(&["host-x86_64-unknown-linux-gnu-", "hipv4-amdgcn-amd-amdhsa--gfx90a"])),
        (format!("{P}/lib/waybill-fixture-d.bc"), bc),
        // An ELF-magic file the binary tier cannot parse: a file-tier component
        // (as in `tests/file_tier_orphan_emit.rs`).
        (format!("{P}/opt/waybill-fixture-tier"), b"\x7FELF\x02\x01\x01\x00waybill-fixture-tier".to_vec()),
    ]
}

fn files_copies() -> Files {
    let bytes = shared_lib("copies", "libwaybill-fixture-c.so.1");
    vec![
        (format!("{P}/lib/libwaybill-fixture-c.so.1"), bytes.clone()),
        (format!("{P}/lib/libwaybill-fixture-c-copy.so.1"), bytes),
    ]
}

fn files_odd_paths() -> Files {
    let inner = shared_lib("inner", "libwaybill-fixture-inner.so.1");
    vec![
        (format!("{P}/lib/with space/libwaybill-fixture-p%41ct.so.1"), shared_lib("odd", "libwaybill-fixture-p%41ct.so.1")),
        (format!("{P}/share/waybill-fixture-bundle.tar"), tar(&[("inner/libwaybill-fixture-inner.so.1", &inner)])),
    ]
}

fn write_files(root: &Path, files: &Files) {
    for (rel, bytes) in files {
        put(root, rel, bytes);
    }
}

fn files_all_kinds_tree(root: &Path) {
    write_files(root, &files_all_kinds());
}

fn files_copies_tree(root: &Path) {
    write_files(root, &files_copies());
    std::os::unix::fs::symlink("libwaybill-fixture-c.so.1", root.join(format!("{P}/lib/libwaybill-fixture-c.so"))).unwrap();
}

fn files_odd_paths_tree(root: &Path) {
    write_files(root, &files_odd_paths());
}

fn lockfile_sha512_tree(root: &Path) {
    text(root, "app/package.json", "{\"name\":\"waybill-fixture-app\",\"version\":\"1.0.0\",\"dependencies\":{\"waybill-fixture-dep\":\"1.0.0\"}}\n");
    text(
        root,
        "app/package-lock.json",
        r#"{
  "name": "waybill-fixture-app",
  "version": "1.0.0",
  "lockfileVersion": 3,
  "requires": true,
  "packages": {
    "": {"name": "waybill-fixture-app", "version": "1.0.0", "dependencies": {"waybill-fixture-dep": "1.0.0"}},
    "node_modules/waybill-fixture-dep": {
      "version": "1.0.0",
      "resolved": "https://registry.npmjs.org/waybill-fixture-dep/-/waybill-fixture-dep-1.0.0.tgz",
      "integrity": "sha512-z4PhNX7vuL3xVChQ1m2AB9Yg5AULVxXcg/SpIdNs6c5H0NE8XYXysP+DGNKHfuwvY7kxvUdBeoGlODJ6+SfaPg=="
    }
  }
}
"#,
    );
}

fn no_file_components_tree(root: &Path) {
    text(root, "app/Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    text(root, "app/Cargo.lock", "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\n");
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    // Spec 2017: the profile writes a versionless file's time as its version.
    common::pin_mtimes(&root);
    (dir, root)
}

// ---------------------------------------------------------------------
// Scans (harness copied from tests/binary_hashes_version_files.rs)
// ---------------------------------------------------------------------

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    masks: Vec<String>,
    status: i32,
    written: bool,
    stderr: String,
}

fn scan_with(root: &Path, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut masks = Vec::new();
    for path in [std::fs::canonicalize(root).unwrap(), root.to_path_buf()] {
        let text = path.to_str().unwrap().to_string();
        masks.push(text.clone());
        masks.push(text.trim_start_matches('/').to_string());
    }
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    let o = cmd
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("WAYBILL_INCLUDE_TEST_BINARIES")
        .env_remove("WAYBILL_NO_BINARY_SCAN")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("WAYBILL_FAIL_ON_LOST_READER")
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .env("PATH", out.path())
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .arg("--no-deep-hash")
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(extra)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
    let written = files.iter().all(|f| f.is_file());
    let read = |p: &PathBuf| -> Value {
        if p.is_file() { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() } else { Value::Null }
    };
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| masked(&masks, rest))).collect();
    warnings.sort();
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
        masks,
        status: o.status.code().expect("the scan was killed by a signal"),
        written,
        stderr,
    }
}

fn masked(masks: &[String], line: &str) -> String {
    let mut line = line.to_string();
    for m in masks {
        line = line.replace(m.as_str(), "<root>");
    }
    line
}

fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    text.lines().map(|l| masked(&run.masks, l)).collect::<Vec<_>>().join("\n") + "\n"
}

fn documents(run: &Run) -> [String; 5] {
    [
        stable(run, &run.cdx),
        stable(run, &run.spdx),
        stable(run, &run.spdx3),
        run.warnings.join("\n") + "\n",
        format!("{}\n", run.status),
    ]
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bsi_sha512_deployable_hash")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_BSI_SHA512_DEPLOYABLE_HASH").is_some()
}

fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if updating() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the saved baseline");
}

/// Scans `build`'s tree twice with `extra`, requires the results identical,
/// and compares them with `name`'s files: the three documents when written,
/// the warnings, the exit status, and clap's `error:` lines (a refused run,
/// as the base binary refuses `--profile`, writes no document).
fn compare(name: &str, build: impl Fn(&Path), extra: &[&str]) -> Run {
    let (_dir, root) = tree(build);
    let run = scan_with(&root, extra);
    compare_run(name, &run);
    run
}

/// `compare`'s comparison of one run with `name`'s files.
fn compare_run(name: &str, run: &Run) {
    let errors = |r: &Run| -> String {
        r.stderr.lines().filter(|l| l.starts_with("error:")).map(|l| masked(&r.masks, l)).collect::<Vec<_>>().join("\n") + "\n"
    };
    let docs = documents(run);
    // Spec 2022 D2: one scan; the saved baseline is the repeat check.
    check(&format!("{name}.status.txt"), &docs[4]);
    check(&format!("{name}.errors.txt"), &errors(run));
    check(&format!("{name}.warnings.txt"), &docs[3]);
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json"].iter().zip(&docs) {
        let path = fixtures().join(format!("{name}.{s}"));
        if run.written {
            check(&format!("{name}.{s}"), d);
        } else if updating() {
            let _ = std::fs::remove_file(&path);
        } else {
            assert!(!path.exists(), "{name}: the baseline has {s} but this run wrote no document: {}", run.stderr);
        }
    }
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

#[test]
fn s1712_lockfile_sha512() {
    compare("lockfile_sha512", lockfile_sha512_tree, &[]);
}

#[test]
fn s1712_no_file_components() {
    compare("no_file_components", no_file_components_tree, &[]);
}

/// The other baselines' runs, by baseline name: each tree is scanned once by
/// `the_shared_scans_pass_every_check`, and both its baseline and the checks
/// below that read that scan run against it.
type Runs = std::collections::BTreeMap<&'static str, Run>;

/// A baseline's name, its tree and its extra arguments.
type SharedTree = (&'static str, fn(&Path), &'static [&'static str]);

const SHARED: [SharedTree; 8] = [
    ("files_all_kinds", files_all_kinds_tree, &[]),
    ("files_all_kinds.bsi", files_all_kinds_tree, PROFILE),
    ("files_copies", files_copies_tree, &[]),
    ("files_copies.bsi", files_copies_tree, PROFILE),
    ("files_odd_paths", files_odd_paths_tree, &[]),
    ("files_odd_paths.bsi", files_odd_paths_tree, PROFILE),
    ("lockfile_sha512.bsi", lockfile_sha512_tree, PROFILE),
    ("no_file_components.bsi", no_file_components_tree, PROFILE),
];

macro_rules! baseline {
    ($($test:ident => $name:literal;)*) => {
        $(
            fn $test(runs: &Runs) {
                compare_run($name, &runs[$name]);
            }
        )*
    };
}

baseline! {
    s1712_files_all_kinds => "files_all_kinds";
    s1712_files_all_kinds_profile => "files_all_kinds.bsi";
    s1712_files_copies => "files_copies";
    s1712_files_copies_profile => "files_copies.bsi";
    s1712_files_odd_paths => "files_odd_paths";
    s1712_files_odd_paths_profile => "files_odd_paths.bsi";
    s1712_lockfile_sha512_profile => "lockfile_sha512.bsi";
    s1712_no_file_components_profile => "no_file_components.bsi";
}

/// Spec 2022: the baselines above and the checks below, each formerly its own
/// test scanning the trees it reads, run against one scan of each tree; a
/// failure names every check that failed.
#[test]
fn the_shared_scans_pass_every_check() {
    let runs: Runs = SHARED
        .iter()
        .map(|(name, build, extra)| {
            let (_dir, root) = tree(build);
            (*name, scan_with(&root, extra))
        })
        .collect();
    common::checks::run(
        &runs,
        &[
            ("s1712_files_all_kinds", s1712_files_all_kinds),
            ("s1712_files_all_kinds_profile", s1712_files_all_kinds_profile),
            ("s1712_files_copies", s1712_files_copies),
            ("s1712_files_copies_profile", s1712_files_copies_profile),
            ("s1712_files_odd_paths", s1712_files_odd_paths),
            ("s1712_files_odd_paths_profile", s1712_files_odd_paths_profile),
            ("s1712_lockfile_sha512_profile", s1712_lockfile_sha512_profile),
            ("s1712_no_file_components_profile", s1712_no_file_components_profile),
            ("s1712_us1_every_file_component_carries_both_digests", s1712_us1_every_file_component_carries_both_digests),
            ("s1712_us1_an_archive_member_carries_its_own_digests", s1712_us1_an_archive_member_carries_its_own_digests),
            ("s1712_us2_profile_places_each_file_components_hash", s1712_us2_profile_places_each_file_components_hash),
            ("s1712_us2_no_placement_on_lockfile_packages", s1712_us2_no_placement_on_lockfile_packages),
            ("s1712_us2_profile_on_nothing_and_unknown_profile", s1712_us2_profile_on_nothing_and_unknown_profile),
            ("s1712_us2_profile_output_is_schema_valid", s1712_us2_profile_output_is_schema_valid),
        ],
    );
}

// ---------------------------------------------------------------------
// Views
// ---------------------------------------------------------------------

fn cdx_components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(cdx, &mut out);
    out
}

fn cdx_prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn source_files(c: &Value) -> Vec<String> {
    cdx_prop(c, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

fn is_file_component(c: &Value) -> bool {
    c["purl"].as_str().is_some_and(|p| p.contains("?file-sha256=")) || cdx_prop(c, "waybill:component-tier") == Some("file")
}

/// Values of one algorithm in a CycloneDX component's own `hashes`.
fn cdx_hashes(c: &Value, alg: &str) -> Vec<String> {
    c["hashes"].as_array().into_iter().flatten().filter(|h| h["alg"] == alg).map(|h| h["content"].as_str().unwrap().to_string()).collect()
}

/// By component name: (SHA-256s, SHA-512s) in each format's hash field.
type ByName = std::collections::BTreeMap<String, (Vec<String>, Vec<String>)>;

fn hash_fields(run: &Run) -> [ByName; 3] {
    let mut cdx = ByName::new();
    for c in cdx_components(&run.cdx).into_iter().filter(|c| is_file_component(c)) {
        cdx.insert(c["name"].as_str().unwrap().to_string(), (cdx_hashes(c, "SHA-256"), cdx_hashes(c, "SHA-512")));
    }
    let names: std::collections::BTreeSet<String> = cdx.keys().cloned().collect();
    let mut spdx = ByName::new();
    for p in run.spdx["packages"].as_array().into_iter().flatten() {
        let Some(name) = p["name"].as_str().filter(|n| names.contains(*n)) else { continue };
        let get = |alg: &str| -> Vec<String> {
            p["checksums"].as_array().into_iter().flatten().filter(|h| h["algorithm"] == alg).map(|h| h["checksumValue"].as_str().unwrap().to_string()).collect()
        };
        spdx.insert(name.to_string(), (get("SHA256"), get("SHA512")));
    }
    let mut spdx3 = ByName::new();
    for e in run.spdx3["@graph"].as_array().into_iter().flatten() {
        if e["type"] != "software_Package" && e["type"] != "software_File" {
            continue;
        }
        let Some(name) = e["name"].as_str().filter(|n| names.contains(*n)) else { continue };
        // A BSI distribution file (spec 1712, US2) shares its package's name;
        // the package's own element is the one with the PURL, or a file-tier file.
        if e["type"] == "software_File" && spdx3.contains_key(name) {
            continue;
        }
        let get = |alg: &str| -> Vec<String> {
            e["verifiedUsing"].as_array().into_iter().flatten().filter(|h| h["algorithm"] == alg).map(|h| h["hashValue"].as_str().unwrap().to_string()).collect()
        };
        if e["type"] == "software_File" && run.spdx3["@graph"].as_array().unwrap().iter().any(|p| p["type"] == "software_Package" && p["name"] == name) {
            continue;
        }
        spdx3.insert(name.to_string(), (get("sha256"), get("sha512")));
    }
    [cdx, spdx, spdx3]
}

/// FR-001 to FR-003: every file component carries exactly one SHA-256 and
/// one SHA-512, each equal to the digest of its file as the test wrote it.
fn assert_digests(run: &Run, files: &Files, label: &str) {
    let by_path: std::collections::BTreeMap<&str, &Vec<u8>> = files.iter().map(|(p, b)| (p.as_str(), b)).collect();
    let fields = hash_fields(run);
    let mut checked = 0;
    for c in cdx_components(&run.cdx).into_iter().filter(|c| is_file_component(c)) {
        let name = c["name"].as_str().unwrap();
        let path = source_files(c).into_iter().min().unwrap();
        let Some(bytes) = by_path.get(path.as_str()) else {
            // An archive member: its bytes are inside the archive.
            assert!(path.contains("!/"), "{label}: {path} was not written by the test");
            continue;
        };
        let want = (vec![hex256(bytes)], vec![hex512(bytes)]);
        for (fmt, f) in ["cdx", "spdx", "spdx3"].iter().zip(&fields) {
            assert_eq!(f.get(name), Some(&want), "{label}/{fmt}: {name}");
        }
        checked += 1;
    }
    assert!(checked > 0, "{label}: no file component checked");
}

// ---------------------------------------------------------------------
// US1 (T010): each file component carries its SHA-512
// ---------------------------------------------------------------------

fn s1712_us1_every_file_component_carries_both_digests(runs: &Runs) {
    for (label, files, components) in [
        ("files_all_kinds", files_all_kinds(), 8usize),
        ("files_copies", files_copies(), 1),
        ("files_odd_paths", files_odd_paths(), 3),
    ] {
        let run = &runs[label];
        assert_digests(run, &files, label);
        assert_eq!(cdx_components(&run.cdx).into_iter().filter(|c| is_file_component(c)).count(), components, "{label}");
    }
}

/// The archive member's SHA-512 is its own bytes' (an opened archive's
/// member is a file component, spec 1683).
fn s1712_us1_an_archive_member_carries_its_own_digests(runs: &Runs) {
    let run = &runs["files_odd_paths"];
    let inner = shared_lib("inner", "libwaybill-fixture-inner.so.1");
    let c = cdx_components(&run.cdx).into_iter().find(|c| c["name"] == "libwaybill-fixture-inner.so.1").unwrap();
    assert_eq!((cdx_hashes(c, "SHA-256"), cdx_hashes(c, "SHA-512")), (vec![hex256(&inner)], vec![hex512(&inner)]));
}

/// FR-005: `--no-hashes` removes the SHA-512 with every other hash.
#[test]
fn s1712_us1_no_hashes_removes_it() {
    let (_d, root) = tree(files_all_kinds_tree);
    let run = scan_with(&root, &["--no-hashes"]);
    for (fmt, f) in ["cdx", "spdx", "spdx3"].iter().zip(hash_fields(&run)) {
        assert!(!f.is_empty(), "{fmt}");
        assert!(f.values().all(|(a, b)| a.is_empty() && b.is_empty()), "{fmt}: {f:?}");
    }
}

// ---------------------------------------------------------------------
// US2 (T018): the hash is where the guideline puts it
// ---------------------------------------------------------------------

/// A component's `distribution` references.
fn distribution_refs(c: &Value) -> Vec<&Value> {
    c["externalReferences"].as_array().into_iter().flatten().filter(|r| r["type"] == "distribution").collect()
}

/// C262's value in each format, from document-scope properties/annotations.
fn c262(run: &Run) -> [Option<String>; 3] {
    let envelope = |s: &str| -> Option<String> {
        let v: Value = serde_json::from_str(s).ok()?;
        (v["field"] == "waybill:profile").then(|| v["value"].as_str().unwrap().to_string())
    };
    let cdx = run.cdx["metadata"]["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "waybill:profile")
        .map(|p| p["value"].as_str().unwrap().to_string());
    let spdx = run.spdx["annotations"].as_array().into_iter().flatten().find_map(|a| envelope(a["comment"].as_str()?));
    let spdx3 = run.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["type"] == "Annotation")
        .find_map(|e| envelope(e["statement"].as_str()?));
    [cdx, spdx, spdx3]
}

fn spdx3_dist(run: &Run) -> Vec<(&Value, &Value)> {
    let graph = run.spdx3["@graph"].as_array().unwrap();
    graph
        .iter()
        .filter(|e| e["relationshipType"] == "hasDistributionArtifact")
        .map(|r| {
            let to = r["to"][0].as_str().unwrap();
            (r, graph.iter().find(|e| e["spdxId"] == to).unwrap())
        })
        .collect()
}

/// The saved baselines of one tree, without and with the profile, as a run.
fn saved(name: &str) -> Run {
    let read = |s: &str| -> Value {
        let path = fixtures().join(format!("{name}.{s}"));
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
    };
    Run {
        cdx: read("cdx.json"),
        spdx: read("spdx.json"),
        spdx3: read("spdx3.json"),
        warnings: Vec::new(),
        masks: Vec::new(),
        status: 0,
        written: true,
        stderr: String::new(),
    }
}

/// Without the profile nothing is placed, and the profile adds C262 to SPDX
/// 2.3 and nothing else. Read from the two saved baselines, which
/// `s1712_files_all_kinds` and `s1712_files_all_kinds_profile` compare on
/// every run (spec 2022: this scanned the tree twice more; a regeneration
/// that let the two drift apart would otherwise go unnoticed).
#[test]
fn s1712_us2_no_profile_no_placement_and_spdx23_unchanged() {
    let plain = saved("files_all_kinds");
    let profiled = saved("files_all_kinds.bsi");
    assert!(cdx_components(&plain.cdx).iter().all(|c| distribution_refs(c).is_empty()));
    assert!(spdx3_dist(&plain).is_empty());
    assert_eq!(c262(&plain), [None, None, None]);
    assert!(c262(&profiled)[1].is_some(), "control: the profiled baseline carries C262");
    let strip_c262 = |v: &Value| -> Value {
        let mut v = mask_nondeterministic(v);
        if let Some(a) = v["annotations"].as_array_mut() {
            a.retain(|x| !x["comment"].as_str().unwrap_or("").contains("waybill:profile"));
        }
        // Spec 2017: undo a derived version and its C350.
        for p in v["packages"].as_array_mut().into_iter().flatten() {
            let derived = p["annotations"].as_array().is_some_and(|a| a.iter().any(|x| x["comment"].as_str().unwrap_or("").contains("waybill:version-derivation")));
            if derived {
                if let Some(a) = p["annotations"].as_array_mut() {
                    a.retain(|x| !x["comment"].as_str().unwrap_or("").contains("waybill:version-derivation"));
                    if a.is_empty() {
                        p.as_object_mut().unwrap().remove("annotations");
                    }
                }
                p["versionInfo"] = Value::String("NOASSERTION".into());
            }
        }
        v
    };
    assert_eq!(strip_c262(&profiled.spdx), strip_c262(&plain.spdx));
}

fn s1712_us2_profile_places_each_file_components_hash(runs: &Runs) {
    for (label, files, comps, binaries) in [
        ("files_all_kinds", files_all_kinds(), 8usize, 7usize),
        ("files_copies", files_copies(), 1, 1),
        ("files_odd_paths", files_odd_paths(), 3, 3),
    ] {
        let run = &runs[format!("{label}.bsi").as_str()];
        assert_eq!(run.status, 0, "{label}: {}", run.stderr);
        let _ = files;
        let mut placed = 0;
        for c in cdx_components(&run.cdx) {
            let refs = distribution_refs(c);
            if !is_file_component(c) {
                assert!(refs.is_empty() && cdx_prop(c, "bsi:component:filename").is_none(), "{label}: {}", c["name"]);
                continue;
            }
            // FR-006: exactly one, its SHA-512 the component's, its url the
            // first sorted path, percent-encoded; the filename its last segment.
            assert_eq!(refs.len(), 1, "{label}: {}", c["name"]);
            let r = refs[0];
            assert_eq!(r["hashes"], serde_json::json!([{"alg": "SHA-512", "content": cdx_hashes(c, "SHA-512")[0]}]));
            let path = source_files(c).into_iter().min().unwrap();
            let url = path.replace('%', "%25").replace(' ', "%20");
            assert_eq!(r["url"], url, "{label}");
            let filename = path.rsplit('/').next().unwrap();
            assert_eq!(cdx_prop(c, "bsi:component:filename"), Some(filename), "{label}");
            placed += 1;
        }
        assert_eq!(placed, comps, "{label}");
        // FR-007: one SPDX 3 file per file-level binary, none for file-tier.
        let dist = spdx3_dist(run);
        assert_eq!(dist.len(), binaries, "{label}");
        let filenames: std::collections::BTreeSet<String> = cdx_components(&run.cdx)
            .into_iter()
            .filter(|c| c["purl"].as_str().is_some_and(|p| p.contains("?file-sha256=")))
            .map(|c| cdx_prop(c, "bsi:component:filename").unwrap().to_string())
            .collect();
        for (rel, file) in &dist {
            assert_eq!(rel["completeness"], "complete");
            assert_eq!(file["type"], "software_File");
            // FR-009: the same path in both formats.
            assert!(filenames.contains(file["name"].as_str().unwrap()), "{label}: {}", file["name"]);
            let algs: Vec<&str> = file["verifiedUsing"].as_array().unwrap().iter().map(|h| h["algorithm"].as_str().unwrap()).collect();
            assert_eq!(algs, ["sha256", "sha512"]);
        }
        // FR-011a.
        assert_eq!(c262(run), [Some("bsi-tr-03183".into()), Some("bsi-tr-03183".into()), Some("bsi-tr-03183".into())]);
    }
}

/// Hashes off with the profile: the url and filename stay, no digest.
#[test]
fn s1712_us2_no_hashes_with_profile_keeps_url_and_filename() {
    let (_d, root) = tree(files_all_kinds_tree);
    let run = scan_with(&root, &["--profile", "bsi-tr-03183", "--no-hashes"]);
    for c in cdx_components(&run.cdx).into_iter().filter(|c| is_file_component(c)) {
        let refs = distribution_refs(c);
        assert_eq!(refs.len(), 1);
        assert!(refs[0].get("hashes").is_none() && refs[0]["url"].is_string());
        assert!(cdx_prop(c, "bsi:component:filename").is_some());
    }
    for (_, file) in spdx3_dist(&run) {
        assert!(file.get("verifiedUsing").is_none() && file["name"].is_string());
    }
}

/// FR-006/FR-007: a package from a lockfile has no deployable file, even
/// with a source path and a lockfile SHA-512: no placement in either format.
/// Its own registry `distribution` reference stays, without hashes.
fn s1712_us2_no_placement_on_lockfile_packages(runs: &Runs) {
    let run = &runs["lockfile_sha512.bsi"];
    let comps = cdx_components(&run.cdx);
    let npm: Vec<&&Value> = comps.iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:npm/"))).collect();
    assert!(npm.iter().any(|c| !cdx_hashes(c, "SHA-512").is_empty()), "control: a lockfile SHA-512 is present");
    assert!(npm.iter().any(|c| !source_files(c).is_empty()), "control: a lockfile package has a source path");
    for c in comps {
        assert!(distribution_refs(c).iter().all(|r| r.get("hashes").is_none()), "{}", c["name"]);
        assert!(cdx_prop(c, "bsi:component:filename").is_none(), "{}", c["name"]);
    }
    assert!(spdx3_dist(run).is_empty());
}

/// A tree with nothing to place: C262 only. An unknown profile: refused.
fn s1712_us2_profile_on_nothing_and_unknown_profile(runs: &Runs) {
    let run = &runs["no_file_components.bsi"];
    assert_eq!(c262(run), [Some("bsi-tr-03183".into()), Some("bsi-tr-03183".into()), Some("bsi-tr-03183".into())]);
    assert!(spdx3_dist(run).is_empty());
    let (_d, root) = tree(no_file_components_tree);
    let bad = scan_with(&root, &["--profile", "bsi"]);
    assert_eq!(bad.status, 2);
    assert!(!bad.written);
    assert!(bad.stderr.contains("bsi-tr-03183"), "{}", bad.stderr);
}

/// FR-011: profile output validates (CycloneDX 1.6 and 1.7, SPDX 3).
fn s1712_us2_profile_output_is_schema_valid(runs: &Runs) {
    let run = &runs["files_all_kinds.bsi"];
    let errors = common::cdx_schema::cdx_validation_errors(&run.cdx);
    assert!(errors.is_empty(), "CycloneDX 1.6: {errors:?}");
    let (_d, root) = tree(files_all_kinds_tree);
    let run17 = scan_with(&root, &["--profile", "bsi-tr-03183", "--cyclonedx-version", "1.7"]);
    let errors = common::cdx_schema::cdx17_validation_errors(&run17.cdx);
    assert!(errors.is_empty(), "CycloneDX 1.7: {errors:?}");
    let validator = common::workspace_root().join(".venv/spdx3-validate/bin/spdx3-validate");
    if !validator.exists() {
        assert!(std::env::var("WAYBILL_REQUIRE_SPDX3_VALIDATOR").ok().as_deref() != Some("1"));
        eprintln!("[bsi_sha512_deployable_hash] S1712-SPDX3-VALIDATOR-SKIPPED");
        return;
    }
    let out = tempfile::tempdir().unwrap();
    let doc = out.path().join("d.spdx3.json");
    std::fs::write(&doc, serde_json::to_vec(&run.spdx3).unwrap()).unwrap();
    let o = common::spdx3_validate::command(&validator).arg("--quiet").arg("-j").arg(&doc).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success() && !text.contains("Violation of type"), "spdx3-validate:\n{text}");
}
