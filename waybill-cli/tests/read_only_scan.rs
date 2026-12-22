//! Spec 1975 (#2035): a scan does not write into the tree it scans.
//!
//! The trees are tagged git repositories built in code, scanned with the
//! host's `go` and `cargo`; a case whose tool is missing prints
//! `S1975-TOOLCHAIN-ABSENT: <tool>` and returns. Go modules come from a
//! `GOPROXY=file://…` directory the test writes (zips built with the `zip`
//! crate, as `scan_maven_executable_jar.rs` does), and `go mod download`
//! fills a per-test module cache so `--offline` scans find them.
//!
//! Each case's three documents and its classifier summary line were saved
//! at the base commit (`WAYBILL_UPDATE_READ_ONLY_SCAN=1` rewrites them);
//! what the base binary wrote into each tree is recorded in
//! `specs/1975-read-only-scan/measurements/base_tree_changes.md`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::put;
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;
use sha2::{Digest, Sha256};

// ---------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------

fn tool(name: &str) -> bool {
    let ok = Command::new(name).arg(if name == "cargo" { "--version" } else { "version" }).output().is_ok_and(|o| o.status.success());
    if !ok {
        println!("S1975-TOOLCHAIN-ABSENT: {name}");
    }
    ok
}

fn real_home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap())
}

// ---------------------------------------------------------------------
// A Go module proxy and cache
// ---------------------------------------------------------------------

const DEP: &str = "example.com/waybill-fixture-dep";
const LEAF: &str = "example.com/waybill-fixture-leaf";

