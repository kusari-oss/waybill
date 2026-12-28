//! Spec 1690 (US3): gradle's options reach the reader as they did before
//! the reader took them from the `CatalogContext`.
//!
//! Measured at the base commit: a `WAYBILL_GRADLE_*` variable set by hand
//! has **no effect**. The scan command writes all five from the flags on
//! every run (`GradleCliFlags::export_env`), "0" or the default when a flag
//! is absent, so the variables are an internal channel and not an operator
//! interface. Each case below therefore checks two things: the flag has the
//! effect it had, and the hand-set variable still has none.
//!
//! The fixture's `./gradlew` is the repository's bash mock, wrapped here so
//! that every invocation's arguments are logged. That makes each option
//! observable without a JDK: `--gradle-daemon` drops `--no-daemon`,
//! extra configurations add `--configuration` calls, and so on. The
//! timeout is not visible in the arguments; for it the test can only show
//! that the document equals the base commit's.
//!
//! Expected files under `tests/fixtures/catalog_facts/gradle_options/` were
//! written at the base commit, before any production change
//! (`WAYBILL_UPDATE_CATALOG_FACTS_BASELINE=1`).
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

fn source_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/golden_inputs/gradle/wrapper_single_subproject")
}

/// Spec 1975: the scan gives Gradle `--project-cache-dir <a scratch
/// directory>`, a fresh temporary path each run; the logged argv names it
/// `<scratch>`.
fn mask_project_cache_dir(argv: &str) -> String {
    let mut out = String::new();
    for line in argv.lines() {
        let mut words = Vec::new();
        let mut masking = false;
        for w in line.split(' ') {
            if masking {
                words.push("<scratch>");
                masking = false;
                continue;
            }
            masking = w == "--project-cache-dir";
            words.push(w);
        }
        out.push_str(&words.join(" "));
        out.push('\n');
    }
    out
}

