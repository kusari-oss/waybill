//! Spec 1980 — the keyless conformance lane's classifier,
//! `scripts/keyless-attribution.sh`, against fixture verdict directories.
//!
//! A failed keyless run is classified from outcomes alone (spec FR-007):
//! the setup, build, suite and control steps' outcomes, and the verdict
//! file each keyless test writes. Each test here pins one of the seven
//! rules in `specs/1980-keyless-failure-attribution/contracts/attribution.md`,
//! or the order between two of them, so a mutation of the script fails a
//! named test without a CI run.
//!
//! Unix-only: the script is bash. It must also run under bash 3.2, which
//! is macOS's `/bin/bash`, because the macOS lanes run this file.

#![cfg(unix)]
#![cfg_attr(test, allow(clippy::unwrap_used))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

/// The six keyless tests, as the harness names their verdict files.
const SIX: [&str; 6] = [
    "m779_us1_workload_identity_signs",
    "m809_t015_keyless_writes_document_and_sidecar_and_validates",
    "m809_t016_signature_verifies_and_tamper_is_detected",
    "m809_t017_two_formats_produce_two_correctly_associated_artifacts",
    "m809_t024_signature_reference_is_inside_the_signed_document",
    "us2b_keyless_fr016_info_log_fields_m222",
];

/// Write one `<test>.verdict` per entry: `(test, verdict, stage)`.
fn verdicts(records: &[(&str, &str, Option<&str>)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (test, verdict, stage) in records {
        let mut body = format!("test={test}\nverdict={verdict}\n");
        if let Some(s) = stage {
            body.push_str(&format!("stage={s}\n"));
        }
        std::fs::write(dir.path().join(format!("{test}.verdict")), body).unwrap();
    }
    dir
}

/// All six tests with one verdict.
fn all(verdict: &str) -> tempfile::TempDir {
    let records: Vec<_> = SIX.iter().map(|t| (*t, verdict, None)).collect();
    verdicts(&records)
}

struct Run {
    code: i32,
    out: BTreeMap<String, String>,
    stdout: String,
    summary: String,
}

impl Run {
    fn class(&self) -> &str {
        self.out.get("class").map(String::as_str).unwrap_or("<missing>")
    }
    fn stage(&self) -> &str {
        self.out.get("stage").map(String::as_str).unwrap_or("<missing>")
    }
    fn evidence(&self) -> &str {
        self.out.get("evidence").map(String::as_str).unwrap_or("<missing>")
    }
}

fn run_script(args: &[&str]) -> Run {
    let summary = tempfile::NamedTempFile::new().unwrap();
    let out = Command::new(repo_root().join("scripts/keyless-attribution.sh"))
        .args(args)
        .arg("--summary")
        .arg(summary.path())
        .output()
        .expect("run scripts/keyless-attribution.sh");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let parsed = stdout
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Run {
        code: out.status.code().unwrap_or(-1),
        out: parsed,
        stdout,
        summary: std::fs::read_to_string(summary.path()).unwrap(),
    }
}

fn classify(setup: &str, build: &str, suite: &str, control: &str, dir: &Path) -> Run {
    classify_with(setup, build, suite, control, dir, &[])
}

fn classify_with(
    setup: &str,
    build: &str,
    suite: &str,
    control: &str,
    dir: &Path,
    extra: &[&str],
) -> Run {
    let dir = dir.to_str().unwrap();
    let mut args = vec![
        "--setup", setup, "--build", build, "--suite", suite, "--control", control,
        "--verdicts", dir,
    ];
    args.extend_from_slice(extra);
    let run = run_script(&args);
    assert_eq!(run.code, 0, "the classifier must exit 0 once it classifies; stdout:\n{}", run.stdout);
    run
}

// Rule 1: a setup or build step failed, so no keyless test could start.

#[test]
fn rule1_a_failed_build_is_could_not_run_at_build() {
    let empty = verdicts(&[]);
    let run = classify("success", "failure", "skipped", "skipped", empty.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "build"));
}

#[test]
fn rule1_a_failed_setup_is_could_not_run_at_setup() {
    let empty = verdicts(&[]);
    let run = classify("failure", "skipped", "skipped", "skipped", empty.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "setup"));
}

// Rule 2: green needs a positive record from every test.

#[test]
fn rule2_six_passed_records_are_green() {
    let dir = all("passed");
    let run = classify("success", "success", "success", "skipped", dir.path());
    assert_eq!((run.class(), run.stage()), ("none", ""));
}

// Rule 3: a passing suite step is not green unless every test passed
// (the spec's plan-time correction).

#[test]
fn rule3_a_skipped_test_on_a_passing_suite_is_could_not_run_at_gate() {
    let dir = all("skipped");
    let run = classify("success", "success", "success", "skipped", dir.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "gate"));
}

#[test]
fn rule3_a_passing_suite_with_no_records_is_could_not_run_at_suite() {
    let empty = verdicts(&[]);
    let run = classify("success", "success", "success", "skipped", empty.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "suite"));
}

