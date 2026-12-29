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

use crate::common;
use crate::corpus_harness_195;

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
    compare_run(name, &run);
    run
}

/// `compare`'s comparison of one run with `name`'s files.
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

fn s1705_exported_targets_tree(runs: &Runs) {
    compare_run("exported", &runs["exported"]);
}

fn s1705_sysdeps_tree(runs: &Runs) {
    compare_run("sysdeps", &runs["sysdeps"]);
}

fn s1705_nested_tree(runs: &Runs) {
    compare_run("nested", &runs["nested"]);
}

fn s1705_therock_tree(runs: &Runs) {
    compare_run("therock", &runs["therock"]);
}

fn s1705_bundled_tree(runs: &Runs) {
    compare_run("bundled", &runs["bundled"]);
}

/// The baselines above' runs, by baseline name: each tree is scanned once by
/// `the_shared_scans_pass_every_check`, and both its baseline and the checks
/// below that read that scan run against it.
type Runs = std::collections::BTreeMap<&'static str, Run>;

const SHARED: [NamedTree; 5] = [
    ("exported", exported_tree),
    ("sysdeps", sysdeps_tree),
    ("nested", nested_tree),
    ("therock", therock_tree),
    ("bundled", bundled_tree),
];

/// Spec 2022: the baselines above and the checks below, each formerly its own
/// test scanning the tree it reads, run against one scan of each tree; a
/// failure names every check that failed.
#[test]
fn the_shared_scans_pass_every_check() {
    let runs: Runs = SHARED
        .iter()
        .map(|(name, build)| {
            let (_dir, root) = tree(build);
            (*name, scan(&root, &[]))
        })
        .collect();
    common::checks::run(
        &runs,
        &[
            ("s1705_exported_targets_tree", s1705_exported_targets_tree),
            ("s1705_sysdeps_tree", s1705_sysdeps_tree),
            ("s1705_nested_tree", s1705_nested_tree),
            ("s1705_therock_tree", s1705_therock_tree),
            ("s1705_bundled_tree", s1705_bundled_tree),
            ("s1705_us3_a_linked_file_reaches_its_packages", s1705_us3_a_linked_file_reaches_its_packages),
            ("s1705_us2_renamed_libraries_reach_their_records", s1705_us2_renamed_libraries_reach_their_records),
            ("s1705_us1_therock_submodules_have_pinned_identities", s1705_us1_therock_submodules_have_pinned_identities),
            ("s1705_us5_a_tree_also_shipped_in_a_product_library_keeps_no_scope", s1705_us5_a_tree_also_shipped_in_a_product_library_keeps_no_scope),
            ("s1705_us4_a_bundled_tree_joins_only_on_evidence", s1705_us4_a_bundled_tree_joins_only_on_evidence),
        ],
    );
}

/// SC-006: unchanged by this spec, byte for byte.
#[test]
fn s1705_control_tree_is_unchanged() {
    compare("control", control_tree, &[]);
}

