//! Milestone 192 (issue: graph-completeness partial-value regression
//! on operator-supplied roots) — integration tests.
//!
//! Reproduces the Kusari pico scenario: scanning a Go source repo
//! with `--root-name X --root-version Y` was reporting
//! `waybill:graph-completeness: partial` with reason
//! `multi-ecosystem-partial-root: golang`. Post-m192 it reports
//! `complete` — the operator's synthetic root now covers the
//! per-ecosystem-root slot so the classifier no longer over-fires.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::common;
use common::bin;
use common::normalize::apply_fake_home_env;

fn scan_with_args(dir: &Path, format: &str, extra_args: &[&str]) -> Value {
    let workdir = tempfile::tempdir().expect("workdir tempdir");
    let fake_home = tempfile::tempdir().expect("fake-home tempdir");
    let out_ext = match format {
        "cyclonedx-json" => "cdx.json",
        "spdx-2.3-json" => "spdx.json",
        "spdx-3-json" => "spdx3.json",
        _ => panic!("unknown format {format}"),
    };
    let out_path = workdir.path().join(format!("out.{out_ext}"));

    let mut cmd = Command::new(bin());
    apply_fake_home_env(&mut cmd, fake_home.path());
    cmd.args([
        "--offline",
        "sbom",
        "scan",
        "--path",
        dir.to_str().unwrap(),
        "--format",
        format,
        "--output",
        out_path.to_str().unwrap(),
    ]);
    for a in extra_args {
        cmd.arg(*a);
    }
    let output = cmd.output().expect("spawn waybill");
    assert!(
        output.status.success(),
        "scan failed: format={format} args={extra_args:?} stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes = std::fs::read(&out_path).expect("read output");
    serde_json::from_slice(&bytes).expect("parse output json")
}

/// Small synthetic Go source project — go.mod + main.go. The point
/// isn't the dep tree; it's that the scan emits Go components AND
/// accepts the operator's --root-name override.
///
/// Spec 1974 (#2032): this go.mod required `github.com/spf13/cobra` with
/// no go.sum, and the scan said `complete` only because the requirement
/// was dropped. It is listed now, as declared, so the Go inventory is not
/// complete. The fixture requires nothing, which gives the components the
/// old one gave (the main module and `stdlib`) and keeps `complete` true.
///
/// Measured 2026-12-17: disabling milestone 192's synthesis in
/// `graph_completeness/bfs.rs` fails none of these tests, with this
/// fixture or the old one, because the main module already seeds the
/// golang root. The synthesis is covered by `bfs.rs`'s `m192_*` unit
/// tests, which do fail.
fn build_go_source_project(dir: &Path) -> PathBuf {
    let project = dir.join("m192-go-project");
    std::fs::create_dir_all(&project).expect("mkdir project");
    std::fs::write(
        project.join("go.mod"),
        "module example.com/m192\n\n\
         go 1.22\n",
    )
    .expect("write go.mod");
    std::fs::write(
        project.join("main.go"),
        "package main\n\nimport \"github.com/spf13/cobra\"\n\n\
         fn main() {}\n", // deliberately not compiled — waybill doesn't build the code
    )
    .expect("write main.go");
    project
}

fn cdx_graph_completeness_value(doc: &Value) -> Option<String> {
    doc["metadata"]["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"].as_str() == Some("waybill:graph-completeness"))
        .and_then(|p| p["value"].as_str().map(str::to_string))
}

fn cdx_graph_completeness_reason(doc: &Value) -> Option<String> {
    doc["metadata"]["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"].as_str() == Some("waybill:graph-completeness-reason"))
        .and_then(|p| p["value"].as_str().map(str::to_string))
}

// ── US1 acceptance: --root-name Go source repo emits `complete` ───

#[test]
fn us1_go_source_with_root_name_reports_complete() {
    // The primary regression case from the Kusari pico report. Pre-m192
    // this returned `partial: multi-ecosystem-partial-root: golang`.
    let dir = tempfile::tempdir().unwrap();
    let project = build_go_source_project(dir.path());
    let doc = scan_with_args(
        &project,
        "cyclonedx-json",
        &["--root-name", "m192-service", "--root-version", "abc123"],
    );

    let value = cdx_graph_completeness_value(&doc)
        .expect("waybill:graph-completeness annotation present");
    assert_eq!(
        value, "complete",
        "operator-override Go source scan MUST report `complete` post-m192 (pre-m192 was `partial: multi-ecosystem-partial-root: golang`)"
    );

    // Reason annotation MUST be absent for a clean-complete scan.
    let reason = cdx_graph_completeness_reason(&doc);
    assert!(
        reason.is_none(),
        "graph-completeness-reason MUST be absent on a `complete` scan; got: {reason:?}"
    );
}

// ── US1 acceptance: cross-format consistency ─────────────────────

// ── US1 acceptance: --root-purl-type golang (Q2 answer A path) ────

#[test]
fn us1_root_purl_type_golang_reports_complete_no_duplicate_root() {
    // Q2 answer A: when operator picks `--root-purl-type golang`, the
    // target_ref is pkg:golang/... — the golang ecosystem is covered
    // by the operator's own root, no duplicate placeholder needed.
    let dir = tempfile::tempdir().unwrap();
    let project = build_go_source_project(dir.path());
    let doc = scan_with_args(
        &project,
        "cyclonedx-json",
        &[
            "--root-name",
            "github.com/example/m192-svc",
            "--root-version",
            "abc123",
            "--root-purl-type",
            "golang",
        ],
    );
    let value = cdx_graph_completeness_value(&doc)
        .expect("graph-completeness annotation present");
    assert_eq!(value, "complete");
    // Sanity: root PURL is pkg:golang/... (not pkg:generic/...).
    let root_purl = doc["metadata"]["component"]["purl"]
        .as_str()
        .expect("metadata.component.purl present");
    assert!(
        root_purl.starts_with("pkg:golang/"),
        "root PURL must reflect --root-purl-type; got: {root_purl}"
    );
}

// ── FR-004 / SC-004 byte-identity guard: native-root path is untouched ──
