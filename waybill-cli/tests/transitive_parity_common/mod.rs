//! Transitive-parity harness — milestone 083 (issue #111).
//!
//! Shared infrastructure for the per-ecosystem `transitive_parity_*`
//! regression tests: run waybill on a vendored fixture and read its
//! dependency edges from the SPDX 2.3 `DEPENDS_ON` relationships, as PURLs.
//!
//! Spec 2022: the cross-tool comparison this harness also ran was
//! observation-only (it logged a diff and could not fail), so it was
//! removed with its tool runners, diff and skip logic, and CI no longer
//! installs the comparison tools.

#![allow(dead_code)] // Per-ecosystem files use a subset of these helpers.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

// Reuse the same fake-home env helper that all other integration
// tests use (CDX/SPDX regression, holistic parity, etc.) for
// cross-test consistency on subprocess env setup.
pub use crate::common::normalize::apply_fake_home_env;

/// A directed dependency edge between two PURL-identified components.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Edge {
    pub from: String,
    pub to: String,
}

impl Edge {
    pub fn new<F: Into<String>, T: Into<String>>(from: F, to: T) -> Self {
        Self { from: from.into(), to: to.into() }
    }
}

/// Run waybill against a fixture and return the dep edges as `Edge`
/// tuples. Uses SPDX 2.3 emission as the lingua franca with the
/// other two tools.
pub fn run_mikebom(fixture_path: &Path) -> Vec<Edge> {
    let bin = env!("CARGO_BIN_EXE_waybill");
    let tmp = tempfile::tempdir().expect("tempdir");
    let out = tmp.path().join("waybill.spdx.json");
    let fake_home = tempfile::tempdir().expect("fake-home");
    let mut cmd = Command::new(bin);
    apply_fake_home_env(&mut cmd, fake_home.path());
    cmd.arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(fixture_path)
        .arg("--format")
        .arg("spdx-2.3-json")
        .arg("--output")
        .arg(&out)
        .arg("--no-deep-hash");
    let output = cmd.output().expect("waybill invokes");
    assert!(
        output.status.success(),
        "waybill failed for {}: {}",
        fixture_path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes = std::fs::read(&out).expect("read waybill output");
    let doc: serde_json::Value =
        serde_json::from_slice(&bytes).expect("parse waybill SPDX 2.3");
    extract_edges_spdx_2_3(&doc)
}

// ============================================================
// Edge extraction
// ============================================================

/// Walk an SPDX 2.3 document's `relationships[]` for `DEPENDS_ON`
/// entries, resolve SPDX-IDs to PURLs via the `packages[]` lookup,
/// and emit normalized `Edge` tuples. Drops edges where either
/// endpoint has no PURL — those aren't comparable across tools.
pub fn extract_edges_spdx_2_3(doc: &serde_json::Value) -> Vec<Edge> {
    let mut purl_by_spdxid: BTreeMap<String, String> = BTreeMap::new();
    if let Some(packages) = doc.get("packages").and_then(|v| v.as_array()) {
        for p in packages {
            let id = match p.get("SPDXID").and_then(|v| v.as_str()) {
                Some(s) => s.to_string(),
                None => continue,
            };
            let purl = p
                .get("externalRefs")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter().find_map(|r| {
                        if r.get("referenceType").and_then(|v| v.as_str()) == Some("purl") {
                            r.get("referenceLocator")
                                .and_then(|v| v.as_str())
                                .map(String::from)
                        } else {
                            None
                        }
                    })
                });
            if let Some(p) = purl {
                purl_by_spdxid.insert(id, normalize_purl(&p));
            }
        }
    }

    let mut edges: Vec<Edge> = Vec::new();
    if let Some(rels) = doc.get("relationships").and_then(|v| v.as_array()) {
        for r in rels {
            // SPDX 2.3 §11.1 has both DEPENDS_ON (forward) and
            // DEPENDENCY_OF (reverse) relationship types. Different
            // SBOM tools choose different representations for the
            // same logical edge: trivy + waybill emit DEPENDS_ON,
            // syft emits DEPENDENCY_OF. The audit normalizes both
            // to a forward-direction `Edge` so cross-tool
            // comparison sees the same set.
            let rel_type = r.get("relationshipType").and_then(|v| v.as_str());
            let (from_field, to_field) = match rel_type {
                Some("DEPENDS_ON") => ("spdxElementId", "relatedSpdxElement"),
                Some("DEPENDENCY_OF") => ("relatedSpdxElement", "spdxElementId"),
                _ => continue,
            };
            let from_id = r.get(from_field).and_then(|v| v.as_str());
            let to_id = r.get(to_field).and_then(|v| v.as_str());
            let (Some(f), Some(t)) = (from_id, to_id) else {
                continue;
            };
            let (Some(from_purl), Some(to_purl)) =
                (purl_by_spdxid.get(f), purl_by_spdxid.get(t))
            else {
                continue;
            };
            edges.push(Edge::new(from_purl.clone(), to_purl.clone()));
        }
    }
    edges.sort();
    edges.dedup();
    edges
}

// ============================================================
// PURL normalization (per VR-083-004)
// ============================================================

/// Normalize a PURL for cross-tool comparison: lowercase the package
/// type, strip qualifiers (the `?repository_url=...` suffix some
/// tools add and others omit). Sort + dedup is handled by the
/// caller.
pub fn normalize_purl(purl: &str) -> String {
    // Strip qualifiers (?...)
    let no_qualifiers = match purl.find('?') {
        Some(idx) => &purl[..idx],
        None => purl,
    };
    // Lowercase the package type (between `pkg:` and the first `/`).
    if let Some(after_pkg) = no_qualifiers.strip_prefix("pkg:") {
        if let Some(slash_idx) = after_pkg.find('/') {
            let (pkg_type, rest) = after_pkg.split_at(slash_idx);
            return format!("pkg:{}{}", pkg_type.to_lowercase(), rest);
        }
    }
    no_qualifiers.to_string()
}

// ============================================================
// Workspace path helper
// ============================================================

pub fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

pub fn fixture_path(eco_subpath: &str) -> PathBuf {
    // Milestone 090: transitive_parity fixtures moved to the
    // `waybill-test-fixtures` repo. Resolve via build.rs's
    // WAYBILL_FIXTURES_DIR rather than against workspace_root.
    PathBuf::from(env!("WAYBILL_FIXTURES_DIR"))
        .join("transitive_parity")
        .join(eco_subpath)
}

// (sanity tests for this module live in
// `waybill-cli/tests/transitive_parity_common_sanity.rs`.)
