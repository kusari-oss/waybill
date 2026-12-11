//! CycloneDX byte-identity regression test — milestone 010 T010 + T011.
//!
//! The load-bearing guarantee behind FR-022 / SC-006: existing CDX
//! output must not drift as SPDX emission lands. For each of the 9
//! ecosystems waybill supports today, this test runs `waybill sbom
//! scan` against a committed fixture, normalizes the two fields
//! CycloneDX intentionally varies per invocation (`serialNumber`, a
//! fresh UUID; `metadata.timestamp`, `Utc::now()`), and compares the
//! result byte-for-byte against a pinned golden fixture under
//! `waybill-cli/tests/fixtures/golden/cyclonedx/`.
//!
//! Updating a golden: set `WAYBILL_UPDATE_CDX_GOLDENS=1` and rerun the
//! test. The normalized output is written back to the golden file.
//! Commit the diff only after reviewing — any change here is a real
//! CDX-output change and needs an audit.

use std::path::PathBuf;
use std::process::Command;


#[allow(unused_imports)]


use crate::common;
use common::normalize::{apply_fake_home_env, apply_placeholder_version, normalize_cdx_for_golden};
use common::{case_fixture_path, workspace_root, EcosystemCase, CASES};

fn golden_path(label: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/golden/cyclonedx")
        .join(format!("{label}.cdx.json"))
}

/// Run `waybill sbom scan` against a fixture and return the raw CDX
/// JSON text.
///
/// The scan subprocess runs with `HOME` and related cache-pointing
/// env vars redirected to an empty tempdir. Several ecosystem
/// scanners read home-dir caches to discover additional components
/// beyond what's in the fixture:
///
///   - Maven: `$HOME/.m2/repository/`, `$M2_REPO`, `$MAVEN_HOME` —
///     reads cached POMs to find transitives. My dev box has
///     commons-text cached; CI runners do not, so the dev-generated
///     golden had a commons-text Package that the CI output was
///     missing.
///   - Go: `$GOPATH`, `$GOMODCACHE` (defaults under `$HOME/go/`) —
///     reads module zip metadata when cached.
///   - Cargo: `$CARGO_HOME` (defaults to `$HOME/.cargo/`) — rarely
///     affects output today but isolate for future-proofing.
///
/// With all five redirected to a per-test tempdir, the scanner's
/// home-cache lookups uniformly hit an empty directory on both
/// macOS dev and Linux CI, making the golden portable. The scan
/// target (the fixture) still provides all the real component data.
fn run_scan(case: &EcosystemCase) -> String {
    let fx = case_fixture_path(case);
    assert!(
        fx.exists(),
        "fixture path missing for {}: {}",
        case.label,
        fx.display()
    );
    let bin = env!("CARGO_BIN_EXE_waybill");
    let tmp = tempfile::tempdir().expect("tempdir");
    let out_path = tmp.path().join("waybill.cdx.json");
    let fake_home = tempfile::tempdir().expect("fake-home tempdir");
    let mut cmd = Command::new(bin);
    apply_fake_home_env(&mut cmd, fake_home.path());
    // Spec 1691: the committed goldens state the placeholder version.
    apply_placeholder_version(&mut cmd);
    cmd.arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(&fx)
        .arg("--output")
        .arg(&out_path)
        .arg("--no-deep-hash");
    if let Some(code) = case.deb_codename {
        cmd.arg("--deb-codename").arg(code);
    }
    let output = cmd.output().expect("waybill should run");
    assert!(
        output.status.success(),
        "scan failed for {}: stderr={}",
        case.label,
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::read_to_string(&out_path).expect("read produced sbom")
}

/// Write or compare a golden file. Accepts a test-time toggle via
/// `WAYBILL_UPDATE_CDX_GOLDENS=1` to rewrite instead of diff.
fn assert_or_update_golden(label: &str, normalized: &str) {
    let path = golden_path(label);
    let update = std::env::var("WAYBILL_UPDATE_CDX_GOLDENS")
        .ok()
        .map(|v| v == "1")
        .unwrap_or(false);
    if update || !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create golden dir");
        }
        std::fs::write(&path, normalized.as_bytes())
            .expect("write golden file");
        eprintln!(
            "[cdx_regression] updated golden for {label}: {}",
            path.display()
        );
        return;
    }
    // Milestone 100: strip CR on read so Windows runners (where git's
    // default `core.autocrlf=true` may rewrite checked-out goldens to
    // CRLF) compare apples-to-apples against the LF-emitted SBOM.
    // The committed .gitattributes pins `eol=lf` for future checkouts
    // but doesn't retroactively fix already-checked-out files.
    let golden = std::fs::read_to_string(&path)
        .expect("read pinned golden")
        .replace("\r\n", "\n");
    if golden != normalized {
        // Write the actual produced output alongside the golden so a
        // maintainer can diff them with their own tooling — cleaner
        // than dumping kilobytes into the test failure message.
        let actual = path.with_extension("actual.json");
        std::fs::write(&actual, normalized.as_bytes())
            .expect("write actual.json for diff");

        // Line-level diff dump to stderr so CI logs show exactly
        // what changed without needing to download an artifact or
        // re-run locally. First 100 differing lines is enough for
        // any realistic drift; silently capped so we don't flood
        // the log if the entire document shape changed.
        eprintln!("\n--- GOLDEN/ACTUAL DIFF for ecosystem {label} ---");
        diff_to_stderr(&golden, normalized);
        eprintln!("--- end diff ---\n");

        panic!(
            "CDX regression for ecosystem {label}: output differs from \
             pinned golden.\n  golden: {}\n  actual: {}\nTo accept the \
             change, run: WAYBILL_UPDATE_CDX_GOLDENS=1 cargo test \
             --test cdx_regression",
            path.display(),
            actual.display()
        );
    }
}

