//! pip-poetry transitive-parity regression test — milestone 083.
//!
//! Fixture: python-poetry/poetry @ 1.8.4 (commit `6a071c1`).
//! Manifest + lockfile only per spec FR-002 + Q1. Self-hosting case
//! per research §2 (poetry's own pyproject.toml + poetry.lock).

use crate::transitive_parity_common;

use std::path::PathBuf;
use transitive_parity_common::*;

const FIXTURE_SUBPATH: &str = "pip_poetry";

// Baseline timeline for the python-poetry/poetry @ 1.8.4 fixture:
//
// Pre-#236 (alpha.23 and earlier):  62 edges.
// Issue #236 (alpha.24):             88 edges.
//   Pip-poetry projects without a top-level main-module annotation
//   fell through to `synthesize_root`, and #236 added synth-root →
//   graph-root `DEPENDS_ON` edges (mirrors CDX's primary-dependency
//   fallback). 26 graph-root packages → 26 new edges; 62 + 26 = 88.
// Milestone 670 T005:                63 edges.
//   T005 reverses the m018 "Poetry-legacy = skip main-module" policy.
//   `python-poetry/poetry` (whose pyproject.toml is `[tool.poetry]`-only)
//   NOW emits a real main-module → `synthesize_root` no longer fires
//   for this fixture, dropping the 26 synth-root DEPENDS_ON edges
//   (88 - 26 = 62 baseline + 1 for the main-module's own presence
//   in the graph = 63). The Poetry-legacy main-module has an empty
//   depends list per T005 v1 scope (depends fabrication for graph
//   edges is a follow-up; see reference_pip_manifest_declared_deps
//   memory-note). Downstream consumers who want the pre-m670 fan-out
//   should treat this as a known reduction accompanying the m018
//   policy reversal — the semantic signal is preserved via the
//   emitted main-module component + separate design-tier components
//   for Poetry-legacy declared deps.
//
// 63 → 64: dependency names now match under full PEP 503, so keyring's
// `"jaraco.classes" = "*"` resolves to the locked `jaraco-classes`
// (`keyring → jaraco-classes`). Until then jaraco-classes looked orphaned
// and was reached only through the root fallback (`poetry → jaraco-classes`,
// which poetry does not declare), which this replaces in the CycloneDX graph.
//
// 64 → 89: spec 1537 (#1566) gives SPDX the root fallback CycloneDX always
// had. The root is the Poetry-legacy main module, whose `depends` is empty,
// so it has no edges of its own. CycloneDX attached the 25 graph-top
// packages to it; SPDX 2.3 and SPDX 3 applied the fallback only to a
// synthetic root, so they attached none and disagreed with CycloneDX on the
// subject's direct dependencies (measured at `main`: 25 / 0 / 0). All three
// now share one rule (`generate::root_edges`, research R2): 25 / 25 / 25.
//
// 89 → 100: spec 1972 (#2014). A scan with a project no longer attaches the
// graph-tops to its root, so the 25 fallback edges go; the Poetry-legacy
// main module now depends on what `[tool.poetry]` declares (dependencies,
// dev-dependencies and groups, milestone 670's deferred half): 36 edges.
// 64 + 36 = 100, and every lock entry is reached through them.
const EXPECTED_WAYBILL_EDGE_COUNT: usize = 100;

const EXPECTED_REPRESENTATIVE_EDGES: &[(&str, &str)] = &[
    // build → packaging.
    ("pkg:pypi/build", "pkg:pypi/packaging"),
    // build → tomli.
    ("pkg:pypi/build", "pkg:pypi/tomli"),
    // build → pyproject-hooks.
    ("pkg:pypi/build", "pkg:pypi/pyproject-hooks"),
];

fn fixture() -> PathBuf {
    fixture_path(FIXTURE_SUBPATH)
}

#[test]
fn fixture_present() {
    let f = fixture();
    assert!(f.join("pyproject.toml").exists(), "missing pyproject.toml at {}", f.display());
    assert!(f.join("poetry.lock").exists(), "missing poetry.lock at {}", f.display());
}

#[test]
fn transitive_edges_match_baseline() {
    let mikebom_edges = run_mikebom(&fixture());
    assert_eq!(
        mikebom_edges.len(),
        EXPECTED_WAYBILL_EDGE_COUNT,
        "waybill edge count drifted from the alpha.24 baseline."
    );
    let edge_set: std::collections::HashSet<(String, String)> = mikebom_edges
        .iter()
        .map(|e| (strip_version(&e.from).to_string(), strip_version(&e.to).to_string()))
        .collect();
    for (from_prefix, to_prefix) in EXPECTED_REPRESENTATIVE_EDGES {
        assert!(
            edge_set.contains(&(from_prefix.to_string(), to_prefix.to_string())),
            "expected representative edge missing: {from_prefix} → {to_prefix}"
        );
    }
}

#[test]
fn cross_tool_parity_check() {
    if let Some(reason) = maybe_skip(&["trivy", "syft"]) {
        eprintln!("transitive_parity_pip_poetry::cross_tool_parity_check skipped: {reason}");
        return;
    }
    let waybill = run_mikebom(&fixture());
    let trivy = run_trivy(&fixture());
    let syft = run_syft(&fixture());
    let diff = compute_edge_diff(&waybill, &trivy, &syft);
    eprintln!("\n=== pip-poetry audit (python-poetry/poetry @ 1.8.4) ===");
    eprintln!(
        "edge counts: waybill={} trivy={} syft={}",
        waybill.len(),
        trivy.len(),
        syft.len()
    );
    eprintln!("diff:\n{}", format_edge_diff(&diff));
}

fn strip_version(purl: &str) -> &str {
    match purl.rfind('@') {
        Some(i) => &purl[..i],
        None => purl,
    }
}
