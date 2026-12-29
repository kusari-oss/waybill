//! Spec 1698: three fixes found while readers moved behind the cataloger
//! interface.
//!
//! - #1848: a `package-lock.json` at format version 1 skips only its own
//!   project; the scan's other npm projects are read.
//! - #1850: `--fail-on-lost-reader` gives exit status 3 when a reader's
//!   results are missing from the documents the scan wrote.
//! - #1866: for root inference, an Erlang project read from
//!   `<p>/src/<name>.app.src` is in directory `<p>`.
//!
//! Every expected file under `tests/fixtures/post_move_reader_fixes/` was
//! written by this test (`WAYBILL_UPDATE_POST_MOVE_BASELINE=1`), all of
//! them first at the base commit, before any production change (commit
//! `0ab13169`). The seven trees this change alters (the six with a
//! version 1 lockfile, and `erlang-sub-with-loss`) were saved again after
//! it, each compared first with its prediction
//! (`specs/1698-post-move-reader-fixes/measurements/predictions.md`).
//! The other twelve are the bytes saved at the base commit.
//!
//! Trees are written here with `waybill-fixture-*` names. Scans run
//! offline with an empty `PATH` and a temporary `HOME`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, gzip, tar};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const C255: &str = "waybill:cataloger-failures";

fn write(root: &Path, rel: &str, body: &str) {
    put(root, rel, body.as_bytes());
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

fn package_json(name: &str, dep: &str) -> String {
    format!(r#"{{"name":"{name}","version":"1.0.0","dependencies":{{"{dep}":"^1.0.0"}}}}"#)
}

/// A `package-lock.json` at format version 3 with one dependency.
fn lock_v3(name: &str, dep: &str) -> String {
    format!(
        r#"{{"name":"{name}","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{{"":{{"name":"{name}","version":"1.0.0","dependencies":{{"{dep}":"^1.0.0"}}}},"node_modules/{dep}":{{"version":"1.0.4","resolved":"https://registry.example.invalid/{dep}/-/{dep}-1.0.4.tgz","integrity":"sha512-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=="}}}}}}"#
    )
}

/// A `package-lock.json` at format version 1 with one dependency.
fn lock_v1(name: &str, dep: &str) -> String {
    format!(
        r#"{{"name":"{name}","version":"1.0.0","lockfileVersion":1,"requires":true,"dependencies":{{"{dep}":{{"version":"1.0.4","resolved":"https://registry.example.invalid/{dep}/-/{dep}-1.0.4.tgz"}}}}}}"#
    )
}

/// Whether a tree holds its version 1 lockfiles, or is the twin in which
/// they were never written.
#[derive(Clone, Copy, PartialEq)]
enum V1 {
    Present,
    Removed,
}

fn current(root: &Path, dir: &str) {
    write(root, &format!("{dir}/package.json"), &package_json("waybill-fixture-web", "waybill-fixture-new"));
    write(root, &format!("{dir}/package-lock.json"), &lock_v3("waybill-fixture-web", "waybill-fixture-new"));
}

fn legacy(root: &Path, dir: &str, name: &str, dep: &str, v1: V1) {
    write(root, &format!("{dir}/package.json"), &package_json(name, dep));
    if v1 == V1::Present {
        write(root, &format!("{dir}/package-lock.json"), &lock_v1(name, dep));
    }
}

/// A current project in `a-web/`, an old one in `b-legacy/`.
fn npm_v3_then_v1(root: &Path, v1: V1) {
    current(root, "a-web");
    legacy(root, "b-legacy", "waybill-fixture-legacy", "waybill-fixture-old", v1);
}

/// The same two projects with the old one's directory sorting first.
fn npm_v1_then_v3(root: &Path, v1: V1) {
    legacy(root, "a-legacy", "waybill-fixture-legacy", "waybill-fixture-old", v1);
    current(root, "b-web");
}

fn npm_v1_alone(root: &Path, v1: V1) {
    legacy(root, "legacy", "waybill-fixture-legacy", "waybill-fixture-old", v1);
}

/// An old project that also has a `yarn.lock`.
fn npm_v1_with_yarn(root: &Path, v1: V1) {
    legacy(root, "legacy", "waybill-fixture-legacy", "waybill-fixture-old", v1);
    write(
        root,
        "legacy/yarn.lock",
        "# yarn lockfile v1\n\n\nwaybill-fixture-old@^1.0.0:\n  version \"1.0.7\"\n  resolved \"https://registry.example.invalid/waybill-fixture-old/-/waybill-fixture-old-1.0.7.tgz#0000000000000000000000000000000000000000\"\n",
    );
}

/// A workspace root with an old lockfile and one member.
fn npm_v1_workspace(root: &Path, v1: V1) {
    write(
        root,
        "mono/package.json",
        r#"{"name":"waybill-fixture-mono","version":"1.0.0","workspaces":["packages/*"],"dependencies":{"waybill-fixture-old":"^1.0.0"}}"#,
    );
    if v1 == V1::Present {
        write(root, "mono/package-lock.json", &lock_v1("waybill-fixture-mono", "waybill-fixture-old"));
    }
    write(root, "mono/packages/member/package.json", &package_json("waybill-fixture-member", "waybill-fixture-inner"));
}

fn npm_two_v1(root: &Path, v1: V1) {
    legacy(root, "a-legacy", "waybill-fixture-legacy", "waybill-fixture-old", v1);
    legacy(root, "b-legacy", "waybill-fixture-older", "waybill-fixture-oldest", v1);
}

fn erlang_app(root: &Path, dir: &str, app: &str) {
    write(
        root,
        &format!("{dir}/{app}.app.src"),
        &format!("{{application, {app},\n [{{description, \"fixture\"}},\n  {{vsn, \"1.0.0\"}},\n  {{applications, [kernel, stdlib]}}\n ]}}.\n"),
    );
}

/// An Erlang project at `sub/erl/` and, inside it but outside `src/`, a
/// lone version 1 lockfile: a loss that produces no npm component.
fn erlang_sub_with_loss(root: &Path, v1: V1) {
    write(root, "sub/erl/rebar.config", "{erl_opts, [debug_info]}.\n{deps, []}.\n");
    erlang_app(root, "sub/erl/src", "waybill_fixture_app");
    if v1 == V1::Present {
        write(root, "sub/erl/assets/package-lock.json", &lock_v1("waybill-fixture-assets", "waybill-fixture-old"));
    }
}

fn erlang_umbrella(root: &Path) {
    write(root, "rebar.config", "{erl_opts, [debug_info]}.\n{deps, []}.\n");
    erlang_app(root, "apps/one/src", "waybill_fixture_one");
    erlang_app(root, "apps/two/src", "waybill_fixture_two");
}

/// A `*.app.src` that is not in a directory named `src`.
fn erlang_flat(root: &Path) {
    write(root, "flat/rebar.config", "{deps, []}.\n");
    erlang_app(root, "flat", "waybill_fixture_flat");
}

fn erlang_config_only(root: &Path) {
    write(root, "cfg/rebar.config", "{deps, [{waybill_fixture_dep, \"1.2.3\"}]}.\n");
}

/// Nothing any of the three fixes reads.
fn other_tree(root: &Path) {
    write(root, "requirements.txt", "waybill-fixture-pylib==1.2.3\n");
}

/// A Helm chart whose `Chart.yaml` does not parse: a reader failure.
fn failing_reader_tree(root: &Path) {
    write(root, "Chart.yaml", "apiVersion: v2\nname: [unclosed\n");
    write(root, "requirements.txt", "waybill-fixture-pylib==1.2.3\n");
}

/// An unsupported `Cargo.lock`: the scan ends without a document.
fn fatal_tree(root: &Path) {
    write(root, "Cargo.toml", "[package]\nname = \"waybill-fixture-crate\"\nversion = \"0.1.0\"\n");
    write(root, "Cargo.lock", "version = 99\n");
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    roots: [String; 2],
    status: i32,
    /// Whether the three documents were written.
    written: bool,
    stderr: String,
}

/// How one scan is run.
#[derive(Clone, Copy, Default)]
struct How<'a> {
    /// Extra arguments after the scan's own.
    extra: &'a [&'a str],
    /// Environment variables set for the scan.
    env: &'a [(&'a str, &'a str)],
    /// The scan is not told its root: it is inferred.
    unnamed: bool,
}

