//! Holistic cross-format parity (milestone 013 T010, US1).
//!
//! Spec clarification Q1 + Q2: drive the catalog at
//! `docs/reference/sbom-format-mapping.md`, look up each row's
//! extractor in `waybill::parity::extractors::EXTRACTORS`, and for
//! every universal-parity row assert that the three formats carry
//! the same observable values (per the row's `Directionality`).
//!
//! One `#[test]` per ecosystem (9) + one for the synthetic
//! container-image fixture from `common::synthetic_image::build_benchmark_fixture`.
//! Each test runs a single triple-format scan
//! (`--format cyclonedx-json,spdx-2.3-json,spdx-3-json`) so the
//! cross-format comparison is on outputs from one canonical
//! traversal.


use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use waybill::parity::{catalog, extractors};


use crate::common;
use common::normalize::apply_fake_home_env;
use common::{case_fixture_path, workspace_root, EcosystemCase, CASES};

fn mapping_doc_path() -> PathBuf {
    workspace_root().join("docs/reference/sbom-format-mapping.md")
}struct TripleScan {
    cdx: serde_json::Value,
    spdx23: serde_json::Value,
    spdx3: serde_json::Value,
}

enum InputKind {
    Path,
    Image,
}

fn triple_scan_at_path(
    label: &str,
    fixture: &PathBuf,
    deb_codename: Option<&str>,
    input: InputKind,
) -> TripleScan {
    let tmp = tempfile::tempdir().expect("tempdir");
    triple_scan_into(tmp.path(), "out", label, fixture, deb_codename, input)
}

/// [`triple_scan_at_path`], writing `<stem>.cdx.json`, `<stem>.spdx.json`
/// and `<stem>.spdx3.json` into `dir`.
fn triple_scan_into(
    dir: &Path,
    stem: &str,
    label: &str,
    fixture: &PathBuf,
    deb_codename: Option<&str>,
    input: InputKind,
) -> TripleScan {
    assert!(
        fixture.exists(),
        "fixture missing for {label}: {}",
        fixture.display()
    );
    let fake_home = tempfile::tempdir().expect("fake-home");
    let cdx_path = dir.join(format!("{stem}.cdx.json"));
    let spdx23_path = dir.join(format!("{stem}.spdx.json"));
    let spdx3_path = dir.join(format!("{stem}.spdx3.json"));
    let bin = env!("CARGO_BIN_EXE_waybill");
    let mut cmd = Command::new(bin);
    let input_flag = match input {
        InputKind::Path => "--path",
        InputKind::Image => "--image",
    };
    apply_fake_home_env(&mut cmd, fake_home.path());
    cmd
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg(input_flag)
        .arg(fixture)
        .arg("--format")
        .arg("cyclonedx-json,spdx-2.3-json,spdx-3-json")
        .arg("--output")
        .arg(format!("cyclonedx-json={}", cdx_path.to_string_lossy()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", spdx23_path.to_string_lossy()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", spdx3_path.to_string_lossy()))
        .arg("--no-deep-hash");
    if let Some(code) = deb_codename {
        cmd.arg("--deb-codename").arg(code);
    }
    let out = cmd.output().expect("waybill runs");
    assert!(
        out.status.success(),
        "scan failed for {label}: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let read = |p: &PathBuf| -> serde_json::Value {
        let s = std::fs::read_to_string(p)
            .unwrap_or_else(|e| panic!("{label}: read {} failed: {e}", p.display()));
        serde_json::from_str(&s)
            .unwrap_or_else(|e| panic!("{label}: parse {} failed: {e}", p.display()))
    };
    TripleScan {
        cdx: read(&cdx_path),
        spdx23: read(&spdx23_path),
        spdx3: read(&spdx3_path),
    }
}

/// Known parity gaps — pre-existing per-ecosystem-reader oversights
/// that this test correctly surfaces but that are scoped to follow-up
/// milestones rather than the one currently in flight. Each entry:
/// `(ecosystem_label, row_id, justification)`.
///
/// Empty after milestone 085 closed the maven `("maven", "B1", _)`
/// gap by adding a `groupId:artifactId` lookup key for maven entries
/// in `scan_fs/mod.rs`'s `name_to_purl` map. New gaps may be added
/// here in the future when a CDX-side fix exposes a pre-existing
/// SPDX-side parity divergence that needs its own follow-up.
const KNOWN_PARITY_GAPS: &[(&str, &str, &str)] = &[];

