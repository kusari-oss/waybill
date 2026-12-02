//! Spec 1653's build-tree test harness, shared by `cmake_build_tree.rs` and
//! spec 1673's `cmake_compile_edges.rs` (T005). Each includes it with
//! `#[path = "cmake_bt_harness/mod.rs"] mod cmake_bt_harness;` after its own
//! `mod common;` and `corpus_harness_195` declarations. It is not in
//! `tests/common/`: 196 test files include that module and only 18 include
//! `corpus_harness_195`, which `masked` needs.
//!
//! Fixtures under `tests/fixtures/cmake_build_tree/<config>/` are reduced
//! copies of real build trees captured by a spec's probe; `materialise`
//! copies one into a temp dir and substitutes the `@SRC@`/`@BUILD@`/
//! `@PREFIX@`/`@DEPS@` placeholders `reduce.py` left in their place.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::cmake_fetch::{cdx_components, prop};
use crate::common::git_fixture::GitFixture;
use crate::corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

pub const C122: &str = "waybill:optional-derivation";
pub const C245: &str = "waybill:cmake-build-settlement";
pub const C246: &str = "waybill:cmake-build-tree-coverage";
pub const ROWS: &[&str] = &["A1", "C122", "C232", "C245", "C246"];

// ---------------------------------------------------------------------
// Harness (T005)
// ---------------------------------------------------------------------

pub struct Fixture {
    pub fx: GitFixture,
    pub src: PathBuf,
    pub build: PathBuf,
}

pub fn fixture_dir(config: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cmake_build_tree").join(config)
}

pub fn copy_tree(from: &Path, to: &Path, subst: &dyn Fn(&str) -> String) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().unwrap().is_dir() {
            copy_tree(&src, &dst, subst);
        } else if e.file_name() == ".fixture-keep" {
            // Directory placeholder for git; the directory itself is the evidence.
        } else {
            let bytes = std::fs::read(&src).unwrap();
            match String::from_utf8(bytes) {
                Ok(text) => std::fs::write(&dst, subst(&text)).unwrap(),
                Err(e) => std::fs::write(&dst, e.into_bytes()).unwrap(),
            }
        }
    }
}

/// `config`'s source as a git repository at `<fx>/tree`, its build tree at
/// `<fx>/build` (outside the source, so a source-only scan never sees it),
/// and an install prefix at `<fx>/prefix` holding the header-only `hdronly`.
pub fn materialise(config: &str) -> Fixture {
    let fx = GitFixture::new();
    fx.repo("tree");
    let (src, build, prefix, deps) = (fx.path("tree"), fx.path("build"), fx.path("prefix"), fx.path("deps"));
    let s = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let (s_src, s_build, s_prefix, s_deps) = (s(&src), s(&build), s(&prefix), s(&deps));
    let subst = move |t: &str| {
        t.replace("@SRC@", &s_src).replace("@BUILD@", &s_build).replace("@PREFIX@", &s_prefix).replace("@DEPS@", &s_deps)
    };
    let dir = fixture_dir(config);
    copy_tree(&dir.join("source"), &src, &subst);
    copy_tree(&dir.join("build"), &build, &subst);
    std::fs::create_dir_all(prefix.join("include/hdronly")).unwrap();
    std::fs::write(prefix.join("include/hdronly/hdronly.hpp"), "inline int hdronly_answer() { return 42; }\n").unwrap();
    std::fs::create_dir_all(prefix.join("lib/cmake/hdronly")).unwrap();
    std::fs::write(prefix.join("lib/cmake/hdronly/hdronlyConfig.cmake"), "# fixture\n").unwrap();
    std::fs::create_dir_all(&deps).unwrap();
    Fixture { fx, src, build }
}

pub struct Scan {
    pub cdx: Value,
    pub spdx23: Value,
    pub spdx3: Value,
    pub log: String,
}

/// The binary under test, or `WAYBILL_BUILD_TREE_BIN` when generating the
/// control golden from `main`'s binary (T006).
pub fn binary() -> String {
    std::env::var("WAYBILL_BUILD_TREE_BIN").unwrap_or_else(|_| crate::common::bin().to_string())
}

pub fn run(fx: &GitFixture, path: &Path, extra: &[&std::ffi::OsStr]) -> (std::process::Output, [PathBuf; 3], tempfile::TempDir) {
    let out_dir = tempfile::tempdir().unwrap();
    let files = [
        out_dir.path().join("o.cdx.json"),
        out_dir.path().join("o.spdx.json"),
        out_dir.path().join("o.spdx3.json"),
    ];
    let out = Command::new(binary())
        .env("HOME", fx.home())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", fx.home().join(".gitconfig"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("RUST_LOG", "warn,waybill::cmake_build_tree=info")
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(path)
        .args(["--no-deep-hash", "--root-name", "waybill-fixture-root", "--root-version", "1"])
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
    (out, files, out_dir)
}

/// Scan `f.src`, naming each of `trees` with `--cmake-build-tree`.
pub fn scan_bt(f: &Fixture, trees: &[&Path]) -> Scan {
    let mut extra: Vec<&std::ffi::OsStr> = Vec::new();
    for t in trees {
        extra.push("--cmake-build-tree".as_ref());
        extra.push(t.as_os_str());
    }
    let (out, files, _dir) = run(&f.fx, &f.src, &extra);
    let log = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "scan failed: {log}");
    let read = |p: &Path| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap();
    let s = Scan { cdx: read(&files[0]), spdx23: read(&files[1]), spdx3: read(&files[2]), log };
    assert_bt_invariants(&s);
    s
}

