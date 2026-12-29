//! Spec 1709 (#1915, #1916, #1917): every shipped binary and library is
//! present, linked to what it loads, and listed once.
//!
//! - a `DT_NEEDED` entry the standard directories and RUNPATH miss resolves to
//!   the one shipped content whose own `DT_SONAME` matches;
//! - every static archive (an `ar` with no `debian-binary` member) is a file
//!   component, and a listed one is linked to its package;
//! - identical copies in one directory are one component.
//!
//! Every expected file under `tests/fixtures/shipped_binaries_complete/` was
//! first written at the base commit `a6ea799f`, before any production change
//! (`WAYBILL_UPDATE_SHIPPED_BINARIES_COMPLETE=1`). Fixtures are synthetic.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{elf_with_dynamic, llvm_bitcode};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const P: &str = "opt/waybill-fixture";
const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

// ---------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------

/// A shared library declaring `soname`; `tag` makes its bytes distinct.
fn lib(soname: &str, tag: &str) -> Vec<u8> {
    elf_with_dynamic(ET_DYN, Some(soname), &[], &[], format!("\0waybill-fixture {tag}\0").as_bytes())
}

/// A program needing `needed`, with `runpath`.
fn program(needed: &[&str], runpath: &[&str], tag: &str) -> Vec<u8> {
    elf_with_dynamic(ET_EXEC, None, needed, runpath, format!("\0waybill-fixture program {tag}\0").as_bytes())
}

/// An `ar` archive. Copied from `tests/five_readers.rs`.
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

/// A static library: a symbol index and one object member.
fn static_lib(tag: &str) -> Vec<u8> {
    ar(&[("/", b"\0\0\0\0"), ("waybill-fixture.o/", format!("\x7fELF waybill-fixture {tag}").as_bytes())])
}

/// A `.tar` holding `members`.
fn tarball(members: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    for (name, data) in members {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, name, data.as_slice()).unwrap();
    }
    b.into_inner().unwrap()
}

fn cmake_record(root: &Path, pkg: &str, version: &str, files: &[&str]) {
    let dir = format!("{P}/lib/cmake/{pkg}");
    put(root, &format!("{dir}/{pkg}ConfigVersion.cmake"), format!("set(PACKAGE_VERSION \"{version}\")\n").as_bytes());
    let mut main = String::from("get_filename_component(_IMPORT_PREFIX \"${CMAKE_CURRENT_LIST_FILE}\" PATH)\n");
    for _ in 0..3 {
        main.push_str("get_filename_component(_IMPORT_PREFIX \"${_IMPORT_PREFIX}\" PATH)\n");
    }
    put(root, &format!("{dir}/{pkg}Targets.cmake"), main.as_bytes());
    let release: String = files
        .iter()
        .enumerate()
        .map(|(i, f)| format!("set_target_properties(wf::t{i} PROPERTIES\n  IMPORTED_LOCATION_RELEASE \"${{_IMPORT_PREFIX}}/{f}\"\n  )\n"))
        .collect();
    put(root, &format!("{dir}/{pkg}Targets-release.cmake"), release.as_bytes());
}

fn chmod(root: &Path, rel: &str, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(root.join(rel), std::fs::Permissions::from_mode(mode)).unwrap();
}

// ---------------------------------------------------------------------
// Trees (tasks.md T003)
// ---------------------------------------------------------------------

const SONAME: &str = "libwaybill-fixture.so.1";

fn soname_tree(root: &Path) {
    put(root, &format!("{P}/bin/waybill-fixture-tool"), &program(&[SONAME, "libc.so.6"], &["$ORIGIN/../lib"], "tool"));
    put(root, &format!("{P}/lib/sub/libwaybill-fixture.so.1.0"), &lib(SONAME, "one"));
}

fn soname_ambiguous_tree(root: &Path) {
    put(root, &format!("{P}/bin/waybill-fixture-tool"), &program(&[SONAME], &["$ORIGIN/../lib"], "tool"));
    put(root, &format!("{P}/lib/a/libwaybill-fixture.so.1.0"), &lib(SONAME, "a"));
    put(root, &format!("{P}/lib/b/libwaybill-fixture.so.1.0"), &lib(SONAME, "b"));
}