/// Copies the mock-wrapper fixture and wraps `gradlew` to log its arguments.
fn project(dir: &Path) -> PathBuf {
    let root = dir.join("waybill-fixture-gradle");
    std::fs::create_dir_all(&root).unwrap();
    for name in ["build.gradle", "settings.gradle"] {
        std::fs::copy(source_fixture().join(name), root.join(name)).unwrap();
    }
    std::fs::copy(source_fixture().join("gradlew"), root.join("gradlew.real")).unwrap();
    // The log path is relative to the script, so the script's bytes (which
    // the file tier hashes into the document) are the same on every run.
    std::fs::write(
        root.join("gradlew"),
        "#!/usr/bin/env bash\nhere=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\necho \"$*\" >> \"$here/../argv.log\"\nexec \"$here/gradlew.real\" \"$@\"\n",
    )
    .unwrap();
    for f in ["gradlew", "gradlew.real"] {
        std::fs::set_permissions(root.join(f), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    root
}

struct Outcome {
    document: String,
    argv: String,
}

/// One scan with `flags` on the command line and `vars` in the child's
/// environment.
fn scan(flags: &[&str], vars: &[(&str, &str)]) -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let out = dir.path().join("o.cdx.json");
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env("PATH", "/usr/bin:/bin");
    for (k, v) in vars {
        cmd.env(k, v);
    }
    let o = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(&out)
        .args(flags)
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let mut v = mask_nondeterministic(&doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let argv = mask_project_cache_dir(&std::fs::read_to_string(dir.path().join("argv.log")).unwrap_or_default());
    // Spec 1983 (#1843): the static tier cites the build file inside the
    // tree, so the document names no part of the random scan directory.
    let real = std::fs::canonicalize(dir.path()).unwrap();
    let real = real.to_str().unwrap().trim_start_matches('/').to_string();
    let document = serde_json::to_string_pretty(&v).unwrap() + "\n";
    assert!(!document.contains(&real), "the scan directory is in the document");
    assert!(!document.contains("/T/") && !document.contains("tmp"), "a host path is left in the document");
    Outcome { document, argv }
}

fn check(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalog_facts/gradle_options").join(name);
    if std::env::var_os("WAYBILL_UPDATE_CATALOG_FACTS_BASELINE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the base commit's");
}

/// The scan with no option, and the one with `--gradle-resolve` alone,
/// shared by the checks below (spec 2022).
struct Shared {
    none: Outcome,
    resolve: Outcome,
}

/// By flag: the document and wrapper invocations of the base commit. By
/// hand-set variable alone: no effect, exactly as with no option.
fn option(s: &Shared, name: &str, flags: &[&str], vars: &[(&str, &str)]) -> Outcome {
    let by_flag = scan(flags, &[]);
    option_of(s, name, &by_flag, vars);
    by_flag
}

/// `option`, for a by-flag scan already run.
fn option_of(s: &Shared, name: &str, by_flag: &Outcome, vars: &[(&str, &str)]) {
    check(&format!("{name}.cdx.json"), &by_flag.document);
    check(&format!("{name}.argv.txt"), &by_flag.argv);
    let by_var = scan(&[], vars);
    let none = &s.none;
    assert!(by_var.argv.is_empty(), "{name}: a hand-set variable ran the wrapper:\n{}", by_var.argv);
    assert_eq!(by_var.document, none.document, "{name}: a hand-set variable changed the document");
}

fn no_option_never_runs_the_wrapper(s: &Shared) {
    let o = &s.none;
    assert!(o.argv.is_empty(), "the wrapper ran without --gradle-resolve:\n{}", o.argv);
    check("none.cdx.json", &o.document);
}

fn resolve(s: &Shared) {
    let o = &s.resolve;
    option_of(s, "resolve", o, &[("WAYBILL_GRADLE_RESOLVE", "1")]);
    // Controls: the wrapper ran, without a daemon, and the subprocess tier won.
    assert!(o.argv.contains("dependencies") && o.argv.contains("--no-daemon"), "{}", o.argv);
    assert!(o.document.contains("\"subprocess\""), "the subprocess tier is not in the document");
}

fn daemon(s: &Shared) {
    let o = option(
        s,
        "daemon",
        &["--gradle-resolve", "--gradle-daemon"],
        &[("WAYBILL_GRADLE_RESOLVE", "1"), ("WAYBILL_GRADLE_DAEMON", "1")],
    );
    // The `projects` probe always runs without a daemon; the flag governs
    // the `dependencies` calls.
    let deps: Vec<&str> = o.argv.lines().filter(|l| l.starts_with("dependencies")).collect();
    assert!(!deps.is_empty() && deps.iter().all(|l| !l.contains("--no-daemon")), "{}", o.argv);
}

fn extra_configurations(s: &Shared) {
    let o = option(
        s,
        "extra-configurations",
        &["--gradle-resolve", "--gradle-extra-configurations", "waybillFixtureClasspath"],
        &[("WAYBILL_GRADLE_RESOLVE", "1"), ("WAYBILL_GRADLE_EXTRA_CONFIGURATIONS", "waybillFixtureClasspath")],
    );
    assert!(o.argv.contains("waybillFixtureClasspath"), "{}", o.argv);
}

fn resolve_buildscript(s: &Shared) {
    let plain = &s.resolve;
    let o = option(
        s,
        "resolve-buildscript",
        &["--gradle-resolve", "--gradle-resolve-buildscript"],
        &[("WAYBILL_GRADLE_RESOLVE", "1"), ("WAYBILL_GRADLE_RESOLVE_BUILDSCRIPT", "1")],
    );
    // Measured at the base commit: with this fixture the flag adds no
    // wrapper invocation, so it is not observable here. The case still
    // pins the document and the invocations to the base commit's.
    assert_eq!(o.argv, plain.argv);
}

/// The timeout does not show in the wrapper's arguments. Flag and variable
/// must still give one document, equal to the base commit's.
fn timeout(s: &Shared) {
    option(
        s,
        "timeout",
        &["--gradle-resolve", "--gradle-timeout-secs", "45"],
        &[("WAYBILL_GRADLE_RESOLVE", "1"), ("WAYBILL_GRADLE_TIMEOUT_SECS", "45")],
    );
}

/// Spec 2022: the checks above, each formerly its own test that ran the
/// no-option scan (and two the `--gradle-resolve` scan), run against one of
/// each; a failure names every check that failed.
#[test]
fn the_shared_scans_pass_every_check() {
    let s = Shared { none: scan(&[], &[]), resolve: scan(&["--gradle-resolve"], &[]) };
    crate::common::checks::run(
        &s,
        &[
            ("no_option_never_runs_the_wrapper", no_option_never_runs_the_wrapper),
            ("resolve", resolve),
            ("daemon", daemon),
            ("extra_configurations", extra_configurations),
            ("resolve_buildscript", resolve_buildscript),
            ("timeout", timeout),
        ],
    );
}