/// One module version in the file proxy: `go.mod` and one `.go` file.
fn proxy_module(proxy: &Path, path: &str, version: &str, go_file: &str) {
    let at = proxy.join(path).join("@v");
    std::fs::create_dir_all(&at).unwrap();
    let go_mod = format!("module {path}\n\ngo 1.22\n");
    std::fs::write(at.join("list"), format!("{version}\n")).unwrap();
    std::fs::write(at.join(format!("{version}.info")), format!("{{\"Version\":\"{version}\",\"Time\":\"2024-01-01T00:00:00Z\"}}")).unwrap();
    std::fs::write(at.join(format!("{version}.mod")), &go_mod).unwrap();
    let file = std::fs::File::create(at.join(format!("{version}.zip"))).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let prefix = format!("{path}@{version}");
    for (name, body) in [("go.mod", go_mod.as_str()), ("x.go", go_file)] {
        zip.start_file(format!("{prefix}/{name}"), options).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

/// The environment every Go-related scan and setup step shares.
struct GoEnv {
    _dir: tempfile::TempDir,
    proxy: PathBuf,
    cache: PathBuf,
    gopath: PathBuf,
    /// `go.sum` lines, by module, as `go mod download -json` reports them.
    sums: BTreeMap<String, (String, String)>,
}

impl GoEnv {
    fn new() -> GoEnv {
        let dir = tempfile::tempdir().unwrap();
        let proxy = dir.path().join("proxy");
        let cache = dir.path().join("modcache");
        let gopath = dir.path().join("gopath");
        proxy_module(&proxy, LEAF, "v1.0.0", "package leaf\n");
        proxy_module(&proxy, DEP, "v1.0.0", &format!("package dep\n\nimport _ \"{LEAF}\"\n"));
        let mut env = GoEnv { _dir: dir, proxy, cache, gopath, sums: BTreeMap::new() };
        let mut cmd = Command::new("go");
        env.apply(&mut cmd);
        cmd.args(["mod", "download", "-json", &format!("{DEP}@v1.0.0"), &format!("{LEAF}@v1.0.0")]).current_dir(env._dir.path());
        let o = cmd.output().unwrap();
        assert!(o.status.success(), "go mod download: {}", String::from_utf8_lossy(&o.stderr));
        let text = String::from_utf8(o.stdout).unwrap();
        for chunk in text.split("\n}\n").filter(|c| !c.trim().is_empty()) {
            let v: Value = serde_json::from_str(&format!("{chunk}\n}}")).unwrap();
            env.sums.insert(v["Path"].as_str().unwrap().to_string(), (v["Sum"].as_str().unwrap().to_string(), v["GoModSum"].as_str().unwrap().to_string()));
        }
        env
    }

    fn apply(&self, cmd: &mut Command) {
        cmd.env("GOPROXY", format!("file://{}", self.proxy.display()))
            .env("GOSUMDB", "off")
            .env("GOMODCACHE", &self.cache)
            .env("GOPATH", &self.gopath)
            .env("GOFLAGS", "-modcacherw")
            .env("GOTOOLCHAIN", "local")
            .env_remove("GOWORK");
    }

    /// `go.sum` with `dep`'s two lines and `leaf`'s `/go.mod` line, but not
    /// `leaf`'s `h1:` line, which `go list all` needs.
    fn incomplete_go_sum(&self) -> String {
        let (dep_h1, dep_mod) = &self.sums[DEP];
        let (_, leaf_mod) = &self.sums[LEAF];
        format!("{DEP} v1.0.0 {dep_h1}\n{DEP} v1.0.0/go.mod {dep_mod}\n{LEAF} v1.0.0/go.mod {leaf_mod}\n")
    }
}

/// A module requiring `dep` (and `leaf`, indirect), importing `dep`.
fn go_module(root: &Path, dir: &str, name: &str, go_sum: &str) {
    put(root, &format!("{dir}/go.mod"), format!("module example.com/waybill-fixture-{name}\n\ngo 1.22\n\nrequire (\n\t{DEP} v1.0.0\n\t{LEAF} v1.0.0 // indirect\n)\n").as_bytes());
    put(root, &format!("{dir}/main.go"), format!("package main\n\nimport _ \"{DEP}\"\n\nfunc main() {{}}\n").as_bytes());
    put(root, &format!("{dir}/go.sum"), go_sum.as_bytes());
}

// ---------------------------------------------------------------------
// Cases
// ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Net {
    Online,
    Offline,
}

struct Case {
    name: &'static str,
    /// The scan root, relative to the case's top directory.
    root: &'static str,
    net: Net,
    tool: &'static str,
    env: &'static [(&'static str, &'static str)],
}

const CASES: &[Case] = &[
    Case { name: "go-workspace-online", root: "tree", net: Net::Online, tool: "go", env: &[] },
    Case { name: "go-workspace-offline", root: "tree", net: Net::Offline, tool: "go", env: &[] },
    Case { name: "go-module-offline", root: "tree", net: Net::Offline, tool: "go", env: &[] },
    Case { name: "go-module-online", root: "tree", net: Net::Online, tool: "go", env: &[] },
    Case { name: "go-above-root-offline", root: "tree/a", net: Net::Offline, tool: "go", env: &[] },
    Case { name: "go-gowork-off-offline", root: "tree", net: Net::Offline, tool: "go", env: &[("GOWORK", "off")] },
    Case { name: "cargo-stale", root: "tree", net: Net::Online, tool: "cargo", env: &[] },
    Case { name: "cargo-fresh", root: "tree", net: Net::Online, tool: "cargo", env: &[] },
    Case { name: "plugin", root: "tree", net: Net::Offline, tool: "git", env: &[] },
];

fn case(name: &str) -> &'static Case {
    CASES.iter().find(|c| c.name == name).unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
        .args(["-c", "user.email=waybill-fixture@example.com", "-c", "user.name=waybill-fixture", "-c", "init.defaultBranch=main"])
        // No background maintenance: after a commit git starts a detached
        // process that holds .git/objects/maintenance.lock for a moment, and a
        // scan that checks its root is unchanged sees it come or go.
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        // Spec 1977: a fixed date makes the tree's commit, and so the
        // repository subject's version, the same on every run.
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

fn gitify(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", "init"]);
    git(dir, &["tag", "v1.0.0"]);
}

fn cargo(dir: &Path, args: &[&str]) {
    let o = Command::new("cargo").args(args).current_dir(dir).output().unwrap();
    assert!(o.status.success(), "cargo {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

/// Builds the case's tree under `top`. Go cases use `go`.
fn build(c: &Case, top: &Path, go: Option<&GoEnv>) {
    let tree = top.join("tree");
    match c.name {
        "go-workspace-online" | "go-workspace-offline" | "go-above-root-offline" | "go-gowork-off-offline" => {
            put(&tree, "go.work", b"go 1.22\n\nuse ./a\n");
            go_module(&tree, "a", "a", &go.unwrap().incomplete_go_sum());
        }
        "go-module-offline" | "go-module-online" => {
            go_module(&tree, ".", "m", &go.unwrap().incomplete_go_sum());
        }
        "cargo-stale" | "cargo-fresh" => {
            // A workspace with one member, so the manifest alone does not
            // decide feature activation (#1302 applies to a lone package).
            put(&tree, "Cargo.toml", b"[workspace]\nmembers = [\"app\"]\nresolver = \"2\"\n");
            let app = "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nwaybill-fixture-opt = { path = \"../opt\", optional = true }\n";
            put(&tree, "app/Cargo.toml", app.as_bytes());
            put(&tree, "app/src/main.rs", b"fn main() {}\n");
            for lib in ["opt", "opt2"] {
                put(&tree, &format!("{lib}/Cargo.toml"), format!("[package]\nname = \"waybill-fixture-{lib}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").as_bytes());
                put(&tree, &format!("{lib}/src/lib.rs"), b"");
            }
            cargo(&tree, &["generate-lockfile", "--offline"]);
            if c.name == "cargo-stale" {
                // A dependency added after locking: the usual stale lock.
                let more = format!("{app}waybill-fixture-opt2 = {{ path = \"../opt2\", optional = true }}\n");
                std::fs::write(tree.join("app/Cargo.toml"), more).unwrap();
            }
        }
        "plugin" => {
            put(&tree, "waybill-fixture.deps", b"waybill-fixture-app 1.0.0\n");
        }
        other => panic!("no case {other}"),
    }
    gitify(&tree);
}

// ---------------------------------------------------------------------
// The tree record
// ---------------------------------------------------------------------

/// Every file and directory under `dir`, `.git` included, with a content
/// hash for files. Symlinks are listed, not followed.
fn listing(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            let rel = p.strip_prefix(dir).unwrap().to_string_lossy().into_owned();
            let meta = std::fs::symlink_metadata(&p).unwrap();
            if meta.is_dir() {
                out.insert(rel, "dir".into());
                stack.push(p);
            } else if meta.file_type().is_symlink() {
                out.insert(rel, format!("link {}", std::fs::read_link(&p).unwrap().display()));
            } else {
                out.insert(rel, format!("{:x}", Sha256::digest(std::fs::read(&p).unwrap())));
            }
        }
    }
    out
}

/// What changed between two listings: `<path> (created|changed|removed)`.
fn changes(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<String> {
    let mut out = Vec::new();
    for (p, v) in after {
        match before.get(p) {
            None => out.push(format!("{p} (created)")),
            Some(b) if b != v => out.push(format!("{p} (changed)")),
            _ => {}
        }
    }
    for p in before.keys().filter(|p| !after.contains_key(*p)) {
        out.push(format!("{p} (removed)"));
    }
    out.sort();
    out
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    docs: Vec<(String, Value)>,
    /// Files created, changed or removed under the case's top directory.
    changes: Vec<String>,
    /// The classifier's summary line, its timing removed.
    classifier: Option<String>,
    status: i32,
    stderr: String,
    masks: Vec<(String, &'static str)>,
}

impl Run {
    fn cdx(&self) -> &Value {
        &self.docs.iter().find(|(n, _)| n == "o.cdx.json").unwrap().1
    }
}

/// Builds the case and scans it. `None` when its tool is missing.
fn run_case(name: &str) -> Option<Run> {
    run_case_with(name, |_| {}, |_| {})
}

/// `prepare` runs on the case's top directory after the tree is built;
/// `extra` adjusts the scan's command.
fn run_case_with(name: &str, prepare: impl FnOnce(&Path), extra: impl FnOnce(&mut Command)) -> Option<Run> {
    let c = case(name);
    if !tool(c.tool) || !tool("git") {
        return None;
    }
    let go = (c.tool == "go").then(GoEnv::new);
    let dir = tempfile::tempdir().unwrap();
    let top = dir.path().join("waybill-fixture-case");
    std::fs::create_dir_all(&top).unwrap();
    build(c, &top, go.as_ref());
    prepare(&top);
    let root = top.join(c.root);
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();

    let before = listing(&top);
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    // The scan gets an empty HOME; the tools keep their own homes.
    cmd.env("HOME", home.path())
        .env("RUSTUP_HOME", std::env::var_os("RUSTUP_HOME").unwrap_or_else(|| real_home().join(".rustup").into()))
        .env("CARGO_HOME", std::env::var_os("CARGO_HOME").unwrap_or_else(|| real_home().join(".cargo").into()))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env("RUST_LOG", "info")
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .env_remove("WAYBILL_OFFLINE");
    if let Some(g) = &go {
        g.apply(&mut cmd);
    }
    for (k, v) in c.env {
        cmd.env(k, v);
    }
    if c.net == Net::Offline {
        cmd.arg("--offline");
    }
    cmd.args(["sbom", "scan", "--no-deep-hash", "--no-deps-dev", "--no-clearly-defined", "--path"]).arg(&root);
    if go.is_some() {
        // Spec 1990: the case's module cache stands in for the host's, so
        // `go mod why` gets past its preflight and the root check covers it.
        cmd.arg("--go-host-cache");
    }
    if c.tool == "cargo" {
        // Spec 1990 (#2134): the cargo cases are about `cargo metadata`,
        // which runs only with this.
        cmd.arg("--cargo-host-cache");
    }
    cmd.args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"]);
    for (fmt, file) in [("cyclonedx-json", "o.cdx.json"), ("spdx-2.3-json", "o.spdx.json"), ("spdx-3-json", "o.spdx3.json")] {
        cmd.arg("--output").arg(format!("{fmt}={}", out.path().join(file).display()));
    }
    extra(&mut cmd);
    let o = cmd.output().unwrap();
    let after = listing(&top);
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    let classifier = stderr.lines().find(|l| l.contains("go-mod-why classification:")).map(|l| {
        let l = &l[l.find("go-mod-why classification:").unwrap()..];
        l.split_whitespace().filter(|w| !w.starts_with("elapsed_ms=")).collect::<Vec<_>>().join(" ")
    });
    let mut docs: Vec<(String, Value)> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (p.file_name().unwrap().to_string_lossy().into_owned(), serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap())
        })
        .collect();
    docs.sort_by(|a, b| a.0.cmp(&b.0));
    let mut mask_paths: Vec<(&Path, &'static str)> = vec![(&top, "<top>"), (home.path(), "<home>")];
    if let Some(g) = &go {
        mask_paths.push((g._dir.path(), "<goenv>"));
    }
    let run = Run {
        docs,
        changes: changes(&before, &after),
        classifier,
        status: o.status.code().unwrap_or(-1),
        stderr,
        masks: masks(&mask_paths),
    };
    // Go leaves module-cache directories read-only; make the temp tree removable.
    let _ = Command::new("chmod").args(["-R", "u+w"]).arg(dir.path()).status();
    Some(run)
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

fn baselines_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/read_only_scan")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_READ_ONLY_SCAN").is_some()
}

/// The saved baseline is `want`, this run's text is `actual`
/// (`assert_eq!`'s left and right).
fn check(name: &str, actual: &str) {
    let path = baselines_dir().join(name);
    if updating() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the saved baseline (left: baseline, right: this run)");
}

fn masks(paths: &[(&Path, &'static str)]) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    for (p, n) in paths {
        out.push((p.to_str().unwrap().to_string(), *n));
        if let Ok(c) = std::fs::canonicalize(p) {
            out.push((c.to_str().unwrap().to_string(), *n));
        }
    }
    out.sort_by_key(|m| std::cmp::Reverse(m.0.len()));
    out
}

fn masked(masks: &[(String, &'static str)], text: &str) -> String {
    let mut s = text.to_string();
    for (path, name) in masks {
        s = s.replace(path.as_str(), name);
    }
    s
}

/// Each case's three documents and its classifier summary line.
#[test]
fn baselines() {
    for c in CASES {
        let Some(run) = run_case(c.name) else { continue };
        assert_eq!(run.status, 0, "{}: {}", c.name, run.stderr);
        for (file, doc) in &run.docs {
            let v = mask_nondeterministic(doc);
            check(&format!("{}/{file}", c.name), &masked(&run.masks, &(serde_json::to_string_pretty(&v).unwrap() + "\n")));
        }
        check(&format!("{}/classifier.txt", c.name), &(run.classifier.clone().unwrap_or_else(|| "(none)".into()) + "\n"));
        println!("{}: changes {:?}", c.name, run.changes);
    }
}

// ---------------------------------------------------------------------
// User Story 1: a Go scan leaves the tree unchanged
// ---------------------------------------------------------------------

#[test]
fn us1_go_scans_leave_the_tree_unchanged() {
    for name in ["go-workspace-online", "go-workspace-offline", "go-module-offline", "go-module-online", "go-above-root-offline", "go-gowork-off-offline"] {
        let Some(run) = run_case(name) else { return };
        assert_eq!(run.status, 0, "{name}: {}", run.stderr);
        assert!(run.changes.is_empty(), "{name}: the scan changed {:?}", run.changes);
    }
}

/// The spec's edge case: a read-only tree gives the verdicts a writable one
/// does, since nothing needs writing.
#[test]
fn us1_a_read_only_tree_gives_the_same_verdicts() {
    let Some(writable) = run_case("go-workspace-online") else { return };
    let Some(read_only) = run_case_with(
        "go-workspace-online",
        |top| {
            let o = Command::new("chmod").args(["-R", "a-w"]).arg(top.join("tree")).status().unwrap();
            assert!(o.success());
        },
        |_| {},
    ) else {
        return;
    };
    assert_eq!(read_only.status, 0, "{}", read_only.stderr);
    assert!(writable.classifier.is_some());
    assert_eq!(read_only.classifier, writable.classifier, "(left: read-only tree, right: writable tree)");
    assert!(read_only.changes.is_empty(), "{:?}", read_only.changes);
}

/// FR-008: a `go` child still running after its caller stopped waiting for
/// it leaves no scratch behind. A fake `go` sleeps past a 200 ms classifier
/// budget; the test waits for every fake child to finish, so none outlives
/// the test.
#[test]
fn us1_a_timed_out_child_leaves_no_scratch() {
    let fake = tempfile::tempdir().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let log = fake.path().join("calls");
    std::fs::write(
        fake.path().join("go"),
        format!(
            "#!/bin/sh\nif [ \"$1\" = version ]; then echo 'go version go1.27.3 waybill-fixture'; exit 0; fi\necho start >> '{log}'\nsleep 2\necho end >> '{log}'\nexit 1\n",
            log = log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(fake.path().join("go"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", fake.path().display(), std::env::var("PATH").unwrap_or_default());
    let tmp_path = tmp.path().to_path_buf();
    let Some(run) = run_case_with(
        "go-workspace-online",
        |_| {},
        |cmd| {
            cmd.env("PATH", &path).env("TMPDIR", &tmp_path).env("WAYBILL_GO_MOD_WHY_BUDGET_MS", "200");
        },
    ) else {
        return;
    };
    assert_eq!(run.status, 0, "{}", run.stderr);
    let scratch_dirs = || -> Vec<String> {
        std::fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
            .filter(|n| n.starts_with("waybill-scratch-"))
            .collect()
    };
    assert!(scratch_dirs().is_empty(), "after the scan: {:?}", scratch_dirs());
    // Wait for every fake child to end (each logs start and end).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let (starts, ends) = (text.matches("start").count(), text.matches("end").count());
        if starts > 0 && starts == ends {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "fake go children did not finish: {text:?}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(scratch_dirs().is_empty(), "after the children ended: {:?}", scratch_dirs());
    assert!(run.stderr.contains("budget"), "the classifier timed out: {}", run.stderr.lines().filter(|l| l.contains("go-mod-why")).collect::<Vec<_>>().join("\n"));
}

/// FR-002, FR-004: when the scratch cannot be made (here, a temporary
/// directory the scan cannot write), the `go` children are not run in the
/// tree instead; the classifier records `scratch-unavailable`.
#[test]
fn us1_no_scratch_means_the_child_is_not_run() {
    let tmp = tempfile::tempdir().unwrap();
    let locked = tmp.path().join("waybill-fixture-read-only-tmp");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o555)).unwrap();
    if std::fs::write(locked.join("probe"), "x").is_ok() {
        println!("S1975-MODE-TESTS-SKIPPED: permissions do not bind (running as root)");
        return;
    }
    let Some(run) = run_case_with("go-workspace-online", |_| {}, |cmd| {
        cmd.env("TMPDIR", &locked);
    }) else {
        return;
    };
    std::fs::set_permissions(&locked, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert!(run.changes.is_empty(), "{:?}", run.changes);
    let classifier = run.classifier.as_deref().unwrap_or("");
    assert!(classifier.contains("skipped=scratch-unavailable"), "{classifier}");
    let reason = run.cdx()["metadata"]["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "waybill:go-mod-why-reason")
        .and_then(|p| p["value"].as_str());
    assert_eq!(reason, Some("scratch-unavailable"));
}

// ---------------------------------------------------------------------
// User Story 2: a stale Cargo.lock is not rewritten
// ---------------------------------------------------------------------

/// Every component, nested ones included.
fn cdx_components(cdx: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = cdx["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn props(c: &Value) -> BTreeMap<&str, &str> {
    c["properties"].as_array().into_iter().flatten().filter_map(|p| Some((p["name"].as_str()?, p["value"].as_str()?))).collect()
}

#[test]
fn us2_a_stale_cargo_lock_is_not_rewritten() {
    let Some(run) = run_case("cargo-stale") else { return };
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert!(run.changes.is_empty(), "the scan changed {:?}", run.changes);
    let opt = cdx_components(run.cdx()).into_iter().find(|c| c["name"] == "waybill-fixture-opt").unwrap_or_else(|| panic!("no optional component: {:?}", cdx_components(run.cdx()).iter().map(|c| (c["purl"].as_str(), c["scope"].as_str())).collect::<Vec<_>>()));
    assert_eq!(props(opt).get("waybill:cargo-activation-evidence").copied(), Some("absent-lockfile-stale"));
}

// ---------------------------------------------------------------------
// User Story 3: the test suite catches a scan that writes
// ---------------------------------------------------------------------

const CHECK_ENV: &str = "WAYBILL_CHECK_SCAN_ROOT_UNCHANGED";

/// A fake `go` on `PATH`: `go version` answers; every other call writes
/// `marker` into its working directory and fails.
fn writing_fake_go() -> (tempfile::TempDir, String) {
    let fake = tempfile::tempdir().unwrap();
    std::fs::write(
        fake.path().join("go"),
        "#!/bin/sh\nif [ \"$1\" = version ]; then echo 'go version go1.27.3 waybill-fixture'; exit 0; fi\necho x > marker\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(fake.path().join("go"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", fake.path().display(), std::env::var("PATH").unwrap_or_default());
    (fake, path)
}

/// FR-007's control: a subprocess that writes into the tree makes the scan
/// fail, naming the file, while the outputs are still written.
#[test]
fn us3_a_scan_that_writes_fails_naming_the_file() {
    let (_fake, path) = writing_fake_go();
    let Some(run) = run_case_with("go-workspace-online", |_| {}, |cmd| {
        cmd.env("PATH", &path).env(CHECK_ENV, "1");
    }) else {
        return;
    };
    assert_eq!(run.status, 4, "{}", run.stderr);
    // The fake ran in the member (`go mod graph`) and in the workspace
    // root (the classifier's preflight).
    assert!(run.stderr.contains("error: the scan changed files under the scan root: a/marker (created), marker (created)"), "{}", run.stderr);
    assert_eq!(run.docs.len(), 3, "the outputs are written either way");
}

/// Without the variable, the same write goes unreported: the check is
/// what fails the control.
#[test]
fn us3_without_the_variable_the_write_is_not_checked() {
    let (_fake, path) = writing_fake_go();
    let Some(run) = run_case_with("go-workspace-online", |_| {}, |cmd| {
        cmd.env("PATH", &path).env_remove(CHECK_ENV);
    }) else {
        return;
    };
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert!(run.changes.iter().any(|c| c.ends_with("marker (created)")), "the fake go did write: {:?}", run.changes);
}

/// The scan's own outputs are written after the check's second fingerprint,
/// so an output inside the scan root does not trip it.
#[test]
fn us3_an_output_inside_the_scan_root_is_not_a_write() {
    let Some(run) = run_case_with("go-module-online", |_| {}, |cmd| {
        cmd.env(CHECK_ENV, "1");
    }) else {
        return;
    };
    assert_eq!(run.status, 0, "{}", run.stderr);
    let Some(dumped) = run_case_with("go-module-online", |_| {}, |cmd| {
        // `--dump-catalogers` into a directory inside the scan root.
        let root = cmd.get_args().skip_while(|a| *a != "--path").nth(1).unwrap().to_owned();
        cmd.env(CHECK_ENV, "1").arg("--dump-catalogers").arg(Path::new(&root).join("waybill-fixture-dump"));
    }) else {
        return;
    };
    assert_eq!(dumped.status, 0, "{}", dumped.stderr);
    assert!(dumped.changes.iter().any(|c| c.starts_with("tree/waybill-fixture-dump")), "the dump was written inside the root: {:?}", dumped.changes);
}

// ---------------------------------------------------------------------
// User Story 4: an opt-in subprocess's writes are known
// ---------------------------------------------------------------------

/// A `#!/bin/sh` plugin printing a one-entry cataloger document; with
/// `write`, it first creates `waybill-fixture-plugin-output.txt` in the
/// scan root it is given.
fn plugin_script(dir: &Path, write: bool) -> PathBuf {
    let doc = serde_json::json!({
        "schema": "waybill-cataloger-document/v1", "waybill_version": "0.0.0",
        "cataloger": "waybill-fixture-writer", "status": "ran",
        "entries": [{"purl": "pkg:generic/waybill-fixture-app@1.0.0", "name": "waybill-fixture-app", "version": "1.0.0",
                     "source_path": "waybill-fixture.deps", "sbom_tier": "source"}],
    });
    let before = if write { "echo x > \"$1/waybill-fixture-plugin-output.txt\"" } else { ":" };
    let p = dir.join("waybill-fixture-plugin.sh");
    std::fs::write(&p, format!("#!/bin/sh\n{before}\ncat <<'EOF'\n{doc}\nEOF\n")).unwrap();
    std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    p
}

/// C337 in each format, as the JSON value the document carries.
fn c337(run: &Run) -> [Option<Value>; 3] {
    const KEY: &str = "waybill:scan-root-writes";
    let cdx = run.cdx()["metadata"]["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == KEY)
        .map(|p| serde_json::from_str(p["value"].as_str().unwrap()).unwrap());
    let envelope = |text: &str| -> Option<Value> {
        let v: Value = serde_json::from_str(text).ok()?;
        (v["field"] == KEY).then(|| v["value"].clone())
    };
    let spdx23 = run.docs.iter().find(|(n, _)| n == "o.spdx.json").unwrap().1["annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|a| envelope(a["comment"].as_str()?));
    let spdx3 = run.docs.iter().find(|(n, _)| n == "o.spdx3.json").unwrap().1["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["type"] == "Annotation")
        .find_map(|a| envelope(a["statement"].as_str()?));
    [cdx, spdx23, spdx3]
}

/// FR-006: a plugin cannot be kept from writing, so what it changed under
/// the scan root is recorded (C337), in all three formats, and the
/// test-suite check accepts the recorded files.
#[test]
fn us4_a_plugin_s_writes_are_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let script = plugin_script(dir.path(), true);
    let Some(run) = run_case_with("plugin", |_| {}, |cmd| {
        cmd.env(CHECK_ENV, "1").arg("--plugin").arg(&script);
    }) else {
        return;
    };
    assert_eq!(run.status, 0, "{}", run.stderr);
    let want = serde_json::json!({
        "files": [{"path": "waybill-fixture-plugin-output.txt", "change": "created"}],
        "by": ["plugin:waybill-fixture-writer"],
    });
    let [cdx, spdx23, spdx3] = c337(&run);
    // The CycloneDX property's value is the JSON text of the object.
    assert_eq!(cdx.as_ref(), Some(&want), "CycloneDX");
    assert_eq!(spdx23.map(|v| if v.is_string() { serde_json::from_str(v.as_str().unwrap()).unwrap() } else { v }), Some(want.clone()), "SPDX 2.3");
    assert_eq!(spdx3.map(|v| if v.is_string() { serde_json::from_str(v.as_str().unwrap()).unwrap() } else { v }), Some(want), "SPDX 3");
}

#[test]
fn us4_a_plugin_that_writes_nothing_gives_no_record() {
    let dir = tempfile::tempdir().unwrap();
    let script = plugin_script(dir.path(), false);
    let Some(run) = run_case_with("plugin", |_| {}, |cmd| {
        cmd.arg("--plugin").arg(&script);
    }) else {
        return;
    };
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert_eq!(c337(&run), [None, None, None]);
}

/// Cache warming's `go mod download` wrote `go.work.sum` (research R4);
/// it runs against the scratch copy too.
#[test]
fn us4_cache_warming_leaves_the_tree_unchanged() {
    let Some(run) = run_case_with("go-workspace-online", |_| {}, |cmd| {
        cmd.arg("--warm-go-cache=per-workspace");
    }) else {
        return;
    };
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert!(run.changes.is_empty(), "{:?}", run.changes);
    assert!(run.stderr.contains("warming Go module cache"), "cache warming ran");
}

