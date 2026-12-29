//! `scripts/verify/doc-impact.py`, verify-local's report of the documents a
//! branch may have left stale: which lines it lists, which it leaves out, and
//! its two notes. No other test runs it.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use crate::common;

const GUIDE: &str = "# Guide\n\n## Running\n\nRun `scripts/tool.sh` with WAYBILL_OLD_KNOB set.\n\n\
## Steps\n\nThe near-tests step runs first.\n\n## Dispatch\n\nDispatch with `-f closure_mode=always`, not `-f other_input=x`.\n\n## Other\n\nWAYBILL_CARRIED is read too.\n";

const WORKFLOW: &str = "on:\n  workflow_dispatch:\n    inputs:\n      closure_mode:\n        description: one\n      other_input:\n        description: two\njobs: {}\n";

/// Git with no global or system configuration: `config` is an empty file.
fn git(dir: &Path, config: &Path, args: &[&str]) {
    let o = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

fn write(dir: &Path, files: &[(&str, &str)]) {
    for (f, body) in files {
        let p = dir.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
}

/// A repository whose base commit has a governed script, an ungoverned one, a
/// guide, the spec-notes file, a governing spec and a changelog; `head` is
/// written over it and committed. The report's text.
fn report(head: &[(&str, &str)]) -> String {
    let d = tempfile::tempdir().unwrap();
    let config = d.path().join("gitconfig");
    std::fs::write(&config, "").unwrap();
    let r = &d.path().join("repo");
    std::fs::create_dir(r).unwrap();
    git(r, &config, &["init", "-q"]);
    write(
        r,
        &[
            ("scripts/tool.sh", "echo \"$WAYBILL_OLD_KNOB\" \"$WAYBILL_CARRIED\"\nnote near-tests PASS\n"),
            ("scripts/verify-local.sh", "echo verify\n"),
            (".github/workflows/w.yml", WORKFLOW),
            ("docs/guide.md", GUIDE),
            ("docs/development/spec-notes.md", "# Notes\n"),
            ("specs/2014-verify-automation/spec.md", "# Spec\n\nIt runs `scripts/tool.sh`.\n"),
            ("CHANGELOG.md", "# Changes\n\n- `scripts/tool.sh` was added.\n"),
        ],
    );
    git(r, &config, &["add", "-A"]);
    git(r, &config, &["commit", "-q", "-m", "base"]);
    git(r, &config, &["tag", "base"]);
    write(
        r,
        &[("scripts/tool.sh", "echo \"$WAYBILL_NEW_KNOB\" \"$WAYBILL_CARRIED\"\n"), ("scripts/verify-local.sh", "echo verify\necho more\n"),
            (".github/workflows/w.yml", &WORKFLOW.replace("description: one", "description: one, changed")),
        ],
    );
    write(r, head);
    git(r, &config, &["add", "-A"]);
    git(r, &config, &["commit", "-q", "-m", "head"]);
    let out = d.path().join("report.txt");
    let script = common::workspace_root().join("scripts/verify/doc-impact.py");
    let o = Command::new("python3")
        .arg("-I")
        .arg(script)
        .arg("base")
        .arg(&out)
        .arg(r)
        .env("GIT_CONFIG_GLOBAL", &config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    std::fs::read_to_string(out).unwrap()
}

/// The section of `report` under `doc § "section"`, up to its blank line.
fn section<'a>(report: &'a str, head: &str) -> Option<&'a str> {
    let start = report.find(head)?;
    let rest = &report[start..];
    Some(&rest[..rest.find("\n\n").unwrap_or(rest.len())])
}

#[test]
fn doc_impact_lists_lines_naming_changes_and_notes_the_missing_records() {
    let rep = report(&[]);
    let running = section(&rep, "docs/guide.md § \"Running\"").unwrap_or_else(|| panic!("{rep}"));
    assert!(running.contains("5: Run `scripts/tool.sh`"), "{rep}");
    assert!(running.contains("scripts/tool.sh, tool.sh, WAYBILL_OLD_KNOB (gone)"), "{rep}");
    let steps = section(&rep, "docs/guide.md § \"Steps\"").unwrap_or_else(|| panic!("{rep}"));
    assert!(steps.contains("[near-tests (gone)]"), "{rep}");
    // The input whose definition changed, not the one beside it.
    let dispatch = section(&rep, "docs/guide.md § \"Dispatch\"").unwrap_or_else(|| panic!("{rep}"));
    assert!(dispatch.ends_with("[closure_mode]"), "{rep}");
    // WAYBILL_CARRIED is on the edited line as often before as after.
    assert!(!rep.contains("§ \"Other\""), "{rep}");
    assert!(!rep.contains("CHANGELOG.md §") && !rep.contains("specs/2014-verify-automation/spec.md §"), "{rep}");
    assert!(rep.contains("NOTE no docs/development/spec-notes.md entry, and 3 file(s) outside Markdown changed"), "{rep}");
    assert!(
        rep.contains("NOTE specs/2014-verify-automation/spec.md governs scripts/verify-local.sh and is not edited: add a dated amendment"),
        "{rep}"
    );
    assert!(rep.trim_end().ends_with("; 2 note(s)"), "{rep}");
}

#[test]
fn doc_impact_leaves_out_lines_the_branch_edits_and_records_it_kept() {
    let rep = report(&[
        ("docs/guide.md", &GUIDE.replace("with WAYBILL_OLD_KNOB set", "with WAYBILL_NEW_KNOB set")),
        ("docs/development/spec-notes.md", "# Notes\n\n- tool.sh reads a new knob.\n"),
        ("specs/2014-verify-automation/spec.md", "# Spec\n\n- Amendment: more.\n"),
    ]);
    assert!(!rep.contains("§ \"Running\""), "{rep}");
    assert!(section(&rep, "docs/guide.md § \"Steps\"").is_some(), "{rep}");
    assert!(!rep.contains("NOTE no docs/development/spec-notes.md entry"), "{rep}");
    assert!(rep.contains("NOTE specs/2014-verify-automation/spec.md governs scripts/verify-local.sh; it is edited"), "{rep}");
    assert!(rep.trim_end().ends_with("; 1 note(s)"), "{rep}");
}
