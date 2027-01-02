//! The parity report `waybill sbom parity-check` prints (moved from
//! `cli/parity_cmd.rs` in spec 2023 so the integration tests compute it
//! in-process rather than starting `waybill` for it).

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::Value;

use super::catalog::{CatalogRow, Format, FormatCoverage};
use super::extractors::{Directionality, ParityExtractor, EXTRACTORS};
use super::verdict::{row_verdict, Verdict};

#[derive(Serialize, Debug, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CoverageStatus {
    /// Extractor returned at least one value.
    Present { value_count: usize },
    /// The catalog classifies this format-row as Omitted /
    /// Deferred. The extractor is skipped; the diagnostic
    /// preserves the reason verbatim.
    Restricted { reason: String },
    /// Extractor returned empty AND the row's classification
    /// expects the datum to be present in this format. This
    /// flags a parity gap when paired with a Present sibling
    /// in another format (i.e., the datum is in some formats
    /// but not all). When EVERY format's status is `Absent`,
    /// the scan simply doesn't carry the datum (not a gap).
    Absent,
}

#[derive(Serialize, Debug, Clone)]
pub struct CoverageRowReport {
    pub row_id: String,
    pub label: String,
    pub section: char,
    pub directional: String,
    pub cdx: CoverageStatus,
    pub spdx23: CoverageStatus,
    pub spdx3: CoverageStatus,
    pub universal_parity: bool,
    /// Spec 1654: `pass`, `fail` or `not-checked` — the row's result under
    /// its directionality. `universal_parity` is the catalog's expectation,
    /// not the result.
    pub verdict: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct CoverageSummary {
    pub universal_parity_rows_total: usize,
    pub universal_parity_rows_passing: usize,
    pub format_restricted_rows: usize,
    pub parity_gaps: usize,
}

#[derive(Serialize, Debug, Clone)]
pub struct CoverageReport {
    pub summary: CoverageSummary,
    pub rows: Vec<CoverageRowReport>,
}

impl CoverageReport {
    /// Render the per-section grouped table to stdout per the
    /// quickstart.md example. Section headers are alphabetic
    /// (A / B / C / …); each row shows three `[<format> <icon>
    /// (N)]` markers.
    pub fn render_table(&self, out: &mut dyn std::io::Write) -> std::io::Result<()> {
        let mut current_section: Option<char> = None;
        for row in &self.rows {
            if Some(row.section) != current_section {
                writeln!(out, "\n=== Section {} ===", row.section)?;
                current_section = Some(row.section);
            }
            writeln!(
                out,
                "  {:<5} {:<48} [CDX {}] [SPDX2.3 {}] [SPDX3 {}]",
                row.row_id,
                row.label,
                fmt_status(&row.cdx),
                fmt_status(&row.spdx23),
                fmt_status(&row.spdx3),
            )?;
        }
        writeln!(out)?;
        writeln!(
            out,
            "Universal-parity rows: {} / {}  {}",
            self.summary.universal_parity_rows_passing,
            self.summary.universal_parity_rows_total,
            if self.summary.parity_gaps == 0 {
                "✓"
            } else {
                "✗"
            }
        )?;
        writeln!(
            out,
            "Format-restricted rows: {}",
            self.summary.format_restricted_rows
        )?;
        writeln!(out, "Parity gaps: {}", self.summary.parity_gaps)?;
        Ok(())
    }