#[test]
fn rule3_a_missing_verdict_directory_is_no_record() {
    let parent = tempfile::tempdir().unwrap();
    let gone = parent.path().join("never-created");
    let run = classify("success", "success", "success", "skipped", &gone);
    assert_eq!((run.class(), run.stage()), ("could-not-run", "suite"));
}

// Rule 4: a cancelled suite, or a failed one with no record.

#[test]
fn rule4_a_failed_suite_with_no_records_is_could_not_run_at_suite() {
    let empty = verdicts(&[]);
    let run = classify("success", "success", "failure", "success", empty.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "suite"));
}

#[test]
fn rule4_a_cancelled_suite_is_could_not_run_even_with_a_started_record() {
    // Without rule 4, the `started` record would make this rule 6's
    // waybill-defect: a timeout is not a verdict on waybill.
    let dir = verdicts(&[(SIX[2], "started", None), (SIX[0], "passed", None)]);
    let run = classify("success", "success", "cancelled", "skipped", dir.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "suite"));
}

#[test]
fn rule4_no_records_is_the_suite_even_when_the_control_failed() {
    // No keyless test started, so the stage is the suite, not the control
    // that ran afterwards (rule 4 before rule 5). T024 mutation C6.
    let empty = verdicts(&[]);
    let run = classify("success", "success", "failure", "failure", empty.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "suite"));
}

// Rule 5: a failed control means the services did not work.

#[test]
fn rule5_a_failed_control_beats_a_failed_test() {
    let dir = verdicts(&[(SIX[2], "failed", None), (SIX[0], "passed", None)]);
    let run = classify_with(
        "success", "success", "failure", "failure", dir.path(),
        &["--control-part", "sign"],
    );
    assert_eq!((run.class(), run.stage()), ("could-not-run", "control"));
    assert!(
        run.evidence().ends_with("control: failure (part: sign)"),
        "evidence must name the control's failing part: {}",
        run.evidence()
    );
}

// Rule 6: a test failed after its checks ran, and the control passed.

#[test]
fn rule6_a_failed_test_with_a_passing_control_is_a_waybill_defect() {
    let dir = verdicts(&[(SIX[2], "failed", None), (SIX[0], "passed", None)]);
    let run = classify("success", "success", "failure", "success", dir.path());
    assert_eq!((run.class(), run.stage()), ("waybill-defect", ""));
}

#[test]
fn rule6_a_test_left_at_started_counts_as_failed() {
    let dir = verdicts(&[(SIX[2], "started", None), (SIX[0], "passed", None)]);
    let run = classify("success", "success", "failure", "success", dir.path());
    assert_eq!(run.class(), "waybill-defect");
}

#[test]
fn rule6_an_unknown_verdict_counts_as_failed() {
    let dir = verdicts(&[(SIX[2], "bogus", None)]);
    let run = classify("success", "success", "failure", "success", dir.path());
    assert_eq!(run.class(), "waybill-defect");
}

#[test]
fn mixed_run_a_test_that_ran_and_failed_wins_over_one_that_could_not_run() {
    // Clarify Q1 (A5): defect evidence is not hidden by a sibling that
    // could not run.
    let dir = verdicts(&[
        (SIX[2], "could-not-run", Some("trust-root")),
        (SIX[3], "failed", None),
        (SIX[0], "passed", None),
    ]);
    let run = classify("success", "success", "failure", "success", dir.path());
    assert_eq!(run.class(), "waybill-defect");
    assert!(run.evidence().contains(&format!("failed: {}", SIX[3])), "{}", run.evidence());
    assert!(
        run.evidence().contains(&format!("could-not-run: {} (trust-root)", SIX[2])),
        "{}",
        run.evidence()
    );
}

// Rule 7: every failing test recorded could-not-run.

#[test]
fn rule7_only_could_not_run_failures_are_could_not_run_at_trust_root() {
    // Run 50458154908's shape: one verify call could not load the trust
    // root; nothing failed after its checks ran; the control passes.
    let dir = verdicts(&[
        (SIX[2], "could-not-run", Some("trust-root")),
        (SIX[0], "passed", None),
        (SIX[1], "passed", None),
    ]);
    let run = classify("success", "success", "failure", "success", dir.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "trust-root"));
}

#[test]
fn rule7_a_failed_suite_step_whose_tests_all_passed_is_could_not_run_at_suite() {
    let dir = all("passed");
    let run = classify("success", "success", "failure", "success", dir.path());
    assert_eq!((run.class(), run.stage()), ("could-not-run", "suite"));
}

// Output shape.

#[test]
fn evidence_lists_tests_by_verdict_and_ends_with_the_control() {
    let dir = verdicts(&[
        (SIX[2], "failed", None),
        (SIX[0], "passed", None),
        (SIX[1], "passed", None),
    ]);
    let run = classify("success", "success", "failure", "success", dir.path());
    assert_eq!(
        run.evidence(),
        format!("failed: {}; passed: {}, {}; control: success", SIX[2], SIX[0], SIX[1])
    );
    assert!(run.summary.contains("waybill-defect"), "summary:\n{}", run.summary);
}