/// Plain line-diff between `golden` and `actual`, printed to stderr.
/// Each line that appears in `golden` but not `actual` is prefixed
/// with `-`; each line in `actual` but not `golden` is prefixed with
/// `+`. Context is implied by line number — we print the first
/// differing line-index and a few surrounding lines, up to a cap, so
/// the CI log shows the full picture without drowning in
/// same-on-both-sides lines.
fn diff_to_stderr(golden: &str, actual: &str) {
    let g: Vec<&str> = golden.lines().collect();
    let a: Vec<&str> = actual.lines().collect();
    let max_lines = g.len().max(a.len());
    let mut printed = 0usize;
    const CAP: usize = 100;
    for i in 0..max_lines {
        let gl = g.get(i).copied().unwrap_or("<absent>");
        let al = a.get(i).copied().unwrap_or("<absent>");
        if gl != al {
            if printed >= CAP {
                eprintln!("... (diff capped at {CAP} lines)");
                break;
            }
            eprintln!("  line {:4}:", i + 1);
            eprintln!("    - {gl}");
            eprintln!("    + {al}");
            printed += 1;
        }
    }
}

fn run_case(case: &EcosystemCase) {
    let raw = run_scan(case);
    let normalized = normalize_cdx_for_golden(&raw, &workspace_root());
    // Sanity: the two volatile fields must exist in every produced
    // CDX document (they are required by the CDX 1.6 schema and by
    // waybill's builder). If they ever stop being emitted, the
    // normalization below is a silent no-op and this test becomes
    // meaningless — fail loudly instead.
    let reparsed: serde_json::Value =
        serde_json::from_str(&raw).expect("produced SBOM is valid JSON");
    assert!(
        reparsed
            .get("serialNumber")
            .and_then(|v| v.as_str())
            .is_some(),
        "{}: CDX output missing serialNumber",
        case.label
    );
    assert!(
        reparsed
            .get("metadata")
            .and_then(|m| m.get("timestamp"))
            .and_then(|v| v.as_str())
            .is_some(),
        "{}: CDX output missing metadata.timestamp",
        case.label
    );
    assert_or_update_golden(case.label, &normalized);
}

// One test per ecosystem so a failure names the offender directly.
//
// Milestone 100: apk + deb + rpm production readers are
// `#[cfg(unix)]`-gated (Linux-only OS package managers); on Windows
// they don't compile and the emitted SBOM has no `pkg:{apk,deb,rpm}`
// components, so the goldens (minted on Linux with those components)
// can never match. Gate the corresponding regression tests to match.

#[cfg(unix)]
#[test]
fn cdx_regression_apk() {
    run_case(&CASES[0]);
}

#[test]
fn cdx_regression_cargo() {
    run_case(&CASES[1]);
}

#[cfg(unix)]
#[test]
fn cdx_regression_deb() {
    run_case(&CASES[2]);
}

#[test]
fn cdx_regression_gem() {
    run_case(&CASES[3]);
}

#[test]
fn cdx_regression_golang() {
    run_case(&CASES[4]);
}

#[test]
fn cdx_regression_maven() {
    run_case(&CASES[5]);
}

#[test]
fn cdx_regression_npm() {
    run_case(&CASES[6]);
}

#[test]
fn cdx_regression_pip() {
    run_case(&CASES[7]);
}

#[cfg(unix)]
#[test]
fn cdx_regression_rpm() {
    run_case(&CASES[8]);
}

// Milestone 103: source-tree-build ecosystems (Bazel WORKSPACE/MODULE,
// CMake FetchContent/ExternalProject_Add). Fixtures are stay-set
// under waybill-cli/tests/fixtures/{bazel,cmake}/.

#[test]
fn cdx_regression_bazel() {
    run_case(&CASES[9]);
}

#[test]
fn cdx_regression_cmake() {
    run_case(&CASES[10]);
}
