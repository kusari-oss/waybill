//! Spec 2022 (US3, FR-006): `scripts/verify/test-budget.py` fails a test or
//! a test file over its time budget, honours a listed ceiling, and refuses a
//! log with no test line in it.
#![allow(clippy::unwrap_used)]

use std::process::Command;

use crate::common;

fn line(secs: f64, name: &str) -> String {
    format!("        PASS [{secs:>8.3}s] (    1/4593) waybill::it {name}\n")
}

/// The script on `log` with `budget` as its budget file: (exit code, output).
fn run(log: &str, budget: &str) -> (i32, String) {
    let d = tempfile::tempdir().unwrap();
    let (log_path, budget_path) = (d.path().join("gate.log"), d.path().join("time-budget.tsv"));
    std::fs::write(&log_path, log).unwrap();
    std::fs::write(&budget_path, budget).unwrap();
    let script = common::workspace_root().join("scripts/verify/test-budget.py");
    let o = Command::new("python3").arg("-I").arg(script).arg(&log_path).arg(&budget_path).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

#[test]
fn a_log_within_budget_passes() {
    let (code, out) = run(&(line(0.4, "a::x") + &line(4.9, "b::y")), "");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_slow_test_fails() {
    let (code, out) = run(&line(5.5, "a::slow"), "");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("test\ta::slow\t5.5 s > 5.0 s"), "{out}");
}

#[test]
fn a_slow_file_fails() {
    let log: String = (0..5).map(|i| line(4.5, &format!("big::t{i}"))).collect();
    let (code, out) = run(&log, "");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("file\tbig\t22.5 s > 20.0 s"), "{out}");
}

#[test]
fn a_listed_ceiling_is_honoured_and_enforced() {
    let budget = "test\ta::slow\t9.0\t6.0\t2026-12-28\ta real-nix scan\n";
    assert_eq!(run(&line(8.0, "a::slow"), budget).0, 0);
    let (code, out) = run(&line(9.5, "a::slow"), budget);
    assert_eq!(code, 1, "{out}");
}

#[test]
fn a_log_with_no_test_line_is_refused() {
    let (code, out) = run("    Finished `test` profile\n", "");
    assert_eq!(code, 2, "a check that read nothing passed nothing: {out}");
}