fn soname_external_tree(root: &Path) {
    put(root, &format!("{P}/bin/waybill-fixture-tool"), &program(&["libwaybill-fixture-absent.so.3"], &["$ORIGIN/../lib"], "tool"));
}

fn soname_runpath_ok_tree(root: &Path) {
    put(root, &format!("{P}/bin/waybill-fixture-tool"), &program(&[SONAME], &["$ORIGIN/../lib/sub"], "tool"));
    put(root, &format!("{P}/lib/sub/{SONAME}"), &lib(SONAME, "one"));
}

fn soname_build_runpath_tree(root: &Path) {
    put(
        root,
        &format!("{P}/bin/waybill-fixture-tool"),
        &program(&[SONAME], &["/home/runner/_work/waybill-fixture/build/lib"], "tool"),
    );
    put(root, &format!("{P}/lib/sub/libwaybill-fixture.so.1.0"), &lib(SONAME, "one"));
}

fn soname_copies_tree(root: &Path) {
    put(root, &format!("{P}/bin/waybill-fixture-tool"), &program(&[SONAME], &["$ORIGIN/../lib"], "tool"));
    let bytes = lib(SONAME, "copy");
    for name in ["libwaybill-fixture.so", "libwaybill-fixture.so.1", "libwaybill-fixture.so.1.0"] {
        put(root, &format!("{P}/lib/sub/{name}"), &bytes);
    }
}

fn archives_tree(root: &Path) {
    put(root, &format!("{P}/lib/libwaybill-fixture-unlisted.a"), &static_lib("unlisted"));
    put(root, &format!("{P}/lib/libwaybill-fixture-listed.a"), &static_lib("listed"));
    cmake_record(root, "WaybillFixtureP", "4.5.6", &["lib/libwaybill-fixture-listed.a"]);
    put(root, &format!("{P}/lib/libwaybill-fixture-empty.a"), b"!<arch>\n");
    put(root, &format!("{P}/lib/libwaybill-fixture-thin.a"), b"!<thin>\n");
}

fn archive_in_tar_tree(root: &Path) {
    put(root, &format!("{P}/dist/waybill-fixture-bundle.tar"), &tarball(&[("lib/libwaybill-fixture-inner.a", static_lib("inner"))]));
}

fn package_ar_tree(root: &Path) {
    let pkg = ar(&[("debian-binary", b"2.0\n"), ("control.tar.gz", b"\x1f\x8b"), ("data.tar.gz", b"\x1f\x8b")]);
    put(root, &format!("{P}/pkgs/waybill-fixture.ipk"), &pkg);
    put(root, &format!("{P}/pkgs/waybill-fixture.a"), &pkg);
}

fn copies_one_dir_tree(root: &Path) {
    let bytes = lib("libwaybill-fixture-c.so.2", "c");
    for name in ["libwaybill-fixture-c.so", "libwaybill-fixture-c.so.2", "libwaybill-fixture-c.so.2.0"] {
        put(root, &format!("{P}/lib/{name}"), &bytes);
    }
    chmod(root, &format!("{P}/lib/libwaybill-fixture-c.so"), 0o600);
}

fn copies_two_dirs_tree(root: &Path) {
    let bytes = lib("libwaybill-fixture-d.so.1", "d");
    put(root, &format!("{P}/lib/a/libwaybill-fixture-d.so.1"), &bytes);
    put(root, &format!("{P}/lib/b/libwaybill-fixture-d.so.1"), &bytes);
}

fn copy_and_symlink_tree(root: &Path) {
    let bytes = lib("libwaybill-fixture-e.so.1", "e");
    put(root, &format!("{P}/lib/libwaybill-fixture-e.so.1.0"), &bytes);
    put(root, &format!("{P}/lib/libwaybill-fixture-e.so.1"), &bytes);
    std::os::unix::fs::symlink("libwaybill-fixture-e.so.1.0", root.join(format!("{P}/lib/libwaybill-fixture-e.so"))).unwrap();
}