    pub fn render_json(&self, out: &mut dyn std::io::Write) -> anyhow::Result<()> {
        serde_json::to_writer_pretty(&mut *out, self)?;
        writeln!(out)?;
        Ok(())
    }
}

fn fmt_status(s: &CoverageStatus) -> String {
    match s {
        CoverageStatus::Present { value_count } => format!("✓ ({value_count})"),
        CoverageStatus::Restricted { .. } => "· (n/a)".into(),
        CoverageStatus::Absent => "· (0)".into(),
    }
}

fn coverage_to_status(coverage: &FormatCoverage, value_count: usize) -> CoverageStatus {
    match coverage {
        FormatCoverage::Present => {
            if value_count > 0 {
                CoverageStatus::Present { value_count }
            } else {
                CoverageStatus::Absent
            }
        }
        FormatCoverage::Omitted { reason } | FormatCoverage::Deferred { reason } => {
            CoverageStatus::Restricted {
                reason: reason.clone(),
            }
        }
    }
}


pub fn build_report(
    rows: &[CatalogRow],
    cdx: &Value,
    spdx23: &Value,
    spdx3: &Value,
) -> CoverageReport {
    let mut row_reports: Vec<CoverageRowReport> = Vec::new();
    let mut universal_total = 0usize;
    let mut universal_pass = 0usize;
    let mut restricted = 0usize;
    let mut gaps = 0usize;

    for row in rows {
        let classification = row.classification();
        let extractor: Option<&ParityExtractor> =
            EXTRACTORS.iter().find(|e| e.row_id == row.id);

        // Milestone 071: pull the actual extracted sets (not just
        // their counts) so we can apply per-Directionality invariant
        // checks. Pre-071 this function only checked presence parity
        // ("all 3 non-empty"), which silently missed real gaps where
        // SymmetricEqual rows had different set contents across
        // formats. The integration test `tests/holistic_parity.rs`
        // already does the rigorous check; this CLI subcommand now
        // matches its semantics so external consumers running
        // `waybill sbom parity-check` get the same answer.
        let (cdx_set, spdx23_set, spdx3_set) = match extractor {
            Some(e) => (
                if classification.is_checked(Format::Cdx) {
                    (e.cdx)(cdx)
                } else {
                    BTreeSet::new()
                },
                if classification.is_checked(Format::Spdx23) {
                    (e.spdx23)(spdx23)
                } else {
                    BTreeSet::new()
                },
                if classification.is_checked(Format::Spdx3) {
                    (e.spdx3)(spdx3)
                } else {
                    BTreeSet::new()
                },
            ),
            None => (BTreeSet::new(), BTreeSet::new(), BTreeSet::new()),
        };
        let cdx_count = cdx_set.len();
        let spdx23_count = spdx23_set.len();
        let spdx3_count = spdx3_set.len();

        let cdx_status = coverage_to_status(&classification.cdx, cdx_count);
        let spdx23_status = coverage_to_status(&classification.spdx23, spdx23_count);
        let spdx3_status = coverage_to_status(&classification.spdx3, spdx3_count);

        let universal_parity = classification.is_universal_parity();
        // Spec 1654 (#1695): the per-directionality rule lives in one place,
        // `parity::verdict::row_verdict`, which `tests/holistic_parity.rs`
        // is also checked against. A universal row no format carries is
        // `not-checked` per row and still counts as passing, as before.
        let verdict = row_verdict(
            extractor.map(|e| e.directional),
            universal_parity,
            &cdx_set,
            &spdx23_set,
            &spdx3_set,
        );
        if universal_parity {
            universal_total += 1;
            if verdict == Verdict::Fail {
                gaps += 1;
            } else {
                universal_pass += 1;
            }
        } else {
            restricted += 1;
        }

        row_reports.push(CoverageRowReport {
            row_id: row.id.clone(),
            label: row.label.clone(),
            section: row.section,
            directional: extractor
                .map(|e| match e.directional {
                    Directionality::SymmetricEqual => "symmetric_equal",
                    Directionality::CdxSubsetOfSpdx => "cdx_subset_of_spdx",
                    Directionality::PresenceOnly => "presence_only",
                    Directionality::CdxOnly => "cdx_only",
                })
                .unwrap_or("unknown")
                .to_string(),
            cdx: cdx_status,
            spdx23: spdx23_status,
            spdx3: spdx3_status,
            universal_parity,
            verdict: verdict.as_str().to_string(),
        });
    }

    CoverageReport {
        summary: CoverageSummary {
            universal_parity_rows_total: universal_total,
            universal_parity_rows_passing: universal_pass,
            format_restricted_rows: restricted,
            parity_gaps: gaps,
        },
        rows: row_reports,
    }
}
