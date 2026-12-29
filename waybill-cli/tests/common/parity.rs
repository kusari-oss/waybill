//! Spec 1654 (#1695) — the one parity assertion integration tests share.
//!
//! Ten files asserted parity with private copies of a helper that read each
//! row's `universal_parity` field as the verdict. That field is the catalog's
//! expectation (should the row appear in every format), so the assertion
//! could not fail: removing a row from one format left it `true`. Since spec
//! 1654 every row carries `verdict` (`pass`, `fail`, `not-checked`), computed
//! by the same rule that counts `summary.parity_gaps`.

use std::path::Path;
use std::sync::OnceLock;

use serde_json::Value;

/// The report `waybill sbom parity-check --format json` prints for the three
/// documents in `out_dir`, computed in-process by the same library code
/// (`waybill::parity::report::build_report`). Spec 2023: starting `waybill`
/// for it cost a process per assertion, 497 in one run of the suite.
pub fn report_json(out_dir: &Path) -> Value {
    let read = |name: &str| -> Value {
        let p = out_dir.join(name);
        let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("parity-check input {} could not be read: {e}", p.display()));
        serde_json::from_slice(&bytes).unwrap_or_else(|e| panic!("parity-check input {} is not JSON: {e}", p.display()))
    };
    let (cdx, spdx23, spdx3) = (read("waybill.cdx.json"), read("waybill.spdx.json"), read("waybill.spdx3.json"));
    static ROWS: OnceLock<Vec<waybill::parity::catalog::CatalogRow>> = OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        waybill::parity::catalog::parse_mapping_doc(&super::workspace_root().join("docs/reference/sbom-format-mapping.md"))
    });
    serde_json::to_value(waybill::parity::report::build_report(rows, &cdx, &spdx23, &spdx3)).unwrap_or_else(|e| panic!("parity report: {e}"))
}

/// Compute the `waybill sbom parity-check --format json` report over the three documents in
/// `out_dir` (`waybill.cdx.json`, `waybill.spdx.json`, `waybill.spdx3.json`)
/// and assert every format agrees:
///
/// - no row has `verdict == "fail"`;
/// - `summary.parity_gaps == 0`;
/// - the number of `fail` rows equals `summary.parity_gaps`, so the per-row
///   field cannot drift from the count.
///
/// On failure it names each failing row with the three formats' presence and
/// value count.
pub fn assert_parity(out_dir: &Path) {
    let report: Value = report_json(out_dir);
    let rows = report["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("parity-check JSON has no rows: {report}"));
    let failing: Vec<String> = rows
        .iter()
        .filter(|r| r["verdict"] == "fail")
        .map(|r| {
            let fmt = |f: &str| match r[f]["kind"].as_str() {
                Some("present") => format!("{f} {}", r[f]["value_count"]),
                Some(k) => format!("{f} {k}"),
                None => format!("{f} ?"),
            };
            format!(
                "{} ({}): {}, {}, {}",
                r["row_id"].as_str().unwrap_or("?"),
                r["label"].as_str().unwrap_or("?"),
                fmt("cdx"),
                fmt("spdx23"),
                fmt("spdx3")
            )
        })
        .collect();
    let gaps = report["summary"]["parity_gaps"]
        .as_u64()
        .unwrap_or_else(|| panic!("parity-check JSON has no summary.parity_gaps: {}", report["summary"]));
    assert_eq!(
        failing.len() as u64,
        gaps,
        "the per-row verdicts and summary.parity_gaps disagree: {failing:#?} vs {gaps}"
    );
    assert!(
        failing.is_empty(),
        "{} parity gap(s) in {}:\n  {}",
        failing.len(),
        out_dir.display(),
        failing.join("\n  ")
    );
}

/// Spec 1656 (#1720): assert that each named catalog row's verdict is `pass`
/// on the three documents in `out_dir`, for a fixture whose other rows carry
/// gaps filed elsewhere (A7 #1700, B1/B2 #1701). A positive signal: a row
/// that is `not-checked` (absent from every format) fails here, so the
/// assertion cannot pass by the row never being emitted.
pub fn assert_rows_pass(out_dir: &Path, row_ids: &[&str]) {
    let report: Value = report_json(out_dir);
    let rows = report["rows"].as_array().unwrap_or_else(|| panic!("parity-check JSON has no rows: {report}"));
    for id in row_ids {
        let row = rows
            .iter()
            .find(|r| r["row_id"] == *id)
            .unwrap_or_else(|| panic!("parity-check has no row {id}"));
        assert_eq!(row["verdict"], "pass", "row {id} in {}: {row}", out_dir.display());
    }
}