/// None of the shapes: a program and the library its RUNPATH finds.
fn control_tree(root: &Path) {
    put(root, &format!("{P}/bin/waybill-fixture-app"), &program(&["libwaybill-fixture-k.so.1", "libc.so.6"], &["$ORIGIN/../lib"], "app"));
    put(root, &format!("{P}/lib/libwaybill-fixture-k.so.1"), &lib("libwaybill-fixture-k.so.1", "k"));
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

// ---------------------------------------------------------------------
// Scans (harness copied from tests/test_runner_evidence.rs)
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

fn scan(root: &Path) -> Run {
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shipped_binaries_complete")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_SHIPPED_BINARIES_COMPLETE").is_some()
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

/// Scans `build`'s tree twice, requires the results identical, and compares
/// documents, warnings and exit status with `name`'s files.
fn compare(name: &str, build: impl Fn(&Path)) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root);
    compare_run(name, &run);
    run
}

/// `compare`'s comparison of one scan with `name`'s files.
fn compare_run(name: &str, run: &Run) {
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(run);
    // Spec 2022 D2: one scan; the saved baseline is the repeat check.
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

macro_rules! baseline {
    ($($test:ident => $name:literal, $build:ident;)*) => {
        $(
            #[test]
            fn $test() {
                compare($name, $build);
            }
        )*
    };
}

baseline! {
    s1709_soname_runpath_ok_tree => "soname_runpath_ok", soname_runpath_ok_tree;
    s1709_control_tree_is_unchanged => "control", control_tree;
}

// The other baselines are checks of the scans their semantic tests share
// (spec 2022): one scan per tree.

/// One scan of `soname_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_soname_tree_scan_passes_every_check() {
    let (_d, root) = tree(soname_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_soname_tree", s1709_soname_tree),
            ("s1709_us1_a_shipped_library_its_runpath_misses_is_linked_to_its_file", s1709_us1_a_shipped_library_its_runpath_misses_is_linked_to_its_file),
        ],
    );
}

fn s1709_soname_tree(run: &Run) {
    compare_run("soname", run);
}

/// One scan of `soname_ambiguous_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_soname_ambiguous_tree_scan_passes_every_check() {
    let (_d, root) = tree(soname_ambiguous_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_soname_ambiguous_tree", s1709_soname_ambiguous_tree),
            ("s1709_us1_an_ambiguous_soname_keeps_its_stand_in_and_says_why", s1709_us1_an_ambiguous_soname_keeps_its_stand_in_and_says_why),
        ],
    );
}

fn s1709_soname_ambiguous_tree(run: &Run) {
    compare_run("soname_ambiguous", run);
}

/// One scan of `soname_external_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_soname_external_tree_scan_passes_every_check() {
    let (_d, root) = tree(soname_external_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_soname_external_tree", s1709_soname_external_tree),
            ("s1709_us1_a_library_no_file_declares_keeps_todays_form", s1709_us1_a_library_no_file_declares_keeps_todays_form),
        ],
    );
}

fn s1709_soname_external_tree(run: &Run) {
    compare_run("soname_external", run);
}

/// One scan of `soname_build_runpath_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_soname_build_runpath_tree_scan_passes_every_check() {
    let (_d, root) = tree(soname_build_runpath_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_soname_build_runpath_tree", s1709_soname_build_runpath_tree),
            ("s1709_us1_a_build_machine_runpath_is_not_followed", s1709_us1_a_build_machine_runpath_is_not_followed),
        ],
    );
}

fn s1709_soname_build_runpath_tree(run: &Run) {
    compare_run("soname_build_runpath", run);
}

/// One scan of `soname_copies_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_soname_copies_tree_scan_passes_every_check() {
    let (_d, root) = tree(soname_copies_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_soname_copies_tree", s1709_soname_copies_tree),
            ("s1709_us1_identical_copies_are_one_candidate", s1709_us1_identical_copies_are_one_candidate),
        ],
    );
}

fn s1709_soname_copies_tree(run: &Run) {
    compare_run("soname_copies", run);
}

