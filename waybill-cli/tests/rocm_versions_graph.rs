//! Spec 1705 (#1541, #1894, #1820, #1893): shipped components have versions,
//! and the graph reaches them.
//!
//! Every expected file under `tests/fixtures/rocm_versions_graph/` was first
//! written by this test at the base commit `0328ccb0`, before any production
//! change (`WAYBILL_UPDATE_ROCM_VERSIONS_GRAPH=1`). The documents of the
//! feature trees change deliberately afterwards; each change is listed in
//! `specs/1705-rocm-versions-graph/measurements/goldens.md` with its reason.
//! The control tree's never does (SC-006).
//!
//! The trees are synthetic install prefixes; nothing is fetched.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{elf_shared_lib, elf_with_dynamic};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn text(root: &Path, rel: &str, s: &str) {
    put(root, rel, s.as_bytes());
}

#[allow(dead_code)]
fn link(root: &Path, rel: &str, to: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(to, p).unwrap();
}

/// `.rodata` holding the file's own name (so no two files share a hash) and
/// `paths`, NUL-separated: the compiled-source paths spec 1534 reads.
fn rodata(rel: &str, paths: &[&str]) -> Vec<u8> {
    let mut r = format!("\0{rel}\0").into_bytes();
    for p in paths {
        r.extend_from_slice(p.as_bytes());
        r.push(0);
    }
    r
}

/// A shared library with a soname and embedded source paths.
fn lib(root: &Path, rel: &str, soname: &str, paths: &[&str]) {
    put(root, rel, &elf_with_dynamic(ET_DYN, Some(soname), &[], &[], &rodata(rel, paths)));
}

/// A program needing `needed`, found through `runpath`.
fn program(root: &Path, rel: &str, needed: &[&str], runpath: &[&str], paths: &[&str]) {
    put(root, rel, &elf_with_dynamic(ET_EXEC, None, needed, runpath, &rodata(rel, paths)));
}

fn cmake_version(root: &Path, dir: &str, name: &str, version: &str) {
    text(root, &format!("{dir}/{name}-config-version.cmake"), &format!("set(PACKAGE_VERSION \"{version}\")\n"));
}

