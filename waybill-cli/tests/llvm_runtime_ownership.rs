//! Spec 1710 (#1914, #1807): LLVM toolchain runtimes owned by what ships
//! them.
//!
//! - a CMake package that names its files but states no version is a
//!   versionless package its files depend on (clarification Q1);
//! - a hand-written CMake config that derives its own prefix is read like an
//!   exported-targets file;
//! - a static library's members' read-only string sections are read for
//!   source paths, with every consequence they have for a shared library
//!   (clarification Q2);
//! - the compiler stamp, the OpenMP interface version and a resource
//!   directory attribute nothing.
//!
//! Every expected file under `tests/fixtures/llvm_runtime_ownership/` was
//! first written at the base commit `02d303b1`, before any production
//! change (`WAYBILL_UPDATE_LLVM_RUNTIME_OWNERSHIP=1`). Fixtures are synthetic.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{elf_with_dynamic, elf_with_sections, llvm_bitcode};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const P: &str = "opt/waybill-fixture";
const ET_REL: u16 = 1;
const ET_DYN: u16 = 3;
const EM_X86_64: u16 = 62;
/// A TheRock build-machine checkout, as compiled-source paths name it.
const W: &str = "/__w/TheRock/TheRock";
const SUBMODULE: &str = "compiler/waybill-fixture-llvm";

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn text(root: &Path, rel: &str, s: &str) {
    put(root, rel, s.as_bytes());
}

// ---------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------

/// NUL-separated strings, led by a tag so no two files share a hash.
fn strings(tag: &str, items: &[&str]) -> Vec<u8> {
    let mut r = format!("\0waybill-fixture {tag}\0").into_bytes();
    for s in items {
        r.extend_from_slice(s.as_bytes());
        r.push(0);
    }
    r
}

/// A shared library whose `.rodata` holds `items`.
fn lib(root: &Path, rel: &str, soname: &str, items: &[&str]) {
    put(root, rel, &elf_with_dynamic(ET_DYN, Some(soname), &[], &[], &strings(rel, items)));
}

/// An ELF relocatable object with the given sections.
fn object(sections: &[(&str, &[u8])]) -> Vec<u8> {
    elf_with_sections(ET_REL, EM_X86_64, 0, 0, 0, sections)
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

/// A static library of one object whose `section` holds `items`.
fn static_lib(tag: &str, section: &str, items: &[&str]) -> Vec<u8> {
    let o = object(&[(section, &strings(tag, items))]);
    ar(&[("/", b"\0\0\0\0"), ("waybill-fixture.o/", &o)])
}

/// A hand-written CMake config that derives `var` from its own location,
/// raises it `raises` times, and names `locations` under it.
fn handwritten_config(var: &str, raises: usize, locations: &[&str]) -> String {
    let mut s = format!("get_filename_component({var} \"${{CMAKE_CURRENT_LIST_FILE}}\" PATH)\n");
    for _ in 0..raises {
        s.push_str(&format!("get_filename_component({var} \"${{{var}}}\" PATH)\n"));
    }
    for (i, loc) in locations.iter().enumerate() {
        s.push_str(&format!(
            "add_library(wf_{i} STATIC IMPORTED)\nset_target_properties(wf_{i} PROPERTIES\n  IMPORTED_LOCATION \"{loc}\")\n"
        ));
    }
    s
}

/// An export set in `<P>/lib/cmake/<name>` naming `<P>/<location>`s, with no
/// version file.
fn export_set(root: &Path, name: &str, locations: &[&str]) {
    let dir = format!("{P}/lib/cmake/{name}");
    let mut main = String::from("get_filename_component(_IMPORT_PREFIX \"${CMAKE_CURRENT_LIST_FILE}\" PATH)\n");
    for _ in 0..3 {
        main.push_str("get_filename_component(_IMPORT_PREFIX \"${_IMPORT_PREFIX}\" PATH)\n");
    }
    text(root, &format!("{dir}/{name}Targets.cmake"), &main);
    let release: String = locations
        .iter()
        .enumerate()
        .map(|(i, l)| format!("set_target_properties(wf::t{i} PROPERTIES\n  IMPORTED_LOCATION_RELEASE \"${{_IMPORT_PREFIX}}/{l}\"\n  )\n"))
        .collect();
    text(root, &format!("{dir}/{name}Targets-release.cmake"), &release);
}

fn version_file(root: &Path, name: &str, version: &str) {
    text(root, &format!("{P}/lib/cmake/{name}/{name}ConfigVersion.cmake"), &format!("set(PACKAGE_VERSION \"{version}\")\n"));
}

fn manifest(root: &Path) {
    text(
        root,
        &format!("{P}/share/therock/therock_manifest.json"),
        &format!(
            r#"{{
  "the_rock_commit": "1111111111111111111111111111111111111111",
  "github_job": "waybill-fixture-job",
  "github_run_id": "1",
  "rocm_package_version": "9.9.0a20260101",
  "rocm_version": "9.9.0",
  "submodules": [
    {{"submodule_name": "waybill-fixture-llvm", "submodule_path": "{SUBMODULE}",
     "submodule_url": "https://github.com/waybill-fixture/waybill-fixture-llvm.git",
     "pin_sha": "2222222222222222222222222222222222222222", "patches": []}}
  ],
  "flags": {{}}
}}
"#
        ),
    );
}

