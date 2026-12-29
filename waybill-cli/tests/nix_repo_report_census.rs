//! Milestone 925 SC-004 — a Nix repository's files are attributable.
//!
//! Note what this does NOT assert: that `files_unclaimed` drops. That count
//! uses the milestone-924 sole-claimant rule, and `go_binary` registers `**/*`,
//! so every file has at least two claimants and the count is unmoved by any
//! reader. SC-004 was originally written against that number and was amended
//! once measurement showed it could never move.

#![cfg(test)]
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

fn binary_path() -> &'static str { env!("CARGO_BIN_EXE_waybill") }

fn report(root: &Path) -> serde_json::Value {
    // The output path must be unique per CALL, not per process.
    //
    // `std::process::id()` is the *test binary's* pid, so every test in this
    // file derived the same path -- and the harness runs them on parallel
    // threads. Both shelled out to `repo report --output <same file>`, and a
    // read that landed while the other invocation had the file open and
    // truncated saw zero bytes: `EOF while parsing a value`. It is timing
    // dependent, so it passed 25/25 locally and failed on a slower, more
    // contended CI runner.
    //
    // A per-call tempdir removes the shared name entirely rather than making
    // the window smaller. It is also self-cleaning, which the old path was
    // not -- it left a file in the system temp dir after every run.
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("report.json");
    let st = Command::new(binary_path())
        .args(["repo", "report", "--path", root.to_str().unwrap(),
               "--output", out.to_str().unwrap()])
        .status().unwrap();
    assert!(st.success(), "repo report failed: {st:?}");
    let bytes = std::fs::read(&out).unwrap();
    assert!(
        !bytes.is_empty(),
        "repo report exited 0 but wrote nothing to {}; if this fires, the \
         output path is being shared again",
        out.display()
    );
    serde_json::from_slice(&bytes).unwrap()
}

fn nix_tree() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nix/single-github/flake.lock");
    std::fs::copy(&src, d.path().join("flake.lock")).unwrap();
    // The expression files this feature deliberately does not read.
    for f in ["flake.nix", "default.nix", "shell.nix"] {
        std::fs::write(d.path().join(f), "{ }\n").unwrap();
    }
    d
}

/// One report of the Nix tree, shared by the checks that read it.
#[test]
fn the_shared_report_passes_every_check() {
    let d = nix_tree();
    let r = report(d.path());
    crate::common::checks::run(
        &r,
        &[
            ("the_nix_reader_matches_the_lockfile", the_nix_reader_matches_the_lockfile),
            (
                "unread_nix_expression_files_are_attributed_to_the_nix_ecosystem",
                unread_nix_expression_files_are_attributed_to_the_nix_ecosystem,
            ),
        ],
    );
}

/// FR-014 — the reader claims `flake.lock` during the walk.
fn the_nix_reader_matches_the_lockfile(r: &serde_json::Value) {
    let matched = r["readers"].as_array().unwrap().iter()
        .find(|x| x["reader_id"].as_str() == Some("nix"))
        .and_then(|x| x["files_matched"].as_u64());
    assert_eq!(
        matched, Some(1),
        "the nix reader must appear in the census having matched the lockfile; \
         absence means the registration did not take. readers={:?}",
        r["readers"]
    );
}

/// SC-004 — the Nix files this feature does NOT read are still attributed to a
/// named ecosystem, so they read as "recognised, not parsed" rather than as
/// files waybill has never heard of.
fn unread_nix_expression_files_are_attributed_to_the_nix_ecosystem(r: &serde_json::Value) {
    let nix_markers = r["directories"].as_array().unwrap().iter()
        .flat_map(|dir| dir["ecosystems"].as_array().map(|a| a.to_vec()).unwrap_or_default())
        .filter(|e| e["ecosystem"].as_str() == Some("nix"))
        .count();
    assert!(
        nix_markers >= 3,
        "flake.nix, default.nix and shell.nix are Nix expressions this milestone \
         does not evaluate — being unread is fine, being unrecognisable is not. \
         got {nix_markers} nix markers"
    );
}
