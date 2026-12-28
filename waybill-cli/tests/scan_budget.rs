//! Spec 2022 (US3, FR-006): a debug waybill run by a nextest test records the
//! test, and `scripts/verify/scan-budget.py` fails a test that runs waybill
//! more often than its budget, refuses a log with nothing in it, and fails an
//! allowance the run no longer needs.
#![allow(clippy::unwrap_used)]

use std::process::Command;

use crate::common;

/// `scan-budget.py` over a count directory holding `log`, with `budget`:
/// (exit code, output).
fn run(log: &str, budget: &str) -> (i32, String) {
    let d = tempfile::tempdir().unwrap();
    let counts = d.path().join("counts");
    std::fs::create_dir_all(&counts).unwrap();
    std::fs::write(counts.join("run.log"), log).unwrap();
    let budget_path = d.path().join("scan-budget.tsv");
    std::fs::write(&budget_path, budget).unwrap();
    let script = common::workspace_root().join("scripts/verify/scan-budget.py");
    let o = Command::new("python3").arg("-I").arg(script).arg(&counts).arg(&budget_path).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn runs(test: &str, n: usize) -> String {
    format!("waybill::it${test}\n").repeat(n)
}

#[test]
fn within_the_default_passes() {
    let (code, out) = run(&(runs("a::x", 1) + &runs("b::y", 6)), "");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn over_the_default_fails() {
    let (code, out) = run(&runs("a::many", 7), "");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("over\ta::many\truns waybill 7 times > 6"), "{out}");
}

#[test]
fn a_listed_allowance_is_honoured_and_enforced() {
    let budget = "a::many\t20\ta determinism check\n";
    assert_eq!(run(&runs("a::many", 20), budget).0, 0);
    let (code, out) = run(&runs("a::many", 21), budget);
    assert_eq!(code, 1, "{out}");
}

#[test]
fn an_allowance_no_longer_needed_fails() {
    let (code, out) = run(&runs("a::fewer", 2), "a::fewer\t20\twas a loop\n");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("stale\ta::fewer"), "{out}");
    let (code, out) = run(&runs("b::x", 1), "a::gone\t20\twas deleted\n");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("stale\ta::gone"), "{out}");
}

#[test]
fn a_log_with_no_test_is_refused() {
    let (code, out) = run("", "");
    assert_eq!(code, 2, "a check that read nothing passed nothing: {out}");
}

/// The hook: a debug waybill with the directory and a nextest attempt id
/// set records the test once per run; without the attempt id it records
/// nothing.
#[test]
fn a_debug_waybill_records_the_test_that_ran_it() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("counts");
    let run_once = |attempt: Option<&str>| {
        let mut cmd = Command::new(common::bin());
        cmd.arg("--version").env("WAYBILL_INVOCATION_COUNT_DIR", &dir).env_remove("NEXTEST_ATTEMPT_ID");
        if let Some(a) = attempt {
            cmd.env("NEXTEST_ATTEMPT_ID", a);
        }
        assert!(cmd.output().unwrap().status.success());
    };
    run_once(None);
    assert!(!dir.join("r1.log").exists(), "no attempt id, nothing recorded");
    run_once(Some("r1:waybill::it$waybill_fixture::t"));
    run_once(Some("r1:waybill::it$waybill_fixture::t"));
    assert_eq!(std::fs::read_to_string(dir.join("r1.log")).unwrap(), "waybill::it$waybill_fixture::t\n".repeat(2));
}