/// One scan of `archives_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_archives_tree_scan_passes_every_check() {
    let (_d, root) = tree(archives_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_archives_tree", s1709_archives_tree),
            ("s1709_us2_every_static_library_is_a_library_with_its_hash", s1709_us2_every_static_library_is_a_library_with_its_hash),
            ("s1709_us2_a_listed_static_library_is_contained_in_its_package", s1709_us2_a_listed_static_library_is_contained_in_its_package),
            ("s1709_us2_a_static_library_is_never_opened", s1709_us2_a_static_library_is_never_opened),
        ],
    );
}

fn s1709_archives_tree(run: &Run) {
    compare_run("archives", run);
}

/// One scan of `archive_in_tar_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_archive_in_tar_tree_scan_passes_every_check() {
    let (_d, root) = tree(archive_in_tar_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_archive_in_tar_tree", s1709_archive_in_tar_tree),
            ("s1709_us2_a_static_library_inside_an_opened_archive_has_its_member_path", s1709_us2_a_static_library_inside_an_opened_archive_has_its_member_path),
        ],
    );
}

fn s1709_archive_in_tar_tree(run: &Run) {
    compare_run("archive_in_tar", run);
}

/// One scan of `package_ar_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_package_ar_tree_scan_passes_every_check() {
    let (_d, root) = tree(package_ar_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_package_ar_tree", s1709_package_ar_tree),
            ("s1709_us2_a_package_is_not_a_static_library_whatever_its_name", s1709_us2_a_package_is_not_a_static_library_whatever_its_name),
        ],
    );
}

fn s1709_package_ar_tree(run: &Run) {
    compare_run("package_ar", run);
}

/// One scan of `copies_one_dir_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_copies_one_dir_tree_scan_passes_every_check() {
    let (_d, root) = tree(copies_one_dir_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_copies_one_dir_tree", s1709_copies_one_dir_tree),
            ("s1709_us3_identical_copies_in_one_directory_are_one_component", s1709_us3_identical_copies_in_one_directory_are_one_component),
        ],
    );
}

fn s1709_copies_one_dir_tree(run: &Run) {
    compare_run("copies_one_dir", run);
}

/// One scan of `copies_two_dirs_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_copies_two_dirs_tree_scan_passes_every_check() {
    let (_d, root) = tree(copies_two_dirs_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_copies_two_dirs_tree", s1709_copies_two_dirs_tree),
            ("s1709_us3_same_named_copies_in_two_directories_stay_one_component", s1709_us3_same_named_copies_in_two_directories_stay_one_component),
        ],
    );
}

fn s1709_copies_two_dirs_tree(run: &Run) {
    compare_run("copies_two_dirs", run);
}

/// One scan of `copy_and_symlink_tree`, shared by its baseline and the checks that read it.
#[test]
fn the_copy_and_symlink_tree_scan_passes_every_check() {
    let (_d, root) = tree(copy_and_symlink_tree);
    let run = scan(&root);
    crate::common::checks::run(
        &run,
        &[
            ("s1709_copy_and_symlink_tree", s1709_copy_and_symlink_tree),
            ("s1709_us3_a_copy_and_a_link_join_one_component", s1709_us3_a_copy_and_a_link_join_one_component),
        ],
    );
}

fn s1709_copy_and_symlink_tree(run: &Run) {
    compare_run("copy_and_symlink", run);
}

// ---------------------------------------------------------------------
// Views of the three documents, by component name
// ---------------------------------------------------------------------

/// One component as each format states it: type or purpose, and SHA-256.
#[derive(Debug, PartialEq)]
struct Stated {
    kind: String,
    sha256: Option<String>,
}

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

fn spdx3_packages(spdx3: &Value) -> impl Iterator<Item = &Value> {
    spdx3["@graph"].as_array().into_iter().flatten().filter(|e| e["type"] == "software_Package")
}