// ---------------------------------------------------------------------
// Trees (tasks.md T003)
// ---------------------------------------------------------------------

const BITCODE: [&str; 3] = ["waybill-fixture-a.bc", "waybill-fixture-b.bc", "waybill-fixture-c.bc"];

fn bitcode_files(root: &Path) {
    for (i, f) in BITCODE.iter().enumerate() {
        let mut bc = llvm_bitcode("amdgcn-amd-amdhsa");
        bc.extend_from_slice(format!("waybill-fixture {i}").as_bytes());
        put(root, &format!("{P}/amdgcn/bitcode/{f}"), &bc);
    }
}

fn devlibs_config(root: &Path) {
    let mut locs: Vec<String> = BITCODE.iter().map(|f| format!("${{WF_DEVICE_PREFIX}}/amdgcn/bitcode/{f}")).collect();
    locs.push("${WF_DEVICE_PREFIX}/amdgcn/bitcode/waybill-fixture-missing.bc".to_string());
    locs.push("${OTHER_PREFIX}/amdgcn/bitcode/waybill-fixture-a.bc".to_string());
    let refs: Vec<&str> = locs.iter().map(String::as_str).collect();
    text(
        root,
        &format!("{P}/lib/cmake/WaybillFixtureDev/WaybillFixtureDevConfig.cmake"),
        &handwritten_config("WF_DEVICE_PREFIX", 3, &refs),
    );
}

fn config_versionless_tree(root: &Path) {
    bitcode_files(root);
    devlibs_config(root);
}

fn config_with_version_tree(root: &Path) {
    bitcode_files(root);
    devlibs_config(root);
    version_file(root, "WaybillFixtureDev", "4.5.6");
}

fn config_generated_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-gen.so.1"), "libwaybill-fixture-gen.so.1", &[]);
    text(
        root,
        &format!("{P}/lib/cmake/WaybillFixtureGen/WaybillFixtureGenConfig.cmake"),
        "get_filename_component(PACKAGE_PREFIX_DIR \"${CMAKE_CURRENT_LIST_DIR}/../../../\" ABSOLUTE)\n\
         include(\"${CMAKE_CURRENT_LIST_DIR}/WaybillFixtureGenTargets.cmake\")\n",
    );
}

fn exports_versionless_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-omp.so"), "libwaybill-fixture-omp.so", &[]);
    export_set(root, "waybill-fixture-omp", &["lib/libwaybill-fixture-omp.so"]);
}

fn exports_also_versioned_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-x.so.1"), "libwaybill-fixture-x.so.1", &[]);
    export_set(root, "waybill-fixture-xa", &["lib/libwaybill-fixture-x.so.1"]);
    export_set(root, "waybill-fixture-xb", &["lib/libwaybill-fixture-x.so.1"]);
    version_file(root, "waybill-fixture-xb", "2.0.0");
}

fn two_versionless_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-y.so.1"), "libwaybill-fixture-y.so.1", &[]);
    export_set(root, "waybill-fixture-ya", &["lib/libwaybill-fixture-y.so.1"]);
    export_set(root, "waybill-fixture-yb", &["lib/libwaybill-fixture-y.so.1"]);
}

fn search_pairs_versionless_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-v.so.1"), "libwaybill-fixture-v.so.1", &[]);
    export_set(root, "WaybillFixtureV", &["lib/libwaybill-fixture-v.so.1"]);
    text(
        root,
        "app/CMakeLists.txt",
        "cmake_minimum_required(VERSION 3.20)\nproject(waybill-fixture-app VERSION 1.0)\nfind_package(WaybillFixtureV REQUIRED)\n",
    );
}

fn test_package_versionless_tree(root: &Path) {
    put(
        root,
        &format!("{P}/bin/waybill-fixture-check"),
        &elf_with_dynamic(2, None, &[], &[], &strings("check", &[])),
    );
    export_set(root, "waybill-fixture-q-tests", &["bin/waybill-fixture-check"]);
}

fn rt_path(file: &str) -> String {
    format!("{W}/{SUBMODULE}/rt/{file}")
}

fn static_paths_therock_tree(root: &Path) {
    manifest(root);
    let (a, b) = (rt_path("a.c"), rt_path("b.c"));
    put(root, &format!("{P}/lib/libwaybill-fixture-rt.a"), &static_lib("rt-static", ".rodata.str1.1", &[&a]));
    // Control: the same evidence in a shared library, attributed today.
    lib(root, &format!("{P}/lib/libwaybill-fixture-rt.so"), "libwaybill-fixture-rt.so", &[&b]);
}

