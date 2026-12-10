//! Spec 1714 (#1914): listed binaries are contained, and more of an installed
//! tree's binaries get their owner.
//!
//! Every expected file under `tests/fixtures/listed_binary_ownership/` was
//! first written by this test at the base commit `b677be48`, before any
//! production change (`WAYBILL_UPDATE_LISTED_BINARY_OWNERSHIP=1`). The feature
//! trees' documents change deliberately afterwards; each change is listed in
//! `specs/1714-listed-binary-ownership/measurements/goldens.md` with its
//! reason. The control tree's never does (FR-014).
//!
//! The trees are synthetic install prefixes; nothing is fetched.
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

/// A static library: a symbol index and one object member.
fn static_lib(tag: &str) -> Vec<u8> {
    ar(&[("/", b"\0\0\0\0"), ("waybill-fixture.o/", format!("\x7fELF waybill-fixture {tag}").as_bytes())])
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

fn therock_manifest(root: &Path, submodules: &str) {
    text(
        root,
        &format!("{SDK}/share/therock/therock_manifest.json"),
        &format!(
            r#"{{
  "the_rock_commit": "1111111111111111111111111111111111111111",
  "rocm_package_version": "9.9.0a20260101",
  "rocm_version": "9.9.0",
  "submodules": [{submodules}],
  "flags": {{}}
}}
"#
        ),
    );
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

/// The trees are install prefixes at the scan root, with TheRock's manifest
/// there, as in the ROCm SDK. The document's root is then `rocm` with edges
/// of its own, so the graph-top fallback does not attach every binary to it,
/// and an unattributed binary is an orphan, as measured on the SDK (T005).
const SDK: &str = ".";
const W: &str = "/w/TheRock/TheRock";

/// US1: a record listing a program and a library by compiled path (C227),
/// the program linking the library; a record naming a library through its
/// exported target (spec 1705's file -> package edge today); two records of
/// different versions naming one file; and a binary with no evidence.
fn listed_by_record_tree(root: &Path) {
    therock_manifest(root, "");
    cmake_version(root, &format!("{SDK}/lib/cmake/waybill-fixture-pkg"), "waybill-fixture-pkg", "1.0.0");
    let src = ["/w/src/waybill-fixture-pkg/src/core.cc"];
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-pkgcore.so.1"), "libwaybill-fixture-pkgcore.so.1", &src);
    program(
        root,
        &format!("{SDK}/bin/waybill-fixture-pkg-tool"),
        &["libwaybill-fixture-pkgcore.so.1"],
        &["$ORIGIN/../lib"],
        &["/w/src/waybill-fixture-pkg/tools/main.cc"],
    );
    let dir = format!("{SDK}/lib/cmake/waybill-fixture-exp");
    cmake_version(root, &dir, "waybill-fixture-exp", "2.0.0");
    exported_target(root, &dir, "waybill-fixture-exp", "wf::exp", "lib/libwaybill-fixture-expimpl.so.2");
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-expimpl.so.2"), "libwaybill-fixture-expimpl.so.2", &[]);
    for (n, v) in [("waybill-fixture-left", "1.0.0"), ("waybill-fixture-right", "1.1.0")] {
        let dir = format!("{SDK}/lib/cmake/{n}");
        cmake_version(root, &dir, n, v);
        exported_target(root, &dir, n, &format!("wf::{n}"), "lib/libwaybill-fixture-both.so.1");
    }
    lib(root, &format!("{SDK}/lib/libwaybill-fixture-both.so.1"), "libwaybill-fixture-both.so.1", &[]);
    program(root, &format!("{SDK}/bin/waybill-fixture-stray"), &[], &[], &[]);
}

/// US1: a TheRock submodule lists a library by its compiled paths.
fn listed_by_submodule_tree(root: &Path) {
    therock_manifest(
        root,
        r#"{"submodule_name": "waybill-fixture-mono", "submodule_path": "waybill-fixture-mono",
     "submodule_url": "https://github.com/waybill-fixture/waybill-fixture-mono",
     "pin_sha": "3333333333333333333333333333333333333333", "patches": []}"#,
    );
    lib(
        root,
        &format!("{SDK}/lib/libwaybill-fixture-mono.so.1"),
        "libwaybill-fixture-mono.so.1",
        &[&format!("{W}/waybill-fixture-mono/projects/one/a.cpp")],
    );
}