fn assert_holistic_parity(label: &str, scan: &TripleScan) {
    let rows = catalog::parse_mapping_doc(&mapping_doc_path());
    assert!(
        !rows.is_empty(),
        "{label}: catalog parse returned zero rows; mapping doc path or parser is broken"
    );

    let mut universal_count = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut known_gaps_hit: Vec<String> = Vec::new();

    for row in &rows {
        let classification = row.classification();
        if !classification.is_universal_parity() {
            continue;
        }
        let extractor = extractors::EXTRACTORS
            .iter()
            .find(|e| e.row_id == row.id)
            .unwrap_or_else(|| {
                panic!(
                    "{label}: catalog row {} ({}) is universal-parity but has no entry in EXTRACTORS",
                    row.id, row.label
                )
            });
        universal_count += 1;

        let cdx_set = (extractor.cdx)(&scan.cdx);
        let spdx23_set = (extractor.spdx23)(&scan.spdx23);
        let spdx3_set = (extractor.spdx3)(&scan.spdx3);

        // Spec 1654 (#1695): this test keeps its own per-directionality
        // checks for their detailed messages, and must agree with the one
        // rule `parity-check` reports, `parity::verdict::row_verdict`.
        let verdict = waybill::parity::verdict::row_verdict(
            Some(extractor.directional),
            true,
            &cdx_set,
            &spdx23_set,
            &spdx3_set,
        );
        let flagged_before = failures.len() + known_gaps_hit.len();

        match extractor.directional {
            extractors::Directionality::SymmetricEqual => {
                let three_way_equal = cdx_set == spdx23_set && spdx23_set == spdx3_set;
                if !three_way_equal {
                    // Milestone 084: per-(ecosystem, row_id) known-gap
                    // allowlist — see KNOWN_PARITY_GAPS at module top
                    // for justifications. Failures listed there are
                    // demoted to a warning (not a panic) and recorded
                    // as known-gaps-hit for visibility.
                    if let Some((_, _, justification)) = KNOWN_PARITY_GAPS
                        .iter()
                        .find(|(eco, rid, _)| *eco == label && *rid == row.id)
                    {
                        known_gaps_hit.push(format!(
                            "  KNOWN GAP {} ({}) [SymmetricEqual]: {}",
                            row.id, row.label, justification
                        ));
                        continue;
                    }
                    let only_cdx: BTreeSet<_> =
                        cdx_set.difference(&spdx23_set).cloned().collect();
                    let only_spdx23: BTreeSet<_> =
                        spdx23_set.difference(&cdx_set).cloned().collect();
                    let only_spdx3: BTreeSet<_> =
                        spdx3_set.difference(&cdx_set).cloned().collect();
                    failures.push(format!(
                        "  {} ({}) [SymmetricEqual]\n    CDX={cdx_set:?}\n    SPDX2.3={spdx23_set:?}\n    SPDX3={spdx3_set:?}\n    only-in-CDX vs SPDX2.3: {only_cdx:?}\n    only-in-SPDX2.3: {only_spdx23:?}\n    only-in-SPDX3 vs CDX: {only_spdx3:?}",
                        row.id, row.label
                    ));
                }
            }
            extractors::Directionality::CdxSubsetOfSpdx => {
                let cdx_subset_spdx23 = cdx_set.is_subset(&spdx23_set);
                let cdx_subset_spdx3 = cdx_set.is_subset(&spdx3_set);
                if !(cdx_subset_spdx23 && cdx_subset_spdx3) {
                    let missing_spdx23: BTreeSet<_> =
                        cdx_set.difference(&spdx23_set).cloned().collect();
                    let missing_spdx3: BTreeSet<_> =
                        cdx_set.difference(&spdx3_set).cloned().collect();
                    failures.push(format!(
                        "  {} ({}) [CdxSubsetOfSpdx]\n    CDX={cdx_set:?}\n    SPDX2.3={spdx23_set:?}\n    SPDX3={spdx3_set:?}\n    in-CDX-not-in-SPDX2.3: {missing_spdx23:?}\n    in-CDX-not-in-SPDX3: {missing_spdx3:?}",
                        row.id, row.label
                    ));
                }
            }
            extractors::Directionality::PresenceOnly => {
                let any_present =
                    !cdx_set.is_empty() || !spdx23_set.is_empty() || !spdx3_set.is_empty();
                if any_present {
                    let all_present =
                        !cdx_set.is_empty() && !spdx23_set.is_empty() && !spdx3_set.is_empty();
                    if !all_present {
                        failures.push(format!(
                            "  {} ({}) [PresenceOnly]\n    CDX-empty={} SPDX2.3-empty={} SPDX3-empty={}\n    CDX={cdx_set:?}\n    SPDX2.3={spdx23_set:?}\n    SPDX3={spdx3_set:?}",
                            row.id,
                            row.label,
                            cdx_set.is_empty(),
                            spdx23_set.is_empty(),
                            spdx3_set.is_empty()
                        ));
                    }
                }
            }
            extractors::Directionality::CdxOnly => {
                // Milestone 052/part-2: CDX-only finer-info carve-outs
                // (Principle V) — the SPDX sides intentionally do NOT
                // mirror this property; they carry the same lifecycle
                // signal natively via OTHER catalog rows (e.g., B2's
                // typed dep-relationships / lifecycleScope), asserted
                // independently by those rows' extractors.
                //
                // NOTHING is asserted here — not the SPDX sets, and not
                // the CDX set either. This arm is intentionally inert.
                // The previous comment read "Only the CDX side is
                // parity-checked under this row," which invited the
                // reading that the CDX side IS checked. It is not.
                //
                // Do not "fix" this by asserting the CDX set is
                // non-empty. That was measured (issue #807) and fails on
                // 8 of 9 ecosystem fixtures, correctly: C42's annotation
                // requires a non-runtime lifecycle scope, and only the
                // maven fixture has test-scoped dependencies. The
                // failures would be false. This harness cannot tell
                // legitimate absence from regression for such a signal.
                let _ = (&cdx_set, &spdx23_set, &spdx3_set);
            }
        }
        let flagged = failures.len() + known_gaps_hit.len() > flagged_before;
        assert_eq!(
            flagged,
            verdict == waybill::parity::verdict::Verdict::Fail,
            "{label}: row {} ({}): holistic_parity and parity-check's row_verdict disagree",
            row.id,
            row.label
        );
    }

    assert!(
        universal_count > 0,
        "{label}: catalog parsed but produced zero universal-parity rows; classification is broken"
    );

    if !known_gaps_hit.is_empty() {
        eprintln!(
            "{label}: {} known-gap(s) demoted (NOT failures):\n{}",
            known_gaps_hit.len(),
            known_gaps_hit.join("\n")
        );
    }

    if !failures.is_empty() {
        panic!(
            "{label}: holistic parity failed for {} of {} universal-parity rows:\n{}",
            failures.len(),
            universal_count,
            failures.join("\n")
        );
    }
}

