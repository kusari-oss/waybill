//! Mutation tests for the two release gates in `scripts/`.
//!
//! Both gates exist because prose did not hold. `CLAUDE.md` has said "check
//! the gate's own exit status, not a pipeline's" and "measure before
//! designing" for milestones, with worked examples, and v0.11.0 still shipped
//! as a patch and still had its fixtures hand-edited to clear a grep. A rule
//! that needs cooperation is not a gate.
//!
//! So each test here answers the only question that matters about a gate:
//! **can it fail?** A gate that cannot is indistinguishable from one that
//! passed, which is the same vacuity trap the SBOM invariant catalogue exists
//! to avoid (`docs/reference/sbom-invariants.md`).
//!
//! Unix-only, deliberately and at the test level rather than via an early
//! `return` inside each body: `gate.sh` is POSIX shell, the gates run in CI's
//! Linux lane and on maintainers' macOS, and Windows has no role in cutting a
//! release. An early-return shim would also trip Windows clippy, which
//! `pre-pr.sh` cannot see.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("waybill-cli sits inside the workspace root")
        .to_path_buf()
}

// ---------------------------------------------------------------------------
// scripts/check-release-version.py
// ---------------------------------------------------------------------------

/// Run the version gate against a synthetic changelog + Cargo.toml.
fn check_version(changelog: &str, cargo_version: &str) -> Output {
    let dir = tempfile::tempdir().expect("tempdir");
    let cl = dir.path().join("CHANGELOG.md");
    let ct = dir.path().join("Cargo.toml");
    std::fs::write(&cl, changelog).expect("write changelog");
    std::fs::write(
        &ct,
        format!("[workspace.package]\nversion = \"{cargo_version}\"\n"),
    )
    .expect("write cargo");
    Command::new("python3")
        .arg(repo_root().join("scripts/check-release-version.py"))
        .arg(&cl)
        .arg(&ct)
        .output()
        .expect("python3 is on PATH; CI workflows already invoke it")
}