/// US1: one binary whose compiled paths name two records (the SDK's
/// `amdsmitst`, listed by `amd_smi` and `rocm_smi`).
fn listed_twice_tree(root: &Path) {
    therock_manifest(root, "");
    cmake_version(root, &format!("{SDK}/lib/cmake/waybill-fixture-a"), "waybill-fixture-a", "1.0.0");
    cmake_version(root, &format!("{SDK}/lib/cmake/waybill-fixture-b"), "waybill-fixture-b", "2.0.0");
    program(
        root,
        &format!("{SDK}/share/waybill-fixture-a/tests/waybill-fixture-abtst"),
        &[],
        &[],
        &["/w/src/waybill-fixture-a/tests/t.cc", "/w/src/waybill-fixture-b/tests/u.cc"],
    );
}

/// FR-017: an unlisted binary holding a bundled tree. The binary is an
/// orphan, so its nested tree is contained in an orphan.
fn listed_under_orphan_tree(root: &Path) {
    therock_manifest(root, "");
    lib(
        root,
        &format!("{SDK}/lib/libwaybill-fixture-holder.so.1"),
        "libwaybill-fixture-holder.so.1",
        &["/w/app/third_party/waybill-fixture-bt/src/bt.cc", "/w/app/src/x.cc"],
    );
}

/// US2: pkg-config `Libs:` link names.
fn pc_link_names_tree(root: &Path) {
    therock_manifest(root, "");
    let p = format!("{SDK}/lib/waybill-fixture-sys");
    let pc = format!("{p}/lib/pkgconfig");
    // Two-variable libdir; the link name is not the record's name.
    text(
        root,
        &format!("{pc}/waybill-fixture-nl-3.0.pc"),
        "prefix=${pcfiledir}/../..\nexec_prefix=${prefix}\nlibdir=${exec_prefix}/lib\nName: waybill-fixture-nl\nVersion: 3.12.0\nLibs: -L${libdir} -lwaybill-fixture-nl-3\n",
    );
    lib(root, &format!("{p}/lib/librocm_sysdeps_waybill_fixture_nl_3.so.200"), "librocm_sysdeps_waybill_fixture_nl_3.so.200", &[]);
    link(root, &format!("{p}/lib/libwaybill-fixture-nl-3.so"), "librocm_sysdeps_waybill_fixture_nl_3.so.200");
    // An executable shared object (typed application) and a static library.
    text(
        root,
        &format!("{pc}/waybill-fixture-cap.pc"),
        "prefix=${pcfiledir}/../..\nlibdir=${prefix}/lib\nVersion: 2.69\nLibs: -L${libdir} -lwaybill-fixture-cap -lpthread\n",
    );
    program(root, &format!("{p}/lib/libwaybill-fixture-cap.so"), &[], &[], &[]);
    put(root, &format!("{p}/lib/libwaybill-fixture-cap.a"), &static_lib("cap"));
    // A line naming two in-tree libraries: attributes nothing (FR-004a).
    text(
        root,
        &format!("{pc}/waybill-fixture-two.pc"),
        "prefix=${pcfiledir}/../..\nlibdir=${prefix}/lib\nVersion: 4.2.2\nLibs: -L${libdir} -lwaybill-fixture-two -lwaybill-fixture-dep\n",
    );
    lib(root, &format!("{p}/lib/libwaybill-fixture-two.so.6"), "libwaybill-fixture-two.so.6", &[]);
    link(root, &format!("{p}/lib/libwaybill-fixture-two-alias.so"), "libwaybill-fixture-two.so.6");
    lib(root, &format!("{p}/lib/libwaybill-fixture-dep.so.10"), "libwaybill-fixture-dep.so.10", &[]);
    // Libs.private and Requires name files that exist: nothing.
    text(
        root,
        &format!("{pc}/waybill-fixture-priv.pc"),
        "prefix=${pcfiledir}/../..\nlibdir=${prefix}/lib\nVersion: 1.0\nRequires: waybill-fixture-req\nLibs:\nLibs.private: -L${libdir} -lwaybill-fixture-priv\n",
    );
    lib(root, &format!("{p}/lib/libwaybill-fixture-priv.so"), "libwaybill-fixture-priv.so", &[]);
    lib(root, &format!("{p}/lib/libwaybill-fixture-req.so"), "libwaybill-fixture-req.so", &[]);
    // A link name with no file, and a directory outside the scan root.
    text(root, &format!("{pc}/waybill-fixture-absent.pc"), "Version: 1.0\nLibs: -L/opt/outside -lwaybill-fixture-absent\n");
}