/// One ecosystem's triple-format scan, with the case it scanned and the
/// directory holding its documents as `waybill.cdx.json`,
/// `waybill.spdx.json` and `waybill.spdx3.json`, the names
/// `waybill sbom parity-check --scan-dir` reads.
pub(crate) struct CaseScan {
    pub(crate) case: &'static EcosystemCase,
    pub(crate) dir: tempfile::TempDir,
    triple: TripleScan,
}

fn run_ecosystem(scan: &CaseScan) {
    assert_holistic_parity(scan.case.label, &scan.triple);
}

/// Spec 2023: `parity_<ecosystem>` and the checks of the same scan in
/// `sbomqs_parity` (and, for npm, `parity_cmd`), each formerly its own test
/// or loop iteration running the same triple-format scan, run against one
/// scan per ecosystem; a failure names every check that failed.
fn the_triple_scan_passes_every_check(case: &'static EcosystemCase, checks: &[common::checks::Check<'_, CaseScan>]) {
    let dir = tempfile::tempdir().expect("tempdir");
    let fixture = case_fixture_path(case);
    let triple = triple_scan_into(dir.path(), "waybill", case.label, &fixture, case.deb_codename, InputKind::Path);
    common::checks::run(&CaseScan { case, dir, triple }, checks);
}

const SBOMQS: common::checks::Check<'static, CaseScan> = (
    "sbomqs_parity::sbomqs_spdx_score_meets_or_beats_cdx_across_ecosystems",
    crate::sbomqs_parity::sbomqs_spdx_score_meets_or_beats_cdx_across_ecosystems,
);