/// `name` as CycloneDX, SPDX 2.3 and SPDX 3 state it, in that order.
fn stated(run: &Run, name: &str) -> [Option<Stated>; 3] {
    let cdx = cdx_components(&run.cdx).into_iter().find(|c| c["name"] == name).map(|c| Stated {
        kind: c["type"].as_str().unwrap_or("").to_string(),
        sha256: c["hashes"].as_array().and_then(|h| h.iter().find(|h| h["alg"] == "SHA-256")).map(|h| h["content"].as_str().unwrap().to_string()),
    });
    let spdx = run.spdx["packages"].as_array().into_iter().flatten().find(|p| p["name"] == name).map(|p| Stated {
        kind: p["primaryPackagePurpose"].as_str().unwrap_or("").to_string(),
        sha256: p["checksums"]
            .as_array()
            .and_then(|h| h.iter().find(|h| h["algorithm"] == "SHA256"))
            .map(|h| h["checksumValue"].as_str().unwrap().to_string()),
    });
    let spdx3 = spdx3_packages(&run.spdx3).find(|p| p["name"] == name).map(|p| Stated {
        kind: p["software_primaryPurpose"].as_str().unwrap_or("").to_string(),
        sha256: p["verifiedUsing"]
            .as_array()
            .and_then(|h| h.iter().find(|h| h["algorithm"] == "sha256"))
            .map(|h| h["hashValue"].as_str().unwrap().to_string()),
    });
    [cdx, spdx, spdx3]
}

/// Dependency edges between named components, per format, the document
/// root left out.
fn edges(run: &Run) -> [std::collections::BTreeSet<(String, String)>; 3] {
    use std::collections::{BTreeSet, HashMap};
    let root = "waybill-fixture-root";
    let keep = |a: &str, b: &str| a != root && b != root;
    let names: HashMap<&str, &str> = cdx_components(&run.cdx)
        .into_iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?, c["name"].as_str()?)))
        .collect();
    let names = &names;
    let cdx: BTreeSet<(String, String)> = run.cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|d| {
            let from = names.get(d["ref"].as_str().unwrap_or("")).copied().unwrap_or("");
            d["dependsOn"].as_array().into_iter().flatten().filter_map(move |t| Some((from, *names.get(t.as_str()?)?)))
        })
        .filter(|(a, b)| !a.is_empty() && keep(a, b))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let names2: HashMap<&str, &str> = run.spdx["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["SPDXID"].as_str()?, p["name"].as_str()?)))
        .collect();
    let spdx: BTreeSet<(String, String)> = run.spdx["relationships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["relationshipType"] == "DEPENDS_ON")
        .filter_map(|r| Some((*names2.get(r["spdxElementId"].as_str()?)?, *names2.get(r["relatedSpdxElement"].as_str()?)?)))
        .filter(|(a, b)| keep(a, b))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let names3: HashMap<&str, &str> =
        spdx3_packages(&run.spdx3).filter_map(|p| Some((p["spdxId"].as_str()?, p["name"].as_str()?))).collect();
    let names3 = &names3;
    let spdx3: BTreeSet<(String, String)> = run.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["type"] == "Relationship" && r["relationshipType"] == "dependsOn")
        .flat_map(|r| {
            let from = names3.get(r["from"].as_str().unwrap_or("")).copied();
            r["to"].as_array().into_iter().flatten().filter_map(move |t| Some((from?, *names3.get(t.as_str()?)?)))
        })
        .filter(|(a, b)| keep(a, b))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    [cdx, spdx, spdx3]
}

fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

fn library(sha: &str) -> [Option<Stated>; 3] {
    let s = |kind: &str| Some(Stated { kind: kind.to_string(), sha256: Some(sha.to_string()) });
    [s("library"), s("LIBRARY"), s("library")]
}

// ---------------------------------------------------------------------
// US2 (T008): every static library is present
// ---------------------------------------------------------------------

fn s1709_us2_every_static_library_is_a_library_with_its_hash(run: &Run) {
    let expected = [
        ("libwaybill-fixture-unlisted.a", static_lib("unlisted")),
        ("libwaybill-fixture-listed.a", static_lib("listed")),
        ("libwaybill-fixture-empty.a", b"!<arch>\n".to_vec()),
        ("libwaybill-fixture-thin.a", b"!<thin>\n".to_vec()),
    ];
    for (name, bytes) in &expected {
        assert_eq!(stated(run, name), library(&sha256(bytes)), "{name}");
        let c = cdx_components(&run.cdx).into_iter().find(|c| c["name"] == *name).unwrap();
        assert_eq!(cdx_prop(c, "waybill:binary-class"), Some("ar"), "{name}: C10");
    }
}

