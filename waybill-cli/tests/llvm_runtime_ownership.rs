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

use crate::common;
use crate::corpus_harness_195;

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
    compare_run(name, &run);
    run
}

/// `compare`'s comparisons, of a scan already run (spec 2022).
fn compare_run(name: &str, run: &Run) {
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    // Spec 2022 D2: one scan; the saved baseline is the repeat check.
    let docs = documents(run);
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

/// `baseline!` for a tree a shared test scans: each entry is a check of
/// that scan, and `SHARED_TREES` names each entry's builder.
macro_rules! baseline_checks {
    ($($test:ident => $name:literal, $build:ident;)*) => {
        $(
            fn $test(t: &Trees) {
                compare_run($name, t.run($name));
            }
        )*
        const SHARED_TREES: &[(&str, fn(&Path))] = &[$(($name, $build)),*];
    };
}

/// Trees built and scanned once each, by baseline name (spec 2022): a
/// tree's baseline and every check that reads it share its one scan.
struct Trees(Vec<(&'static str, tempfile::TempDir, PathBuf, Run)>);

impl Trees {
    fn scan(names: &[&'static str]) -> Self {
        Trees(
            names
                .iter()
                .map(|&name| {
                    let build = SHARED_TREES.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no tree {name}")).1;
                    let (dir, root) = tree(build);
                    let run = scan(&root);
                    (name, dir, root, run)
                })
                .collect(),
        )
    }

    fn get(&self, name: &str) -> (&Path, &Run) {
        let (_, _, root, run) = self.0.iter().find(|(n, ..)| *n == name).unwrap_or_else(|| panic!("no shared scan of {name}"));
        (root, run)
    }

    fn run(&self, name: &str) -> &Run {
        self.get(name).1
    }
}

baseline! {
    s1710_config_generated_tree => "config_generated", config_generated_tree;
    s1710_static_thin_tree => "static_thin", static_thin_tree;
    s1710_control_tree_is_unchanged => "control", control_tree;
}

// Spec 2022: the baselines of the trees the checks below read too. Each is
// a check of the one scan its tree's shared test runs.
baseline_checks! {
    s1710_config_versionless_tree => "config_versionless", config_versionless_tree;
    s1710_config_with_version_tree => "config_with_version", config_with_version_tree;
    s1710_exports_versionless_tree => "exports_versionless", exports_versionless_tree;
    s1710_exports_also_versioned_tree => "exports_also_versioned", exports_also_versioned_tree;
    s1710_two_versionless_tree => "two_versionless", two_versionless_tree;
    s1710_search_pairs_versionless_tree => "search_pairs_versionless", search_pairs_versionless_tree;
    s1710_test_package_versionless_tree => "test_package_versionless", test_package_versionless_tree;
    s1710_static_paths_therock_tree => "static_paths_therock", static_paths_therock_tree;
    s1710_static_debug_only_tree => "static_debug_only", static_debug_only_tree;
    s1710_static_headers_only_tree => "static_headers_only", static_headers_only_tree;
    s1710_static_vendored_tree => "static_vendored", static_vendored_tree;
    s1710_guard_version_file_tree => "guard_version_file", guard_version_file_tree;
    s1710_guard_named_by_pkgconfig_tree => "guard_named_by_pkgconfig", guard_named_by_pkgconfig_tree;
    s1710_traps_tree => "traps", traps_tree;
}

// ---------------------------------------------------------------------
// Views of the three documents (copied from tests/shipped_binaries_complete.rs)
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

fn spdx3_packages(spdx3: &Value) -> impl Iterator<Item = &Value> {
    spdx3["@graph"].as_array().into_iter().flatten().filter(|e| e["type"] == "software_Package")
}

/// Dependency edges between named components, per format, the document
/// root left out.
fn edges(run: &Run) -> [std::collections::BTreeSet<(String, String)>; 3] {
    use std::collections::{BTreeSet, HashMap};
    let root = "waybill-fixture-root";
    let keep = |a: &str, b: &str| a != root && b != root;
    // The document's root component is in `metadata.component`, outside
    // `components[]`: a main module can be it.
    let names: HashMap<&str, &str> = cdx_components(&run.cdx)
        .into_iter()
        .chain(std::iter::once(&run.cdx["metadata"]["component"]))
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

/// The package named `purl` (no version) in each format: whether it is
/// present and has no version.
fn versionless_in_all_formats(run: &Run, purl: &str) -> bool {
    let cdx = cdx_components(&run.cdx).into_iter().any(|c| c["purl"] == purl && c.get("version").is_none());
    let name = purl.trim_start_matches("pkg:generic/");
    // SPDX 2.3 states an unknown version as NOASSERTION.
    let spdx = run.spdx["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|p| p["name"] == name && p.get("versionInfo").is_none_or(|v| v == "NOASSERTION"));
    let spdx3 = spdx3_packages(&run.spdx3).any(|p| p["name"] == name && p.get("software_packageVersion").is_none());
    cdx && spdx && spdx3
}

fn count_purl(run: &Run, purl: &str) -> usize {
    cdx_components(&run.cdx).into_iter().filter(|c| c["purl"] == purl).count()
}

fn coverage(run: &Run) -> Value {
    let v = run.cdx["metadata"]["properties"]
        .as_array()
        .and_then(|a| a.iter().find(|p| p["name"] == "waybill:installed-library-coverage"))
        .and_then(|p| p["value"].as_str())
        .unwrap_or("null");
    serde_json::from_str(v).unwrap()
}

fn edge(from: &str, to: &str) -> (String, String) {
    (from.to_string(), to.to_string())
}

/// Spec 1714: `(container, contained)` by name in each format: CycloneDX
/// nesting, SPDX 2.3 `CONTAINS`, SPDX 3 `contains`.
fn containment(run: &Run) -> [std::collections::BTreeSet<(String, String)>; 3] {
    use std::collections::{BTreeSet, HashMap};
    fn nest(cs: &Value, parent: Option<&str>, out: &mut BTreeSet<(String, String)>) {
        for c in cs.as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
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
    let names3: HashMap<&str, &str> =
        spdx3_packages(&run.spdx3).filter_map(|p| Some((p["spdxId"].as_str()?, p["name"].as_str()?))).collect();
    let mut spdx3 = BTreeSet::new();
    for r in run.spdx3["@graph"].as_array().into_iter().flatten() {
        if r["type"] != "Relationship" || r["relationshipType"] != "contains" {
            continue;
        }
        let Some(from) = names3.get(r["from"].as_str().unwrap_or("")) else { continue };
        for t in r["to"].as_array().into_iter().flatten() {
            if let Some(to) = t.as_str().and_then(|t| names3.get(t)) {
                spdx3.insert((from.to_string(), to.to_string()));
            }
        }
    }
    [cdx, spdx, spdx3]
}

/// Spec 1714 (FR-018): each `(owner, file)` is containment in every format,
/// and the file no longer has spec 1705's `dependsOn` edge to the owner.
fn every_format_contains(run: &Run, want: &[(String, String)]) {
    for (i, (c, e)) in containment(run).iter().zip(edges(run).iter()).enumerate() {
        for (owner, file) in want {
            assert!(c.contains(&(owner.clone(), file.clone())), "format {i}: {owner} does not contain {file}: {c:?}");
            assert!(!e.contains(&(file.clone(), owner.clone())), "format {i}: {file} -> {owner} edge remains");
        }
    }
}

fn every_format_has(run: &Run, want: &[(String, String)]) {
    for (i, e) in edges(run).iter().enumerate() {
        for w in want {
            assert!(e.contains(w), "format {i} lacks {w:?}: {e:?}");
        }
    }
}

// ---------------------------------------------------------------------
// US1 (T010): device-library bitcode has an owner
// ---------------------------------------------------------------------

fn s1710_us1_a_handwritten_config_makes_a_versionless_package_that_contains_its_files(t: &Trees) {
    let run = t.run("config_versionless");
    let purl = "pkg:generic/waybillfixturedev";
    assert!(versionless_in_all_formats(run, purl));
    let c = cdx_components(&run.cdx).into_iter().find(|c| c["purl"] == purl).unwrap();
    assert_eq!(cdx_prop(c, "waybill:version-absence"), Some("not-declared"));
    assert_eq!(cdx_prop(c, "waybill:source-mechanism"), Some("cmake-package-config"));
    let want: Vec<_> = BITCODE.iter().map(|f| edge("waybillfixturedev", f)).collect();
    every_format_contains(run, &want);
    let pc = &coverage(run)["package-config"];
    assert_eq!((pc["versionless"].as_u64(), pc["not-shipped"].as_u64(), pc["unresolved-location"].as_u64()), (Some(3), Some(1), Some(1)), "{pc}");
}

fn s1710_us1_a_version_record_beside_the_config_owns_its_files(t: &Trees) {
    let run = t.run("config_with_version");
    assert_eq!(count_purl(run, "pkg:generic/waybillfixturedev"), 0, "no versionless package");
    let want: Vec<_> = BITCODE.iter().map(|f| edge("waybillfixturedev", f)).collect();
    every_format_contains(run, &want);
    assert_eq!(count_purl(run, "pkg:generic/waybillfixturedev@4.5.6"), 1);
}

fn s1710_us1_an_export_set_with_no_version_makes_a_versionless_package(t: &Trees) {
    let run = t.run("exports_versionless");
    assert!(versionless_in_all_formats(run, "pkg:generic/waybill-fixture-omp"));
    every_format_contains(run, &[edge("waybill-fixture-omp", "libwaybill-fixture-omp.so")]);
}

fn s1710_us1_a_versioned_owner_wins_and_no_orphan_versionless_package_is_made(t: &Trees) {
    let run = t.run("exports_also_versioned");
    assert_eq!(count_purl(run, "pkg:generic/waybill-fixture-xa"), 0);
    for (i, c) in containment(run).iter().enumerate() {
        let owners: Vec<_> = c.iter().filter(|(_, b)| b == "libwaybill-fixture-x.so.1").collect();
        assert_eq!(owners, [&edge("waybill-fixture-xb", "libwaybill-fixture-x.so.1")], "format {i}");
    }
    every_format_contains(run, &[edge("waybill-fixture-xb", "libwaybill-fixture-x.so.1")]);
}

fn s1710_us1_two_versionless_owners_give_no_edge(t: &Trees) {
    let run = t.run("two_versionless");
    for (i, e) in edges(run).iter().enumerate() {
        assert!(!e.iter().any(|(a, _)| a == "libwaybill-fixture-y.so.1"), "format {i}: {e:?}");
    }
    for (i, c) in containment(run).iter().enumerate() {
        assert!(!c.iter().any(|(_, b)| b == "libwaybill-fixture-y.so.1"), "format {i}: not contained either: {c:?}");
    }
    assert_eq!(coverage(run)["file-package-containment"]["ambiguous"], 1);
}

fn s1710_us1_an_in_tree_search_meets_the_versionless_package(t: &Trees) {
    let run = t.run("search_pairs_versionless");
    assert_eq!(count_purl(run, "pkg:generic/waybillfixturev"), 1, "one component");
    every_format_has(
        run,
        &[edge("waybill-fixture-app", "waybillfixturev")],
    );
    every_format_contains(run, &[edge("waybillfixturev", "libwaybill-fixture-v.so.1")]);
}

fn s1710_us1_a_versionless_test_package_and_its_files_are_test_scoped(t: &Trees) {
    let run = t.run("test_package_versionless");
    for name in ["waybill-fixture-check", "waybill-fixture-q-tests"] {
        let c = cdx_components(&run.cdx).into_iter().find(|c| c["name"] == name).unwrap();
        assert_eq!(c["scope"], "excluded", "{name}");
    }
}

fn s1710_us1_the_guards_make_no_versionless_package(t: &Trees) {
    let run = t.run("guard_named_by_pkgconfig");
    assert_eq!(count_purl(run, "pkg:generic/waybill-fixture-g2"), 0);
    assert_eq!(coverage(run)["exported-targets"]["named-by-versioned-record"], 1);
    // Spec 1711 (#1919): `WaybillFixtureG1Config-version.cmake` is one of
    // CMake's four version-file names, so it is now read: the export set
    // attaches to its record and no versionless package is made. The
    // version-file guard is tested by spec 1711's `guard_empty_version` tree.
    let run = t.run("guard_version_file");
    assert_eq!(count_purl(run, "pkg:generic/waybillfixtureg1"), 0);
    assert_eq!(count_purl(run, "pkg:generic/waybillfixtureg1@0.1.0"), 1);
    assert_eq!(coverage(run)["exported-targets"]["attached"], 1);
    assert!(coverage(run)["exported-targets"].get("version-file-present").is_none());
}

// ---------------------------------------------------------------------
// US2 (T014): static runtimes attributed by their paths
// ---------------------------------------------------------------------

/// A per-component annotation's value in each format: CycloneDX's property,
/// and the envelope's `value` in both SPDX formats.
fn annotation(run: &Run, name: &str, key: &str) -> [Option<Value>; 3] {
    let cdx = cdx_components(&run.cdx)
        .into_iter()
        .find(|c| c["name"] == name)
        .and_then(|c| cdx_prop(c, key))
        .map(|v| serde_json::from_str(v).unwrap_or_else(|_| Value::String(v.to_string())));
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

/// The file names the submodule component lists, per format.
fn listed_by_submodule(run: &Run) -> [Vec<String>; 3] {
    annotation(run, "waybill-fixture-llvm", "waybill:embedded-path-binaries").map(|v| {
        let mut names: Vec<String> = v
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|e| e["path"].as_str().map(|p| p.rsplit('/').next().unwrap_or(p).to_string()))
            .collect();
        names.sort();
        names
    })
}

fn s1710_us2_a_static_library_is_attributed_as_its_shared_counterpart_is(t: &Trees) {
    let run = t.run("static_paths_therock");
    let want = ["libwaybill-fixture-rt.a".to_string(), "libwaybill-fixture-rt.so".to_string()];
    for (i, got) in listed_by_submodule(run).iter().enumerate() {
        assert_eq!(got, &want, "format {i}");
    }
}

fn s1710_us2_debug_sections_and_header_paths_do_not_attribute(t: &Trees) {
    for name in ["static_debug_only", "static_headers_only"] {
        let run = t.run(name);
        for (i, got) in listed_by_submodule(run).iter().enumerate() {
            assert!(got.is_empty(), "format {i}: {got:?}");
        }
    }
}

fn s1710_us2_vendored_code_in_a_static_library_is_a_nested_bundled_tree(t: &Trees) {
    let run = t.run("static_vendored");
    let lib = cdx_components(&run.cdx).into_iter().find(|c| c["name"] == "libwaybill-fixture-vend.a").unwrap();
    let nested: Vec<&str> = lib["components"].as_array().into_iter().flatten().filter_map(|c| c["name"].as_str()).collect();
    assert_eq!(nested, ["waybill-fixture-zz"]);
    assert!(run.spdx["packages"].as_array().unwrap().iter().any(|p| p["name"] == "waybill-fixture-zz"));
    assert!(spdx3_packages(&run.spdx3).any(|p| p["name"] == "waybill-fixture-zz"));
}

fn s1710_us2_no_archive_member_is_ever_a_component(t: &Trees) {
    for name in ["static_paths_therock", "static_vendored", "static_debug_only"] {
        let run = t.run(name);
        let all = format!("{}{}{}", run.cdx, run.spdx, run.spdx3);
        assert!(!all.contains("waybill-fixture.o"), "a member appears in a document");
    }
}

// ---------------------------------------------------------------------
// US3 (T015): no evidence, no owner
// ---------------------------------------------------------------------

fn s1710_us3_the_stamp_the_interface_version_and_a_directory_attribute_nothing(t: &Trees) {
    let run = t.run("traps");
    for (i, got) in listed_by_submodule(run).iter().enumerate() {
        assert!(got.is_empty(), "format {i}: {got:?}");
    }
    for (i, e) in edges(run).iter().enumerate() {
        for lib in ["libwaybill-fixture-stamped.so.1", "libwaybill-fixture-omp5.so", "libclang_rt.waybill-fixture-x86_64.so"] {
            assert!(!e.iter().any(|(a, _)| a == lib), "format {i}: {lib} has an edge: {e:?}");
        }
    }
}

// ---------------------------------------------------------------------
// Shared scans (spec 2022)
// ---------------------------------------------------------------------

/// Spec 2022: `config_versionless`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn config_versionless_passes_every_check() {
    let t = Trees::scan(&["config_versionless"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_config_versionless_tree", s1710_config_versionless_tree),
            ("s1710_us1_a_handwritten_config_makes_a_versionless_package_that_contains_its_files", s1710_us1_a_handwritten_config_makes_a_versionless_package_that_contains_its_files),
        ],
    );
}

/// Spec 2022: `config_with_version`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn config_with_version_passes_every_check() {
    let t = Trees::scan(&["config_with_version"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_config_with_version_tree", s1710_config_with_version_tree),
            ("s1710_us1_a_version_record_beside_the_config_owns_its_files", s1710_us1_a_version_record_beside_the_config_owns_its_files),
        ],
    );
}

/// Spec 2022: `exports_versionless`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn exports_versionless_passes_every_check() {
    let t = Trees::scan(&["exports_versionless"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_exports_versionless_tree", s1710_exports_versionless_tree),
            ("s1710_us1_an_export_set_with_no_version_makes_a_versionless_package", s1710_us1_an_export_set_with_no_version_makes_a_versionless_package),
        ],
    );
}

/// Spec 2022: `exports_also_versioned`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn exports_also_versioned_passes_every_check() {
    let t = Trees::scan(&["exports_also_versioned"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_exports_also_versioned_tree", s1710_exports_also_versioned_tree),
            ("s1710_us1_a_versioned_owner_wins_and_no_orphan_versionless_package_is_made", s1710_us1_a_versioned_owner_wins_and_no_orphan_versionless_package_is_made),
        ],
    );
}

/// Spec 2022: `two_versionless`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn two_versionless_passes_every_check() {
    let t = Trees::scan(&["two_versionless"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_two_versionless_tree", s1710_two_versionless_tree),
            ("s1710_us1_two_versionless_owners_give_no_edge", s1710_us1_two_versionless_owners_give_no_edge),
        ],
    );
}

/// Spec 2022: `search_pairs_versionless`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn search_pairs_versionless_passes_every_check() {
    let t = Trees::scan(&["search_pairs_versionless"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_search_pairs_versionless_tree", s1710_search_pairs_versionless_tree),
            ("s1710_us1_an_in_tree_search_meets_the_versionless_package", s1710_us1_an_in_tree_search_meets_the_versionless_package),
        ],
    );
}

/// Spec 2022: `test_package_versionless`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn test_package_versionless_passes_every_check() {
    let t = Trees::scan(&["test_package_versionless"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_test_package_versionless_tree", s1710_test_package_versionless_tree),
            ("s1710_us1_a_versionless_test_package_and_its_files_are_test_scoped", s1710_us1_a_versionless_test_package_and_its_files_are_test_scoped),
        ],
    );
}