/// C246 invariants (contracts/annotations.md), on every scan.
pub fn assert_bt_invariants(s: &Scan) {
    let Some(cov) = coverage_bt(s) else { return };
    let settled: Vec<Value> = cdx_components(&s.cdx).into_iter().filter_map(|c| prop(c, C245)).map(|v| serde_json::from_str(v).unwrap()).collect();
    let decl = ["taken", "not-taken", "incomplete", "no-evidence"].iter().map(|k| cov["declarations"][k].as_u64().unwrap()).sum::<u64>();
    let not_build_only = settled.iter().filter(|v| v["build-only"] != true).count() as u64;
    let build_only = settled.iter().filter(|v| v["build-only"] == true).count() as u64;
    assert!(decl >= not_build_only, "declarations counted before the per-PURL merge cover every settled component: {cov}");
    assert_eq!(cov["build-only"].as_u64().unwrap(), build_only, "C246 build-only = C245 build-only components: {cov}");
}

/// C245 of the one component whose CycloneDX `name` is `name`.
pub fn settlement(s: &Scan, name: &str) -> Value {
    serde_json::from_str(prop(named(s, name), C245).unwrap_or_else(|| panic!("{name} has no C245"))).unwrap()
}

pub fn named<'a>(s: &'a Scan, name: &str) -> &'a Value {
    let hits: Vec<&Value> = cdx_components(&s.cdx).into_iter().filter(|c| c["name"] == name).collect();
    assert_eq!(hits.len(), 1, "exactly one component named {name}: {:?}", cdx_components(&s.cdx).iter().map(|c| (&c["name"], &c["purl"])).collect::<Vec<_>>());
    hits[0]
}

pub fn coverage_bt(s: &Scan) -> Option<Value> {
    prop(&s.cdx["metadata"], C246).map(|v| serde_json::from_str(v).unwrap())
}

/// CycloneDX scope, `required` when absent.
pub fn scope(c: &Value) -> &str {
    c["scope"].as_str().unwrap_or("required")
}

/// FR-012: the formats agree, CycloneDX validates, no `bom-ref` repeats.
pub fn parity(s: &Scan) {
    for row in ROWS {
        let e = waybill::parity::extractors::EXTRACTORS
            .iter()
            .find(|e| e.row_id == *row)
            .unwrap_or_else(|| panic!("no extractor for {row}"));
        let (a, b, c) = ((e.cdx)(&s.cdx), (e.spdx23)(&s.spdx23), (e.spdx3)(&s.spdx3));
        assert_eq!(a, b, "{row}: CycloneDX and SPDX 2.3 disagree");
        assert_eq!(a, c, "{row}: CycloneDX and SPDX 3 disagree");
    }
    let errors = crate::common::cdx_schema::cdx_validation_errors(&s.cdx);
    assert!(errors.is_empty(), "CycloneDX schema errors: {errors:?}");
    let mut refs: Vec<&str> = cdx_components(&s.cdx).into_iter().filter_map(|c| c["bom-ref"].as_str()).collect();
    refs.extend(s.cdx["metadata"]["component"]["bom-ref"].as_str());
    let mut seen = std::collections::BTreeSet::new();
    let dups: Vec<&str> = refs.iter().copied().filter(|r| !seen.insert(*r)).collect();
    assert!(dups.is_empty(), "duplicate bom-refs: {dups:?}");
}

/// Mask the temp-dir prefix so two fixtures' documents compare.
pub fn masked(v: &Value, f: &Fixture) -> Value {
    let s = serde_json::to_string(&mask_nondeterministic(v)).unwrap();
    let root = f.fx.path("").to_string_lossy().trim_end_matches('/').to_string();
    serde_json::from_str(&s.replace(&root, "/TMP")).unwrap()
}

// ---------------------------------------------------------------------
// T006 (FR-001, SC-004): no --cmake-build-tree, byte-identical to main.
// ---------------------------------------------------------------------

pub fn basis(v: &Value) -> Vec<&str> {
    v["basis"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect()
}

/// Checked scan: parity, schema, refs, and no host path (SC-006).
pub fn checked(f: &Fixture, trees: &[&Path]) -> Scan {
    let s = scan_bt(f, trees);
    parity(&s);
    assert_no_host_paths(f, &s);
    s
}

/// SC-006: no string in any format names the temp dir, its canonical form,
/// or the scan's `$HOME`.
pub fn assert_no_host_paths(f: &Fixture, s: &Scan) {
    let roots = [f.fx.path(""), std::fs::canonicalize(f.fx.path("")).unwrap(), f.fx.home()];
    for (name, doc) in [("cdx", &s.cdx), ("spdx23", &s.spdx23), ("spdx3", &s.spdx3)] {
        let text = doc.to_string();
        for r in &roots {
            let r = r.to_string_lossy().trim_end_matches('/').to_string();
            let r = serde_json::to_string(&r).unwrap();
            let r = &r[1..r.len() - 1];
            assert!(!text.contains(r), "{name} contains the host path {r}");
        }
    }
}
