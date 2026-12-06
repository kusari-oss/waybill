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
//! written by this test (`WAYBILL_UPDATE_POST_MOVE_BASELINE=1`): those
//! without a suffix at the base commit, before any production change;
//! the `*-after` files hold the documents this change predicted
//! (`specs/1698-post-move-reader-fixes/measurements/predictions.md`).
//!
//! Trees are written here with `waybill-fixture-*` names. Scans run
//! offline with an empty `PATH` and a temporary `HOME`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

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

/// Scans the tree three times, requires the three results identical and
/// the three formats to hold the same packages, and compares the three
/// documents, the warnings and the exit status with the saved baseline.
fn case_how(name: &str, build: impl Fn(&Path), how: How<'_>) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, how);
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(&run);
    for _ in 0..2 {
        let again = scan(&root, how);
        assert_eq!(docs, documents(&again), "{name}: two scans of one tree differ");
    }
    assert_same_packages(name, &run);
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
    run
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

baseline!(base_npm_v3_then_v1, "npm-v3-then-v1", |r: &Path| npm_v3_then_v1(r, V1::Present));
baseline!(base_npm_v3_then_v1_removed, "npm-v3-then-v1-removed", |r: &Path| npm_v3_then_v1(r, V1::Removed));
baseline!(base_npm_v1_then_v3, "npm-v1-then-v3", |r: &Path| npm_v1_then_v3(r, V1::Present));
baseline!(base_npm_v1_then_v3_removed, "npm-v1-then-v3-removed", |r: &Path| npm_v1_then_v3(r, V1::Removed));
baseline!(base_npm_v1_alone, "npm-v1-alone", |r: &Path| npm_v1_alone(r, V1::Present));
baseline!(base_npm_v1_alone_removed, "npm-v1-alone-removed", |r: &Path| npm_v1_alone(r, V1::Removed));
baseline!(base_npm_v1_with_yarn, "npm-v1-with-yarn", |r: &Path| npm_v1_with_yarn(r, V1::Present));
baseline!(base_npm_v1_with_yarn_removed, "npm-v1-with-yarn-removed", |r: &Path| npm_v1_with_yarn(r, V1::Removed));
baseline!(base_npm_v1_workspace, "npm-v1-workspace", |r: &Path| npm_v1_workspace(r, V1::Present));
baseline!(base_npm_v1_workspace_removed, "npm-v1-workspace-removed", |r: &Path| npm_v1_workspace(r, V1::Removed));
baseline!(base_npm_two_v1, "npm-two-v1", |r: &Path| npm_two_v1(r, V1::Present));
baseline!(base_npm_two_v1_removed, "npm-two-v1-removed", |r: &Path| npm_two_v1(r, V1::Removed));
baseline!(base_erlang_umbrella, "erlang-umbrella", erlang_umbrella);
baseline!(base_erlang_flat, "erlang-flat", erlang_flat);
baseline!(base_erlang_config_only, "erlang-config-only", erlang_config_only);
baseline!(base_other, "other", other_tree);
baseline!(base_failing_reader, "failing-reader", failing_reader_tree);

#[test]
fn base_erlang_sub_with_loss() {
    case_how("erlang-sub-with-loss", |r: &Path| erlang_sub_with_loss(r, V1::Present), UNNAMED);
    case_how("erlang-sub-with-loss-removed", |r: &Path| erlang_sub_with_loss(r, V1::Removed), UNNAMED);
}
