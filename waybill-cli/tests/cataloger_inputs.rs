//! Spec 1693 (#1483 slice 2c): pip, git_submodule, installed_lib and cmake
//! run through the `Cataloger` trait, and cmake reads the submodule
//! directories as a declared input.
//!
//! Every expected file under `tests/fixtures/cataloger_inputs/` was written
//! by this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_CATALOGER_INPUTS_BASELINE=1`).
//!
//! Every file of every tree is written here with `waybill-fixture-*` names.
//! The git repository is built with fixed dates, so its commits are the same
//! on every run; nothing is fetched.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const GITLINK_COMMIT: &str = "1111111111111111111111111111111111111111";
const SUBMODULE_PATH: &str = "third_party/waybill-fixture-dep";
const SUBMODULE_URL: &str = "https://github.com/waybill-org/waybill-fixture-dep.git";

const ROOT_CMAKE: &str = "cmake_minimum_required(VERSION 3.25)\nproject(waybill_fixture_app)\ninclude(FetchContent)\ninclude(cmake/ClientMatrices.cmake)\nFetchContent_Declare(waybill-fixture-fetched URL https://example.invalid/waybill-fixture-fetched-1.0.tar.gz)\nadd_subdirectory(sub)\n";

/// Spec 1538 C-12's shape: a guarded fetch of the repository the tree
/// already holds as a submodule, which the cross-reader merge records on
/// the submodule's component.
const SUB_CMAKE: &str = "if(NOT TARGET waybill-fixture-dep)\nFetchContent_Declare(waybill-fixture-dep GIT_REPOSITORY https://github.com/waybill-org/waybill-fixture-dep.git GIT_TAG v9.0)\nendif()\n";

