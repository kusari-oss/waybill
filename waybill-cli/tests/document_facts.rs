//! Spec 1722 (#1834, emitter side, part 1): the document facts reach the
//! emitters through one fact set. Three cases no committed suite pinned byte
//! for byte, saved at the base commit `ef567b5b` before any production
//! change (`WAYBILL_UPDATE_DOCUMENT_FACTS=1` rewrites them):
//!
//! - **`archive-members`:** a parent and a `.tar` member. Both have a
//!   `.gitmodules` (C222) and a CMake `file(DOWNLOAD)` (C229), so the merge
//!   sums them. The member alone has Gradle, Haskell and Pants projects and
//!   divergent crates, so the merge drops each and counts it in
//!   `summaries_not_merged` (the archives INFO line, saved too).
//! - **`split`:** two project directories under `--split=directory`. Every
//!   split document carries the scan's document rows.
//! - **`anchors-with-supplement`:** a top-level git submodule (the reader's
//!   root anchor) and a supplement declaring its own root anchor.
//!
//! Each case scans once.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, tar};
use common::git_fixture::GitFixture;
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

/// C222: a `.gitmodules` the reader sees. Outside a git repository each
/// entry is skipped with its reason, and the record is still written.
const GITMODULES: &str = "[submodule \"third_party/waybill-fixture-sub\"]\n\tpath = third_party/waybill-fixture-sub\n\turl = https://example.invalid/waybill-fixture-sub.git\n";

/// C229: one literal `file(DOWNLOAD)`.
fn cmake(url: &str) -> String {
    format!(
        "cmake_minimum_required(VERSION 3.20)\nproject(waybill-fixture-cm)\nfile(DOWNLOAD {url} ${{CMAKE_BINARY_DIR}}/waybill-fixture.tar.gz)\n"
    )
}

/// Spec 1690's Gradle, Pants (JVM) and Haskell trees
/// (`scan_fs/package_db/mod.rs`'s `tree_with_haskell`).
const GRADLE_LOCK: &str = "dev.waybill.fixture:waybill-fixture-lib:1.2.3=runtimeClasspath\nempty=\n";
const PANTS_JVM_LOCK: &str = "# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---\n# {\n#   \"version\": 1,\n#   \"generated_with_requirements\": []\n# }\n# --- END PANTS LOCKFILE METADATA ---\n\n[[entries]]\ndirectDependencies = []\ndependencies = []\nfile_name = \"waybill-fixture-jvm-1.0.0.jar\"\n\n[entries.coord]\ngroup = \"dev.waybill.fixture\"\nartifact = \"waybill-fixture-jvm\"\nversion = \"1.0.0\"\n\n[entries.file_digest]\nfingerprint = \"0000000000000000000000000000000000000000000000000000000000000001\"\nserialized_bytes_length = 1000\n";
const CABAL: &str = "cabal-version: 2.4\nname: waybill-fixture-hs\nversion: 0.1.0\n\nlibrary\n  build-depends: base, waybill-fixture-dep >=1.0, {{ not a dependency }}\n";

/// `tests/cataloger_errors.rs`'s divergent crates: one PURL, two contents.
fn divergent_cargo(extra: &str) -> String {
    format!("[package]\nname = \"waybill-fixture-twin\"\nversion = \"1.0.0\"\n\n[dependencies]\nwaybill-fixture-dep = \"1\"\n{extra}")
}

fn archive_tree(root: &Path) {
    put(root, ".gitmodules", GITMODULES.as_bytes());
    put(root, "CMakeLists.txt", cmake("https://example.invalid/waybill-fixture-parent.tar.gz").as_bytes());
    let members = vec![
        file(".gitmodules", GITMODULES.as_bytes()),
        file("CMakeLists.txt", cmake("https://example.invalid/waybill-fixture-member.tar.gz").as_bytes()),
        file("jvmapp/gradle.lockfile", GRADLE_LOCK.as_bytes()),
        file("jvmapp/build.gradle", b"plugins { id 'java' }\n"),
        file("3rdparty/jvm/default.lock", PANTS_JVM_LOCK.as_bytes()),
        file("hs/waybill-fixture-hs.cabal", CABAL.as_bytes()),
        file("crates/waybill-fixture-twin/Cargo.toml", divergent_cargo("").as_bytes()),
        file(
            "mirrors/waybill-fixture-twin/Cargo.toml",
            divergent_cargo("waybill-fixture-other = \"1\"\n").as_bytes(),
        ),
    ];
    std::fs::write(root.join("waybill-fixture-member.tar"), tar(&members)).unwrap();
}

