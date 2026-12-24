//! Spec 1723 (#1834, #1835's catalog half): every reader document row is
//! declared. Four cases no committed suite pinned byte for byte, saved at
//! the base commit `c0b2bb3d` before any production change
//! (`WAYBILL_UPDATE_DECLARED_DOCUMENT_ROWS=1` rewrites them):
//!
//! - **`go-signals`:** a `go.work` with two modules and a GOROOT-shaped
//!   directory, scanned with `--warm-go-cache=per-workspace` and no `go` on
//!   `PATH`: the Go workspace mode (C112), toolchains (C136), cache warming's
//!   failure (C119) and mode (C118), with the transitive coverage, the
//!   fallback count and `go mod why`'s status. Not `--offline`: under it,
//!   warming is `offline-inhibited` and records no failure. Every network
//!   path is off instead, and any request goes to a refused proxy.
//! - **`cmake-coverages`:** spec 1653's `fetch` build-tree fixture with a
//!   `find_package` added, scanned with `--cmake-build-tree`: C231, C237 and
//!   C246.
//! - **`archive-members`:** a parent and a `.tar` member. The CMake
//!   coverages sum; the member's Go values, Helm mode and Maven coordinate
//!   are dropped and counted in `summaries_not_merged`; its toolchains are
//!   unioned under the archive's path; its os-release fields are dropped
//!   uncounted.
//! - **`maven-coordinate`:** a scan-target JAR under `target/`, which the
//!   JAR walker turns into the document's root coordinate.
//!
//! Each case scans once.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;
use crate::cmake_bt_harness;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, tar, zip};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

const GO_WORK: &str = "go 1.22\n\nuse (\n\t./mod-a\n\t./mod-b\n)\n";

fn go_mod(name: &str) -> String {
    format!("module example.invalid/waybill-fixture-{name}\n\ngo 1.22\n\nrequire example.invalid/waybill-fixture-dep v1.0.0\n")
}

const GO_SUM: &str = "example.invalid/waybill-fixture-dep v1.0.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\nexample.invalid/waybill-fixture-dep v1.0.0/go.mod h1:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=\n";

const MAIN_GO: &str = "package main\n\nfunc main() {}\n";

/// A GOROOT: milestone 217 records the directory holding `src/go.mod`
/// declaring `module std` as a toolchain and does not scan it as a project.
const GOROOT_STD: &str = "module std\n\ngo 1.26\n";

fn go_tree(root: &Path) {
    put(root, "go.work", GO_WORK.as_bytes());
    for m in ["a", "b"] {
        put(root, &format!("mod-{m}/go.mod"), go_mod(m).as_bytes());
        put(root, &format!("mod-{m}/go.sum"), GO_SUM.as_bytes());
        put(root, &format!("mod-{m}/main.go"), MAIN_GO.as_bytes());
    }
    put(root, "goroot/src/go.mod", GOROOT_STD.as_bytes());
}

/// C231 and C237: one `FetchContent_Declare` and one `find_package`.
fn cmake(name: &str) -> String {
    format!(
        "cmake_minimum_required(VERSION 3.20)\nproject({name})\ninclude(FetchContent)\nFetchContent_Declare(waybill-fixture-fetched URL https://example.invalid/waybill-fixture-fetched-1.0.0.tar.gz)\nFetchContent_MakeAvailable(waybill-fixture-fetched)\nfind_package(waybill-fixture-found CONFIG REQUIRED)\n"
    )
}

const CHART: &str = "apiVersion: v2\nname: waybill-fixture-chart\nversion: 0.1.0\n";
const CHART_VALUES: &str = "image:\n  repository: example.invalid/waybill-fixture-image\n  tag: \"1.0.0\"\n";

/// `os-release` without `VERSION_ID`: the scan records it missing.
const OS_RELEASE_NO_VERSION: &str = "ID=waybill-fixture\nNAME=\"Waybill Fixture\"\n";