/// An export set in `dir` (`<prefix>/lib/cmake/<name>`, three levels below
/// the prefix) whose one target lives at `<prefix>/<location>`.
fn exported_target(root: &Path, dir: &str, name: &str, target: &str, location: &str) {
    let mut main = String::from("get_filename_component(_IMPORT_PREFIX \"${CMAKE_CURRENT_LIST_FILE}\" PATH)\n");
    for _ in 0..3 {
        main.push_str("get_filename_component(_IMPORT_PREFIX \"${_IMPORT_PREFIX}\" PATH)\n");
    }
    text(root, &format!("{dir}/{name}-targets.cmake"), &main);
    text(
        root,
        &format!("{dir}/{name}-targets-release.cmake"),
        &format!(
            "set_target_properties({target} PROPERTIES\n  IMPORTED_LOCATION_RELEASE \"${{_IMPORT_PREFIX}}/{location}\"\n  )\n"
        ),
    );
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

const SDK: &str = "opt/sdk";

/// #1894: a package whose library file a name match cannot reach (the
/// record is `waybill-fixture-core`, the file `libwaybill-fixture-impl`);
/// its exported target names the file, and a program links it. Two
/// packages of different versions naming one file contradict each other.
fn exported_tree(root: &Path) {
    let dir = format!("{SDK}/lib/cmake/waybill-fixture-core");
    cmake_version(root, &dir, "waybill-fixture-core", "2.4.0");
    exported_target(root, &dir, "waybill-fixture-core", "wf::core", "lib/libwaybill-fixture-impl.so.2.4.0");
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-impl.so.2.4.0"), "libwaybill-fixture-impl.so.2", &[]);
    link(root, &format!("{SDK}/lib/libwaybill-fixture-impl.so.2"), "libwaybill-fixture-impl.so.2.4.0");
    program(root, &format!("{SDK}/bin/waybill-fixture-tool"), &["libwaybill-fixture-impl.so.2"], &["$ORIGIN/../lib"], &[]);
    // A second package of the same release exporting the same file, as
    // `hip-lang` does `libamdhip64` beside `hip`: an edge to both.
    let lang = format!("{SDK}/lib/cmake/waybill-fixture-core-lang");
    cmake_version(root, &lang, "waybill-fixture-core-lang", "2.4.0");
    exported_target(root, &lang, "waybill-fixture-core-lang", "wf::core-lang", "lib/libwaybill-fixture-impl.so.2.4.0");
    // Two packages whose export sets name one file: no edge (ambiguous).
    for (n, v) in [("waybill-fixture-left", "1.0.0"), ("waybill-fixture-right", "1.1.0")] {
        let dir = format!("{SDK}/lib/cmake/{n}");
        cmake_version(root, &dir, n, v);
        exported_target(root, &dir, n, &format!("wf::{n}"), "lib/libwaybill-fixture-both.so.1");
    }
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-both.so.1"), "libwaybill-fixture-both.so.1", &[]);
    program(root, &format!("{SDK}/bin/waybill-fixture-both-tool"), &["libwaybill-fixture-both.so.1"], &["$ORIGIN/../lib"], &[]);
}

/// US2: renamed system libraries under `lib/rocm_sysdeps/lib/`. One is
/// reached by its exported target, one by pkg-config through its
/// development link, and a program links both.
fn sysdeps_tree(root: &Path) {
    let sd = format!("{SDK}/lib/rocm_sysdeps");
    let dir = format!("{sd}/lib/cmake/waybill-fixture-z");
    cmake_version(root, &dir, "waybill-fixture-z", "1.3.1");
    exported_target(root, &dir, "waybill-fixture-z", "wf::z", "lib/librocm_sysdeps_waybill-fixture-z.so.1.3.1");
    lib(root, &format!("{sd}/lib/librocm_sysdeps_waybill-fixture-z.so.1.3.1"), "librocm_sysdeps_waybill-fixture-z.so.1", &[]);
    link(root, &format!("{sd}/lib/librocm_sysdeps_waybill-fixture-z.so.1"), "librocm_sysdeps_waybill-fixture-z.so.1.3.1");
    text(root, &format!("{sd}/lib/pkgconfig/waybill-fixture-x.pc"), "Name: waybill-fixture-x\nVersion: 2.7.5\nLibs: -lwaybill-fixture-x\n");
    lib(root, &format!("{sd}/lib/librocm_sysdeps_waybill-fixture-x.so.1"), "librocm_sysdeps_waybill-fixture-x.so.1", &[]);
    link(root, &format!("{sd}/lib/libwaybill-fixture-x.so"), "librocm_sysdeps_waybill-fixture-x.so.1");
    // Nothing describes this one.
    lib(root, &format!("{sd}/lib/librocm_sysdeps_waybill-fixture-y.so.2"), "librocm_sysdeps_waybill-fixture-y.so.2", &[]);
    program(
        root,
        &format!("{SDK}/bin/waybill-fixture-app"),
        &[
            "librocm_sysdeps_waybill-fixture-z.so.1",
            "librocm_sysdeps_waybill-fixture-x.so.1",
            "librocm_sysdeps_waybill-fixture-y.so.2",
        ],
        &["$ORIGIN/../lib/rocm_sysdeps/lib"],
        &[],
    );
}

/// #1893: a declared test binary with a bundled tree compiled into it, and
/// a product library with the same bundled tree.
fn nested_tree(root: &Path) {
    text(root, &format!("{SDK}/lib/pkgconfig/waybill-fixture-p.pc"), "Version: 1.0\n");
    let gtest = ["/w/app/third_party/waybill-fixture-gtest/src/gtest.cc", "/w/app/src/x.cc"];
    program(root, &format!("{SDK}/bin/waybill-fixture-p-test"), &[], &[], &gtest);
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-p.so.1"), "libwaybill-fixture-p.so.1", &gtest);
    text(
        root,
        &format!("{SDK}/bin/waybill-fixture-p/CTestTestfile.cmake"),
        "add_test(unit \"../waybill-fixture-p-test\")\n",
    );
}

/// US1: a TheRock-shaped prefix. Two submodules: one built into exactly one
/// installed package, one monorepo whose binaries belong to two packages
/// and to none.
fn therock_tree(root: &Path) {
    text(
        root,
        &format!("{SDK}/share/therock/therock_manifest.json"),
        r#"{
  "the_rock_commit": "1111111111111111111111111111111111111111",
  "github_job": "waybill-fixture-job",
  "github_run_id": "1",
  "rocm_package_version": "9.9.0a20260101",
  "rocm_version": "9.9.0",
  "submodules": [
    {"submodule_name": "waybill-fixture-base", "submodule_path": "base/waybill-fixture-base",
     "submodule_url": "https://github.com/waybill-fixture/waybill-fixture-base.git",
     "pin_sha": "2222222222222222222222222222222222222222", "patches": []},
    {"submodule_name": "waybill-fixture-libs", "submodule_path": "waybill-fixture-libs",
     "submodule_url": "https://github.com/waybill-fixture/waybill-fixture-libs",
     "pin_sha": "3333333333333333333333333333333333333333",
     "patches": ["patches/waybill-fixture-libs/0001-x.patch"]}
  ],
  "flags": {"STAMP_LIBRARY_GIT_VERSIONS": true}
}
"#,
    );
    for (n, v) in [("waybill-fixture-base", "1.0.0"), ("waybill-fixture-alpha", "3.1.0"), ("waybill-fixture-beta", "4.0.0")] {
        cmake_version(root, &format!("{SDK}/lib/cmake/{n}"), n, v);
    }
    let w = "/w/TheRock/TheRock";
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-base.so.1"), "libwaybill-fixture-base.so.1", &[&format!("{w}/base/waybill-fixture-base/src/b.cc")]);
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-alpha.so.3"), "libwaybill-fixture-alpha.so.3", &[&format!("{w}/waybill-fixture-libs/projects/alpha/a.cpp")]);
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-beta.so.4"), "libwaybill-fixture-beta.so.4", &[&format!("{w}/waybill-fixture-libs/projects/beta/b.cpp")]);
    program(root, &format!("{SDK}/bin/waybill-fixture-runner"), &[], &[], &[&format!("{w}/waybill-fixture-libs/tools/r.cpp")]);
    // A name that only resembles a submodule's: never matched.
    program(root, &format!("{SDK}/bin/waybill-fixture-other"), &[], &[], &["/w/elsewhere/not-waybill-fixture-libs/o.cpp"]);
}