fn static_debug_only_tree(root: &Path) {
    manifest(root);
    put(root, &format!("{P}/lib/libwaybill-fixture-dbg.a"), &static_lib("dbg", ".debug_str", &[&rt_path("d.c")]));
}

fn static_headers_only_tree(root: &Path) {
    manifest(root);
    put(root, &format!("{P}/lib/libwaybill-fixture-hdr.a"), &static_lib("hdr", ".rodata.str1.1", &[&rt_path("h.h"), &rt_path("i.hpp")]));
}

fn static_vendored_tree(root: &Path) {
    put(
        root,
        &format!("{P}/lib/libwaybill-fixture-vend.a"),
        &static_lib("vend", ".rodata.str1.1", &["/w/app/third_party/waybill-fixture-zz/src/z.c", "/w/app/src/own.c"]),
    );
}

fn static_thin_tree(root: &Path) {
    put(root, &format!("{P}/lib/libwaybill-fixture-thin.a"), b"!<thin>\n");
}

fn traps_tree(root: &Path) {
    manifest(root);
    let stamp = "AMD clang version 23.0.0git (https://github.com/waybill-fixture/waybill-fixture-llvm.git 2222222222222222222222222222222222222222+PATCHED)";
    lib(root, &format!("{P}/lib/libwaybill-fixture-stamped.so.1"), "libwaybill-fixture-stamped.so.1", &[stamp]);
    lib(root, &format!("{P}/lib/libwaybill-fixture-omp5.so"), "libwaybill-fixture-omp5.so", &["@(#) LLVM OMP version: 5.0.20140926"]);
    lib(
        root,
        &format!("{P}/lib/clang/23/lib/linux/libclang_rt.waybill-fixture-x86_64.so"),
        "libclang_rt.waybill-fixture-x86_64.so",
        &[],
    );
}

/// Research R1 guard: a version file the reader does not recognise.
fn guard_version_file_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-g1.so.1"), "libwaybill-fixture-g1.so.1", &[]);
    export_set(root, "WaybillFixtureG1", &["lib/libwaybill-fixture-g1.so.1"]);
    text(
        root,
        &format!("{P}/lib/cmake/WaybillFixtureG1/WaybillFixtureG1Config-version.cmake"),
        "set(PACKAGE_VERSION \"0.1.0\")\n",
    );
}

/// Research R1 guard: a versioned record of the same name under another
/// prefix. (Under the same prefix spec 1532's lookup already attaches to it:
/// measured at the base.)
fn guard_named_by_pkgconfig_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-g2.so.1"), "libwaybill-fixture-g2.so.1", &[]);
    export_set(root, "waybill-fixture-g2", &["lib/libwaybill-fixture-g2.so.1"]);
    text(root, "opt/waybill-fixture-other/lib/pkgconfig/waybill-fixture-g2.pc", "Version: 0.80.0\n");
}

/// None of the shapes: an ELF library and the versioned record that lists it.
fn control_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-k.so.1"), "libwaybill-fixture-k.so.1", &[]);
    export_set(root, "waybill-fixture-k", &["lib/libwaybill-fixture-k.so.1"]);
    version_file(root, "waybill-fixture-k", "1.2.3");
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/llvm_runtime_ownership")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_LLVM_RUNTIME_OWNERSHIP").is_some()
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
    s1710_config_versionless_tree => "config_versionless", config_versionless_tree;
    s1710_config_with_version_tree => "config_with_version", config_with_version_tree;
    s1710_config_generated_tree => "config_generated", config_generated_tree;
    s1710_exports_versionless_tree => "exports_versionless", exports_versionless_tree;
    s1710_exports_also_versioned_tree => "exports_also_versioned", exports_also_versioned_tree;
    s1710_two_versionless_tree => "two_versionless", two_versionless_tree;
    s1710_search_pairs_versionless_tree => "search_pairs_versionless", search_pairs_versionless_tree;
    s1710_test_package_versionless_tree => "test_package_versionless", test_package_versionless_tree;
    s1710_static_paths_therock_tree => "static_paths_therock", static_paths_therock_tree;
    s1710_static_debug_only_tree => "static_debug_only", static_debug_only_tree;
    s1710_static_headers_only_tree => "static_headers_only", static_headers_only_tree;
    s1710_static_vendored_tree => "static_vendored", static_vendored_tree;
    s1710_static_thin_tree => "static_thin", static_thin_tree;
    s1710_guard_version_file_tree => "guard_version_file", guard_version_file_tree;
    s1710_guard_named_by_pkgconfig_tree => "guard_named_by_pkgconfig", guard_named_by_pkgconfig_tree;
    s1710_traps_tree => "traps", traps_tree;
    s1710_control_tree_is_unchanged => "control", control_tree;
}
