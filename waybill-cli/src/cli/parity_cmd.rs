//! `waybill sbom parity-check` subcommand (milestone 013 US3 /
//! T013–T017).
//!
//! Reads three already-emitted format outputs from a directory
//! (`<dir>/waybill.cdx.json`, `<dir>/waybill.spdx.json`,
//! `<dir>/waybill.spdx3.json`) and renders a per-datum × per-
//! format coverage table using the same catalog + extractor
//! table as the holistic_parity test (US1). Exit codes:
//!
//! - 0: every universal-parity catalog row has its datum
//!   present in all three formats per its [`Directionality`].
//! - 1: at least one universal-parity row's datum is absent in
//!   at least one format that's *expected* to carry it.
//! - 2: input files missing or unparseable.
//!
//! See `specs/013-format-parity-enforcement/quickstart.md` for
//! the canonical end-to-end usage.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use serde_json::Value;

use waybill::parity::catalog::parse_mapping_doc;
// Spec 2023: the report is the library's, so tests compute it in-process.
use waybill::parity::report::build_report;
#[cfg(test)]
use std::collections::BTreeSet;
#[cfg(test)]
use waybill::parity::report::{CoverageReport, CoverageRowReport, CoverageStatus, CoverageSummary};

/// Args for `waybill sbom parity-check`.
#[derive(Args, Debug)]
pub struct ParityCheckArgs {
    /// Directory containing the three previously-emitted format
    /// files: `waybill.cdx.json`, `waybill.spdx.json`,
    /// `waybill.spdx3.json`. All three must be present.
    #[arg(long)]
    pub scan_dir: PathBuf,

    /// Output format. `table` is the default human-readable
    /// per-row × per-format grid; `json` produces the machine
    /// readable [`CoverageReport`] structure for CI consumption.
    #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
    pub format: OutputFormat,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Table,
    Json,
}

/// Per-format coverage status of a single catalog row, computed
/// from running its extractor against the corresponding format
/// output.
fn workspace_root_for_mapping_doc() -> PathBuf {
    // The catalog is the *canonical* doc — `docs/reference/sbom-
    // format-mapping.md`. The binary needs to find it relative to
    // CARGO_MANIFEST_DIR at compile time when running from the
    // workspace; otherwise, callers must `cd` to the repo root.
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn read_format_file(label: &str, path: &PathBuf) -> anyhow::Result<Value> {
    let s = std::fs::read_to_string(path).map_err(|e| {
        anyhow::anyhow!("failed to read {label} at {}: {e}", path.display())
    })?;
    serde_json::from_str(&s).map_err(|e| {
        anyhow::anyhow!("failed to parse {label} at {} as JSON: {e}", path.display())
    })
}

pub async fn execute(args: ParityCheckArgs) -> anyhow::Result<ExitCode> {
    let cdx_path = args.scan_dir.join("waybill.cdx.json");
    let spdx23_path = args.scan_dir.join("waybill.spdx.json");
    let spdx3_path = args.scan_dir.join("waybill.spdx3.json");
    for (label, p) in [
        ("CycloneDX output", &cdx_path),
        ("SPDX 2.3 output", &spdx23_path),
        ("SPDX 3 output", &spdx3_path),
    ] {
        if !p.exists() {
            eprintln!(
                "Error: {label} not found at {} — run `waybill sbom scan ... --format cyclonedx-json,spdx-2.3-json,spdx-3-json` into this directory first.",
                p.display()
            );
            return Ok(ExitCode::from(2));
        }
    }
    let cdx = match read_format_file("CycloneDX output", &cdx_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Error: {e}");
            return Ok(ExitCode::from(2));
        }
    };
    let spdx23 = match read_format_file("SPDX 2.3 output", &spdx23_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Error: {e}");
            return Ok(ExitCode::from(2));
        }
    };
    let spdx3 = match read_format_file("SPDX 3 output", &spdx3_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Error: {e}");
            return Ok(ExitCode::from(2));
        }
    };

    let mapping_doc = workspace_root_for_mapping_doc().join("docs/reference/sbom-format-mapping.md");
    if !mapping_doc.exists() {
        eprintln!(
            "Error: catalog doc not found at {} — `waybill sbom parity-check` must run from the waybill workspace root (or with the doc bundled into the runtime).",
            mapping_doc.display()
        );
        return Ok(ExitCode::from(2));
    }
    let rows = parse_mapping_doc(&mapping_doc);

    let report = build_report(&rows, &cdx, &spdx23, &spdx3);

    let stdout = std::io::stdout();
    let mut handle = stdout.lock();
    match args.format {
        OutputFormat::Table => report.render_table(&mut handle)?,
        OutputFormat::Json => report.render_json(&mut handle)?,
    }

    if report.summary.parity_gaps == 0 {
        Ok(ExitCode::from(0))
    } else {
        Ok(ExitCode::from(1))
    }
}


#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn render_table_includes_section_headers_and_summary() {
        let report = CoverageReport {
            summary: CoverageSummary {
                universal_parity_rows_total: 1,
                universal_parity_rows_passing: 1,
                format_restricted_rows: 0,
                parity_gaps: 0,
            },
            rows: vec![CoverageRowReport {
                row_id: "A1".into(),
                label: "PURL".into(),
                section: 'A',
                directional: "symmetric_equal".into(),
                cdx: CoverageStatus::Present { value_count: 3 },
                spdx23: CoverageStatus::Present { value_count: 3 },
                spdx3: CoverageStatus::Present { value_count: 3 },
                universal_parity: true,
                verdict: "pass".into(),
            }],
        };
        let mut buf: Vec<u8> = Vec::new();
        report.render_table(&mut buf).unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert!(s.contains("Section A"));
        assert!(s.contains("A1"));
        assert!(s.contains("Universal-parity rows: 1 / 1"));
        assert!(s.contains("Parity gaps: 0"));
    }

    #[test]
    fn render_json_emits_summary_and_rows() {
        let report = CoverageReport {
            summary: CoverageSummary {
                universal_parity_rows_total: 1,
                universal_parity_rows_passing: 0,
                format_restricted_rows: 0,
                parity_gaps: 1,
            },
            rows: vec![CoverageRowReport {
                row_id: "A1".into(),
                label: "PURL".into(),
                section: 'A',
                directional: "symmetric_equal".into(),
                cdx: CoverageStatus::Absent,
                spdx23: CoverageStatus::Present { value_count: 1 },
                spdx3: CoverageStatus::Present { value_count: 1 },
                universal_parity: true,
                verdict: "fail".into(),
            }],
        };
        let mut buf: Vec<u8> = Vec::new();
        report.render_json(&mut buf).unwrap();
        let s = String::from_utf8(buf).unwrap();
        let v: Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["summary"]["parity_gaps"], json!(1));
        assert_eq!(v["rows"][0]["row_id"], json!("A1"));
        assert_eq!(v["rows"][0]["cdx"]["kind"], json!("absent"));
        // Spec 1654: the verdict is one added key; every existing key stays.
        let keys: BTreeSet<&str> = v["rows"][0].as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(
            keys,
            BTreeSet::from(["row_id", "label", "section", "directional", "cdx", "spdx23", "spdx3", "universal_parity", "verdict"])
        );
        assert_eq!(v["rows"][0]["verdict"], json!("fail"));
        assert_eq!(v["rows"][0]["universal_parity"], json!(true), "the expectation, unchanged");
    }
}