/// Spec 1714: (container name, contained name) in each format: CycloneDX
/// nesting, SPDX 2.3 `CONTAINS`, SPDX 3 `contains`.
fn containment(run: &Run) -> [std::collections::BTreeSet<(String, String)>; 3] {
    use std::collections::{BTreeSet, HashMap};
    fn nest(cs: &Value, parent: Option<&str>, out: &mut BTreeSet<(String, String)>) {
        for c in cs.as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or_default();
            if let Some(p) = parent {
                out.insert((p.to_string(), name.to_string()));
            }
            nest(&c["components"], Some(name), out);
        }
    }
    let mut cdx = BTreeSet::new();
    nest(&run.cdx["components"], None, &mut cdx);
    let names2: HashMap<&str, &str> = run.spdx["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["SPDXID"].as_str()?, p["name"].as_str()?)))
        .collect();
    let spdx = run.spdx["relationships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["relationshipType"] == "CONTAINS")
        .filter_map(|r| Some((names2.get(r["spdxElementId"].as_str()?)?.to_string(), names2.get(r["relatedSpdxElement"].as_str()?)?.to_string())))
        .collect();
    let graph = run.spdx3["@graph"].as_array().unwrap();
    let names3: HashMap<&str, &str> = graph
        .iter()
        .filter(|e| e["type"] == "software_Package")
        .filter_map(|e| Some((e["spdxId"].as_str()?, e["name"].as_str()?)))
        .collect();
    let mut spdx3 = BTreeSet::new();
    for e in graph.iter().filter(|e| e["type"] == "Relationship" && e["relationshipType"] == "contains") {
        let Some(from) = names3.get(e["from"].as_str().unwrap_or_default()) else { continue };
        for t in e["to"].as_array().into_iter().flatten() {
            if let Some(to) = t.as_str().and_then(|t| names3.get(t)) {
                spdx3.insert((from.to_string(), to.to_string()));
            }
        }
    }
    [cdx, spdx, spdx3]
}

/// Spec 1709 gave a listed static library spec 1705's edge to its package;
/// since spec 1714 (FR-018) the package contains it instead.
fn s1709_us2_a_listed_static_library_is_contained_in_its_package(run: &Run) {
    let want = ("waybillfixturep".to_string(), "libwaybill-fixture-listed.a".to_string());
    for (i, (c, e)) in containment(run).iter().zip(edges(run).iter()).enumerate() {
        assert!(c.contains(&want), "format {i}: {c:?}");
        assert!(!e.contains(&(want.1.clone(), want.0.clone())), "format {i}: the edge is gone");
        assert!(!c.iter().any(|(_, b)| b == "libwaybill-fixture-unlisted.a"), "format {i}: the unlisted one has no owner");
        assert!(!e.iter().any(|(a, _)| a == "libwaybill-fixture-unlisted.a"), "format {i}: the unlisted one has no edge");
    }
}

fn s1709_us2_a_static_library_is_never_opened(run: &Run) {
    let all = format!("{}{}{}", run.cdx, run.spdx, run.spdx3);
    assert!(!all.contains("waybill-fixture.o"), "a member of the archive appears in a document");
}

fn s1709_us2_a_static_library_inside_an_opened_archive_has_its_member_path(run: &Run) {
    let name = "libwaybill-fixture-inner.a";
    assert_eq!(stated(run, name), library(&sha256(&static_lib("inner"))));
    let c = cdx_components(&run.cdx).into_iter().find(|c| c["name"] == name).unwrap();
    assert_eq!(
        cdx_prop(c, "waybill:source-files"),
        Some(r#"["opt/waybill-fixture/dist/waybill-fixture-bundle.tar!/lib/libwaybill-fixture-inner.a"]"#)
    );
}

fn s1709_us2_a_package_is_not_a_static_library_whatever_its_name(run: &Run) {
    assert!(stated(run, "waybill-fixture.a").iter().all(Option::is_none), "the .a-named package");
    assert!(cdx_components(&run.cdx).iter().all(|c| cdx_prop(c, "waybill:binary-class") != Some("ar")));
}

// ---------------------------------------------------------------------
// US3 (T010): one file, one component
// ---------------------------------------------------------------------

/// How many components each format names with `prefix`.
fn count_named(run: &Run, prefix: &str) -> [usize; 3] {
    [
        cdx_components(&run.cdx).iter().filter(|c| c["name"].as_str().is_some_and(|n| n.starts_with(prefix))).count(),
        run.spdx["packages"].as_array().into_iter().flatten().filter(|p| p["name"].as_str().is_some_and(|n| n.starts_with(prefix))).count(),
        spdx3_packages(&run.spdx3).filter(|p| p["name"].as_str().is_some_and(|n| n.starts_with(prefix))).count(),
    ]
}

fn source_files(run: &Run, name: &str) -> Vec<String> {
    let c = cdx_components(&run.cdx).into_iter().find(|c| c["name"] == name).expect(name);
    serde_json::from_str(cdx_prop(c, "waybill:source-files").unwrap()).unwrap()
}

fn s1709_us3_identical_copies_in_one_directory_are_one_component(run: &Run) {
    assert_eq!(count_named(run, "libwaybill-fixture-c"), [1, 1, 1]);
    let lib = format!("{P}/lib");
    assert_eq!(
        source_files(run, "libwaybill-fixture-c.so"),
        [format!("{lib}/libwaybill-fixture-c.so"), format!("{lib}/libwaybill-fixture-c.so.2"), format!("{lib}/libwaybill-fixture-c.so.2.0")]
    );
}

fn s1709_us3_same_named_copies_in_two_directories_stay_one_component(run: &Run) {
    assert_eq!(count_named(run, "libwaybill-fixture-d"), [1, 1, 1]);
    assert_eq!(source_files(run, "libwaybill-fixture-d.so.1").len(), 2);
}

/// Differently named copies in different directories are not folded
/// (FR-006).
#[test]
fn s1709_us3_differently_named_copies_in_two_directories_stay_separate() {
    let (_d, root) = tree(|root| {
        let bytes = lib("libwaybill-fixture-f.so.1", "f");
        put(root, &format!("{P}/lib/a/libwaybill-fixture-f.so.1"), &bytes);
        put(root, &format!("{P}/lib/b/libwaybill-fixture-f.so.1.0"), &bytes);
    });
    let run = scan(&root);
    assert_eq!(count_named(&run, "libwaybill-fixture-f"), [2, 2, 2]);
}

fn s1709_us3_a_copy_and_a_link_join_one_component(run: &Run) {
    assert_eq!(count_named(run, "libwaybill-fixture-e"), [1, 1, 1]);
    assert_eq!(source_files(run, "libwaybill-fixture-e.so.1").len(), 3);
}

// ---------------------------------------------------------------------
// US1 (T015): a shipped library is one component, linked from what loads it
// ---------------------------------------------------------------------

fn stand_ins(run: &Run) -> Vec<String> {
    let mut v: Vec<String> = cdx_components(&run.cdx)
        .into_iter()
        .filter(|c| cdx_prop(c, "waybill:evidence-kind") == Some("dynamic-linkage"))
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    v.sort();
    v
}

fn edge(from: &str, to: &str) -> (String, String) {
    (from.to_string(), to.to_string())
}

/// C260 as each format states it: CycloneDX's property, and the annotation
/// envelope's `value` in both SPDX formats.
fn c260(run: &Run, name: &str) -> [Option<Value>; 3] {
    let key = "waybill:soname-resolution";
    let cdx = cdx_components(&run.cdx)
        .into_iter()
        .find(|c| c["name"] == name)
        .and_then(|c| cdx_prop(c, key))
        .map(|v| serde_json::from_str(v).unwrap());
    let envelope = |s: &str| -> Option<Value> {
        let v: Value = serde_json::from_str(s).ok()?;
        (v["field"] == key).then(|| v["value"].clone())
    };
    let spdx = run.spdx["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == name)
        .and_then(|p| p["annotations"].as_array().into_iter().flatten().find_map(|a| envelope(a["comment"].as_str()?)));
    let id = spdx3_packages(&run.spdx3).find(|p| p["name"] == name).and_then(|p| p["spdxId"].as_str());
    let spdx3 = run.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["type"] == "Annotation" && a["subject"].as_str() == id)
        .find_map(|a| envelope(a["statement"].as_str()?));
    [cdx, spdx, spdx3]
}

fn s1709_us1_a_shipped_library_its_runpath_misses_is_linked_to_its_file(run: &Run) {
    assert_eq!(stand_ins(run), ["libc.so.6"], "no stand-in for the shipped library");
    for (i, e) in edges(run).iter().enumerate() {
        assert!(e.contains(&edge("waybill-fixture-tool", "libwaybill-fixture.so.1.0")), "format {i}: {e:?}");
    }
}

fn s1709_us1_identical_copies_are_one_candidate(run: &Run) {
    assert!(stand_ins(run).is_empty());
    for (i, e) in edges(run).iter().enumerate() {
        assert!(e.contains(&edge("waybill-fixture-tool", "libwaybill-fixture.so")), "format {i}: {e:?}");
    }
    assert_eq!(c260(run, "libwaybill-fixture.so.1"), [None, None, None]);
}

fn s1709_us1_an_ambiguous_soname_keeps_its_stand_in_and_says_why(run: &Run) {
    assert_eq!(stand_ins(run), ["libwaybill-fixture.so.1"]);
    let want = serde_json::json!({
        "reason": "ambiguous",
        "candidates": [format!("{P}/lib/a/libwaybill-fixture.so.1.0"), format!("{P}/lib/b/libwaybill-fixture.so.1.0")],
    });
    assert_eq!(c260(run, "libwaybill-fixture.so.1"), [Some(want.clone()), Some(want.clone()), Some(want)]);
    for (i, e) in edges(run).iter().enumerate() {
        assert!(!e.iter().any(|(a, _)| a == "waybill-fixture-tool"), "format {i}: no edge to either: {e:?}");
    }
}

/// A RUNPATH naming the build machine is never followed, and the soname
/// rule still applies.
fn s1709_us1_a_build_machine_runpath_is_not_followed(run: &Run) {
    assert!(stand_ins(run).is_empty());
    for (i, e) in edges(run).iter().enumerate() {
        assert!(e.contains(&edge("waybill-fixture-tool", "libwaybill-fixture.so.1.0")), "format {i}: {e:?}");
    }
}

fn s1709_us1_a_library_no_file_declares_keeps_todays_form(run: &Run) {
    assert_eq!(stand_ins(run), ["libwaybill-fixture-absent.so.3"]);
    assert_eq!(c260(run, "libwaybill-fixture-absent.so.3"), [None, None, None]);
}

/// Static libraries and GPU bitcode files take their own paths through the
/// binary tier; their copies fold too (measured on the SDK, T016).
#[test]
fn s1709_us3_copies_of_static_libraries_and_bitcode_fold() {
    let (_d, root) = tree(|root| {
        let a = static_lib("g");
        put(root, &format!("{P}/lib/libwaybill-fixture-g.a"), &a);
        put(root, &format!("{P}/lib/libwaybill-fixture-g-copy.a"), &a);
        let bc = llvm_bitcode("amdgcn-amd-amdhsa");
        put(root, &format!("{P}/bitcode/waybill-fixture-1200.bc"), &bc);
        put(root, &format!("{P}/bitcode/waybill-fixture-12-generic.bc"), &bc);
    });
    let run = scan(&root);
    assert_eq!(count_named(&run, "libwaybill-fixture-g"), [1, 1, 1]);
    assert_eq!(source_files(&run, "libwaybill-fixture-g-copy.a").len(), 2);
    assert_eq!(count_named(&run, "waybill-fixture-1"), [1, 1, 1]);
    assert_eq!(source_files(&run, "waybill-fixture-12-generic.bc").len(), 2);
}