/// A tree and the function that builds it.
type NamedTree = (&'static str, fn(&Path));

/// Writes every tree under `$WAYBILL_1705_TREES` for checking the fixture
/// repository's census script against them (`--run-ignored only`).
#[test]
#[ignore]
fn s1705_write_trees() {
    let Some(dir) = std::env::var_os("WAYBILL_1705_TREES") else { return };
    let dir = PathBuf::from(dir);
    let trees: [NamedTree; 6] = [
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

// ---------------------------------------------------------------------
// Assertions
// ---------------------------------------------------------------------

/// (from name, to name) dependency edges of one document.
type EdgeSet = std::collections::BTreeSet<(String, String)>;

/// Every dependency edge, in each format.
fn edges(run: &Run) -> [EdgeSet; 3] {
    use std::collections::{BTreeMap, BTreeSet};
    let mut cdx_names: BTreeMap<String, String> = BTreeMap::new();
    fn walk(cs: &Value, out: &mut BTreeMap<String, String>) {
        for c in cs.as_array().into_iter().flatten() {
            out.insert(c["bom-ref"].as_str().unwrap_or_default().to_string(), c["name"].as_str().unwrap_or_default().to_string());
            walk(&c["components"], out);
        }
    }
    walk(&run.cdx["components"], &mut cdx_names);
    let mut cdx: BTreeSet<(String, String)> = BTreeSet::new();
    for d in run.cdx["dependencies"].as_array().unwrap() {
        let Some(from) = cdx_names.get(d["ref"].as_str().unwrap()) else { continue };
        for t in d["dependsOn"].as_array().into_iter().flatten() {
            if let Some(to) = t.as_str().and_then(|t| cdx_names.get(t)) {
                cdx.insert((from.clone(), to.clone()));
            }
        }
    }
    let spdx_names: BTreeMap<&str, &str> = run.spdx["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["SPDXID"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();
    let spdx: BTreeSet<(String, String)> = run.spdx["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["relationshipType"] == "DEPENDS_ON")
        .filter_map(|r| {
            Some((
                spdx_names.get(r["spdxElementId"].as_str()?)?.to_string(),
                spdx_names.get(r["relatedSpdxElement"].as_str()?)?.to_string(),
            ))
        })
        .collect();
    let graph = run.spdx3["@graph"].as_array().unwrap();
    let names3: BTreeMap<&str, &str> = graph
        .iter()
        .filter(|e| e["type"] == "software_Package")
        .map(|e| (e["spdxId"].as_str().unwrap(), e["name"].as_str().unwrap()))
        .collect();
    let mut spdx3: BTreeSet<(String, String)> = BTreeSet::new();
    for e in graph.iter().filter(|e| e["type"] == "Relationship" && e["relationshipType"] == "dependsOn") {
        let Some(from) = names3.get(e["from"].as_str().unwrap_or_default()) else { continue };
        for t in e["to"].as_array().into_iter().flatten() {
            if let Some(to) = t.as_str().and_then(|t| names3.get(t)) {
                spdx3.insert((from.to_string(), to.to_string()));
            }
        }
    }
    [cdx, spdx, spdx3]
}

/// Spec 1714: (container name, contained name) in each format: CycloneDX
/// nesting, SPDX 2.3 `CONTAINS`, SPDX 3 `contains`.
fn containment(run: &Run) -> [EdgeSet; 3] {
    use std::collections::{BTreeMap, BTreeSet};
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
    let spdx_names: BTreeMap<&str, &str> = run.spdx["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["SPDXID"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();
    let spdx = run.spdx["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["relationshipType"] == "CONTAINS")
        .filter_map(|r| {
            Some((
                spdx_names.get(r["spdxElementId"].as_str()?)?.to_string(),
                spdx_names.get(r["relatedSpdxElement"].as_str()?)?.to_string(),
            ))
        })
        .collect();
    let graph = run.spdx3["@graph"].as_array().unwrap();
    let names3: BTreeMap<&str, &str> = graph
        .iter()
        .filter(|e| e["type"] == "software_Package")
        .map(|e| (e["spdxId"].as_str().unwrap(), e["name"].as_str().unwrap()))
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

/// Spec 1714 (FR-018): `owner` contains `file` in all three formats (they
/// must agree), and the file has no `dependsOn` edge to it.
fn contains(run: &Run, owner: &str, file: &str) -> bool {
    let all = containment(run);
    let found: Vec<bool> = all.iter().map(|c| c.contains(&(owner.to_string(), file.to_string()))).collect();
    assert!(found.iter().all(|f| *f == found[0]), "{owner} contains {file}: the formats disagree: {found:?}");
    assert!(!has_edge(run, file, owner), "{file} -> {owner}: spec 1705's edge remains");
    found[0]
}

fn has_edge(run: &Run, from: &str, to: &str) -> bool {
    let all = edges(run);
    let found: Vec<bool> = all.iter().map(|e| e.contains(&(from.to_string(), to.to_string()))).collect();
    assert!(found.iter().all(|f| *f == found[0]), "{from} -> {to}: the formats disagree: {found:?}");
    found[0]
}

fn c225(run: &Run) -> Value {
    let v = run.cdx["metadata"]["properties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "waybill:installed-library-coverage")
        .unwrap()["value"]
        .as_str()
        .unwrap()
        .to_string();
    serde_json::from_str(&v).unwrap()
}

/// US3 (#1894): a binary reaches the versioned packages its linked file
/// belongs to, through the file, in all three formats; the binary -> file
/// edge stays. Since spec 1714 the packages contain the file (FR-018).
fn s1705_us3_a_linked_file_reaches_its_packages(runs: &Runs) {
    let run = &runs["exported"];
    let file = "libwaybill-fixture-impl.so.2.4.0";
    assert!(has_edge(run, "waybill-fixture-tool", file));
    assert!(contains(run, "waybill-fixture-core", file));
    assert!(contains(run, "waybill-fixture-core-lang", file));
    // Two packages stating different versions: neither contains the file.
    for p in ["waybill-fixture-left", "waybill-fixture-right"] {
        assert!(!contains(run, p, "libwaybill-fixture-both.so.1"), "{p}");
    }
    assert!(has_edge(run, "waybill-fixture-both-tool", "libwaybill-fixture-both.so.1"));
    assert_eq!(c225(run)["file-package-containment"], serde_json::json!({"added": 1, "ambiguous": 1}));
}

/// US2 through US3: a renamed library reaches the upstream package that
/// names it, by its exported target or by pkg-config through its link name.
fn s1705_us2_renamed_libraries_reach_their_records(runs: &Runs) {
    let run = &runs["sysdeps"];
    assert!(contains(run, "waybill-fixture-z", "librocm_sysdeps_waybill-fixture-z.so.1.3.1"));
    assert!(contains(run, "waybill-fixture-x", "librocm_sysdeps_waybill-fixture-x.so.1"));
    assert!(has_edge(run, "waybill-fixture-app", "librocm_sysdeps_waybill-fixture-z.so.1.3.1"));
}

fn cdx_component<'a>(run: &'a Run, purl_prefix: &str) -> Vec<&'a Value> {
    fn walk<'a>(cs: &'a Value, out: &mut Vec<&'a Value>) {
        for c in cs.as_array().into_iter().flatten() {
            out.push(c);
            walk(&c["components"], out);
        }
    }
    let mut all = Vec::new();
    walk(&run.cdx["components"], &mut all);
    all.into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(purl_prefix))).collect()
}

fn property<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn cdx_vcs(c: &Value) -> Vec<String> {
    c["externalReferences"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["type"] == "vcs")
        .map(|r| r["url"].as_str().unwrap().to_string())
        .collect()
}

/// US1 (#1541), FR-007's three cases and FR-008, in all three formats.
fn s1705_us1_therock_submodules_have_pinned_identities(runs: &Runs) {
    let run = &runs["therock"];
    let base_pin = "git+https://github.com/waybill-fixture/waybill-fixture-base.git@2222222222222222222222222222222222222222";
    let libs_pin = "git+https://github.com/waybill-fixture/waybill-fixture-libs@3333333333333333333333333333333333333333";

    // One record: the submodule is that record, which keeps its version.
    assert!(cdx_component(run, "pkg:github/waybill-fixture/waybill-fixture-base").is_empty(), "merged into its record");
    let base = cdx_component(run, "pkg:generic/waybill-fixture-base@1.0.0");
    assert_eq!(base.len(), 1);
    assert_eq!(cdx_vcs(base[0]), [base_pin]);
    assert!(property(base[0], "waybill:therock-submodule").unwrap().contains("\"path\":\"base/waybill-fixture-base\""));

    // A monorepo: its own component; each record gains it as source; the
    // binary no record lists is attributed to it.
    let libs = cdx_component(run, "pkg:github/waybill-fixture/waybill-fixture-libs@3333333333333333333333333333333333333333");
    assert_eq!(libs.len(), 1);
    for r in ["pkg:generic/waybill-fixture-alpha@3.1.0", "pkg:generic/waybill-fixture-beta@4.0.0"] {
        assert_eq!(cdx_vcs(cdx_component(run, r)[0]), [libs_pin], "{r}");
    }
    let c227: Value = serde_json::from_str(property(libs[0], "waybill:embedded-path-binaries").unwrap()).unwrap();
    assert_eq!(c227, serde_json::json!([{"path": "opt/sdk/bin/waybill-fixture-runner"}]));
    assert_eq!(c225(run)["embedded-paths"]["submodule"], 1);
    assert_eq!(c225(run)["embedded-paths"]["no-versioned-match"], 1, "the lookalike path matches nothing");

    // TheRock itself, at its commit, carrying the release; the release is
    // nobody's version.
    let rock = cdx_component(run, "pkg:github/rocm/therock@1111111111111111111111111111111111111111");
    assert_eq!(rock.len(), 1);
    let release: Value = serde_json::from_str(property(rock[0], "waybill:therock-release").unwrap()).unwrap();
    assert_eq!(release["rocm_package_version"], "9.9.0a20260101");
    assert!(has_edge(run, "therock", "waybill-fixture-base"));
    assert!(has_edge(run, "therock", "waybill-fixture-libs"));
    for doc in [&run.cdx, &run.spdx, &run.spdx3] {
        let text = doc.to_string();
        for v in ["\"version\":\"9.9.0a20260101\"", "\"versionInfo\":\"9.9.0a20260101\"", "\"software_packageVersion\":\"9.9.0a20260101\""] {
            assert!(!text.contains(v), "the release is a version: {v}");
        }
    }

    // The source in SPDX 2.3 and 3, natively.
    let spdx_base = run.spdx["packages"].as_array().unwrap().iter().find(|p| p["name"] == "waybill-fixture-base").unwrap();
    assert!(spdx_base["externalRefs"].as_array().unwrap().iter().any(|r| r["referenceType"] == "vcs" && r["referenceLocator"] == base_pin));
    let spdx3_base = run.spdx3["@graph"].as_array().unwrap().iter().find(|e| e["name"] == "waybill-fixture-base" && e["type"] == "software_Package").unwrap();
    assert_eq!(spdx3_base["software_sourceInfo"], base_pin);
}

/// SC-006: no manifest, nothing of US1.
#[test]
fn s1705_us1_nothing_without_a_manifest() {
    let (_dir, root) = tree(|r: &Path| {
        therock_tree(r);
        std::fs::remove_file(r.join(format!("{SDK}/share/therock/therock_manifest.json"))).unwrap();
    });
    let run = scan(&root, &[]);
    assert!(cdx_component(&run, "pkg:github/").is_empty());
    assert!(c225(&run)["embedded-paths"].get("submodule").is_none());
    assert!(!run.cdx.to_string().contains("therock"));
}

/// US2 (FR-009): in a TheRock tree, a renamed library no record lists
/// depends on a versionless component of its upstream library, named from
/// TheRock's own records; a library no record names gets nothing.
#[test]
fn s1705_us2_an_unreached_renamed_library_is_named_without_a_version() {
    let (_dir, root) = tree(|r: &Path| {
        therock_tree(r);
        let sd = format!("{SDK}/lib/rocm_sysdeps/lib");
        lib(r, &format!("{sd}/librocm_sysdeps_z.so.1"), "librocm_sysdeps_z.so.1", &[]);
        lib(r, &format!("{sd}/librocm_sysdeps_bz2.so"), "librocm_sysdeps_bz2.so", &[]);
        program(r, &format!("{SDK}/bin/waybill-fixture-zip"), &["librocm_sysdeps_z.so.1"], &["$ORIGIN/../lib/rocm_sysdeps/lib"], &[]);
    });
    let run = scan(&root, &[]);
    let z = cdx_component(&run, "pkg:generic/zlib");
    assert_eq!(z.len(), 1, "one upstream component");
    assert!(z[0].get("version").is_none(), "no artifact states a version: {}", z[0]);
    assert_eq!(property(z[0], "waybill:source-mechanism"), Some("therock-sysdeps"));
    assert!(z[0].get("cpe").is_none(), "no CPE without a version");
    // Spec 1714 (FR-018): the upstream contains the file; it had an edge.
    assert!(contains(&run, "zlib", "librocm_sysdeps_z.so.1"));
    assert!(has_edge(&run, "waybill-fixture-zip", "librocm_sysdeps_z.so.1"));
    assert!(cdx_component(&run, "pkg:generic/bzip2").is_empty() && cdx_component(&run, "pkg:generic/bz2").is_empty());
}

/// US2: outside a TheRock tree, the rule does nothing.
#[test]
fn s1705_us2_no_upstream_name_without_a_manifest() {
    let (_dir, root) = tree(|r: &Path| {
        lib(r, &format!("{SDK}/lib/rocm_sysdeps/lib/librocm_sysdeps_z.so.1"), "librocm_sysdeps_z.so.1", &[]);
    });
    let run = scan(&root, &[]);
    assert!(cdx_component(&run, "pkg:generic/zlib").is_empty());
}

/// US5 (#1893): a bundled tree compiled only into test binaries is test,
/// with an inherited derivation, in all three formats.
#[test]
fn s1705_us5_what_is_compiled_into_a_test_binary_is_test() {
    let (_dir, root) = tree(|r: &Path| {
        text(r, &format!("{SDK}/lib/pkgconfig/waybill-fixture-p.pc"), "Version: 1.0\n");
        let gtest = ["/w/app/third_party/waybill-fixture-gtest/src/gtest.cc", "/w/app/src/x.cc"];
        program(r, &format!("{SDK}/bin/waybill-fixture-p-test"), &[], &[], &gtest);
        program(r, &format!("{SDK}/bin/waybill-fixture-q-test"), &[], &[], &gtest);
        text(
            r,
            &format!("{SDK}/bin/waybill-fixture-p/CTestTestfile.cmake"),
            "add_test(unit \"../waybill-fixture-p-test\")\nadd_test(other \"../waybill-fixture-q-test\")\n",
        );
    });
    let run = scan(&root, &[]);
    let copies = cdx_component(&run, "pkg:generic/waybill-fixture-gtest");
    assert_eq!(copies.len(), 2, "one copy per test binary");
    for c in &copies {
        assert_eq!(c["scope"], "excluded", "{c}");
        assert_eq!(property(c, "waybill:lifecycle-scope"), Some("test"));
        assert_eq!(property(c, "waybill:lifecycle-scope-derivation"), Some("inherited"));
    }
    let spdx_anno = |doc: &Value, field: &str| -> Vec<String> {
        doc.to_string().matches(&format!("\\\"field\\\":\\\"{field}\\\",\\\"value\\\":\\\"inherited\\\"")).map(str::to_string).collect()
    };
    assert_eq!(spdx_anno(&run.spdx, "waybill:lifecycle-scope-derivation").len(), 1, "SPDX 2.3: one package");
    assert_eq!(spdx_anno(&run.spdx3, "waybill:lifecycle-scope-derivation").len(), 1, "SPDX 3: one package");
    // `--exclude-scope test` drops the tree with its containers.
    let dropped = scan(&root, &["--exclude-scope", "test"]);
    assert!(cdx_component(&dropped, "pkg:generic/waybill-fixture-gtest").is_empty());
}

/// US5: copies that disagree (one in a test binary, one in a product
/// library) are one package in SPDX; it is shipped, so no copy is scoped.
/// The `nested` baseline is the base document, unchanged.
fn s1705_us5_a_tree_also_shipped_in_a_product_library_keeps_no_scope(runs: &Runs) {
    let run = &runs["nested"];
    for c in cdx_component(run, "pkg:generic/waybill-fixture-gtest") {
        assert!(c.get("scope").is_none(), "{c}");
    }
}

/// US4 (#1820): a bundled tree joins a same-named record only when the
/// record lists the binary it is compiled into; otherwise the candidate and
/// the reason are recorded, in all three formats.
fn s1705_us4_a_bundled_tree_joins_only_on_evidence(runs: &Runs) {
    // Not listed: the candidate is recorded.
    let run = &runs["bundled"];
    let copy = cdx_component(run, "pkg:generic/waybill-fixture-proto");
    let nested: Vec<&&Value> = copy.iter().filter(|c| c.get("version").is_none()).collect();
    assert_eq!(nested.len(), 1);
    let cand: Value = serde_json::from_str(property(nested[0], "waybill:bundled-candidate").unwrap()).unwrap();
    assert_eq!(cand, serde_json::json!({"candidates": ["pkg:generic/waybill-fixture-proto@31.1.0"], "reason": "container-not-listed"}));
    for doc in [&run.spdx, &run.spdx3] {
        assert!(doc.to_string().contains("container-not-listed"), "the candidate in every format");
    }

    // Listed: the record's own library, built from the tree. Joined.
    let (_dir, root) = tree(|r: &Path| {
        let dir = format!("{SDK}/lib/cmake/waybill-fixture-proto");
        cmake_version(r, &dir, "waybill-fixture-proto", "31.1.0");
        exported_target(r, &dir, "waybill-fixture-proto", "wf::proto", "lib/libwaybill-fixture-pb.so.31");
        lib(r, &format!("{SDK}/lib/libwaybill-fixture-pb.so.31"), "libwaybill-fixture-pb.so.31", &["/w/proto/third_party/waybill-fixture-proto/src/m.cc"]);
    });
    let run = scan(&root, &[]);
    let all = cdx_component(&run, "pkg:generic/waybill-fixture-proto");
    assert_eq!(all.len(), 1, "the nested copy joined the record");
    let c227: Value = serde_json::from_str(property(all[0], "waybill:embedded-path-binaries").unwrap()).unwrap();
    assert_eq!(c227, serde_json::json!([{"bundled": true, "path": "opt/sdk/lib/libwaybill-fixture-pb.so.31"}]));

    // Two same-named records with different versions: a candidate of both.
    let (_dir, root) = tree(|r: &Path| {
        bundled_tree(r);
        text(r, &format!("{SDK}/lib/pkgconfig/waybill-fixture-proto.pc"), "Version: 52.0.0\n");
    });
    let run = scan(&root, &[]);
    let nested: Vec<&Value> =
        cdx_component(&run, "pkg:generic/waybill-fixture-proto").into_iter().filter(|c| c.get("version").is_none()).collect();
    let cand: Value = serde_json::from_str(property(nested[0], "waybill:bundled-candidate").unwrap()).unwrap();
    assert_eq!(cand["reason"], "several-records");
    assert_eq!(cand["candidates"].as_array().unwrap().len(), 2);
}

/// US2 (FR-009): in a TheRock tree, a renamed library its own record lists
/// gets the record's version through US3's edge, and no versionless name.
#[test]
fn s1705_us2_a_listed_renamed_library_gets_no_second_name() {
    let (_dir, root) = tree(|r: &Path| {
        therock_tree(r);
        let sd = format!("{SDK}/lib/rocm_sysdeps");
        let dir = format!("{sd}/lib/cmake/zlib");
        cmake_version(r, &dir, "zlib", "1.3.2");
        exported_target(r, &dir, "zlib", "ZLIB::ZLIB", "lib/librocm_sysdeps_z.so.1.3.2");
        lib(r, &format!("{sd}/lib/librocm_sysdeps_z.so.1.3.2"), "librocm_sysdeps_z.so.1", &[]);
    });
    let run = scan(&root, &[]);
    let z: Vec<&Value> = cdx_component(&run, "pkg:generic/zlib");
    assert_eq!(z.len(), 1, "only the record's component: {z:?}");
    assert_eq!(z[0]["version"], "1.3.2");
    assert!(contains(&run, "zlib", "librocm_sysdeps_z.so.1.3.2"));
}

/// US2 (FR-009): a renamed library whose upstream record no name match
/// reaches (`zlib.pc` beside `librocm_sysdeps_z`, as in the SDK, in two
/// identical copies) depends on that record, not a versionless name.
#[test]
fn s1705_us2_a_renamed_library_reaches_its_record_by_upstream_name() {
    let (_dir, root) = tree(|r: &Path| {
        therock_tree(r);
        for p in [format!("{SDK}/lib/rocm_sysdeps"), format!("{SDK}/lib/rdc/grpc/lib/rocm_sysdeps")] {
            put(r, &format!("{p}/lib/librocm_sysdeps_z.so.1.3.2"), &elf_with_dynamic(ET_DYN, Some("librocm_sysdeps_z.so.1"), &[], &[], &rodata("z", &[])));
            link(r, &format!("{p}/lib/librocm_sysdeps_z.so.1"), "librocm_sysdeps_z.so.1.3.2");
            link(r, &format!("{p}/lib/libz.so"), "librocm_sysdeps_z.so.1");
            text(r, &format!("{p}/lib/pkgconfig/zlib.pc"), "Name: zlib\nVersion: 1.3.2\nLibs: -lz\n");
        }
    });
    let run = scan(&root, &[]);
    let z = cdx_component(&run, "pkg:generic/zlib");
    assert_eq!(z.len(), 1, "the record alone: {z:?}");
    assert_eq!(z[0]["version"], "1.3.2");
    // Spec 1714 (FR-018): the record contains the file; it had an edge.
    assert!(contains(&run, "zlib", "librocm_sysdeps_z.so.1.3.2"));
}