/// US3: libraries built wholly from vendored trees.
fn vendored_tree(root: &Path) {
    therock_manifest(root, "");
    cmake_version(root, &format!("{SDK}/lib/cmake/waybill-fixture-proj"), "waybill-fixture-proj", "1.7.0");
    let dyn_ = "/b/waybill-fixture-proj/external/waybill-fixture-dyn";
    for (n, src) in [
        ("api", format!("{dyn_}/dyninstAPI/src/a.C")),
        ("parse", format!("{dyn_}/parseAPI/src/p.C")),
        ("elf", format!("{dyn_}/elf/src/e.C")),
        ("common", format!("{dyn_}/common/src/c.C")),
        ("walk", format!("{dyn_}/stackwalk/src/w.cpp")),
    ] {
        lib(root, &format!("{SDK}/lib/waybill-fixture-proj/libwaybill-fixture-{n}.so.13"), &format!("libwaybill-fixture-{n}.so.13"), &[&src]);
    }
    lib(
        root,
        &format!("{SDK}/lib/waybill-fixture-proj/libwaybill-fixture-inner.so.2"),
        "libwaybill-fixture-inner.so.2",
        &["/b/waybill-fixture-proj/external/waybill-fixture-outer/external/waybill-fixture-inner/src/i.c"],
    );
    lib(
        root,
        &format!("{SDK}/lib/waybill-fixture-proj/libwaybill-fixture-mixed.so.1"),
        "libwaybill-fixture-mixed.so.1",
        &[&format!("{dyn_}/common/src/m.C"), "/b/waybill-fixture-proj/src/own.cc"],
    );
    lib(
        root,
        &format!("{SDK}/lib/libwaybill-fixture-z.so.1"),
        "libwaybill-fixture-z.so.1",
        &["/b/waybill-fixture-other/_deps/waybill-fixture-z-src/z.c"],
    );
}

/// US4: TheRock sysdeps libraries whose build paths name their upstream.
fn sysdeps_paths_tree(root: &Path) {
    therock_manifest(root, "");
    let sd = format!("{SDK}/lib/rocm_sysdeps/lib");
    lib(
        root,
        &format!("{sd}/librocm_sysdeps_waybill_fixture_up.so.1"),
        "librocm_sysdeps_waybill_fixture_up.so.1",
        &["/b/output/build/third-party/sysdeps/linux/waybill-fixture-up/source/u.c"],
    );
    link(root, &format!("{sd}/libwaybill-fixture-up.so"), "librocm_sysdeps_waybill_fixture_up.so.1");
    lib(
        root,
        &format!("{sd}/librocm_sysdeps_waybill_fixture_two.so.1"),
        "librocm_sysdeps_waybill_fixture_two.so.1",
        &[
            "/b/output/build/third-party/sysdeps/linux/waybill-fixture-one/source/a.c",
            "/b/output/build/third-party/sysdeps/linux/waybill-fixture-two/source/b.c",
        ],
    );
}

/// FR-014: none of the inputs above.
fn no_inputs_tree(root: &Path) {
    text(root, &format!("{SDK}/lib/pkgconfig/waybill-fixture-c.pc"), "Version: 5.0\n");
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/listed_binary_ownership")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_LISTED_BINARY_OWNERSHIP").is_some()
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
fn s1714_listed_by_record_tree() {
    compare("listed_by_record", listed_by_record_tree, &[]);
}

#[test]
fn s1714_listed_by_submodule_tree() {
    compare("listed_by_submodule", listed_by_submodule_tree, &[]);
}

#[test]
fn s1714_listed_twice_tree() {
    compare("listed_twice", listed_twice_tree, &[]);
}

#[test]
fn s1714_listed_under_orphan_tree() {
    compare("listed_under_orphan", listed_under_orphan_tree, &[]);
}

#[test]
fn s1714_pc_link_names_tree() {
    compare("pc_link_names", pc_link_names_tree, &[]);
}

#[test]
fn s1714_vendored_tree() {
    compare("vendored", vendored_tree, &[]);
}

#[test]
fn s1714_sysdeps_paths_tree() {
    compare("sysdeps_paths", sysdeps_paths_tree, &[]);
}

/// FR-014: unchanged by this spec, byte for byte.
#[test]
fn s1714_no_inputs_tree_is_unchanged() {
    compare("no_inputs", no_inputs_tree, &[]);
}