fn stdout_of(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn stderr_of(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

/// The v0.11.0 shape: a patch version over a changelog section that adds a
/// subcommand. This is the defect the gate was written for.
#[test]
fn a_patch_release_that_adds_something_is_refused() {
    let out = check_version(
        "# Changelog\n\n## [Unreleased]\n\n## [0.10.1] - 2026-10-16\n\n\
         ### Added\n\n- **`waybill sbom edit`** derives an edited SBOM.\n\
         - **`waybill sbom verify-chain`** checks a signature.\n\n\
         ## [0.10.0] - 2026-10-05\n\n### Fixed\n\n- something\n",
        "0.10.1",
    );
    assert!(
        !out.status.success(),
        "a patch release carrying `### Added` entries must be refused; got stdout={} stderr={}",
        stdout_of(&out),
        stderr_of(&out)
    );
    let msg = format!("{}{}", stdout_of(&out), stderr_of(&out));
    assert!(msg.contains("patch bump"), "the message must name the class: {msg}");
    assert!(
        msg.contains("sbom edit"),
        "the message must quote the offending entry, so the reader can judge it: {msg}"
    );
}

/// The control that makes the test above mean something: the *same* entries
/// under a minor version pass. Without this, the gate could be refusing the
/// `### Added` heading rather than the version class.
#[test]
fn the_same_added_entries_under_a_minor_version_are_accepted() {
    let out = check_version(
        "# Changelog\n\n## [Unreleased]\n\n## [0.11.0] - 2026-10-16\n\n\
         ### Added\n\n- **`waybill sbom edit`** derives an edited SBOM.\n\
         - **`waybill sbom verify-chain`** checks a signature.\n\n\
         ## [0.10.0] - 2026-10-05\n\n### Fixed\n\n- something\n",
        "0.11.0",
    );
    assert!(
        out.status.success(),
        "a minor release may add things: {}{}",
        stdout_of(&out),
        stderr_of(&out)
    );
    assert!(stdout_of(&out).contains("minor bump"), "{}", stdout_of(&out));
}

#[test]
fn a_patch_release_that_only_fixes_is_accepted() {
    let out = check_version(
        "# Changelog\n\n## [0.10.1] - 2026-10-16\n\n### Fixed\n\n- a real fix\n\n\
         ## [0.10.0] - 2026-10-05\n\n### Fixed\n\n- something\n",
        "0.10.1",
    );
    assert!(
        out.status.success(),
        "a patch that only fixes is exactly what a patch is for: {}{}",
        stdout_of(&out),
        stderr_of(&out)
    );
    assert!(stdout_of(&out).contains("patch bump"), "{}", stdout_of(&out));
}

/// A `Cargo.toml` one patch ahead of the changelog (how every release cycle
/// began before spec 1691, and still what a release PR looks like before its
/// changelog section is cut) must be *named*, not silently passed: a gate
/// whose quiet path looks like approval is how the placeholder went
/// unquestioned in the first place.
#[test]
fn a_development_state_is_named_rather_than_passed_silently() {
    let out = check_version(
        "# Changelog\n\n## [Unreleased]\n\n### Added\n\n- work in progress\n\n\
         ## [0.11.0] - 2026-10-16\n\n### Fixed\n\n- x\n\n## [0.10.0] - 2026-10-05\n\n### Fixed\n\n- y\n",
        "0.11.1",
    );
    assert!(out.status.success(), "{}{}", stdout_of(&out), stderr_of(&out));
    let s = stdout_of(&out);
    assert!(
        s.contains("NOT A RELEASE"),
        "the development state must say so in its own words, never print OK: {s}"
    );
    assert!(
        !s.contains("OK:"),
        "a skipped judgement must not read as a passed one: {s}"
    );
}

/// Regression: the gate first compared `0.10.0` against its own
/// `0.10.0-alpha.2`, whose numerics are identical, read that as a patch bump
/// from itself, and would have let any `### Added` through. The predecessor is
/// the previous *stable* release.
#[test]
fn a_pre_release_of_the_same_version_is_not_the_comparison_basis() {
    let out = check_version(
        "# Changelog\n\n## [0.10.0] - 2026-10-05\n\n### Added\n\n- a feature\n\n\
         ## [0.10.0-alpha.2] - 2026-09-27\n\n### Fixed\n\n- x\n\n\
         ## [0.9.0] - 2026-09-01\n\n### Fixed\n\n- y\n",
        "0.10.0",
    );
    assert!(
        out.status.success(),
        "0.10.0's predecessor is 0.9.0, making this a minor: {}{}",
        stdout_of(&out),
        stderr_of(&out)
    );
    let s = stdout_of(&out);
    assert!(
        s.contains("minor bump from 0.9.0"),
        "the basis must be the previous stable release, not this version's own alpha: {s}"
    );
}

/// The committed tree must satisfy its own gate, or the gate is decoration.
#[test]
fn the_committed_tree_satisfies_the_version_gate() {
    let root = repo_root();
    let out = Command::new("python3")
        .arg(root.join("scripts/check-release-version.py"))
        .arg(root.join("CHANGELOG.md"))
        .arg(root.join("Cargo.toml"))
        .output()
        .expect("python3 on PATH");
    assert!(
        out.status.success(),
        "the committed CHANGELOG.md + Cargo.toml must pass: {}{}",
        stdout_of(&out),
        stderr_of(&out)
    );
}

// ---------------------------------------------------------------------------
// scripts/check-tag-matches-manifest.sh
// ---------------------------------------------------------------------------

/// Run the stable-tag check against a synthetic Cargo.toml.
fn check_tag(tag: &str, manifest: &str) -> Output {
    let dir = tempfile::tempdir().expect("tempdir");
    let ct = dir.path().join("Cargo.toml");
    std::fs::write(&ct, manifest).expect("write cargo");
    Command::new(repo_root().join("scripts/check-tag-matches-manifest.sh"))
        .arg(tag)
        .arg(&ct)
        .output()
        .expect("the script is executable")
}

const MANIFEST_0_20_0: &str =
    "[workspace]\nmembers = [\"a\"]\n\n[workspace.package]\nedition = \"2021\"\nversion = \"0.20.0\"\n\n[workspace.dependencies]\nversion = \"9.9.9\"\n";

/// The build no longer reads git tags, so the release workflow is where a
/// stable tag is checked against `Cargo.toml`.
#[test]
fn a_stable_tag_must_state_the_manifests_version() {
    let ok = check_tag("v0.20.0", MANIFEST_0_20_0);
    assert!(ok.status.success(), "{}", stderr_of(&ok));
    let bad = check_tag("v0.21.0", MANIFEST_0_20_0);
    assert!(!bad.status.success(), "a stable tag ahead of Cargo.toml passed");
    let message = stderr_of(&bad);
    assert!(message.contains("v0.21.0") && message.contains("0.20.0"), "{message}");
}

/// A nightly or other pre-release tag is not compared: `Cargo.toml` holds
/// the last stable release.
#[test]
fn a_pre_release_tag_is_not_compared_with_the_manifest() {
    for tag in ["v0.20.1-nightly.20261205", "v0.21.0-rc.1"] {
        let o = check_tag(tag, MANIFEST_0_20_0);
        assert!(o.status.success(), "{tag}: {}", stderr_of(&o));
        assert!(stdout_of(&o).contains("not a stable release tag"), "{tag}: {}", stdout_of(&o));
    }
}

/// A manifest the script cannot read a version from fails; it does not
/// pass by comparing nothing.
#[test]
fn a_manifest_without_a_workspace_version_fails_the_tag_check() {
    let o = check_tag("v0.20.0", "[package]\nversion = \"0.20.0\"\n");
    assert!(!o.status.success());
    assert!(stderr_of(&o).contains("no [workspace.package] version"), "{}", stderr_of(&o));
}

/// The workflow calls the script, for the tag being released.
#[test]
fn the_release_workflow_checks_a_stable_tag_against_the_manifest() {
    let workflow = std::fs::read_to_string(repo_root().join(".github/workflows/release.yml")).expect("release.yml");
    assert!(workflow.contains("./scripts/check-tag-matches-manifest.sh \"$TAG_NAME\" Cargo.toml"));
}

// ---------------------------------------------------------------------------
// scripts/gate.sh
// ---------------------------------------------------------------------------

struct Gate {
    out: Output,
    log: String,
}

fn run_gate(args: &[&str], shell_cmd: &str) -> Gate {
    let dir = tempfile::tempdir().expect("tempdir");
    let name = args
        .iter()
        .rev()
        .find(|a| !a.starts_with("--"))
        .copied()
        .unwrap_or("gate");
    let out = Command::new(repo_root().join("scripts/gate.sh"))
        .args(args)
        .arg("--")
        .arg("sh")
        .arg("-c")
        .arg(shell_cmd)
        .env("GATE_LOG_DIR", dir.path())
        .output()
        .expect("gate.sh is executable");
    let log = std::fs::read_to_string(dir.path().join(format!("{name}.log"))).unwrap_or_default();
    Gate { out, log }
}

#[test]
fn a_failing_command_fails_the_gate() {
    let g = run_gate(&["boom"], "echo working; exit 3");
    assert!(!g.out.status.success(), "a command exiting 3 must fail the gate");
    assert!(g.log.contains("GATE_EXIT=3"), "log must record the real status: {}", g.log);
    assert!(g.log.contains("GATE_RESULT=fail"), "{}", g.log);
}

/// The reason `--expect` exists. A build that never compiled contains no
/// failures either, so exiting 0 is not evidence the work happened.
#[test]
fn exiting_zero_without_the_expected_signal_fails() {
    let g = run_gate(&["--expect", "all tests passed", "quiet"], "echo nothing to do");
    assert!(
        !g.out.status.success(),
        "a gate that exits 0 without its positive signal must fail: {}",
        String::from_utf8_lossy(&g.out.stdout)
    );
    assert!(g.log.contains("GATE_EXIT=0"), "{}", g.log);
    assert!(g.log.contains("GATE_RESULT=fail"), "{}", g.log);
    assert!(
        g.log.contains("GATE_MISSING_EXPECTED=all tests passed"),
        "the log must name which signal was absent: {}",
        g.log
    );
}

#[test]
fn a_present_expected_signal_passes() {
    let g = run_gate(&["--expect", "all tests passed", "good"], "echo all tests passed");
    assert!(
        g.out.status.success(),
        "stdout={} log={}",
        String::from_utf8_lossy(&g.out.stdout),
        g.log
    );
    assert!(g.log.contains("GATE_RESULT=pass"), "{}", g.log);
}

/// The property the script exists for: a caller who pipes it loses `$?`, and
/// the log still carries the verdict.
#[test]
fn the_verdict_survives_a_caller_that_loses_the_exit_code() {
    let g = run_gate(&["boom"], "exit 3");
    assert!(
        g.log.lines().any(|l| l == "GATE_RESULT=fail"),
        "GATE_RESULT must be recoverable from the log alone: {}",
        g.log
    );
    assert!(
        g.log.lines().any(|l| l == "GATE_EXIT=3"),
        "GATE_EXIT must be recoverable from the log alone: {}",
        g.log
    );
}

/// Regression: the summary used to re-grep the log *after* appending a footer
/// that quotes the patterns it reports on, so a missing signal was found in
/// the very line saying it was missing, and the gate printed
/// `expect: found` for something absent. The verdict was right and the
/// human-readable line lied — the defect this script exists to prevent,
/// committed by the script itself.
#[test]
fn an_expected_signal_is_not_satisfied_by_the_gates_own_footer() {
    let g = run_gate(&["--expect", "GATE_MISSING_EXPECTED", "selfref"], "echo nothing");
    let stdout = String::from_utf8_lossy(&g.out.stdout);
    assert!(
        !g.out.status.success(),
        "a pattern absent from the command's output must fail even when the footer contains it: {stdout}"
    );
    assert!(
        stdout.contains("expect: MISSING"),
        "the summary must report it missing, not found: {stdout}"
    );
    assert!(
        !stdout.contains("expect: found"),
        "the summary must not claim to have found it: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// The nextest positive signal (spec 1658, constitution 4.1.0)
// ---------------------------------------------------------------------------

/// The summary `--expect` from CLAUDE.md and `contracts/gate.md` C2. Kept
/// byte-identical to the documented one by
/// `the_documented_gate_invocation_uses_this_summary_pattern`.
const NEXTEST_SUMMARY: &str =
    r"^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$";

const PASSING_LIB: &str = "#[test] fn a() {}\n#[test] fn b() {}\n#[test] #[ignore] fn c() {}\n";

/// A scratch crate holding `lib_rs`, outside the workspace, with its own
/// target directory.
fn scratch_crate(lib_rs: &str, nextest_toml: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    if let Some(cfg) = nextest_toml {
        std::fs::create_dir(dir.path().join(".config")).expect("mkdir .config");
        std::fs::write(dir.path().join(".config/nextest.toml"), cfg).expect("write nextest.toml");
    }
    std::fs::create_dir(dir.path().join("src")).expect("mkdir src");
    std::fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"gate-probe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("write Cargo.toml");
    std::fs::write(dir.path().join("src/lib.rs"), lib_rs).expect("write lib.rs");
    dir
}

/// Run `gate.sh --expect NEXTEST_SUMMARY` around nextest on a scratch crate.
///
/// The command ends in `; exit 0`, so its exit status says nothing: only the
/// summary expectation can fail the gate. That is the case the expectation
/// exists for (a caller or wrapper that loses the status), and it is what
/// makes each test below able to fail when the expectation is removed.
fn nextest_gate(
    lib_rs: &str,
    nextest_toml: Option<&str>,
    nextest_args: &str,
    env: &[(&str, &str)],
    expect: bool,
) -> Gate {
    let krate = scratch_crate(lib_rs, nextest_toml);
    let logs = tempfile::tempdir().expect("tempdir");
    let mut cmd = Command::new(repo_root().join("scripts/gate.sh"));
    if expect {
        cmd.args(["--expect", NEXTEST_SUMMARY]);
    }
    cmd.arg("nextest-probe")
        .arg("--")
        .arg("sh")
        .arg("-c")
        .arg(format!(
            "cargo nextest run --no-fail-fast --color never {nextest_args}; exit 0"
        ))
        .current_dir(krate.path())
        .env("GATE_LOG_DIR", logs.path())
        .env("CARGO_TARGET_DIR", krate.path().join("target"));
    // An outer nextest run exports its own settings; the inner run must not
    // inherit them.
    for (k, _) in std::env::vars() {
        if k.starts_with("NEXTEST_") {
            cmd.env_remove(k);
        }
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd
        .output()
        .expect("gate.sh is executable, and cargo-nextest is installed (CLAUDE.md, pre-PR)");
    let log = std::fs::read_to_string(logs.path().join("nextest-probe.log")).unwrap_or_default();
    Gate { out, log }
}

fn nextest_installed() {
    let ok = Command::new("cargo")
        .args(["nextest", "--version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    assert!(
        ok,
        "cargo-nextest is required for these gate tests and for pre-pr.sh: \
         brew install cargo-nextest, or cargo install cargo-nextest --locked"
    );
}

#[test]
fn a_passing_nextest_run_passes_the_summary_gate() {
    nextest_installed();
    let g = nextest_gate(PASSING_LIB, None, "", &[], true);
    assert!(g.log.contains("GATE_RESULT=pass"), "{}", g.log);
    assert!(
        g.log.contains("2 tests run: 2 passed, 1 skipped"),
        "the summary the pattern matched: {}",
        g.log
    );
}

#[test]
fn a_failing_test_fails_the_summary_gate_even_with_exit_zero() {
    nextest_installed();
    let lib = "#[test] fn a() {}\n#[test] fn b() { panic!(\"boom\") }\n";
    let g = nextest_gate(lib, None, "", &[], true);
    assert!(g.log.contains("GATE_EXIT=0"), "the status was hidden: {}", g.log);
    assert!(g.log.contains("GATE_RESULT=fail"), "{}", g.log);
    assert!(
        g.log.contains("2 tests run: 1 passed, 1 failed"),
        "no-fail-fast: both tests ran: {}",
        g.log
    );
}

#[test]
fn a_build_that_does_not_compile_fails_the_summary_gate() {
    nextest_installed();
    let g = nextest_gate("#[test] fn a() { undefined_name }\n", None, "", &[], true);
    assert!(g.log.contains("GATE_RESULT=fail"), "{}", g.log);
    assert!(
        !g.log.lines().any(|l| l.trim_start().starts_with("Summary [")),
        "a build that never compiled prints no summary: {}",
        g.log
    );
}

#[test]
fn a_run_of_zero_tests_fails_the_summary_gate() {
    nextest_installed();
    // `--no-tests=pass` makes nextest itself exit 0 on an empty run, so the
    // `[1-9]` in the pattern is the only thing standing between "no tests ran"
    // and a pass.
    let g = nextest_gate(PASSING_LIB, None, "--no-tests=pass -E 'test(=no_such_test)'", &[], true);
    assert!(g.log.contains("0 tests run"), "{}", g.log);
    assert!(g.log.contains("GATE_RESULT=fail"), "{}", g.log);
}

#[test]
fn forced_colour_does_not_break_the_summary_gate() {
    nextest_installed();
    // CI sets CARGO_TERM_COLOR=always (ci.yml). `--color never` must win, or
    // escape codes inside the Summary line would fail every green run.
    let g = nextest_gate(PASSING_LIB, None, "", &[("CARGO_TERM_COLOR", "always")], true);
    assert!(g.log.contains("GATE_RESULT=pass"), "{}", g.log);
}

/// Nextest marks a test that outlives its slow threshold and appends
/// `(N slow)` after `passed` in the summary. A slow test is still a pass; the
/// first version of the pattern rejected it, which CI's first run showed
/// (`9304 passed (1 slow), 56 skipped`, Linux, PR #1724).
#[test]
fn a_slow_test_still_passes_the_summary_gate() {
    nextest_installed();
    let lib = "#[test] fn a() {}\n#[test] fn b() { std::thread::sleep(std::time::Duration::from_millis(1500)) }\n";
    let cfg = "[profile.default]\nslow-timeout = { period = \"500ms\" }\n";
    let g = nextest_gate(lib, Some(cfg), "", &[], true);
    assert!(g.log.contains("(1 slow)"), "the probe must actually be slow: {}", g.log);
    assert!(g.log.contains("GATE_RESULT=pass"), "{}", g.log);
}

/// `pre-pr.sh` must refuse to run without nextest rather than fall back to
/// `cargo test`. PATH holds only what the check needs, and CARGO_HOME points
/// at an empty directory, because cargo also looks for subcommands in
/// `$CARGO_HOME/bin`, where CI's install step puts nextest.
#[test]
fn pre_pr_refuses_to_run_without_nextest() {
    let bin = tempfile::tempdir().expect("tempdir");
    let cargo_home = tempfile::tempdir().expect("tempdir");
    for tool in ["cargo", "rustc", "bash"] {
        let found = Command::new("sh")
            .arg("-c")
            .arg(format!("command -v {tool}"))
            .output()
            .expect("sh");
        let path = String::from_utf8_lossy(&found.stdout).trim().to_string();
        assert!(!path.is_empty(), "{tool} must be on PATH to build this test's PATH");
        std::os::unix::fs::symlink(&path, bin.path().join(tool)).expect("symlink");
    }
    let mut cmd = Command::new(repo_root().join("scripts/pre-pr.sh"));
    cmd.current_dir(repo_root())
        .env("PATH", bin.path())
        .env("CARGO_HOME", cargo_home.path());
    if let Ok(home) = std::env::var("RUSTUP_HOME") {
        cmd.env("RUSTUP_HOME", home);
    } else if let Ok(home) = std::env::var("HOME") {
        cmd.env("RUSTUP_HOME", Path::new(&home).join(".rustup"));
    }
    let out = cmd.output().expect("pre-pr.sh is executable");
    let err = stderr_of(&out);
    assert!(!out.status.success(), "pre-pr.sh must fail without nextest: {err}");
    assert!(
        err.contains("cargo-nextest is required"),
        "the failure must name the missing tool, not some other missing one: {err}"
    );
    // It must stop at the check. Without this, a check that printed the
    // message and carried on would still fail later (no python3 on this
    // PATH), and the two assertions above would pass.
    assert!(
        !stdout_of(&out).contains(">>> "),
        "no pre-PR step may start once nextest is found missing: {}",
        stdout_of(&out)
    );
}

/// `make verify-local` runs the four static checks, then the gate on the same
/// tree. `pre-pr.sh` skips them only when `WAYBILL_PREPR_STATIC_CHECKED` is the
/// tree's current fingerprint, and runs them for any other value. `cargo` and
/// `python3` are stand-ins that print their arguments, so the test sees which
/// steps ran without building anything. `bash` is a wrapper that stands in
/// for the walker audit and runs anything else (pre-pr.sh itself) with the
/// host's bash: macOS's `/bin/bash` 3.2 cannot parse the audit script.
#[test]
fn pre_pr_skips_the_static_checks_only_for_this_trees_fingerprint() {
    let bin = tempfile::tempdir().expect("tempdir");
    let stand_in = |tool: &str, body: String| {
        let p = bin.path().join(tool);
        std::fs::write(&p, body).expect("write stand-in");
        std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("chmod");
    };
    for tool in ["cargo", "python3"] {
        stand_in(tool, format!("#!/bin/sh\necho \"stand-in {tool} $*\"\n"));
    }
    let real_bash = Command::new("sh").args(["-c", "command -v bash"]).output().expect("sh");
    let real_bash = stdout_of(&real_bash).trim().to_string();
    assert!(!real_bash.is_empty(), "bash must be on PATH");
    stand_in(
        "bash",
        format!(
            "#!/bin/sh\nif [ \"$1\" = scripts/check-walker-audit.sh ]; then echo \"stand-in bash $*\"; exit 0; fi\nexec {real_bash} \"$@\"\n"
        ),
    );
    let path = format!("{}:{}", bin.path().display(), std::env::var("PATH").unwrap_or_default());
    let fp = Command::new("bash")
        .arg("scripts/verify/tree-fingerprint.sh")
        .current_dir(repo_root())
        .output()
        .expect("tree-fingerprint.sh runs");
    assert!(fp.status.success(), "tree-fingerprint.sh: {}", stderr_of(&fp));
    let fp = stdout_of(&fp).trim().to_string();
    assert_eq!(fp.len(), 40, "a git object id: {fp}");
    let run = |checked: &str| {
        let out = Command::new(repo_root().join("scripts/pre-pr.sh"))
            .current_dir(repo_root())
            .env("PATH", &path)
            .env("WAYBILL_PREPR_STATIC_CHECKED", checked)
            .output()
            .expect("pre-pr.sh is executable");
        assert!(out.status.success(), "pre-pr.sh with stand-ins: {}{}", stdout_of(&out), stderr_of(&out));
        stdout_of(&out)
    };
    let homoglyphs = "stand-in python3 scripts/check-homoglyphs.py";
    let walker = "stand-in bash scripts/check-walker-audit.sh";
    let skipped = run(&fp);
    assert!(skipped.contains("not run again"), "the fingerprint matched, so the skip is reported: {skipped}");
    assert!(!skipped.contains(homoglyphs), "a matching fingerprint skips the static checks: {skipped}");
    let stale = run("0000000000000000000000000000000000000000");
    assert!(stale.contains(homoglyphs), "a stale fingerprint runs the static checks: {stale}");
    assert!(stale.contains(walker), "the walker audit too: {stale}");
    assert!(!skipped.contains(walker), "{skipped}");
    assert!(!stale.contains("not run again"), "{stale}");
    for out in [&skipped, &stale] {
        assert!(out.contains("stand-in cargo clippy --workspace --all-targets"), "clippy still runs: {out}");
        assert!(out.contains("stand-in cargo clippy -p waybill --no-default-features"), "and the build without default features (#2265): {out}");
        assert!(out.contains("stand-in cargo nextest run --workspace"), "the tests still run: {out}");
        assert!(out.contains(">>> all pre-PR checks passed."), "{out}");
    }
}

/// The pattern these tests exercise is the one CLAUDE.md tells people to run.
#[test]
fn the_documented_gate_invocation_uses_this_summary_pattern() {
    let doc = std::fs::read_to_string(repo_root().join("CLAUDE.md")).expect("CLAUDE.md");
    assert!(
        doc.contains(&format!("--expect '{NEXTEST_SUMMARY}'")),
        "CLAUDE.md's gate invocation must carry the tested summary pattern verbatim"
    );
}

// ---------------------------------------------------------------------------
// Spec 1691 — a version bump is three files, and nothing follows a release
// ---------------------------------------------------------------------------

/// The machinery of the second (development-bump) PR is gone, and the bump
/// script no longer regenerates goldens. If any of it comes back, the
/// release flow in RELEASING.md is wrong again.
/// verify-pr's dry-run review starts once verify-local passed on the head,
/// runs beside the corpus, quality and check steps, and is read after them,
/// including when one of them stops the run (spec 2014, 2026-12-29).
#[test]
fn verify_pr_reviews_beside_the_runs_and_reads_the_review_last() {
    let script = std::fs::read_to_string(repo_root().join("scripts/verify-pr.sh")).expect("verify-pr.sh");
    let at = |needle: &str| script.find(needle).unwrap_or_else(|| panic!("verify-pr.sh lacks {needle:?}"));
    let review = at("swansong pr review \"$pr\" --no-push > \"$V/review.out\" 2>&1 &\nreview_pid=$!");
    assert!(at("note verify-local PASS") < review, "the review starts only after verify-local's check");
    assert!(review < at("gh workflow run public-corpus.yml"), "the review starts before the runs are dispatched");
    assert_eq!(script.matches("swansong pr review \"$pr\"").count(), 1, "one review per run");
    let read = script.rfind("\nreview_collect\n").expect("review_collect after the checks");
    assert!(at("note checks PASS") < read, "the review is read after the checks");
    assert!(script.contains("stop() { note \"$1\" FAIL \"$2\"; review_collect;"), "a stop reports the review too");
}

#[test]
fn the_development_bump_machinery_is_gone() {
    let root = repo_root();
    for gone in ["scripts/check-version-bump.py", ".github/workflows/post-release.yml"] {
        assert!(!root.join(gone).exists(), "{gone} must not exist (spec 1691)");
    }
    let bump = std::fs::read_to_string(root.join("scripts/release-bump.sh")).expect("release-bump.sh");
    let commands: String = bump.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
    for banned in ["regen-goldens", "check-version-bump"] {
        assert!(!commands.contains(banned), "release-bump.sh must not run {banned}");
    }
    // Control: the filter kept the commands.
    assert!(commands.contains("cargo update --workspace"));
    let releasing = std::fs::read_to_string(root.join("RELEASING.md")).expect("RELEASING.md");
    for stale in ["Step 10", "step 10", "post-release.yml", "check-version-bump", "release/begin-"] {
        assert!(!releasing.contains(stale), "RELEASING.md still mentions {stale:?}");
    }
}

/// Between releases `Cargo.toml` now equals the changelog's newest released
/// section. The version gate re-judges that release and passes.
#[test]
fn between_releases_the_version_gate_rejudges_the_last_release() {
    let out = check_version(
        "# Changelog\n\n## [Unreleased]\n\n### Added\n\n- work in progress\n\n\
         ## [0.11.0] - 2026-10-16\n\n### Added\n\n- x\n\n## [0.10.0] - 2026-10-05\n\n### Fixed\n\n- y\n",
        "0.11.0",
    );
    assert!(out.status.success(), "{}{}", stdout_of(&out), stderr_of(&out));
    assert!(stdout_of(&out).contains("minor bump"), "{}", stdout_of(&out));
}

/// `### ` headings that appear more than once in the text between
/// `## [Unreleased]` and the next `## [`.
fn repeated_unreleased_headings(changelog: &str) -> Vec<String> {
    let Some(start) = changelog.find("## [Unreleased]") else {
        return vec!["<no [Unreleased] section>".to_string()];
    };
    let body = &changelog[start + "## [Unreleased]".len()..];
    let body = &body[..body.find("\n## [").unwrap_or(body.len())];
    let mut seen = std::collections::BTreeMap::<&str, usize>::new();
    for line in body.lines() {
        if let Some(h) = line.strip_prefix("### ") {
            *seen.entry(h.trim()).or_default() += 1;
        }
    }
    seen.into_iter().filter(|(_, n)| *n > 1).map(|(h, _)| h.to_string()).collect()
}

/// `[Unreleased]` stays ready to release: each heading once, so cutting a
/// release is renaming the section, not restructuring it (v0.20.0's had
/// `### Fixed` four times).
#[test]
fn unreleased_has_each_heading_once() {
    // Control first: the check can fail.
    let twice = "## [Unreleased]\n\n### Fixed\n\n- a\n\n### Added\n\n- b\n\n### Fixed\n\n- c\n\n## [0.1.0]\n\n### Fixed\n\n- d\n";
    assert_eq!(repeated_unreleased_headings(twice), ["Fixed"]);
    let once = "## [Unreleased]\n\n### Fixed\n\n- a\n\n## [0.1.0]\n\n### Fixed\n\n- d\n";
    assert!(repeated_unreleased_headings(once).is_empty());

    let changelog = std::fs::read_to_string(repo_root().join("CHANGELOG.md")).expect("CHANGELOG.md");
    let repeated = repeated_unreleased_headings(&changelog);
    assert!(repeated.is_empty(), "CHANGELOG.md [Unreleased] repeats: {repeated:?}. Merge the entries under one heading.");
}

// ---------------------------------------------------------------------------
// scripts/nightly-baseline.sh
// ---------------------------------------------------------------------------

/// Pipe a tag list into the baseline script, the way `nightly.yml` pipes
/// `git tag -l 'v*'` into it.
fn nightly_baseline(tags: &[&str]) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(repo_root().join("scripts/nightly-baseline.sh"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("nightly-baseline.sh is executable");
    child
        .stdin
        .as_mut()
        .expect("stdin piped")
        .write_all(format!("{}\n", tags.join("\n")).as_bytes())
        .expect("write tag list");
    child.wait_with_output().expect("collect output")
}

/// #1263 — the case that published an inverted nightly. With `v0.12.1` the
/// latest stable, the baseline must be `0.12.2`, never `0.12.1`: a
/// `v0.12.1-nightly.<date>` tag sorts BEFORE `v0.12.1` under SemVer, so a
/// newer build would look older. Before this the baseline came from
/// `Cargo.toml`, which still said `0.12.1` because the step-10 bump had
/// not merged.
#[test]
fn the_nightly_baseline_outranks_the_latest_stable() {
    let out = nightly_baseline(&["v0.12.0", "v0.12.1", "v0.12.1-nightly.20261023"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert_eq!(stdout_of(&out).trim(), "0.12.2");
}

/// Prerelease tags must not seed a baseline. A nightly built off the last
/// nightly would ratchet the version forward every day, and an `-alpha.`
/// bridge pre-release (RELEASING.md §4) is not a release either.
#[test]
fn prerelease_tags_do_not_seed_the_nightly_baseline() {
    let out = nightly_baseline(&[
        "v0.12.1",
        "v0.13.0-nightly.20261024",
        "v0.14.0-alpha.1",
        "v0.99.0-rc.1",
    ]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert_eq!(
        stdout_of(&out).trim(),
        "0.12.2",
        "only the bare vX.Y.Z tag may seed the baseline"
    );
}

/// Numeric comparison, not lexical: `v0.10.0` outranks `v0.9.0`, and
/// `sort` without numeric keys would disagree.
#[test]
fn the_nightly_baseline_compares_versions_numerically() {
    let out = nightly_baseline(&["v0.9.0", "v0.10.0", "v0.2.0"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert_eq!(stdout_of(&out).trim(), "0.10.1");
}

/// A repository with no stable release yet still has to produce a usable
/// baseline — the nightly channel predates the first stable tag.
#[test]
fn a_repository_with_no_stable_tag_still_gets_a_baseline() {
    let out = nightly_baseline(&["v0.1.0-alpha.3"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert_eq!(stdout_of(&out).trim(), "0.0.1");
}

// ---------------------------------------------------------------------------
// scripts/release-channel.sh
// ---------------------------------------------------------------------------

/// Classify one tag, the way both `release.yml` steps call the script.
fn release_channel(tag: &str) -> Output {
    Command::new(repo_root().join("scripts/release-channel.sh"))
        .arg(tag)
        .output()
        .expect("release-channel.sh is executable")
}

fn channel_of(tag: &str) -> String {
    let out = release_channel(tag);
    assert!(out.status.success(), "{tag}: {}", stderr_of(&out));
    stdout_of(&out).trim().to_string()
}

/// #1266 — the tag shapes that must NOT move `:latest`. The container job
/// emitted it unconditionally, so every 06:00Z nightly took
/// `ghcr.io/kusari-oss/waybill:latest` off the newest stable; measured on
/// 2026-10-23, `:latest` pointed at `0.12.1-nightly.20261023` from 06:37Z
/// until v0.13.0 published at 18:55Z.
#[test]
fn only_a_bare_semver_tag_is_the_stable_channel() {
    for stable in ["v0.13.0", "v1.0.0", "v0.0.1", "v10.20.30"] {
        assert_eq!(channel_of(stable), "stable", "{stable} is a stable tag");
    }
    for prerelease in [
        "v0.12.1-nightly.20261023",
        "v0.14.0-alpha.1",
        "v0.99.0-rc.1",
        "v0.1.0+build.5",
        "v0.13.0-0",
    ] {
        assert_eq!(
            channel_of(prerelease),
            "prerelease",
            "{prerelease} must never move `:latest`"
        );
    }
}

/// A tag that is not SemVer at all is not a stable release either. The
/// classifier must not fall through to `stable` on a shape it does not
/// recognise — that is the direction that republishes `:latest`.
#[test]
fn an_unrecognised_tag_shape_is_not_stable() {
    for odd in ["0.13.0", "v0.13", "v0.13.0.1", "main", "latest", "v0.13.0 "] {
        assert_eq!(
            channel_of(odd),
            "prerelease",
            "{odd:?} is not a bare vX.Y.Z tag"
        );
    }
}

/// A missing or empty tag is a caller bug, and must not be answered with a
/// channel. Exiting non-zero under `set -euo pipefail` fails the step; a
/// silent `prerelease` would hide a workflow that lost `TAG_NAME`.
#[test]
fn a_missing_tag_is_an_error_not_a_channel() {
    for argv in [vec![], vec![""], vec!["v0.13.0", "extra"]] {
        let out = Command::new(repo_root().join("scripts/release-channel.sh"))
            .args(&argv)
            .output()
            .expect("release-channel.sh is executable");
        assert!(
            !out.status.success(),
            "argv {argv:?} must not produce a channel: {}",
            stdout_of(&out)
        );
        assert!(
            stdout_of(&out).trim().is_empty(),
            "argv {argv:?} printed a channel on the error path: {}",
            stdout_of(&out)
        );
    }
}

/// Both callers run the script by a repository-relative path, so both jobs
/// must check the repository out and the file must be executable. A
/// workflow that calls a path that is not there fails the release, not the
/// nightly only, so assert the shape here rather than discovering it at
/// tag-push time.
#[test]
fn both_release_yml_steps_call_the_one_channel_script() {
    let yml = std::fs::read_to_string(repo_root().join(".github/workflows/release.yml"))
        .expect("release.yml is readable");
    assert_eq!(
        yml.matches("./scripts/release-channel.sh").count(),
        2,
        "`Compute image tags` and `Compute prerelease flag from tag` must \
         both consult the shared classifier; a third inline copy of the \
         bare-SemVer regex is how #1266 happened"
    );
    // Every line that emits `:latest` must sit inside the stable branch.
    // Walk back from it to the nearest `if`/`fi` and assert which one it is
    // — a grep for the two strings anywhere in the file would pass even if
    // the guard moved off this echo, which is the exact mistake #1266 was.
    let lines: Vec<&str> = yml.lines().collect();
    let latest_lines: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("waybill:latest"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        latest_lines.len(),
        1,
        "exactly one step may emit the `:latest` tag"
    );
    let guard = lines[..latest_lines[0]]
        .iter()
        .rev()
        .find(|l| {
            let s = l.trim_start();
            s.starts_with("if ") || s.starts_with("fi")
        })
        .copied()
        .unwrap_or("<no enclosing conditional>");
    assert_eq!(
        guard.trim(),
        "if [ \"$channel\" = \"stable\" ]; then",
        "`:latest` is emitted outside the stable-channel guard"
    );
    let meta = std::fs::metadata(repo_root().join("scripts/release-channel.sh"))
        .expect("release-channel.sh exists");
    use std::os::unix::fs::PermissionsExt;
    assert!(
        meta.permissions().mode() & 0o111 != 0,
        "release-channel.sh must be executable; the workflow invokes it directly"
    );
}

// ---------------------------------------------------------------------------
// #1287 — a workflow that picks its own checkout ref must resolve the
// commit it scanned
// ---------------------------------------------------------------------------

/// On a `workflow_dispatch`, `github.sha` is the SHA of the ref the workflow
/// definition was loaded from — the default branch — whatever a `branch`
/// input names. A workflow whose Checkout uses `inputs.branch` and whose
/// output quotes `github.sha` therefore attests to a commit it never looked
/// at. The corpus lane did exactly that inside `corpus-run-summary.md`, the
/// durable artifact a maintainer quotes when landing a change that moves
/// goldens, and `quality-corpus.yml` did it in an artifact name.
///
/// The rule is derived from the files rather than from a list of workflow
/// names, because a list that mirrors a directory falls out of date the way
/// #1287's own un-audited guess did: it named `ebpf-canary.yml` and the
/// release path as suspects, and neither mentions `github.sha` at all,
/// while `quality-corpus.yml` — which it did not name — had the defect.
///
/// What is asserted is that such a workflow resolves the scanned commit
/// itself and uses the result. Whether a *label* describes a `github.sha`
/// honestly is not mechanically decidable, so the two honest shapes are a
/// closed set below: a third one has to justify itself by editing this test.
#[test]
fn a_workflow_that_picks_its_own_ref_resolves_the_commit_it_scanned() {
    let dir = repo_root().join(".github/workflows");
    let mut checked: Vec<String> = Vec::new();
    let mut problems: Vec<String> = Vec::new();

    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect(".github/workflows is readable")
        .map(|e| e.expect("readable dir entry").path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("yml"))
        .collect();
    paths.sort();

    for path in paths {
        let yml = std::fs::read_to_string(&path).expect("workflow is readable");
        // A checkout that resolves a ref from a dispatch input is what makes
        // `github.sha` and the scanned commit diverge. A `pull_request_target`
        // workflow that checks out the default branch on purpose is not in
        // this class — it resolves its subject from the API instead, which
        // `review-gate.yml` does and documents.
        if !yml.contains("ref: ${{ github.event.inputs.branch") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("<unnamed>")
            .to_string();
        checked.push(name.clone());

        if !yml.contains("git rev-parse HEAD") {
            problems.push(format!(
                "{name}: checks out a ref of its own choosing but never resolves the \
                 commit it got. Without `git rev-parse HEAD` after checkout there is \
                 nothing to report but `github.sha`, which is the default branch's tip."
            ));
        }
        if !yml.contains("steps.scanned.outputs.sha") {
            problems.push(format!(
                "{name}: resolves nothing that anything consumes. A resolution step \
                 whose output is never read leaves the reported commit as wrong as \
                 before while looking fixed."
            ));
        }
        for (i, line) in yml.lines().enumerate() {
            if !line.contains("github.sha") {
                continue;
            }
            // A comment mentioning it is inert, in YAML and in a `run:`
            // block's shell alike — and this file's own rationale mentions
            // it repeatedly, which is how this skip was discovered.
            if line.trim_start().starts_with('#') {
                continue;
            }
            // The two honest shapes, deliberately a closed set.
            let fallback_after_scanned = line.contains("steps.scanned.outputs.sha ||");
            let labelled_as_definition = line.contains("DEFINITION");
            if !fallback_after_scanned && !labelled_as_definition {
                problems.push(format!(
                    "{name}:{}: `{}` — a `github.sha` here is either the workflow \
                     definition's commit, in which case name it so (a variable whose \
                     name contains DEFINITION), or a fallback after \
                     `steps.scanned.outputs.sha ||`. Reported as anything else it \
                     names a commit this run did not scan (#1287).",
                    i + 1,
                    line.trim()
                ));
            }
        }
    }

    // The positive control. Without it this test passes when the filter
    // matches nothing — a reworded checkout, a renamed input or a path typo
    // all look exactly like "no workflow has this defect".
    assert!(
        checked.len() >= 2,
        "expected at least two workflows resolving a checkout ref from a dispatch \
         input (public-corpus.yml and quality-corpus.yml both do); found {checked:?}. \
         Either they were reworded, in which case this test checks nothing, or the \
         filter is wrong."
    );
    assert!(
        problems.is_empty(),
        "#1287:\n  {}",
        problems.join("\n  ")
    );
}