#[test]
fn a_could_not_run_summary_says_the_failing_tests_did_not_judge_waybill() {
    let dir = verdicts(&[(SIX[2], "could-not-run", Some("trust-root"))]);
    let run = classify("success", "success", "failure", "success", dir.path());
    assert!(
        run.summary.contains("The failing tests did not judge waybill in this run."),
        "summary:\n{}",
        run.summary
    );
}

#[test]
fn stdout_holds_only_the_three_output_keys() {
    let dir = all("passed");
    let run = classify("success", "success", "success", "skipped", dir.path());
    let keys: Vec<_> = run.stdout.lines().map(|l| l.split('=').next().unwrap()).collect();
    assert_eq!(keys, ["class", "stage", "evidence"], "stdout:\n{}", run.stdout);
}

#[test]
fn a_missing_argument_exits_2_with_nothing_on_stdout() {
    let empty = verdicts(&[]);
    let run = run_script(&[
        "--setup", "success", "--build", "success", "--control", "skipped",
        "--verdicts", empty.path().to_str().unwrap(),
    ]);
    assert_eq!(run.code, 2);
    assert_eq!(run.stdout, "");
}

// ---------------------------------------------------------------------
// The workflow's wiring, read as text (as `release_gates.rs` does). These
// guard against the classifier or the control being disconnected, or the
// log search coming back.
// ---------------------------------------------------------------------

fn workflow() -> String {
    std::fs::read_to_string(repo_root().join(".github/workflows/keyless-conformance.yml"))
        .unwrap()
}

/// The workflow's lines with comments removed.
fn workflow_code() -> Vec<String> {
    workflow()
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(str::to_string)
        .collect()
}

#[test]
fn wiring_the_classifier_gets_all_four_outcomes() {
    let w = workflow();
    for needle in [
        "scripts/keyless-attribution.sh",
        "--setup \"$SETUP\" --build \"$BUILD\" --suite \"$SUITE\" --control \"$CONTROL\"",
        "SETUP: ${{ steps.setup.outcome }}",
        "BUILD: ${{ steps.build.outcome }}",
        "SUITE: ${{ steps.run.outcome }}",
        "CONTROL: ${{ steps.control.outcome }}",
        "--verdicts \"$RUNNER_TEMP/keyless-verdicts\"",
        "WAYBILL_KEYLESS_VERDICT_DIR: ${{ runner.temp }}/keyless-verdicts",
    ] {
        assert!(w.contains(needle), "keyless-conformance.yml lacks {needle:?}");
    }
}

#[test]
fn wiring_the_control_runs_only_after_a_failed_suite() {
    let w = workflow();
    assert!(w.contains("scripts/keyless-control.sh"), "no control step");
    assert!(
        w.contains("if: always() && steps.run.outcome == 'failure'"),
        "the control must run after, and only after, a failed suite (FR-004, FR-005)"
    );
}

#[test]
fn wiring_no_step_searches_the_log() {
    // FR-008: the classification reads outcomes, never error text.
    for line in workflow_code() {
        assert!(!line.contains("grep"), "a step greps again: {line}");
    }
}

#[test]
fn wiring_every_checkout_drops_its_credentials() {
    let w = workflow();
    let checkouts = w.matches("uses: actions/checkout@").count();
    let dropped = w.matches("persist-credentials: false").count();
    assert!(checkouts > 0);
    assert_eq!(checkouts, dropped, "every checkout needs persist-credentials: false");
}

#[test]
fn wiring_no_pull_request_trigger() {
    // FR-016 / m779 SC-008: no pull request is gated on Sigstore.
    for line in workflow_code() {
        assert!(!line.contains("pull_request"), "a pull_request trigger appeared: {line}");
    }
}

#[test]
fn wiring_issue_titles_two_live_and_one_retired() {
    // contracts/records.md: one issue per class (FR-011), and the single
    // pre-1980 title is closed rather than reused (FR-011a).
    let w = workflow();
    for title in [
        "[keyless] waybill keyless signing failed conformance",
        "[keyless] the keyless conformance check cannot run",
        "[keyless] Sigstore keyless conformance failing",
    ] {
        assert!(w.contains(title), "keyless-conformance.yml lacks the title {title:?}");
    }
}

#[test]
fn wiring_issue_jobs_key_on_the_class_and_stay_on_the_default_branch() {
    let w = workflow();
    // Both jobs keep #2081's guard.
    assert_eq!(
        w.matches("&& github.ref_name == github.event.repository.default_branch").count(),
        2,
        "both issue jobs must write only from the default branch"
    );
    assert_eq!(w.matches("&& !inputs.dry_run").count(), 2, "both honour dry_run");
    // Green needs the classifier's `none`, not just a successful job: a
    // run whose tests all skipped passes the job and must close nothing.
    assert!(w.contains("&& needs.keyless.outputs.class == 'none'"), "report-success must require class none");
    assert!(w.contains("&& needs.keyless.outputs.class != 'none'"), "report-failure must key on the class");
    assert!(!w.contains("failure_class"), "the pre-1980 output is gone");
}