fn scan(root: &Path, how: How<'_>) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("WAYBILL_FAIL_ON_LOST_READER")
        .env("PATH", out.path())
        .envs(how.env.iter().copied())
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .arg("--no-deep-hash");
    if !how.unnamed {
        cmd.args(["--root-name", "waybill-fixture-root", "--root-version", "1"]);
    }
    let o = cmd
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(how.extra)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
    let written = files.iter().all(|f| f.is_file());
    let read = |p: &PathBuf| -> Value {
        if written { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() } else { Value::Null }
    };
    let real = std::fs::canonicalize(root).unwrap();
    let rooted = |l: &str| {
        mask_archive_scratch(&l.replace(real.to_str().unwrap(), "<root>").replace(root.to_str().unwrap(), "<root>"))
    };
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| rooted(rest))).collect();
    warnings.sort();
    let roots = [real.to_str().unwrap().to_string(), root.to_str().unwrap().to_string()];
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
        roots,
        status: o.status.code().expect("the scan was killed by a signal"),
        written,
        stderr,
    }
}

fn mask_archive_scratch(line: &str) -> String {
    const MARK: &str = "waybill-archives-";
    let Some(at) = line.find(MARK) else { return line.to_string() };
    let start = line[..at].rfind(char::is_whitespace).map_or(0, |i| i + 1);
    let end = line[at..].find('/').map_or(line.len(), |i| at + i);
    format!("{}<archives>{}", &line[..start], &line[end..])
}


fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    let text = text.replace(&run.roots[0], "<root>").replace(&run.roots[1], "<root>");
    text.lines().map(mask_archive_scratch).collect::<Vec<_>>().join("\n") + "\n"
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/post_move_reader_fixes")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_POST_MOVE_BASELINE").is_some()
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

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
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

/// Scans the tree once (spec 2022 D2: the saved baseline is the repeat
/// check), requires the three formats to hold the same packages, and compares the three
/// documents, the warnings and the exit status with the saved baseline.
fn case_how(name: &str, build: impl Fn(&Path), how: How<'_>) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, how);
    case_run(name, &run);
    run
}

/// `case_how`'s comparisons, of a scan already run (spec 2022).
fn case_run(name: &str, run: &Run) {
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(run);
    assert_same_packages(name, run);
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
}