/// Spec 2022: `traps`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn traps_passes_every_check() {
    let t = Trees::scan(&["traps"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_traps_tree", s1710_traps_tree),
            ("s1710_us3_the_stamp_the_interface_version_and_a_directory_attribute_nothing", s1710_us3_the_stamp_the_interface_version_and_a_directory_attribute_nothing),
        ],
    );
}

/// Spec 2022: the baselines of these trees and the checks that read them,
/// each formerly its own test building and scanning a tree, run against one
/// scan of each; a failure names every check that failed.
#[test]
fn guard_trees_pass_every_check() {
    let t = Trees::scan(&["guard_named_by_pkgconfig", "guard_version_file"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_guard_named_by_pkgconfig_tree", s1710_guard_named_by_pkgconfig_tree),
            ("s1710_guard_version_file_tree", s1710_guard_version_file_tree),
            ("s1710_us1_the_guards_make_no_versionless_package", s1710_us1_the_guards_make_no_versionless_package),
        ],
    );
}

/// Spec 2022: the baselines of these trees and the checks that read them,
/// each formerly its own test building and scanning a tree, run against one
/// scan of each; a failure names every check that failed.
#[test]
fn static_trees_pass_every_check() {
    let t = Trees::scan(&["static_paths_therock", "static_debug_only", "static_headers_only", "static_vendored"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1710_static_paths_therock_tree", s1710_static_paths_therock_tree),
            ("s1710_static_debug_only_tree", s1710_static_debug_only_tree),
            ("s1710_static_headers_only_tree", s1710_static_headers_only_tree),
            ("s1710_static_vendored_tree", s1710_static_vendored_tree),
            ("s1710_us2_a_static_library_is_attributed_as_its_shared_counterpart_is", s1710_us2_a_static_library_is_attributed_as_its_shared_counterpart_is),
            ("s1710_us2_debug_sections_and_header_paths_do_not_attribute", s1710_us2_debug_sections_and_header_paths_do_not_attribute),
            ("s1710_us2_vendored_code_in_a_static_library_is_a_nested_bundled_tree", s1710_us2_vendored_code_in_a_static_library_is_a_nested_bundled_tree),
            ("s1710_us2_no_archive_member_is_ever_a_component", s1710_us2_no_archive_member_is_ever_a_component),
        ],
    );
}