/// US4: a bundled tree beside an installed record of the same name.
fn bundled_tree(root: &Path) {
    cmake_version(root, &format!("{SDK}/lib/cmake/waybill-fixture-proto"), "waybill-fixture-proto", "31.1.0");
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-proto.so.31"), "libwaybill-fixture-proto.so.31", &[]);
    lib(
        root,
        &format!("{SDK}/lib/libwaybill-fixture-rdc.so.1"),
        "libwaybill-fixture-rdc.so.1",
        &["/w/rdc/third_party/waybill-fixture-proto/src/message.cc", "/w/rdc/src/rdc.cc"],
    );
}

/// SC-006: none of the shapes above. A record no file is attributed to (the
/// library's name does not name it), and an unrelated program.
fn control_tree(root: &Path) {
    text(root, &format!("{SDK}/lib/pkgconfig/waybill-fixture-c.pc"), "Version: 5.0\n");
    put(root, &format!("{SDK}/lib/libwaybill-fixture-unnamed.so.5"), &elf_shared_lib(&rodata("c", &[])));
    program(root, &format!("{SDK}/bin/waybill-fixture-unrelated"), &[], &[], &[]);
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

// ---------------------------------------------------------------------
// Scans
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

fn scan(root: &Path, extra: &[&str]) -> Run {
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rocm_versions_graph")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_ROCM_VERSIONS_GRAPH").is_some()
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
fn compare(name: &str, build: impl Fn(&Path), extra: &[&str]) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, extra);
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(&run);
    assert_eq!(docs, documents(&scan(&root, extra)), "{name}: two scans of one tree differ");
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
    run
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

#[test]
fn s1705_exported_targets_tree() {
    compare("exported", exported_tree, &[]);
}

#[test]
fn s1705_sysdeps_tree() {
    compare("sysdeps", sysdeps_tree, &[]);
}

#[test]
fn s1705_nested_tree() {
    compare("nested", nested_tree, &[]);
}

#[test]
fn s1705_therock_tree() {
    compare("therock", therock_tree, &[]);
}

#[test]
fn s1705_bundled_tree() {
    compare("bundled", bundled_tree, &[]);
}

/// SC-006: unchanged by this spec, byte for byte.
#[test]
fn s1705_control_tree_is_unchanged() {
    compare("control", control_tree, &[]);
}

/// Writes every tree under `$WAYBILL_1705_TREES` for checking the fixture
/// repository's census script against them (`--run-ignored only`).
#[test]
#[ignore]
fn s1705_write_trees() {
    let Some(dir) = std::env::var_os("WAYBILL_1705_TREES") else { return };
    let dir = PathBuf::from(dir);
    let trees: [(&str, fn(&Path)); 6] = [
        ("exported", exported_tree),
        ("sysdeps", sysdeps_tree),
        ("nested", nested_tree),
        ("therock", therock_tree),
        ("bundled", bundled_tree),
        ("control", control_tree),
    ];
    for (name, build) in trees {
        let root = dir.join(name);
        std::fs::create_dir_all(&root).unwrap();
        build(&root);
    }
}
