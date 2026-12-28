//! Spec 2022 (US3, SC-003): `scripts/check-test-hygiene.py` fails on each
//! kind of waste it guards against, and passes the forms it allows.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use crate::common;

/// A tree holding `waybill-cli/tests/<file>` = `body` per entry, and the
/// allowlist `allow`; the script's exit status and output.
fn check(files: &[(&str, &str)], allow: &str) -> (bool, String) {
    let d = tempfile::tempdir().unwrap();
    let tests = d.path().join("waybill-cli/tests");
    std::fs::create_dir_all(&tests).unwrap();
    for (f, body) in files {
        let p = tests.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    std::fs::write(tests.join("test-hygiene.allowlist"), allow).unwrap();
    let script = common::workspace_root().join("scripts/check-test-hygiene.py");
    let o = Command::new("python3").arg("-I").arg(script).arg(d.path()).output().unwrap();
    (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn fails_with(files: &[(&str, &str)], allow: &str, rule: &str) {
    let (ok, out) = check(files, allow);
    assert!(!ok, "expected a {rule} finding: {out}");
    assert!(out.lines().any(|l| l.starts_with(rule)), "expected a {rule} finding: {out}");
}

const SCAN_LOOP: &str = "#[test]\nfn t() {\n    for _ in 0..10 {\n        scan();\n    }\n}\n";

#[test]
fn a_clean_tree_passes() {
    let (ok, out) = check(&[("a.rs", "#[test]\nfn t() {\n    let x = scan();\n    assert!(x);\n}\n")], "");
    assert!(ok, "{out}");
}

#[test]
fn a_repeat_loop_fails_unless_listed() {
    fails_with(&[("a.rs", SCAN_LOOP)], "", "repeat");
    let (ok, out) = check(&[("a.rs", SCAN_LOOP)], "repeat\ta.rs\ta reason\n");
    assert!(ok, "a listed loop passes: {out}");
}

#[test]
fn a_repeat_constant_fails_above_its_cap() {
    let body = "const SCANS: usize = 20;\n";
    fails_with(&[("a.rs", body)], "", "repeat");
    fails_with(&[("a.rs", body)], "repeat\ta.rs:3\tthree at most\n", "repeat");
    let (ok, out) = check(&[("a.rs", body)], "repeat\ta.rs:20\tthe determinism file\n");
    assert!(ok, "{out}");
}

#[test]
fn a_host_path_fails_and_a_placeholder_does_not() {
    fails_with(&[("a.rs", "let p = \"/Users/somedev/Projects/x/rpmdb.sqlite\";\n")], "", "host-path");
    fails_with(&[("a.rs", "let p = \"/home/somedev/x\";\n")], "", "host-path");
    let (ok, out) = check(&[("a.rs", "let p = \"/home/user/x\";\nlet q = \"/Users/waybill-fixture/x\";\n")], "");
    assert!(ok, "placeholders pass: {out}");
}

#[test]
fn a_silent_environment_skip_fails_unless_ignored() {
    let skip = "#[test]\nfn t() {\n    if std::env::var(\"WAYBILL_X\").is_err() {\n        return;\n    }\n    assert!(work());\n}\n";
    fails_with(&[("a.rs", skip)], "", "silent-skip");
    let ignored = skip.replace("#[test]\n", "#[test]\n#[ignore = \"needs WAYBILL_X\"]\n");
    let (ok, out) = check(&[("a.rs", &ignored)], "");
    assert!(ok, "an ignored opt-in passes: {out}");
}

#[test]
fn an_entry_matching_nothing_fails() {
    fails_with(&[("a.rs", "fn f() {}\n")], "repeat\tgone.rs\twas reduced\n", "stale-allowlist");
}

#[test]
fn fixtures_are_not_read() {
    let (ok, out) = check(&[("fixtures/x/a.rs", SCAN_LOOP)], "");
    assert!(ok, "{out}");
}

/// The repository's own tests are clean against its allowlist.
#[test]
fn this_repository_is_clean() {
    let script = common::workspace_root().join("scripts/check-test-hygiene.py");
    let o = Command::new("python3").arg("-I").arg(&script).arg(common::workspace_root()).output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let _ = Path::new("");
}
