//! `scripts/changed-code.sh`, and ci.yml's use of it: a pull request of docs
//! and specs only skips the macOS, Windows and keyless lanes, and nothing else.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::io::Write;
use std::process::{Command, Stdio};

use crate::common;

fn verdict(paths: &str) -> String {
    let script = common::workspace_root().join("scripts/changed-code.sh");
    let mut c = Command::new("bash").arg(script).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(paths.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap().trim().to_string()
}

#[test]
fn changed_code_is_false_only_for_docs_and_specs() {
    let cases = [
        ("docs and specs", "docs/a.md\nspecs/2014-x/measurements/m.py\nREADME.md\n.github/pull_request_template.md\n", "code=false"),
        ("one source file", "docs/a.md\nwaybill-cli/src/x.rs\n", "code=true"),
        ("a fixture's Markdown", "waybill-cli/tests/fixtures/x/README.md\n", "code=true"),
        ("an example's Markdown", "examples/plugins/p/README.md\n", "code=true"),
        ("a workflow", ".github/workflows/ci.yml\n", "code=true"),
        ("no paths", "", "code=true"),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(name, paths, want)| {
            let got = verdict(paths);
            (got != *want).then(|| format!("{name}: {got}, expected {want}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// `job`'s lines in ci.yml, up to the next job's key.
fn job(ci: &str, job: &str) -> String {
    let is_key = |l: &str| l.len() > 3 && l.starts_with("  ") && !l[2..].starts_with([' ', '#']) && l.ends_with(':');
    let mut lines = ci.lines().skip_while(|l| *l != format!("  {job}:"));
    let head = lines.next().unwrap_or_else(|| panic!("no job {job}"));
    let body: Vec<&str> = lines.take_while(|l| !is_key(l)).collect();
    format!("{head}\n{}\n", body.join("\n"))
}

#[test]
fn ci_skips_only_the_macos_windows_and_keyless_lanes_on_docs_only() {
    let ci = std::fs::read_to_string(common::workspace_root().join(".github/workflows/ci.yml")).unwrap();
    let gate = "    needs: changes\n    # Skipped on a pull request of docs and specs only (`changes`).\n    if: needs.changes.outputs.code != 'false'\n";
    for j in ["lint-macos", "lint-and-test-macos", "lint-and-test-windows", "lint-and-test-keyless-sbom"] {
        assert!(job(&ci, j).contains(gate), "{j} is not skipped on docs and specs only");
    }
    for j in ["lint", "lint-and-test", "ci-ok"] {
        assert!(!job(&ci, j).contains("outputs.code"), "{j} must run on every pull request");
    }
    assert_eq!(ci.matches("outputs.code != 'false'").count(), 4, "exactly the four lanes are gated");
    let changes = job(&ci, "changes");
    assert!(changes.contains("code: ${{ steps.code.outputs.code }}"), "{changes}");
    assert!(changes.contains("| bash scripts/changed-code.sh >> \"$GITHUB_OUTPUT\""), "{changes}");
    // Push and dispatch runs leave `code` empty, so every lane runs on main.
    assert!(changes.contains("        id: code\n        if: github.event_name == 'pull_request'\n"), "{changes}");
}