/// A JAR the Maven JAR walker takes as the scan target: directly under
/// `target/`, named `<artifactId>-<version>.jar` after its own coordinate.
fn scan_target_jar() -> Vec<u8> {
    let props = "groupId=dev.waybill.fixture\nartifactId=waybill-fixture-app\nversion=1.0.0\n";
    zip(&[("META-INF/maven/dev.waybill.fixture/waybill-fixture-app/pom.properties", props.as_bytes())])
}
const SCAN_TARGET_JAR: &str = "target/waybill-fixture-app-1.0.0.jar";

fn archive_tree(root: &Path) {
    put(root, "CMakeLists.txt", cmake("waybill-fixture-parent").as_bytes());
    let goroot = GOROOT_STD.as_bytes();
    let members = vec![
        file("CMakeLists.txt", cmake("waybill-fixture-member").as_bytes()),
        file("go.work", "go 1.22\n\nuse ./mod-a\n".as_bytes()),
        file("mod-a/go.mod", go_mod("a").as_bytes()),
        file("mod-a/go.sum", GO_SUM.as_bytes()),
        file("mod-a/main.go", MAIN_GO.as_bytes()),
        file("goroot/src/go.mod", goroot),
        file("Chart.yaml", CHART.as_bytes()),
        file("values.yaml", CHART_VALUES.as_bytes()),
        file("etc/os-release", OS_RELEASE_NO_VERSION.as_bytes()),
        file(SCAN_TARGET_JAR, &scan_target_jar()),
    ];
    std::fs::write(root.join("waybill-fixture-member.tar"), tar(&members)).unwrap();
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    /// (file name, document), sorted by name.
    docs: Vec<(String, Value)>,
    stderr: String,
}

const FORMATS: &str = "cyclonedx-json,spdx-2.3-json,spdx-3-json";

/// A directory on no host's `PATH` holding nothing: no `go`, so every Go
/// subprocess degrades the same way on every host.
const NO_TOOLS_PATH: &str = "/nonexistent-bin-dir-for-spec-1723";

/// A refused proxy: a request that slips past the switches fails at once
/// instead of reaching the network.
const REFUSED_PROXY: &str = "http://127.0.0.1:9";

/// One scan with deps.dev and ClearlyDefined off. `offline` adds
/// `--offline`; without it, Go's proxy fetch is switched off and every
/// request is sent to a refused proxy.
fn scan(root: &Path, extra: &[&str], env: &[(&str, &str)], offline: bool) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("RUST_LOG")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("WAYBILL_PKG_ALIAS")
        .env_remove("WAYBILL_OFFLINE");
    if offline {
        cmd.arg("--offline");
    } else {
        for k in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "https_proxy", "http_proxy", "all_proxy"] {
            cmd.env(k, REFUSED_PROXY);
        }
        cmd.env_remove("NO_PROXY").env_remove("no_proxy");
    }
    cmd.args(["sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--path"])
        .arg(root)
        .args(["--format", FORMATS]);
    if !offline {
        cmd.arg("--no-go-proxy-fetch");
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    for (fmt, name) in [("cyclonedx-json", "o.cdx.json"), ("spdx-2.3-json", "o.spdx.json"), ("spdx-3-json", "o.spdx3.json")] {
        cmd.arg("--output").arg(format!("{fmt}={}", out.path().join(name).display()));
    }
    cmd.args(extra);
    let o = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan failed: {stderr}");
    let mut docs: Vec<(String, Value)> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap())
        })
        .collect();
    docs.sort_by(|a, b| a.0.cmp(&b.0));
    Run { docs, stderr }
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/declared_document_rows")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_DECLARED_DOCUMENT_ROWS").is_some()
}

/// The saved baseline is `want`, this run's document is `actual`
/// (`assert_eq!`'s left and right).
fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if updating() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the saved baseline (left: baseline, right: this run)");
}

