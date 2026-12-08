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

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::elf_with_dynamic;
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
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(&run);
    assert_eq!(docs, documents(&scan(&root)), "{name}: two scans of one tree differ");
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
    run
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
    s1709_soname_tree => "soname", soname_tree;
    s1709_soname_ambiguous_tree => "soname_ambiguous", soname_ambiguous_tree;
    s1709_soname_external_tree => "soname_external", soname_external_tree;
    s1709_soname_runpath_ok_tree => "soname_runpath_ok", soname_runpath_ok_tree;
    s1709_soname_build_runpath_tree => "soname_build_runpath", soname_build_runpath_tree;
    s1709_soname_copies_tree => "soname_copies", soname_copies_tree;
    s1709_archives_tree => "archives", archives_tree;
    s1709_archive_in_tar_tree => "archive_in_tar", archive_in_tar_tree;
    s1709_package_ar_tree => "package_ar", package_ar_tree;
    s1709_copies_one_dir_tree => "copies_one_dir", copies_one_dir_tree;
    s1709_copies_two_dirs_tree => "copies_two_dirs", copies_two_dirs_tree;
    s1709_copy_and_symlink_tree => "copy_and_symlink", copy_and_symlink_tree;
    s1709_control_tree_is_unchanged => "control", control_tree;
}