/// Spec 1535's shape: a download list paired with a hash list.
const MATRICES: &str = r#"
set(TEST_MATRICES
  WaybillFixtureA/waybill-fixture-m1
  WaybillFixtureB/waybill-fixture-m2
  waybill-fixture-m3
)
set(TEST_MD5HASH
  aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
  cccccccccccccccccccccccccccccccc
)
list(LENGTH TEST_MATRICES len)
math(EXPR len1 "${len} - 1")
foreach(i RANGE 0 ${len1})
  list(GET TEST_MATRICES ${i} m)
  list(GET TEST_MD5HASH ${i} md5)
  file(DOWNLOAD https://example.invalid/MM/${m}.tar.gz ${CMAKE_MATRICES_DIR}/m.tar.gz STATUS DL)
  file(MD5 ${CMAKE_MATRICES_DIR}/m.tar.gz hash)
endforeach()
"#;

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

/// `git` with an isolated configuration and fixed identity and dates.
fn git(home: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .env("HOME", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
        .env("GIT_AUTHOR_NAME", "waybill-fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "waybill-fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .args(["-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
        // No background maintenance: after a commit git starts a detached
        // process that holds .git/objects/maintenance.lock for a moment, and a
        // scan that checks its root is unchanged sees it come or go.
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

/// A CMake project with a fetch, a guarded fetch and a download list; a
/// Python project; an installed library record. With `submodule`, a git
/// submodule the guarded fetch names.
fn build_tree(home: &Path, root: &Path, submodule: bool) {
    write(root, "CMakeLists.txt", ROOT_CMAKE);
    write(root, "sub/CMakeLists.txt", SUB_CMAKE);
    write(root, "cmake/ClientMatrices.cmake", MATRICES);
    write(root, "py/requirements.txt", "waybill-fixture-pylib==1.2.3\n");
    write(root, "opt/sdk/lib/pkgconfig/waybill-fixture-a.pc", "Version: 1.2.3\n");
    if submodule {
        write(
            root,
            ".gitmodules",
            &format!("[submodule \"{SUBMODULE_PATH}\"]\n\tpath = {SUBMODULE_PATH}\n\turl = {SUBMODULE_URL}\n"),
        );
    }
    git(home, root, &["init", "-q"]);
    git(home, root, &["add", "-A"]);
    git(home, root, &["commit", "-q", "-m", "tree"]);
    if submodule {
        git(
            home,
            root,
            &["update-index", "--add", "--cacheinfo", &format!("160000,{GITLINK_COMMIT},{SUBMODULE_PATH}")],
        );
        git(home, root, &["commit", "-q", "-m", "gitlink"]);
        std::fs::create_dir_all(root.join(SUBMODULE_PATH)).unwrap();
    }
}

struct Fixture {
    dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new(submodule: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let root = dir.path().join("waybill-fixture-root");
        std::fs::create_dir_all(&root).unwrap();
        build_tree(&home, &root, submodule);
        Self { dir, root }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }
}

/// What `git` the scan finds.
enum Git {
    /// The host's.
    Host,
    /// None: `PATH` is an empty directory.
    Missing,
    /// One that exits 1 for every command.
    Failing,
}

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
}

fn scan(fx: &Fixture, git: Git) -> Run {
    let out = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", fx.home())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", fx.home().join(".gitconfig"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1");
    let tools = out.path().join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    match git {
        Git::Host => {}
        Git::Missing => {
            cmd.env("PATH", &tools);
        }
        Git::Failing => {
            use std::os::unix::fs::PermissionsExt;
            let script = tools.join("git");
            std::fs::write(&script, "#!/bin/sh\nexit 1\n").unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            cmd.env("PATH", &tools);
        }
    }
    let o = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&fx.root)
        .args(["--no-deep-hash", "--root-name", "waybill-fixture-root", "--root-version", "1"])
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
    assert!(o.status.success(), "scan failed: {stderr}");
    let read = |p: &PathBuf| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    let real = std::fs::canonicalize(&fx.root).unwrap();
    let rooted = |l: &str| l.replace(real.to_str().unwrap(), "<root>").replace(fx.root.to_str().unwrap(), "<root>");
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| rooted(rest))).collect();
    warnings.sort();
    Run { cdx: read(&files[0]), spdx: read(&files[1]), spdx3: read(&files[2]), warnings }
}

/// A document without what differs between runs: serial, timestamps, and
/// the tool block.
fn stable(doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    serde_json::to_string_pretty(&v).unwrap() + "\n"
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cataloger_inputs")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_CATALOGER_INPUTS_BASELINE").is_some()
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

fn case(name: &str, submodule: bool, git: Git) -> Run {
    let fx = Fixture::new(submodule);
    let run = scan(&fx, git);
    check(&format!("{name}.cdx.json"), &stable(&run.cdx));
    check(&format!("{name}.spdx.json"), &stable(&run.spdx));
    check(&format!("{name}.spdx3.json"), &stable(&run.spdx3));
    check(&format!("{name}.warnings.txt"), &(run.warnings.join("\n") + "\n"));
    run
}

fn components(doc: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = doc["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name).and_then(|p| p["value"].as_str())
}

fn doc_row(cdx: &Value, name: &str) -> Option<Value> {
    prop(&cdx["metadata"], name).map(|v| serde_json::from_str(v).unwrap_or_else(|_| Value::String(v.to_string())))
}

fn mechanisms(cdx: &Value) -> Vec<String> {
    let mut v: Vec<String> =
        components(cdx).iter().filter_map(|c| prop(c, "waybill:source-mechanism")).map(str::to_string).collect();
    v.sort();
    v.dedup();
    v
}

/// FR-013's control: the baseline tree makes every one of the four readers
/// contribute, and carries the three document rows the four produce. A
/// baseline that lacked one would pass while exercising nothing.
#[test]
fn the_tree_with_a_submodule_is_unchanged_and_exercises_all_four_readers() {
    // Parity is not asserted on this tree: it has gaps at the base commit
    // (`specs/1693-cataloger-inputs/measurements/baseline.md`).
    let run = case("with-submodule", true, Git::Host);
    let cdx = &run.cdx;
    let purls: Vec<&str> = components(cdx).iter().filter_map(|c| c["purl"].as_str()).collect();

    // git_submodule: its component and row C222.
    let want = format!("pkg:github/waybill-org/waybill-fixture-dep@{GITLINK_COMMIT}");
    assert!(purls.contains(&want.as_str()), "no submodule component: {purls:?}");
    assert_eq!(doc_row(cdx, "waybill:git-submodule-coverage").expect("C222")["pinned"], 1);

    // cmake: a fetch component, row C229, and row C231 with the guarded
    // fetch merged into the submodule's component by the dispatcher.
    assert!(purls.iter().any(|p| p.contains("waybill-fixture-fetched")), "no fetch component: {purls:?}");
    assert!(doc_row(cdx, "waybill:declared-downloads").is_some(), "C229 absent");
    let fetches = doc_row(cdx, "waybill:cmake-fetch-coverage").expect("C231");
    assert_eq!(fetches["merged"]["existing-component"], 1, "{fetches}");
    assert!(
        components(cdx).iter().any(|c| c["purl"] == want.as_str() && prop(c, "waybill:superseded-declarations").is_some()),
        "the submodule's component does not record the guarded fetch"
    );

    // pip.
    assert!(purls.iter().any(|p| p.starts_with("pkg:pypi/waybill-fixture-pylib@1.2.3")), "no pip component: {purls:?}");

    // installed_lib.
    assert!(
        components(cdx).iter().any(|c| c["name"] == "waybill-fixture-a" && c["version"] == "1.2.3"),
        "no install-record component: {:?}",
        mechanisms(cdx)
    );
}

/// The same tree with no `.gitmodules` and no gitlink: git_submodule
/// returns nothing, and cmake's guarded fetch stands on its own.
#[test]
fn the_tree_without_a_submodule_is_unchanged() {
    let run = case("without-submodule", false, Git::Host);
    assert!(doc_row(&run.cdx, "waybill:git-submodule-coverage").is_none(), "control: no C222 without `.gitmodules`");
    let fetches = doc_row(&run.cdx, "waybill:cmake-fetch-coverage").expect("C231");
    assert_eq!(fetches["merged"]["existing-component"], 0, "{fetches}");
}

/// FR-003: no `git` on `PATH`. The submodule reader reports through its
/// coverage counts; it returns no error.
#[test]
fn a_scan_without_git_is_unchanged() {
    let run = case("git-missing", true, Git::Missing);
    let coverage = doc_row(&run.cdx, "waybill:git-submodule-coverage").expect("C222");
    assert_eq!(coverage["pinned"], 0, "{coverage}");
    assert_eq!(coverage["skipped"]["git-unavailable"], 1, "{coverage}");
}

/// FR-003: a `git` that fails.
#[test]
fn a_scan_with_a_failing_git_is_unchanged() {
    let run = case("git-failing", true, Git::Failing);
    let coverage = doc_row(&run.cdx, "waybill:git-submodule-coverage").expect("C222");
    assert_eq!(coverage["pinned"], 0, "{coverage}");
}

/// SC-006.
#[test]
fn three_scans_of_one_tree_are_identical() {
    let fx = Fixture::new(true);
    let first = scan(&fx, Git::Host);
    for _ in 0..2 {
        let next = scan(&fx, Git::Host);
        assert_eq!(stable(&first.cdx), stable(&next.cdx));
        assert_eq!(stable(&first.spdx), stable(&next.spdx));
        assert_eq!(stable(&first.spdx3), stable(&next.spdx3));
        assert_eq!(first.warnings, next.warnings);
    }
}