/// Paths a document holds that differ per run or host: each given path (and
/// its canonical form), then the system temp directory, without its
/// trailing separator, which macOS's has and Linux's `/tmp` does not.
fn masks(paths: &[(&Path, &'static str)]) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    let mut add = |p: &Path, n: &'static str| {
        out.push((p.to_str().unwrap().to_string(), n));
        if let Ok(c) = std::fs::canonicalize(p) {
            out.push((c.to_str().unwrap().to_string(), n));
        }
    };
    for (p, n) in paths {
        add(p, n);
    }
    let tmp = std::env::temp_dir();
    add(Path::new(tmp.to_str().unwrap().trim_end_matches('/')), "<tmp>");
    out.sort_by_key(|m| std::cmp::Reverse(m.0.len()));
    out
}

/// Each mask applied, then `tempfile`'s random names (six characters after
/// `.tmp`) and the archive scratch directory's.
fn masked(masks: &[(String, &'static str)], text: &str) -> String {
    let mut s = text.to_string();
    for (path, name) in masks {
        s = s.replace(path.as_str(), name);
    }
    for marker in [".tmp", "waybill-archives-"] {
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some(i) = rest.find(marker) {
            out.push_str(&rest[..i + marker.len()]);
            let tail = &rest[i + marker.len()..];
            let n = tail.chars().take_while(char::is_ascii_alphanumeric).count();
            if n == 6 {
                out.push_str("<rand>");
                rest = &tail[n..];
            } else {
                rest = tail;
            }
        }
        out.push_str(rest);
        s = out;
    }
    s
}

fn save_docs(case: &str, run: &Run, masks: &[(String, &'static str)]) {
    for (name, doc) in &run.docs {
        let v = mask_nondeterministic(doc);
        check(&format!("{case}/{name}"), &masked(masks, &(serde_json::to_string_pretty(&v).unwrap() + "\n")));
    }
}

/// The archives INFO line, without its timestamp; elapsed times and byte
/// counts masked.
fn archives_line(stderr: &str) -> String {
    let line = stderr
        .lines()
        .find(|l| l.contains("archives (spec 1683)"))
        .unwrap_or_else(|| panic!("no archives INFO line:\n{stderr}"));
    let line = line.split_once(" INFO ").map(|(_, r)| format!("INFO {r}")).unwrap();
    line.split(' ')
        .map(|w| match w.split_once('=') {
            Some((k, _)) if k == "bytes_read" || k.contains("elapsed") => format!("{k}=<n>"),
            _ => w.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
        + "\n"
}

fn count(line: &str, key: &str) -> usize {
    line.split(' ')
        .find_map(|w| w.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
        .trim()
        .parse()
        .unwrap()
}

fn property<'a>(cdx: &'a Value, name: &str) -> Option<&'a str> {
    cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn cdx(run: &Run) -> &Value {
    &run.docs.iter().find(|(n, _)| n == "o.cdx.json").unwrap().1
}

/// Each row present in the CycloneDX document, and in both SPDX documents'
/// annotations.
fn assert_rows(run: &Run, rows: &[&str]) {
    for row in rows {
        assert!(property(cdx(run), row).is_some(), "{row} absent from CycloneDX");
        for (name, doc) in run.docs.iter().filter(|(n, _)| n.contains("spdx")) {
            assert!(doc.to_string().contains(&format!("\\\"field\\\":\\\"{row}\\\"")), "{row} absent from {name}");
        }
    }
}

// ---------------------------------------------------------------------
// Cases
// ---------------------------------------------------------------------

#[test]
fn s1723_go_signals_reach_every_format() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    go_tree(&root);
    let run = scan(&root, &["--warm-go-cache=per-workspace"], &[("PATH", NO_TOOLS_PATH)], false);
    assert_rows(
        &run,
        &[
            "waybill:go-workspace-mode",
            "waybill:go-toolchain-detected",
            "waybill:go-cache-warming-failed",
            "waybill:go-cache-warming-mode",
            "waybill:go-transitive-coverage",
            "waybill:go-transitive-fallback-count",
            "waybill:go-mod-why",
        ],
    );
    assert_eq!(property(cdx(&run), "waybill:go-cache-warming-mode"), Some("per-workspace"));
    assert!(property(cdx(&run), "waybill:go-cache-warming-failed").unwrap().contains("go-binary-absent"));
    // The control for the advisory case below: an operator who chose a
    // warming mode gets no advice to choose one.
    assert!(!run.stderr.contains(FALLBACK_ADVISORY), "{}", run.stderr);
    save_docs("go-signals", &run, &masks(&[(&root, "<root>")]));
}

/// The advisory `sbom scan` logs when go.sum fallback resolved modules and
/// the operator left cache warming at its default. It reads the fallback
/// count from the document facts after the passes (spec 1723), so it
/// fails if the count does not reach that point.
const FALLBACK_ADVISORY: &str = "waybill:go-transitive-fallback-count > 0 detected.";

#[test]
fn s1723_the_fallback_advisory_reads_the_count_from_the_set() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    go_tree(&root);
    let run = scan(&root, &[], &[("PATH", NO_TOOLS_PATH), ("RUST_LOG", "info")], false);
    assert_eq!(run.stderr.matches(FALLBACK_ADVISORY).count(), 1, "{}", run.stderr);
}

#[test]
fn s1723_cmake_coverages_reach_every_format() {
    let dir = tempfile::tempdir().unwrap();
    let (src, build, prefix, deps) = (
        dir.path().join("waybill-fixture-root"),
        dir.path().join("build"),
        dir.path().join("prefix"),
        dir.path().join("deps"),
    );
    let s = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let (s_src, s_build, s_prefix, s_deps) = (s(&src), s(&build), s(&prefix), s(&deps));
    let subst =
        move |t: &str| t.replace("@SRC@", &s_src).replace("@BUILD@", &s_build).replace("@PREFIX@", &s_prefix).replace("@DEPS@", &s_deps);
    let fixture = cmake_bt_harness::fixture_dir("fetch");
    cmake_bt_harness::copy_tree(&fixture.join("source"), &src, &subst);
    cmake_bt_harness::copy_tree(&fixture.join("build"), &build, &subst);
    std::fs::create_dir_all(&prefix).unwrap();
    std::fs::create_dir_all(&deps).unwrap();
    let lists = src.join("CMakeLists.txt");
    let mut text = std::fs::read_to_string(&lists).unwrap();
    text.push_str("find_package(waybill-fixture-found CONFIG)\n");
    std::fs::write(&lists, text).unwrap();
    let run = scan(&src, &["--cmake-build-tree", build.to_str().unwrap()], &[], true);
    assert_rows(&run, &["waybill:cmake-fetch-coverage", "waybill:cmake-find-coverage", "waybill:cmake-build-tree-coverage"]);
    assert!(property(cdx(&run), "waybill:cmake-build-tree-coverage").unwrap().contains("\"compile-edges\""));
    let m = masks(&[(&src, "<root>"), (&build, "<build>"), (&prefix, "<prefix>"), (&deps, "<deps>")]);
    save_docs("cmake-coverages", &run, &m);
}

/// Spec 2003 (#1979): an opened archive's member, whose scan inherits
/// `--cmake-build-tree`'s variable, doesn't read the operator's build tree
/// again, so C246 counts it once, as without the member.
#[test]
fn s2003_a_member_does_not_read_the_operators_build_tree() {
    let dir = tempfile::tempdir().unwrap();
    let (src, build, prefix, deps) = (
        dir.path().join("waybill-fixture-root"),
        dir.path().join("build"),
        dir.path().join("prefix"),
        dir.path().join("deps"),
    );
    let s = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let (s_src, s_build, s_prefix, s_deps) = (s(&src), s(&build), s(&prefix), s(&deps));
    let subst =
        move |t: &str| t.replace("@SRC@", &s_src).replace("@BUILD@", &s_build).replace("@PREFIX@", &s_prefix).replace("@DEPS@", &s_deps);
    let fixture = cmake_bt_harness::fixture_dir("fetch");
    cmake_bt_harness::copy_tree(&fixture.join("source"), &src, &subst);
    cmake_bt_harness::copy_tree(&fixture.join("build"), &build, &subst);
    std::fs::create_dir_all(&prefix).unwrap();
    std::fs::create_dir_all(&deps).unwrap();
    let count = |run: &Run| -> serde_json::Value {
        let v: serde_json::Value = serde_json::from_str(property(cdx(run), "waybill:cmake-build-tree-coverage").unwrap()).unwrap();
        v["build-trees"].clone()
    };
    let without = scan(&src, &["--cmake-build-tree", build.to_str().unwrap()], &[], true);
    let members = [file("CMakeLists.txt", b"cmake_minimum_required(VERSION 3.20)\nproject(waybill_fixture_member)\n")];
    std::fs::write(src.join("waybill-fixture-member.tar"), tar(&members)).unwrap();
    let with = scan(&src, &["--cmake-build-tree", build.to_str().unwrap()], &[], true);
    assert_eq!(count(&without), serde_json::json!(1));
    assert_eq!(count(&with), count(&without), "the member read the build tree again");
}

/// The member's files sit at the tar's root. The count is
/// `measurements/paths.md`'s, recorded at the base from the merge's DEBUG
/// lines (`archive sub-scan value not merged`).
#[test]
fn s1723_archive_members_combine_as_today() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    archive_tree(&root);
    // Canonical: under a linked root the merge and `pass:workspace-member`
    // disagree (#1977), and macOS's temp directory is under a link.
    let root = std::fs::canonicalize(&root).unwrap();
    let run = scan(
        &root,
        &[],
        &[("RUST_LOG", "info,waybill::scan_fs::archive::merge=debug"), ("PATH", NO_TOOLS_PATH)],
        true,
    );
    let m = masks(&[(&root, "<root>")]);
    save_docs("archive-members", &run, &m);
    let line = archives_line(&run.stderr);
    check("archive-members/archives.info.txt", &masked(&m, &line));
    let dropped: Vec<&str> = run
        .stderr
        .lines()
        .filter(|l| l.contains("archive sub-scan value not merged"))
        .filter_map(|l| l.split_once("field=").map(|(_, f)| f.split_whitespace().next().unwrap_or("")))
        .collect();
    assert_eq!(count(&line, "summaries_not_merged"), MEMBER_PARENT_ONLY, "dropped: {dropped:?}\n{line}");
    let toolchains = property(cdx(&run), "waybill:go-toolchain-detected").unwrap_or_else(|| panic!("no C136"));
    assert!(toolchains.contains("waybill-fixture-member.tar!/goroot"), "{toolchains}");
}

/// `summaries_not_merged` on the archive case, 7: the seven parent-only
/// values the member produced, each named by a DEBUG line: the Go transitive
/// coverage, fallback count, cache warming, `go mod why` status and
/// workspace mode, Helm's mode, and the Maven coordinate. Spec 2003 (#1979):
/// the CMake find coverage (C237), the eighth at spec 1723, now sums.
///
/// The member's os-release fields are dropped without being counted.
const MEMBER_PARENT_ONLY: usize = 7;

#[test]
fn s1723_a_scan_target_jar_is_the_document_root() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    put(&root, SCAN_TARGET_JAR, &scan_target_jar());
    let run = scan(&root, &[], &[], true);
    let component = &cdx(&run)["metadata"]["component"];
    assert_eq!(component["name"], "waybill-fixture-app", "{component}");
    // Spec 1972 (#1980): the same subject in all three formats, named by
    // its package URL.
    let purl = "pkg:maven/dev.waybill.fixture/waybill-fixture-app@1.0.0";
    assert_eq!(component["bom-ref"], purl);
    assert!(cdx(&run)["dependencies"].as_array().unwrap().iter().any(|d| d["ref"] == purl));
    let doc = |name: &str| &run.docs.iter().find(|(n, _)| n == name).unwrap().1;
    let spdx = doc("o.spdx.json");
    let described = spdx["documentDescribes"][0].as_str().unwrap();
    assert!(
        spdx["packages"].as_array().unwrap().iter().any(|p| p["SPDXID"] == described
            && p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceLocator"] == purl)),
        "SPDX 2.3 describes {described}"
    );
    let graph = doc("o.spdx3.json")["@graph"].as_array().unwrap();
    let root_iri = graph.iter().find(|e| e["type"] == "SpdxDocument").unwrap()["rootElement"][0].clone();
    assert!(graph.iter().any(|e| e["spdxId"] == root_iri && e["software_packageUrl"] == purl));
    save_docs("maven-coordinate", &run, &masks(&[(&root, "<root>")]));
}
