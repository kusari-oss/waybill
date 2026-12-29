//! End-to-end test for `waybill sbom parity-check` (milestone
//! 013 US3 / T018).
//!
//! Three scenarios cover the documented exit-code semantics
//! (0 / 1 / 2) and the two output formats (table / json).
//!
//! Each scenario is a check run by
//! `holistic_parity::the_npm_scan_passes_every_check` against that test's
//! triple-format scan of the npm fixture (HOME / package-cache env vars
//! isolated per the cross-host-goldens convention), and shells out via
//! `Command::new(CARGO_BIN_EXE_waybill)` to run `parity-check` on it.

use std::process::Command;


use crate::common;
use common::{bin, workspace_root};


/// Run by `holistic_parity::the_npm_scan_passes_every_check`.
pub(crate) fn parity_check_exit_code_zero_table_output(scan: &crate::holistic_parity::CaseScan) {
    let out = Command::new(bin())
        .current_dir(workspace_root())
        .arg("--offline")
        .arg("sbom")
        .arg("parity-check")
        .arg("--scan-dir")
        .arg(scan.dir.path())
        .output()
        .expect("parity-check runs");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "parity-check expected exit 0, got {:?}; stderr={stderr}",
        out.status.code()
    );
    assert!(
        stdout.contains("Section A"),
        "table output missing section header; stdout={stdout}"
    );
    assert!(
        stdout.contains("A1"),
        "table output missing row A1; stdout={stdout}"
    );
    assert!(
        stdout.contains("Universal-parity rows"),
        "table output missing summary footer; stdout={stdout}"
    );
}

/// Run by `holistic_parity::the_npm_scan_passes_every_check`.
pub(crate) fn parity_check_exit_code_two_when_input_missing(scan: &crate::holistic_parity::CaseScan) {
    // Copy two of the three files out of the shared scan, leaving the
    // third out, to provoke the missing-input failure mode.
    let tmp = tempfile::tempdir().expect("tempdir");
    for f in ["waybill.cdx.json", "waybill.spdx.json"] {
        std::fs::copy(scan.dir.path().join(f), tmp.path().join(f)).expect("copy a scan document");
    }

    let out = Command::new(bin())
        .current_dir(workspace_root())
        .arg("--offline")
        .arg("sbom")
        .arg("parity-check")
        .arg("--scan-dir")
        .arg(tmp.path())
        .output()
        .expect("parity-check runs");
    assert_eq!(
        out.status.code(),
        Some(2),
        "expected exit 2 for missing input, got {:?}; stderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("not found"),
        "expected 'not found' in stderr; got: {stderr}"
    );
}