/// A baseline tree the checks below share: its builder and how it is
/// scanned, by baseline name.
fn shared_tree(name: &str) -> (fn(&Path), How<'static>) {
    match name {
        "npm-v3-then-v1" => (|r: &Path| npm_v3_then_v1(r, V1::Present), How::default()),
        "npm-v3-then-v1-removed" => (|r: &Path| npm_v3_then_v1(r, V1::Removed), How::default()),
        "npm-v1-then-v3" => (|r: &Path| npm_v1_then_v3(r, V1::Present), How::default()),
        "npm-v1-then-v3-removed" => (|r: &Path| npm_v1_then_v3(r, V1::Removed), How::default()),
        "npm-v1-alone" => (|r: &Path| npm_v1_alone(r, V1::Present), How::default()),
        "npm-v1-alone-removed" => (|r: &Path| npm_v1_alone(r, V1::Removed), How::default()),
        "npm-v1-with-yarn" => (|r: &Path| npm_v1_with_yarn(r, V1::Present), How::default()),
        "npm-v1-with-yarn-removed" => (|r: &Path| npm_v1_with_yarn(r, V1::Removed), How::default()),
        "npm-v1-workspace" => (|r: &Path| npm_v1_workspace(r, V1::Present), How::default()),
        "npm-v1-workspace-removed" => (|r: &Path| npm_v1_workspace(r, V1::Removed), How::default()),
        "npm-two-v1" => (|r: &Path| npm_two_v1(r, V1::Present), How::default()),
        "npm-two-v1-removed" => (|r: &Path| npm_two_v1(r, V1::Removed), How::default()),
        "failing-reader" => (failing_reader_tree, How::default()),
        "erlang-sub-with-loss" => (|r: &Path| erlang_sub_with_loss(r, V1::Present), UNNAMED),
        "erlang-sub-with-loss-removed" => (|r: &Path| erlang_sub_with_loss(r, V1::Removed), UNNAMED),
        _ => panic!("no shared tree {name}"),
    }
}

