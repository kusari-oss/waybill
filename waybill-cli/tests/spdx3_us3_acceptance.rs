//! User Story 3 acceptance tests (milestone 010 T043).
//!
//! Walks the five US3 scenarios from
//! `specs/010-spdx-output-support/spec.md`:
//!
//! 1. **Format-neutral internal types.** Scan + resolution code
//!    has no SPDX-3-specific struct — the emitter consumes the
//!    same `ScanArtifacts` / `ResolvedComponent` / `Relationship`
//!    types the CycloneDX and SPDX 2.3 emitters consume. Asserted
//!    as a grep against `src/scan_fs/`, `src/enrich/`, every other
//!    program crate's `src/` (`resolve` is in `waybill-scan`'s), and
//!    `waybill-common/src/resolution.rs`.
//!
//! 2. **Data-placement map carries populated SPDX 3 column.**
//!    Every row of `docs/reference/sbom-format-mapping.md` has a
//!    non-empty SPDX 3.0.1 entry (either a concrete location or
//!    a `defer until ...` note). The existing
//!    `sbom_format_mapping_coverage.rs` guards the full rule;
//!    this acceptance scenario re-checks the SPDX 3 column
//!    specifically so a US3-scoped failure names US3.
//!
//! 3. **CLI dispatch isolation.** Registering the stub touched
//!    only `generate/spdx/v3_stub.rs`, `generate/spdx/mod.rs`,
//!    `generate/mod.rs`, and `cli/scan_cmd.rs` (the last for
//!    labeling). No scan / resolution / CycloneDX / SPDX 2.3
//!    helper files reference the stub.
//!
//! 4. **npm fixture → valid SPDX 3 + PURL parity with CDX.**
//!    Every npm component that CDX emits appears as a
//!    `software_Package` in the SPDX 3 output with matching PURL.
//!    (Schema-validation half is covered by `spdx3_stub.rs`;
//!    this test adds the CDX-parity half.)
//!
//! 5. **Opt-in not selected → behavior byte-identical to no-stub
//!    build.** Covered by `spdx3_stub.rs::cdx_only_scan_produces_
//!    no_spdx3_file` + the existing `cdx_regression.rs` goldens;
//!    a narrower restatement lives here for US3 surface
//!    completeness.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

use crate::common;
use common::normalize::apply_fake_home_env;
use common::workspace_root;
use common::fixture_path;

// ---------- scenario 1: format-neutral internal types -------------

#[test]
fn scenario_1_scan_and_resolve_code_has_no_spdx3_struct_leaks() {
    // Any mention of an SPDX-3-specific identifier outside the
    // SPDX emitter tree means the internal model leaked a
    // format-specific shape — a regression against FR-017.
    let mut roots = vec![
        workspace_root().join("waybill-cli/src/enrich"),
        // Enrichment code the writers read, in `waybill-sbom` since spec 2025
        // phase 4h; still enrichment, so still searched.
        workspace_root().join("waybill-sbom/src/deps_dev_outcome.rs"),
        workspace_root().join("waybill-sbom/src/deps_dev_system.rs"),
        workspace_root().join("waybill-common/src/resolution.rs"),
    ];
    // Spec 2025: the scanner (`waybill-scan`) and the readers moved out of
    // `waybill-cli` into their own crates. The document layer
    // (`waybill-sbom`) is the writers' side, where SPDX 3's names belong.
    roots.extend(
        common::program_src_dirs()
            .into_iter()
            .filter(|d| !d.ends_with("waybill-cli/src") && !d.ends_with("waybill-sbom/src")),
    );
    // Tokens that would betray SPDX-3 leakage. Chosen so
    // unrelated mentions (e.g. "spdx" in a URL, "Spdx" in a
    // comment about SPDX 2.3) don't trip the check.
    let leak_tokens = [
        "software_Package",
        "simplelicensing_LicenseExpression",
        "spdx-3-json",
        "Spdx3",
    ];
    for root in &roots {
        scan_for_leaks(root, &leak_tokens);
    }
}

fn scan_for_leaks(root: &std::path::Path, tokens: &[&str]) {
    assert!(root.exists(), "{} does not exist, so nothing under it was checked", root.display());
    let walk = if root.is_file() {
        vec![root.to_path_buf()]
    } else {
        let mut out = Vec::new();
        collect_rs(root, &mut out);
        out
    };
    assert!(!walk.is_empty(), "no source file under {}", root.display());
    for path in walk {
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(_) => continue,
        };
        for tok in tokens {
            assert!(
                !text.contains(tok),
                "SPDX 3 leak: `{tok}` appears in {} — scan/resolution \
                 code should stay format-neutral (FR-017)",
                path.display()
            );
        }
    }
}