/// Two crates, so `--split=directory` finds boundaries (a `.cabal` or a
/// Gradle project alone gives none, and the split falls back to one
/// document); the other files produce the document rows.
fn split_tree(root: &Path) {
    for c in ["a", "b"] {
        put(root, &format!("{c}/Cargo.toml"), format!("[package]\nname = \"waybill-fixture-{c}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").as_bytes());
        put(root, &format!("{c}/src/main.rs"), b"fn main() {}\n");
    }
    put(root, "hs/waybill-fixture-hs.cabal", CABAL.as_bytes());
    put(root, "jvmapp/gradle.lockfile", GRADLE_LOCK.as_bytes());
    put(root, "jvmapp/build.gradle", b"plugins { id 'java' }\n");
    put(root, "3rdparty/jvm/default.lock", PANTS_JVM_LOCK.as_bytes());
    put(root, ".gitmodules", GITMODULES.as_bytes());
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

/// One scan, `--offline`, with deps.dev and ClearlyDefined off. `env` adds
/// variables (the git fixture's, `RUST_LOG`).
fn scan(root: &Path, extra: &[&str], env: &[(&str, &Path)], split: bool) -> Run {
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
        .args(["--offline", "sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--path"])
        .arg(root)
        .args(["--format", FORMATS]);
    for (k, v) in env {
        cmd.env(k, v);
    }
    if split {
        cmd.arg("--output-dir").arg(out.path());
    } else {
        for (fmt, name) in [("cyclonedx-json", "o.cdx.json"), ("spdx-2.3-json", "o.spdx.json"), ("spdx-3-json", "o.spdx3.json")] {
            cmd.arg("--output").arg(format!("{fmt}={}", out.path().join(name).display()));
        }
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/document_facts")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_DOCUMENT_FACTS").is_some()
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
/// `.tmp`).
fn masked(masks: &[(String, &'static str)], text: &str) -> String {
    let mut s = text.to_string();
    for (path, name) in masks {
        s = s.replace(path.as_str(), name);
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(i) = rest.find(".tmp") {
        out.push_str(&rest[..i + 4]);
        let tail = &rest[i + 4..];
        let n = tail.chars().take_while(char::is_ascii_alphanumeric).count();
        if n == 6 {
            out.push_str("<rand>");
            rest = &tail[n..];
        } else {
            rest = tail;
        }
    }
    out.push_str(rest);
    out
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

// ---------------------------------------------------------------------
// Cases
// ---------------------------------------------------------------------

/// The member's C222 and C229 sum with the parent's; its Gradle, Haskell,
/// Pants and divergence values are dropped and counted. The member's files
/// sit at the tar's root, because the Pants JVM reader finds lockfiles
/// relative to the scan root (under a `member/` prefix it found none). The
/// count is `measurements/paths.md`'s, recorded at the base from the
/// merge's DEBUG lines (`archive sub-scan value not merged`).
#[test]
fn s1722_archive_members_combine_by_their_rules() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    archive_tree(&root);
    // Scanned by its canonical path. Through a symlink (macOS's temp
    // directory is under `/var`, a link to `/private/var`) the member's twin
    // crate loses `waybill:workspace-member`, so the document would differ
    // between hosts. That predates this spec (#1977).
    let root = std::fs::canonicalize(&root).unwrap();
    let debug = Path::new("info,waybill::scan_fs::archive::merge=debug");
    let run = scan(&root, &[], &[("RUST_LOG", debug)], false);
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
    let cdx = &run.docs.iter().find(|(n, _)| n == "o.cdx.json").unwrap().1;
    for row in ["waybill:git-submodule-coverage", "waybill:declared-downloads"] {
        assert!(property(cdx, row).is_some(), "{row} absent");
    }
}

/// `summaries_not_merged` on the archive case at the base (T002).
const MEMBER_PARENT_ONLY: usize = 4;

#[test]
fn s1722_every_split_document_carries_the_document_rows() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    split_tree(&root);
    let run = scan(&root, &["--split=directory"], &[], true);
    let cdx: Vec<&Value> =
        run.docs.iter().filter(|(n, _)| n.ends_with(".cdx.json")).map(|(_, v)| v).collect();
    assert!(cdx.len() >= 2, "{:?}", run.docs.iter().map(|d| &d.0).collect::<Vec<_>>());
    for d in &cdx {
        for row in ["waybill:cabal-entries-skipped", "waybill:gradle-resolution-tier", "waybill:resolve-ownership", "waybill:git-submodule-coverage"] {
            assert!(property(d, row).is_some(), "{row} absent from a split document");
        }
    }
    save_docs("split", &run, &masks(&[(&root, "<root>")]));
}

/// The submodule's anchor (the reader's) and the supplement's are both
/// dependencies of the document root.
#[test]
fn s1722_reader_and_supplement_anchors_both_reach_the_root() {
    // The fixture's commits would carry the time they were made, and the
    // SPDX IDs hash the PURL, which holds the pinned commit. Fixed dates make
    // every hash stable. Set for this process only: nextest runs each test
    // in a process of its own, and the fixture's `git` inherits them.
    std::env::set_var("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z");
    std::env::set_var("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z");
    let fx = GitFixture::new();
    fx.repo("dep");
    fx.repo("app");
    fx.add_submodule("app", "dep", "third_party/waybill-fixture-dep");
    let app = fx.path("app");
    fx.git(&app, &["config", "-f", ".gitmodules", "submodule.third_party/waybill-fixture-dep.url", "https://github.com/waybill-org/waybill-fixture-dep.git"]);
    // Spec 1977: folded into the commit that added the submodule, so no
    // commit in the history records the submodule's temporary path. The
    // app's `HEAD` is then the same on every run, and so is the repository
    // subject this scan names from it (`pkg:generic/app@<HEAD>`).
    fx.git(&app, &["commit", "-q", "-a", "--amend", "--no-edit"]);
    let supplement = fx.home().join("waybill-fixture-supplement.cdx.json");
    std::fs::write(
        &supplement,
        r#"{"bomFormat":"CycloneDX","specVersion":"1.6",
            "metadata":{"component":{"type":"application","name":"waybill-fixture-app","purl":"pkg:github/waybill-fixture/app@v1","bom-ref":"pkg:github/waybill-fixture/app@v1"}},
            "components":[{"type":"library","name":"waybill-fixture-vendored","version":"2.3.4","purl":"pkg:github/waybill-fixture/vendored@v2.3.4","bom-ref":"pkg:github/waybill-fixture/vendored@v2.3.4"}],
            "dependencies":[{"ref":"pkg:github/waybill-fixture/app@v1","dependsOn":["pkg:github/waybill-fixture/vendored@v2.3.4"]}]}"#,
    )
    .unwrap();
    let gitconfig = fx.home().join(".gitconfig");
    let run = scan(
        &app,
        &["--supplement-cdx", supplement.to_str().unwrap()],
        &[("GIT_CONFIG_NOSYSTEM", Path::new("1")), ("GIT_CONFIG_GLOBAL", &gitconfig)],
        false,
    );
    let cdx = &run.docs.iter().find(|(n, _)| n == "o.cdx.json").unwrap().1;
    let root_ref = cdx["metadata"]["component"]["bom-ref"].as_str().unwrap();
    let root_deps: Vec<&str> = cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ref"] == root_ref)
        .and_then(|d| d["dependsOn"].as_array())
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    assert!(root_deps.iter().any(|d| d.contains("waybill-fixture/vendored")), "supplement anchor: {root_deps:?}");
    assert!(root_deps.iter().any(|d| d.contains("waybill-fixture-dep")), "reader anchor: {root_deps:?}");
    save_docs("anchors-with-supplement", &run, &masks(&[(&app, "<app>"), (&fx.home(), "<home>")]));
}