/// Baseline trees built and scanned once each, by baseline name (spec
/// 2022): a tree's baseline and every check that reads it share its scan.
struct Trees(Vec<(&'static str, tempfile::TempDir, PathBuf, Run)>);

impl Trees {
    fn scan(names: &[&'static str]) -> Self {
        Trees(
            names
                .iter()
                .map(|&name| {
                    let (build, how) = shared_tree(name);
                    let (dir, root) = tree(build);
                    let run = scan(&root, how);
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

fn case(name: &str, build: impl Fn(&Path)) -> Run {
    case_how(name, build, How::default())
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

fn purls(doc: &Value) -> Vec<String> {
    let mut v: Vec<String> =
        components(doc).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect();
    v.sort();
    v.dedup();
    v
}

fn spdx_purls(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = doc["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            p["externalRefs"].as_array()?.iter().find(|r| r["referenceType"] == "purl")?["referenceLocator"]
                .as_str()
                .map(str::to_string)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn spdx3_purls(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = doc["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The three formats hold the same packages. The root is in
/// `metadata.component` in CycloneDX and among the packages in SPDX.
fn assert_same_packages(name: &str, run: &Run) {
    let mut cdx = purls(&run.cdx);
    if let Some(root) = run.cdx["metadata"]["component"]["purl"].as_str() {
        cdx.push(root.to_string());
        cdx.sort();
        cdx.dedup();
    }
    assert_eq!(cdx, spdx_purls(&run.spdx), "{name}: CycloneDX and SPDX 2.3 hold different packages");
    assert_eq!(cdx, spdx3_purls(&run.spdx3), "{name}: CycloneDX and SPDX 3 hold different packages");
}

fn has(doc: &Value, purl_prefix: &str) -> bool {
    purls(doc).iter().any(|p| p.starts_with(purl_prefix))
}

/// The C255 records of a CycloneDX document, parsed; empty when absent.
fn failures(cdx: &Value) -> Vec<Value> {
    prop(&cdx["metadata"], C255).map(|v| serde_json::from_str::<Vec<Value>>(v).unwrap()).unwrap_or_default()
}

fn record(cataloger: &str, reason: &str, file: Option<&str>, input: Option<&str>) -> Value {
    let mut r = serde_json::Map::new();
    r.insert("cataloger".into(), cataloger.into());
    r.insert("reason".into(), reason.into());
    if let Some(file) = file {
        r.insert("file".into(), file.into());
    }
    if let Some(input) = input {
        r.insert("input".into(), input.into());
    }
    Value::Object(r)
}

/// The value of a `waybill` annotation envelope's `field` anywhere in an
/// SPDX document (2.3 `annotations[].comment`, 3 `Annotation.statement`).
fn find_field(doc: &Value, field: &str) -> Option<String> {
    let mut stack = vec![doc];
    while let Some(v) = stack.pop() {
        match v {
            Value::String(s) if s.contains(field) => {
                if let Ok(envelope) = serde_json::from_str::<Value>(s) {
                    if envelope["field"] == field {
                        return Some(match &envelope["value"] {
                            Value::String(text) => text.clone(),
                            other => other.to_string(),
                        });
                    }
                }
            }
            Value::Array(a) => stack.extend(a),
            Value::Object(o) => stack.extend(o.values()),
            _ => {}
        }
    }
    None
}

/// C255 as SPDX 2.3 and SPDX 3 carry it: the same value as CycloneDX.
fn c255_everywhere(run: &Run) -> Vec<Value> {
    let cdx = prop(&run.cdx["metadata"], C255).map(str::to_string);
    let text = |doc: &Value| -> Option<String> {
        let all = serde_json::to_string(doc).unwrap();
        // The row's value is a JSON array inside a JSON string inside the
        // annotation envelope; find the field and take the value's text.
        let v = find_field(doc, C255)?;
        let _ = all;
        Some(v)
    };
    assert_eq!(cdx, text(&run.spdx), "SPDX 2.3 carries a different C255");
    assert_eq!(cdx, text(&run.spdx3), "SPDX 3 carries a different C255");
    failures(&run.cdx)
}


fn completeness(run: &Run) -> (String, String) {
    let meta = &run.cdx["metadata"];
    (
        prop(meta, "waybill:graph-completeness").unwrap_or_default().to_string(),
        prop(meta, "waybill:graph-completeness-reason").unwrap_or_default().to_string(),
    )
}

/// The root the document states.
fn root_purl(run: &Run) -> String {
    run.cdx["metadata"]["component"]["purl"].as_str().unwrap_or_default().to_string()
}

const UNNAMED: How<'static> = How { extra: &[], env: &[], unnamed: true };

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

macro_rules! baseline {
    ($test:ident, $name:literal, $build:expr) => {
        #[test]
        fn $test() {
            case($name, $build);
        }
    };
}

baseline!(tree_erlang_umbrella, "erlang-umbrella", erlang_umbrella);
baseline!(tree_erlang_flat, "erlang-flat", erlang_flat);
baseline!(tree_erlang_config_only, "erlang-config-only", erlang_config_only);
baseline!(tree_other, "other", other_tree);

// Spec 2022: the baselines of the trees the checks below read too. Each is
// a check of the one scan its tree's shared test runs.

fn tree_npm_v3_then_v1(t: &Trees) {
    case_run("npm-v3-then-v1", t.run("npm-v3-then-v1"));
}

fn tree_npm_v3_then_v1_removed(t: &Trees) {
    case_run("npm-v3-then-v1-removed", t.run("npm-v3-then-v1-removed"));
}

fn tree_npm_v1_then_v3(t: &Trees) {
    case_run("npm-v1-then-v3", t.run("npm-v1-then-v3"));
}

fn tree_npm_v1_then_v3_removed(t: &Trees) {
    case_run("npm-v1-then-v3-removed", t.run("npm-v1-then-v3-removed"));
}

fn tree_npm_v1_alone(t: &Trees) {
    case_run("npm-v1-alone", t.run("npm-v1-alone"));
}

fn tree_npm_v1_alone_removed(t: &Trees) {
    case_run("npm-v1-alone-removed", t.run("npm-v1-alone-removed"));
}

fn tree_npm_v1_with_yarn(t: &Trees) {
    case_run("npm-v1-with-yarn", t.run("npm-v1-with-yarn"));
}

fn tree_npm_v1_with_yarn_removed(t: &Trees) {
    case_run("npm-v1-with-yarn-removed", t.run("npm-v1-with-yarn-removed"));
}

fn tree_npm_v1_workspace(t: &Trees) {
    case_run("npm-v1-workspace", t.run("npm-v1-workspace"));
}

fn tree_npm_v1_workspace_removed(t: &Trees) {
    case_run("npm-v1-workspace-removed", t.run("npm-v1-workspace-removed"));
}

fn tree_npm_two_v1(t: &Trees) {
    case_run("npm-two-v1", t.run("npm-two-v1"));
}

fn tree_npm_two_v1_removed(t: &Trees) {
    case_run("npm-two-v1-removed", t.run("npm-two-v1-removed"));
}

fn tree_failing_reader(t: &Trees) {
    case_run("failing-reader", t.run("failing-reader"));
}

fn tree_erlang_sub_with_loss(t: &Trees) {
    case_run("erlang-sub-with-loss", t.run("erlang-sub-with-loss"));
    case_run("erlang-sub-with-loss-removed", t.run("erlang-sub-with-loss-removed"));
}

// ---------------------------------------------------------------------
// User Story 1 (#1848): a version 1 lockfile skips only its own project
// ---------------------------------------------------------------------

const V1_WARNING: &str = "package-lock.json v1 unsupported";

fn npm_record(file: &str) -> Value {
    record("npm", "unsupported-lockfile-version", Some(file), None)
}

/// What a document says about its packages: every package (a component
/// with a PURL) in full, and CycloneDX's edges among them. Left out: the
/// document-scope statements a recorded loss changes (checked apart), and
/// file components, which follow a rule about the files on disk (a
/// `package.json` with no lockfile beside it can be reported as a file;
/// with the version 1 lockfile there it is not: `predictions.md`,
/// "Mismatches").
fn inventory(run: &Run) -> [String; 4] {
    let is_file = |r: &str| r.starts_with("pkg:generic/file-tier");
    let mut cdx: Vec<Value> = components(&run.cdx).into_iter().filter(|c| c["purl"].is_string()).cloned().collect();
    cdx.sort_by_key(|c| c["bom-ref"].to_string());
    let edges: Vec<Value> = run.cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| !d["ref"].as_str().is_some_and(is_file))
        .cloned()
        .collect();
    let spdx: Vec<&Value> = run.spdx["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["externalRefs"].as_array().is_some_and(|r| r.iter().any(|x| x["referenceType"] == "purl")))
        .collect();
    let mut spdx3: Vec<&Value> = run.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["type"] == "software_Package")
        .collect();
    spdx3.sort_by_key(|e| e.to_string());
    [
        stable(run, &serde_json::json!(cdx)),
        stable(run, &serde_json::json!(edges)),
        stable(run, &serde_json::json!(spdx)),
        stable(run, &serde_json::json!(spdx3)),
    ]
}

/// FR-009 and the contract's first two points: `tree` holds exactly what
/// its twin without the version 1 lockfiles holds, names each lockfile,
/// and does not state npm complete.
fn assert_reads_as_its_twin(t: &Trees, name: &str, lockfiles: &[&str]) {
    let (run, twin) = (t.run(name), t.run(&format!("{name}-removed")));
    assert_eq!(inventory(run), inventory(twin), "{name}: not what the tree holds with the lockfile removed");
    assert!(purls(&run.cdx).iter().any(|p| p.starts_with("pkg:npm/")), "{name}: control: no npm package at all");

    // One record per lockfile, the same in three formats.
    let want: Vec<Value> = lockfiles.iter().map(|f| npm_record(f)).collect();
    assert_eq!(c255_everywhere(run), want, "{name}");
    assert!(c255_everywhere(twin).is_empty(), "{name}: control: the twin records a loss");

    // npm is not stated complete.
    let (value, reason) = completeness(run);
    assert_eq!(value, "partial", "{name}");
    let (_, twin_reason) = completeness(twin);
    let expected = if twin_reason.is_empty() {
        "cataloger-input-unsupported: npm".to_string()
    } else {
        format!("{twin_reason}; cataloger-input-unsupported: npm")
    };
    assert_eq!(reason, expected, "{name}");
    assert_npm_is_not_stated_complete(name, run);

    // One warning per lockfile, naming it; the twin's warnings otherwise.
    let v1: Vec<&String> = run.warnings.iter().filter(|w| w.contains(V1_WARNING)).collect();
    assert_eq!(v1.len(), lockfiles.len(), "{name}: {:?}", run.warnings);
    for file in lockfiles {
        assert!(v1.iter().any(|w| w.contains(&format!("path=<root>/{file}"))), "{name}: {file} not named: {v1:?}");
    }
    let rest: Vec<&String> = run.warnings.iter().filter(|w| !w.contains(V1_WARNING)).collect();
    assert_eq!(rest, twin.warnings.iter().collect::<Vec<_>>(), "{name}");
    assert!(!run.warnings.iter().any(|w| w.contains("its results are not in the document")), "{name}");
    assert_eq!((run.status, twin.status), (0, 0));
}

/// SC-002: no composition that holds an npm component, and no dependency
/// claim over one, says `complete`; the root's dependency claim does not
/// either.
fn assert_npm_is_not_stated_complete(name: &str, run: &Run) {
    let npm_refs: Vec<String> = components(&run.cdx)
        .iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:npm/")))
        .filter_map(|c| c["bom-ref"].as_str().map(str::to_string))
        .collect();
    assert!(!npm_refs.is_empty(), "{name}: control: no npm component");
    let root_ref = run.cdx["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default().to_string();
    let mut covered = 0;
    for composition in run.cdx["compositions"].as_array().into_iter().flatten() {
        let listed = |key: &str| -> Vec<String> {
            composition[key].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect()
        };
        let (assemblies, dependencies) = (listed("assemblies"), listed("dependencies"));
        let about_npm = assemblies.iter().chain(&dependencies).any(|r| npm_refs.contains(r));
        let about_root = dependencies.contains(&root_ref);
        if about_npm || about_root {
            covered += 1;
            assert_ne!(composition["aggregate"], "complete", "{name}: {composition}");
        }
    }
    assert!(covered >= 2, "{name}: control: the compositions do not cover npm and the root");

    // SPDX 3: no relationship from an npm package or from the root says
    // its list is complete.
    let graph: Vec<&Value> = run.spdx3["@graph"].as_array().into_iter().flatten().collect();
    let subjects: Vec<&str> = graph
        .iter()
        .filter(|e| {
            e["software_packageUrl"]
                .as_str()
                .is_some_and(|p| p.starts_with("pkg:npm/") || p.starts_with("pkg:generic/waybill-fixture-root"))
        })
        .filter_map(|e| e["spdxId"].as_str())
        .collect();
    let mut from_them = 0;
    for r in graph.iter().filter(|e| e["type"] == "Relationship") {
        if r["from"].as_str().is_some_and(|f| subjects.contains(&f)) && !r["completeness"].is_null() {
            from_them += 1;
            assert_ne!(r["completeness"], "complete", "{name}: {r}");
        }
    }
    assert!(from_them >= 1, "{name}: control: no SPDX 3 relationship states completeness for npm or the root");
}

fn a_v1_lockfile_does_not_hide_the_other_npm_projects(t: &Trees) {
    // SC-001: both walk orders hold the readable project's dependency.
    for (name, lockfile) in [
        ("npm-v3-then-v1", "b-legacy/package-lock.json"),
        ("npm-v1-then-v3", "a-legacy/package-lock.json"),
    ] {
        assert_reads_as_its_twin(t, name, &[lockfile]);
        let run = t.run(name);
        for format in [purls(&run.cdx), spdx_purls(&run.spdx), spdx3_purls(&run.spdx3)] {
            assert!(format.contains(&"pkg:npm/waybill-fixture-new@1.0.4".to_string()), "{name}: {format:?}");
            assert!(format.contains(&"pkg:npm/waybill-fixture-web@1.0.0".to_string()), "{name}: {format:?}");
        }
        // Nothing is taken from the version 1 lockfile: it pins 1.0.4 of
        // the old project's dependency, and no document says so.
        assert!(!purls(&run.cdx).iter().any(|p| p == "pkg:npm/waybill-fixture-old@1.0.4"), "{name}");
    }
}

fn a_v1_project_is_read_as_one_without_its_lockfile(t: &Trees) {
    assert_reads_as_its_twin(t, "npm-v1-alone", &["legacy/package-lock.json"]);
    assert_reads_as_its_twin(t, "npm-v1-workspace", &["mono/package-lock.json"]);
}

/// The project's other lockfile is read (spec edge case): the version
/// comes from `yarn.lock`, not from the version 1 `package-lock.json`.
fn a_v1_project_with_another_lockfile_is_read_from_that_lockfile(t: &Trees) {
    assert_reads_as_its_twin(t, "npm-v1-with-yarn", &["legacy/package-lock.json"]);
    let run = t.run("npm-v1-with-yarn");
    assert!(has(&run.cdx, "pkg:npm/waybill-fixture-old@1.0.7"), "{:?}", purls(&run.cdx));
}

fn every_v1_lockfile_is_named(t: &Trees) {
    assert_reads_as_its_twin(
        t,
        "npm-two-v1",
        &["a-legacy/package-lock.json", "b-legacy/package-lock.json"],
    );
}

/// Control for the story (T020): with no version 1 lockfile nothing is
/// recorded. Spec 1992 (#1874): the lockfile-less project's declaration is a
/// design-tier component in either read order, so npm is `partial`, as its
/// `npm-v1-then-v3` twin always read.
fn a_tree_with_no_v1_lockfile_records_nothing(t: &Trees) {
    let run = t.run("npm-v3-then-v1-removed");
    assert!(c255_everywhere(run).is_empty());
    assert_eq!(completeness(run), ("partial".to_string(), "transitive-edges-unresolvable: npm".to_string()));
    assert!(!run.warnings.iter().any(|w| w.contains(V1_WARNING)));
}

/// A lone version 1 project is seen: with no named root it is the
/// document's root, because its own directory contains the loss.
#[test]
fn a_lone_v1_project_is_the_inferred_root() {
    let (_d, root) = tree(|r| npm_v1_alone(r, V1::Present));
    let run = scan(&root, UNNAMED);
    assert_eq!(root_purl(&run), "pkg:npm/waybill-fixture-legacy@1.0.0");
    let (_t, twin_root) = tree(|r| npm_v1_alone(r, V1::Removed));
    assert_eq!(root_purl(&scan(&twin_root, UNNAMED)), "pkg:npm/waybill-fixture-legacy@1.0.0", "control: the twin");
}

// ---------------------------------------------------------------------
// User Story 2 (#1850): --fail-on-lost-reader
// ---------------------------------------------------------------------

const FLAG: How<'static> = How { extra: &["--fail-on-lost-reader"], env: &[], unnamed: false };
const VARIABLE: How<'static> = How { extra: &[], env: &[("WAYBILL_FAIL_ON_LOST_READER", "1")], unnamed: false };

/// The status with and without the flag, and that the documents are the
/// same bytes either way.
fn statuses(name: &str, build: impl Fn(&Path)) -> (i32, i32) {
    let (_d, root) = tree(build);
    let (plain, flagged) = (scan(&root, How::default()), scan(&root, FLAG));
    compared_statuses(name, &plain, &flagged)
}

/// `statuses` of a shared tree, whose plain scan is the shared one (spec
/// 2022); the flagged scan is of the same tree.
fn statuses_of(t: &Trees, name: &str) -> (i32, i32) {
    let (root, plain) = t.get(name);
    let flagged = scan(root, FLAG);
    compared_statuses(name, plain, &flagged)
}

fn compared_statuses(name: &str, plain: &Run, flagged: &Run) -> (i32, i32) {
    assert!(plain.written && flagged.written, "{name}: a document is missing: {}", flagged.stderr);
    assert_eq!(documents(plain)[..4], documents(flagged)[..4], "{name}: the flag changed a document or a warning");
    (plain.status, flagged.status)
}

#[test]
fn a_clean_scan_exits_0_with_the_flag() {
    assert_eq!(statuses("other", other_tree), (0, 0));
    assert_eq!(statuses("npm-v1-alone-removed", |r: &Path| npm_v1_alone(r, V1::Removed)), (0, 0));
}

fn a_known_gap_exits_3_with_the_flag_and_0_without(t: &Trees) {
    assert!(!failures(&t.run("npm-v1-alone").cdx).is_empty(), "control: the tree records a loss");
    assert_eq!(statuses_of(t, "npm-v1-alone"), (0, 3));
}

fn a_failed_reader_exits_3_with_the_flag_and_0_without(t: &Trees) {
    let run = t.run("failing-reader");
    assert_eq!(failures(&run.cdx), [record("helm", "unreadable-input", Some("Chart.yaml"), None)], "control");
    assert_eq!(completeness(run).0, "unknown", "control: a failure, not a known gap");
    assert_eq!(statuses_of(t, "failing-reader"), (0, 3));
}

#[test]
fn the_variable_is_the_flag() {
    let (_d, root) = tree(|r| npm_v1_alone(r, V1::Present));
    assert_eq!(scan(&root, VARIABLE).status, 3);
    for off in ["0", "false"] {
        let how = How { extra: &[], env: &[("WAYBILL_FAIL_ON_LOST_READER", off)], unnamed: false };
        assert_eq!(scan(&root, how).status, 0, "WAYBILL_FAIL_ON_LOST_READER={off}");
    }
}

/// A scan that cannot write a document exits 1, as before, with the flag
/// or without: the new status never stands for "no document".
#[test]
fn a_scan_that_writes_no_document_exits_1() {
    let (_d, root) = tree(fatal_tree);
    for how in [How::default(), FLAG] {
        let run = scan(&root, how);
        assert!(!run.written, "a document was written");
        assert_eq!(run.status, 1, "{}", run.stderr);
    }
}

/// A loss recorded inside an opened archive is the scan's loss.
#[test]
fn a_loss_inside_an_archive_exits_3_with_the_flag() {
    let build = |root: &Path| {
        other_tree(root);
        let members = vec![
            file("inner/package.json", package_json("waybill-fixture-legacy", "waybill-fixture-old").as_bytes()),
            file("inner/package-lock.json", lock_v1("waybill-fixture-legacy", "waybill-fixture-old").as_bytes()),
        ];
        put(root, "waybill-fixture-inner.tar.gz", &gzip(&tar(&members)));
    };
    let (_d, root) = tree(build);
    let run = scan(&root, How::default());
    assert_eq!(
        failures(&run.cdx),
        [npm_record("waybill-fixture-inner.tar.gz!/inner/package-lock.json")],
        "control: the loss is the archive's"
    );
    assert_eq!(statuses("loss-in-archive", build), (0, 3));
}

/// Under `--split` the scan has one status, and every document is
/// written before it is returned.
#[test]
fn a_split_scan_exits_3_with_the_flag() {
    let (_d, root) = tree(|r| {
        current(r, "a-web");
        legacy(r, "b-legacy", "waybill-fixture-legacy", "waybill-fixture-old", V1::Present);
    });
    let run = |flag: bool| {
        let out = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let mut cmd = Command::new(common::bin());
        common::normalize::apply_placeholder_version(&mut cmd);
        cmd.env("HOME", home.path())
            .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
            .env_remove("WAYBILL_FAIL_ON_LOST_READER")
            .env("PATH", out.path())
            .args(["--offline", "sbom", "scan", "--path"])
            .arg(&root)
            .args(["--no-deep-hash", "--split", "--output-dir"])
            .arg(out.path());
        if flag {
            cmd.arg("--fail-on-lost-reader");
        }
        let o = cmd.output().unwrap();
        let mut documents: Vec<String> = std::fs::read_dir(out.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".cdx.json"))
            .collect();
        documents.sort();
        let recorded = documents
            .iter()
            .filter(|n| std::fs::read_to_string(out.path().join(n)).unwrap().contains(C255))
            .count();
        (o.status.code().unwrap(), documents, recorded)
    };
    let (plain, plain_docs, recorded) = run(false);
    let (flagged, flagged_docs, _) = run(true);
    assert!(plain_docs.len() >= 2, "control: the scan split: {plain_docs:?}");
    assert_eq!(recorded, plain_docs.len(), "control: every document carries the record");
    assert_eq!(plain_docs, flagged_docs, "the flag changed which documents were written");
    assert_eq!((plain, flagged), (0, 3));
}

/// The flag belongs to `sbom scan`; `repo report` does not take it.
#[test]
fn repo_report_does_not_take_the_flag() {
    let (_d, root) = tree(other_tree);
    let o = Command::new(common::bin())
        .args(["repo", "report", "--fail-on-lost-reader", "--path"])
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("--fail-on-lost-reader"));
}

// ---------------------------------------------------------------------
// User Story 3 (#1866): an Erlang project's directory
// ---------------------------------------------------------------------

const ERLANG_APP: &str = "pkg:hex/waybill_fixture_app@1.0.0";
const HINT: &str = "waybill:manifest-dir";

/// SC-004: a loss inside the Erlang project's directory, outside `src/`,
/// does not withdraw the project as the root.
fn an_erlang_project_contains_a_loss_beside_its_src(t: &Trees) {
    let run = t.run("erlang-sub-with-loss");
    // Controls: the loss is recorded, it is where the tree put it, and it
    // adds no npm package that could be the root in the project's place.
    assert_eq!(c255_everywhere(run), [npm_record("sub/erl/assets/package-lock.json")]);
    assert!(!purls(&run.cdx).iter().any(|p| p.starts_with("pkg:npm/")), "{:?}", purls(&run.cdx));

    assert_eq!(root_purl(run), ERLANG_APP);
    let heuristic = prop(&run.cdx["metadata"], "waybill:root-selection-heuristic").unwrap_or_default();
    assert!(!heuristic.contains("lost-catalogers"), "the choice was withdrawn: {heuristic}");
    assert!(!run.warnings.iter().any(|w| w.contains("synthetic-placeholder")), "{:?}", run.warnings);

    // What it is without the loss.
    assert_eq!(root_purl(t.run("erlang-sub-with-loss-removed")), ERLANG_APP, "control: the twin");
}

/// Control: a loss outside the Erlang project still withdraws it. The
/// hint moved the directory up one level, not to the scan root.
#[test]
fn an_erlang_project_does_not_contain_a_loss_outside_it() {
    let (_d, root) = tree(|r| {
        erlang_sub_with_loss(r, V1::Removed);
        write(r, "sub/other/package-lock.json", &lock_v1("waybill-fixture-assets", "waybill-fixture-old"));
    });
    let run = scan(&root, UNNAMED);
    assert_ne!(root_purl(&run), ERLANG_APP);
    let heuristic = prop(&run.cdx["metadata"], "waybill:root-selection-heuristic").unwrap_or_default();
    assert!(heuristic.contains(r#""lost-catalogers":["npm"]"#), "{heuristic}");
}

/// The hint is internal: no document of any tree carries it.
fn the_directory_hint_is_in_no_document(t: &Trees) {
    for build in [Some(erlang_umbrella as fn(&Path)), Some(erlang_flat), None] {
        let own;
        let run = match build {
            Some(build) => {
                let (_d, root) = tree(build);
                own = scan(&root, UNNAMED);
                &own
            }
            // `erlang_sub_with_loss(_, V1::Present)`, unnamed: the shared scan.
            None => t.run("erlang-sub-with-loss"),
        };
        assert!(
            has(&run.cdx, "pkg:hex/") || root_purl(run).starts_with("pkg:hex/"),
            "control: an Erlang project was read"
        );
        for doc in [&run.cdx, &run.spdx, &run.spdx3] {
            assert!(!doc.to_string().contains(HINT));
        }
    }
}

// ---------------------------------------------------------------------
// Shared scans (spec 2022)
// ---------------------------------------------------------------------

// `a_clean_scan_exits_0_with_the_flag` also reads `npm-v1-alone-removed`; it
// keeps its own scan, so that no test here runs more than six.

/// Spec 2022: these trees' baselines and the checks that read them, each
/// formerly its own test building and scanning a tree, run against one scan
/// of each; a failure names every check that failed.
#[test]
fn failing_reader_passes_every_check() {
    let t = Trees::scan(&["failing-reader"]);
    crate::common::checks::run(
        &t,
        &[
            ("tree_failing_reader", tree_failing_reader),
            ("a_failed_reader_exits_3_with_the_flag_and_0_without", a_failed_reader_exits_3_with_the_flag_and_0_without),
        ],
    );
}

/// Spec 2022: these trees' baselines and the checks that read them, each
/// formerly its own test building and scanning a tree, run against one scan
/// of each; a failure names every check that failed.
#[test]
fn v1_alone_and_workspace_trees_pass_every_check() {
    let t = Trees::scan(&["npm-v1-alone", "npm-v1-alone-removed", "npm-v1-workspace", "npm-v1-workspace-removed"]);
    crate::common::checks::run(
        &t,
        &[
            ("tree_npm_v1_alone", tree_npm_v1_alone),
            ("tree_npm_v1_alone_removed", tree_npm_v1_alone_removed),
            ("tree_npm_v1_workspace", tree_npm_v1_workspace),
            ("tree_npm_v1_workspace_removed", tree_npm_v1_workspace_removed),
            ("a_v1_project_is_read_as_one_without_its_lockfile", a_v1_project_is_read_as_one_without_its_lockfile),
            ("a_known_gap_exits_3_with_the_flag_and_0_without", a_known_gap_exits_3_with_the_flag_and_0_without),
        ],
    );
}

/// Spec 2022: these trees' baselines and the checks that read them, each
/// formerly its own test building and scanning a tree, run against one scan
/// of each; a failure names every check that failed.
#[test]
fn walk_order_trees_pass_every_check() {
    let t = Trees::scan(&["npm-v3-then-v1", "npm-v3-then-v1-removed", "npm-v1-then-v3", "npm-v1-then-v3-removed"]);
    crate::common::checks::run(
        &t,
        &[
            ("tree_npm_v3_then_v1", tree_npm_v3_then_v1),
            ("tree_npm_v3_then_v1_removed", tree_npm_v3_then_v1_removed),
            ("tree_npm_v1_then_v3", tree_npm_v1_then_v3),
            ("tree_npm_v1_then_v3_removed", tree_npm_v1_then_v3_removed),
            ("a_v1_lockfile_does_not_hide_the_other_npm_projects", a_v1_lockfile_does_not_hide_the_other_npm_projects),
            ("a_tree_with_no_v1_lockfile_records_nothing", a_tree_with_no_v1_lockfile_records_nothing),
        ],
    );
}

/// Spec 2022: these trees' baselines and the checks that read them, each
/// formerly its own test building and scanning a tree, run against one scan
/// of each; a failure names every check that failed.
#[test]
fn yarn_trees_pass_every_check() {
    let t = Trees::scan(&["npm-v1-with-yarn", "npm-v1-with-yarn-removed"]);
    crate::common::checks::run(
        &t,
        &[
            ("tree_npm_v1_with_yarn", tree_npm_v1_with_yarn),
            ("tree_npm_v1_with_yarn_removed", tree_npm_v1_with_yarn_removed),
            ("a_v1_project_with_another_lockfile_is_read_from_that_lockfile", a_v1_project_with_another_lockfile_is_read_from_that_lockfile),
        ],
    );
}

/// Spec 2022: these trees' baselines and the checks that read them, each
/// formerly its own test building and scanning a tree, run against one scan
/// of each; a failure names every check that failed.
#[test]
fn two_v1_trees_pass_every_check() {
    let t = Trees::scan(&["npm-two-v1", "npm-two-v1-removed"]);
    crate::common::checks::run(
        &t,
        &[
            ("tree_npm_two_v1", tree_npm_two_v1),
            ("tree_npm_two_v1_removed", tree_npm_two_v1_removed),
            ("every_v1_lockfile_is_named", every_v1_lockfile_is_named),
        ],
    );
}

/// Spec 2022: these trees' baselines and the checks that read them, each
/// formerly its own test building and scanning a tree, run against one scan
/// of each; a failure names every check that failed.
#[test]
fn erlang_sub_with_loss_trees_pass_every_check() {
    let t = Trees::scan(&["erlang-sub-with-loss", "erlang-sub-with-loss-removed"]);
    crate::common::checks::run(
        &t,
        &[
            ("tree_erlang_sub_with_loss", tree_erlang_sub_with_loss),
            ("an_erlang_project_contains_a_loss_beside_its_src", an_erlang_project_contains_a_loss_beside_its_src),
            ("the_directory_hint_is_in_no_document", the_directory_hint_is_in_no_document),
        ],
    );
}