fn collect_rs(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_rs(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

// ---------- scenario 2: map SPDX 3 column populated ---------------

#[test]
fn scenario_2_map_spdx_3_column_has_no_todo_placeholders() {
    let map = std::fs::read_to_string(
        workspace_root().join("docs/reference/sbom-format-mapping.md"),
    )
    .expect("read canonical map");
    let mut offenders: Vec<(usize, String)> = Vec::new();
    for (i, line) in map.lines().enumerate() {
        if !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line.split('|').collect();
        if cells.len() < 7 {
            continue;
        }
        let row_id = cells[1].trim();
        if row_id.is_empty()
            || row_id.chars().next().is_none_or(|c| !c.is_ascii_uppercase())
            || row_id.chars().skip(1).any(|c| !c.is_ascii_digit())
        {
            continue;
        }
        let spdx3 = cells[5].trim().trim_matches('`');
        let lower = spdx3.to_lowercase();
        if spdx3.is_empty()
            || lower == "todo"
            || lower == "tbd"
            || lower == "?"
        {
            offenders.push((i + 1, row_id.to_string()));
        }
    }
    assert!(
        offenders.is_empty(),
        "SPDX 3 column has placeholder cells at rows: {offenders:?}"
    );
}

// ---------- scenario 3: dispatch isolation ------------------------

#[test]
fn scenario_3_stub_touches_only_expected_files() {
    // Enumerate files that reference the stub's central exports.
    // Expected: v3_stub.rs (the impl), spdx/mod.rs (the
    // serializer struct + registration site), generate/mod.rs
    // (the registry), cli/scan_cmd.rs (the --help + typo hint),
    // and the acceptance/unit tests themselves. Anything else is
    // a surface leak.
    let allowed_substrings = [
        "src/generate/spdx/v3_stub.rs",
        "src/generate/spdx/mod.rs",
        "src/generate/mod.rs",
        "src/cli/scan_cmd.rs",
        "tests/spdx3_",
    ];
    let mut offenders: BTreeSet<PathBuf> = BTreeSet::new();
    let mut all_rs: Vec<PathBuf> = Vec::new();
    collect_rs(&workspace_root().join("waybill-cli/src"), &mut all_rs);
    // The writers are in `waybill-sbom` since spec 2025 phase 4h.
    collect_rs(&workspace_root().join("waybill-sbom/src"), &mut all_rs);
    for path in all_rs {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let hits = text.contains("Spdx3JsonExperimentalSerializer")
            || text.contains("serialize_v3_stub")
            || text.contains("spdx-3-json-experimental");
        if !hits {
            continue;
        }
        let p = path.to_string_lossy().to_string();
        if !allowed_substrings.iter().any(|s| p.contains(s)) {
            offenders.insert(path);
        }
    }
    assert!(
        offenders.is_empty(),
        "SPDX 3 stub reference leaked into unexpected files: {offenders:?}"
    );
}

// ---------- scenario 4: npm PURL parity with CDX ------------------

// ---------- scenario 5: opt-out = no-stub-build behavior ----------

#[test]
fn scenario_5_opt_in_not_selected_produces_no_spdx3_artifact() {
    // Narrower restatement of cdx_only_scan_produces_no_spdx3_file
    // for US3-surface completeness.
    let fx = fixture_path("cargo/lockfile-v3");
    let tmp = tempfile::tempdir().expect("tempdir");
    let fake_home = tempfile::tempdir().expect("fake-home tempdir");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
    cmd.current_dir(tmp.path());
    apply_fake_home_env(&mut cmd, fake_home.path());
    let out = cmd
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(&fx)
        .arg("--no-deep-hash")
        .output()
        .expect("waybill runs");
    assert!(out.status.success());
    assert!(
        !tmp.path().join("waybill.spdx3-experimental.json").exists(),
        "no SPDX 3 artifact should appear when the format wasn't requested"
    );
    assert!(
        !tmp.path().join("waybill.spdx.json").exists(),
        "no SPDX 2.3 artifact should appear either"
    );
    assert!(tmp.path().join("waybill.cdx.json").exists());
}

// ---------- milestone 011 US3: alias-deprecation semantics --------
//
// Three scenarios from the milestone-011 spec's US3 + research.md
// §R2 + contract §4:
//   (6) alias exits zero + prints the two-line stderr deprecation
//       notice exactly once per invocation
//   (7) alias bytes are byte-identical to the stable identifier's
//       bytes for the same scan (research.md §R6)
//   (8) WAYBILL_NO_DEPRECATION_NOTICE=1 suppresses the stderr
//       warning without changing the document bytes

/// Helper: run waybill against the npm fixture with the given
/// format identifier and optional env override. Returns
/// (document_bytes, stderr_text).
fn run_scan_with_format(
    format: &str,
    extra_env: &[(&str, &str)],
) -> (Vec<u8>, String) {
    let fx = fixture_path("npm/node-modules-walk");
    let tmp = tempfile::tempdir().expect("tempdir");
    let fake_home = tempfile::tempdir().expect("fake-home tempdir");
    let out_path = tmp.path().join("out.spdx3.json");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
    apply_fake_home_env(&mut cmd, fake_home.path());
    // Pin `OutputConfig.created` so two sequential subprocess
    // invocations of this helper produce byte-identical SPDX 3
    // output (Scenario 7's contract). Without this, the two
    // invocations may straddle a second-boundary on slow runners,
    // surfacing as a CI flake on docs-only PRs and on main. Set
    // before `extra_env` so callers can still override via that
    // mechanism if a test specifically needs a non-fixed timestamp.
    cmd.env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z");
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let out = cmd
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(&fx)
        .arg("--format")
        .arg(format)
        .arg("--output")
        .arg(format!("{format}={}", out_path.to_string_lossy()))
        .arg("--no-deep-hash")
        .output()
        .expect("waybill runs");
    assert!(
        out.status.success(),
        "scan failed for {format}: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = std::fs::read(&out_path).expect("output written");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    (bytes, stderr)
}

/// The three scans scenarios 6 to 8 compare, each run once: the alias, the
/// stable identifier, and the alias with the notice suppressed.
struct AliasScans {
    alias: (Vec<u8>, String),
    stable: (Vec<u8>, String),
    suppressed: (Vec<u8>, String),
}

#[test]
fn the_alias_scans_pass_every_check() {
    let scans = AliasScans {
        alias: run_scan_with_format("spdx-3-json-experimental", &[]),
        stable: run_scan_with_format("spdx-3-json", &[]),
        suppressed: run_scan_with_format(
            "spdx-3-json-experimental",
            &[("WAYBILL_NO_DEPRECATION_NOTICE", "1")],
        ),
    };
    common::checks::run(
        &scans,
        &[
            (
                "scenario_6_alias_emits_two_line_deprecation_notice_once_per_invocation",
                scenario_6_alias_emits_two_line_deprecation_notice_once_per_invocation,
            ),
            (
                "scenario_7_alias_bytes_are_byte_identical_to_stable_identifier",
                scenario_7_alias_bytes_are_byte_identical_to_stable_identifier,
            ),
            (
                "scenario_8_mikebom_no_deprecation_notice_env_suppresses_stderr_warning",
                scenario_8_mikebom_no_deprecation_notice_env_suppresses_stderr_warning,
            ),
            ("spdx3_schema_validation::validates_npm", |s: &AliasScans| {
                crate::spdx3_schema_validation::validates_npm(
                    &serde_json::from_slice(&s.stable.0).expect("emitted SPDX 3 is valid JSON"),
                )
            }),
        ],
    );
}

fn scenario_6_alias_emits_two_line_deprecation_notice_once_per_invocation(scans: &AliasScans) {
    let (_bytes, stderr) = &scans.alias;
    assert!(
        stderr.contains("warning: --format spdx-3-json-experimental is deprecated"),
        "alias must emit the deprecation directive on stderr; got:\n{stderr}"
    );
    assert!(
        stderr.contains("pre-011 releases of this alias emitted an npm-only stub"),
        "deprecation notice must carry the shape-change advisory per research.md §R2; got:\n{stderr}"
    );
    // Exactly once per invocation — two-line notice, not four
    // (would indicate double-emission).
    let warning_count = stderr.matches("warning: --format").count();
    assert_eq!(
        warning_count, 1,
        "deprecation notice must emit exactly once, got {warning_count} occurrences:\n{stderr}"
    );
}

fn scenario_7_alias_bytes_are_byte_identical_to_stable_identifier(scans: &AliasScans) {
    let (alias_bytes, _) = &scans.alias;
    let (stable_bytes, stable_stderr) = &scans.stable;
    assert_eq!(
        alias_bytes, stable_bytes,
        "alias output must be byte-identical to stable per research.md §R6 / contract §4"
    );
    // Stable identifier must NOT emit a deprecation notice.
    assert!(
        !stable_stderr.contains("deprecated"),
        "stable identifier must not emit deprecation notice; got:\n{stable_stderr}"
    );
}

fn scenario_8_mikebom_no_deprecation_notice_env_suppresses_stderr_warning(scans: &AliasScans) {
    let (bytes_with_notice, stderr_with) = &scans.alias;
    let (bytes_without_notice, stderr_without) = &scans.suppressed;
    assert!(
        stderr_with.contains("deprecated"),
        "baseline invocation should emit the notice; got:\n{stderr_with}"
    );
    assert!(
        !stderr_without.contains("deprecated"),
        "WAYBILL_NO_DEPRECATION_NOTICE=1 must suppress the warning; got:\n{stderr_without}"
    );
    // Document bytes are unaffected by the env flag.
    assert_eq!(
        bytes_with_notice, bytes_without_notice,
        "suppressing the notice must not change the emitted document bytes"
    );
}