// Milestone 100: apk + deb + rpm production readers are
// `#[cfg(unix)]`-gated (Linux-only OS package managers); on Windows
// the emitted SBOM has no `pkg:{apk,deb,rpm}` components, so the
// parity assertions can't hold. Same gating rationale as the
// {cdx,spdx,spdx3}_regression tests. (sbomqs, the other check, is
// provisioned on Linux CI only.)
#[cfg(unix)]
#[test] fn the_apk_scan_passes_every_check()    { the_triple_scan_passes_every_check(&CASES[0], &[("parity_apk", run_ecosystem), SBOMQS]); }
#[test] fn the_cargo_scan_passes_every_check()  { the_triple_scan_passes_every_check(&CASES[1], &[("parity_cargo", run_ecosystem), SBOMQS]); }
#[cfg(unix)]
#[test] fn the_deb_scan_passes_every_check()    { the_triple_scan_passes_every_check(&CASES[2], &[("parity_deb", run_ecosystem), SBOMQS]); }
#[test] fn the_gem_scan_passes_every_check()    { the_triple_scan_passes_every_check(&CASES[3], &[("parity_gem", run_ecosystem), SBOMQS]); }
#[test] fn the_golang_scan_passes_every_check() { the_triple_scan_passes_every_check(&CASES[4], &[("parity_golang", run_ecosystem), SBOMQS]); }
#[test] fn the_maven_scan_passes_every_check()  { the_triple_scan_passes_every_check(&CASES[5], &[("parity_maven", run_ecosystem), SBOMQS]); }
#[test]
fn the_npm_scan_passes_every_check() {
    the_triple_scan_passes_every_check(
        &CASES[6],
        &[
            ("parity_npm", run_ecosystem),
            SBOMQS,
            ("parity_cmd::parity_check_exit_code_zero_table_output", crate::parity_cmd::parity_check_exit_code_zero_table_output),
            ("parity_cmd::parity_check_exit_code_two_when_input_missing", crate::parity_cmd::parity_check_exit_code_two_when_input_missing),
        ],
    );
}
#[test] fn the_pip_scan_passes_every_check()    { the_triple_scan_passes_every_check(&CASES[7], &[("parity_pip", run_ecosystem), SBOMQS]); }
#[cfg(unix)]
#[test] fn the_rpm_scan_passes_every_check()    { the_triple_scan_passes_every_check(&CASES[8], &[("parity_rpm", run_ecosystem), SBOMQS]); }

#[test]
fn parity_synthetic_container_image() {
    // Spec 2022 D4: 20 deb and 60 npm packages, not the benchmark's 500 and
    // 1,500 (26.8 s); a parity check reads each component of a kind the same way.
    let (_keep_alive, image_path) = common::synthetic_image::build_parity_fixture();
    let scan = triple_scan_at_path(
        "synthetic-container-image",
        &image_path,
        None,
        InputKind::Image,
    );
    assert_holistic_parity("synthetic-container-image", &scan);
}

/// #1186 — an explicitly named image that *contains* a main module.
///
/// `parity_synthetic_container_image` above already scans an image, but
/// its fixture places every `package.json` under
/// `usr/lib/node_modules/`, and `should_skip_default_descent`
/// (`scan_fs/package_db/project_roots.rs:44`) skips `node_modules` when
/// looking for project roots. That fixture therefore emits no component
/// carrying `waybill:component-role: main-module` at all, and the CDX
/// builder's graph-root selection is gated on finding one
/// (`generate/cyclonedx/builder.rs:812`). The ten ecosystem cases do
/// have main modules but scan with `--path`, so
/// `ScanTargetKind::ExplicitImage` never applies to them either.
///
/// #1186 needed both conditions at once: an explicit image subject and
/// an in-image main module. No fixture sat in that intersection, so B1
/// — a `SymmetricEqual` comparison of `(from_purl, to_purl)` dependency
/// edges across all three formats, which would have caught it — passed
/// while exercising none of it. This case occupies the intersection.
///
/// The fixture reproduces both halves of the defect. The main module
/// declares no dependencies, so `build_dependencies`' orphan-anchor
/// fallback ("primary depends on every component nothing else depends
/// on", `cyclonedx/dependencies.rs:71-80`) is reachable and will fire
/// on whichever component holds the graph root; the pypi component
/// nothing depends on is what it would wrongly attach. Pre-fix the CDX
/// root moved to the npm main module while the SPDX root stayed on the
/// image subject, so the two edge sets differ in the `from` endpoint.
#[test]
fn parity_image_with_main_module_issue_1186() {
    let files = vec![
        common::synthetic_image::ImageFile {
            path: "etc/os-release",
            content: b"ID=alpine\nVERSION_ID=3.19.1\n".to_vec(),
        },
        // A main module at a genuine project root — not under
        // node_modules, which the root walker skips. No `dependencies`
        // key, so it has no outgoing edges of its own.
        common::synthetic_image::ImageFile {
            path: "usr/src/app/package.json",
            content: br#"{"name":"waybill-fixture-app","version":"0.1.0","license":"MIT"}"#
                .to_vec(),
        },
        // A component in a different ecosystem that nothing depends on:
        // what the orphan-anchor fallback attaches to the graph root.
        common::synthetic_image::ImageFile {
            path: "usr/lib/python3.11/site-packages/waybill_fixture_lib-1.0.0.dist-info/METADATA",
            content: b"Metadata-Version: 2.1\nName: waybill-fixture-lib\nVersion: 1.0.0\nLicense: MIT\n".to_vec(),
        },
    ];
    let (_keep_alive, image_path) = common::synthetic_image::build_synthetic_image(&files);
    let scan = triple_scan_at_path(
        "image-with-main-module",
        &image_path,
        None,
        InputKind::Image,
    );
    assert_holistic_parity("image-with-main-module", &scan);
}
