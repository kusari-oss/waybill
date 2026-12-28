//! Spec 2022: `scripts/verify/record-failures.py` records each failing test
//! of a nextest log once, records the run with its counts, and refuses a log
//! that never reached its Summary rather than recording a clean run.
#![allow(clippy::unwrap_used)]

use std::process::Command;

use crate::common;

/// The script over `log` with a scratch ledger: (exit code, runs.tsv, failures.tsv).
fn record(log: &str) -> (i32, String, String) {
    let d = tempfile::tempdir().unwrap();
    let log_path = d.path().join("run.log");
    std::fs::write(&log_path, log).unwrap();
    let ledger = d.path().join("ledger");
    let script = common::workspace_root().join("scripts/verify/record-failures.py");
    let o = Command::new("python3")
        .arg("-I")
        .arg(script)
        .args(["gate"])
        .arg(&log_path)
        .args(["0123abcd", "waybill-fixture-branch"])
        .env("WAYBILL_TEST_LEDGER_DIR", &ledger)
        .output()
        .unwrap();
    let read = |f: &str| std::fs::read_to_string(ledger.join(f)).unwrap_or_default();
    (o.status.code().unwrap_or(-1), read("runs.tsv"), read("failures.tsv"))
}

const FAILING: &str = "\
        PASS [   0.182s] (1/3) waybill::it a::passes
        FAIL [   2.744s] (2/3) waybill::it a::breaks
     TIMEOUT [ 300.000s] (3/3) waybill::bin/waybill m::tests::hangs
────────────
     Summary [ 302.000s] 3 tests run: 1 passed, 2 failed, 4 skipped
        FAIL [   2.744s] (2/3) waybill::it a::breaks
     TIMEOUT [ 300.000s] (3/3) waybill::bin/waybill m::tests::hangs
";

#[test]
fn each_failure_is_recorded_once_with_its_run() {
    let (code, runs, failures) = record(FAILING);
    assert_eq!(code, 0);
    let rows: Vec<Vec<&str>> = failures.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(rows.len(), 2, "{failures}");
    assert_eq!(rows[0][1..], ["0123abcd", "waybill-fixture-branch", "gate", "FAIL", "waybill::it a::breaks"]);
    assert_eq!(rows[1][4..], ["TIMEOUT", "waybill::bin/waybill m::tests::hangs"]);
    let run: Vec<&str> = runs.trim_end().split('\t').collect();
    assert_eq!(run[1..], ["0123abcd", "waybill-fixture-branch", "gate", "3", "2"]);
}

#[test]
fn a_clean_run_is_recorded_with_no_failure() {
    let (code, runs, failures) = record("     Summary [   1.000s] 5 tests run: 5 passed, 1 skipped\n");
    assert_eq!(code, 0);
    assert!(failures.is_empty(), "{failures}");
    assert!(runs.trim_end().ends_with("\tgate\t5\t0"), "{runs}");
}

#[test]
fn a_log_without_a_summary_records_nothing() {
    let (code, runs, failures) = record("error: could not compile `waybill`\n");
    assert_eq!(code, 2, "a run that never finished is not a clean run");
    assert!(runs.is_empty() && failures.is_empty());
}
