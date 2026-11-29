//! I12 — a bootstrap compiler's boot library carries a non-runtime marker in
//! every format.
//!
//! Spec 1671 (#1708). The complement of I9 over the boot libraries I9 leaves
//! out: a boot library whose C218 compiler is a `ghc-binary-*` release. That
//! compiler builds the project's compiler and is linked into nothing the
//! project ships, so CycloneDX's default `required` would be false of its
//! libraries. Measured before the fix: 74 such components across the five
//! closure goldens, none scoped.
//!
//! Identified by the C218 label prefix, not by the C203 value the producer
//! writes, so the row and the producer do not read one source.
//!
//! **Per format.** CycloneDX: `scope: "excluded"`. SPDX 2.3: a
//! `BUILD_TOOL_OF` from the library, and no `DEPENDS_ON` into it. SPDX 3: a
//! `usesTool` with `scope: build` to it, and no unscoped `dependsOn` into it.
//! A pass that reaches one emitter and not another is exactly what the
//! parity layer is for; this row names the boot libraries it would miss.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{CellOutcome, Violation};
use super::compiler_supplied_scope::is_bootstrap_boot_library;
use super::{cdx_carries_non_runtime_marker, cdx_components};

/// One kind, because a cell carries at most one declaration with one pinned
/// kind. The formats that read a library as runtime are in the example.
pub const KIND_RUNTIME: &str = "bootstrap-boot-library-read-as-runtime";
pub const KINDS: &[&str] = &[KIND_RUNTIME];

fn spdx23_offenders(spdx: &serde_json::Value, purls: &BTreeSet<&str>) -> BTreeSet<String> {
    let mut id_to_purl: BTreeMap<&str, &str> = BTreeMap::new();
    for p in spdx.get("packages").and_then(|v| v.as_array()).into_iter().flatten() {
        let purl = p
            .get("externalRefs")
            .and_then(|r| r.as_array())
            .into_iter()
            .flatten()
            .find(|r| r.get("referenceType").and_then(|t| t.as_str()) == Some("purl"))
            .and_then(|r| r.get("referenceLocator")?.as_str());
        if let (Some(id), Some(purl)) = (p.get("SPDXID").and_then(|v| v.as_str()), purl) {
            id_to_purl.insert(id, purl);
        }
    }
    let mut tool: BTreeSet<&str> = BTreeSet::new();
    let mut runtime_in: BTreeSet<&str> = BTreeSet::new();
    for r in spdx.get("relationships").and_then(|v| v.as_array()).into_iter().flatten() {
        let ty = r.get("relationshipType").and_then(|v| v.as_str()).unwrap_or("");
        let a = r.get("spdxElementId").and_then(|v| v.as_str()).and_then(|i| id_to_purl.get(i)).copied();
        let b = r.get("relatedSpdxElement").and_then(|v| v.as_str()).and_then(|i| id_to_purl.get(i)).copied();
        match (ty, a, b) {
            ("BUILD_TOOL_OF", Some(a), _) => {
                tool.insert(a);
            }
            ("DEPENDS_ON", _, Some(b)) => {
                runtime_in.insert(b);
            }
            _ => {}
        }
    }
    purls
        .iter()
        .filter(|p| id_to_purl.values().any(|v| v == *p))
        .filter(|p| !tool.contains(*p) || runtime_in.contains(*p))
        .map(|p| p.to_string())
        .collect()
}

fn spdx3_offenders(spdx: &serde_json::Value, purls: &BTreeSet<&str>) -> BTreeSet<String> {
    let graph = spdx.get("@graph").and_then(|g| g.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    let iri_to_purl: BTreeMap<&str, &str> = graph
        .iter()
        .filter_map(|e| Some((e.get("spdxId")?.as_str()?, e.get("software_packageUrl")?.as_str()?)))
        .collect();
    let mut tool: BTreeSet<&str> = BTreeSet::new();
    let mut runtime_in: BTreeSet<&str> = BTreeSet::new();
    for e in graph {
        let ty = e.get("relationshipType").and_then(|v| v.as_str()).unwrap_or("");
        let scope = e.get("scope").and_then(|v| v.as_str());
        for to in e.get("to").and_then(|t| t.as_array()).into_iter().flatten() {
            let Some(p) = to.as_str().and_then(|t| iri_to_purl.get(t)).copied() else { continue };
            match (ty, scope) {
                ("usesTool", Some("build")) => {
                    tool.insert(p);
                }
                ("dependsOn", None | Some("runtime")) => {
                    runtime_in.insert(p);
                }
                _ => {}
            }
        }
    }
    purls
        .iter()
        .filter(|p| iri_to_purl.values().any(|v| v == *p))
        .filter(|p| !tool.contains(*p) || runtime_in.contains(*p))
        .map(|p| p.to_string())
        .collect()
}

pub fn check(sboms: &super::EmittedSboms) -> CellOutcome {
    let bootstrap: Vec<&serde_json::Value> =
        cdx_components(&sboms.cdx).iter().filter(|c| is_bootstrap_boot_library(c)).collect();
    if bootstrap.is_empty() {
        return CellOutcome::NotApplicable {
            reason: "no bootstrap compiler's boot library in this document".to_string(),
        };
    }
    let purls: BTreeSet<&str> = bootstrap.iter().filter_map(|c| c.get("purl")?.as_str()).collect();
    let cdx: BTreeSet<String> = bootstrap
        .iter()
        .filter(|c| !cdx_carries_non_runtime_marker(c))
        .filter_map(|c| c.get("purl")?.as_str().map(str::to_string))
        .collect();
    let spdx23 = spdx23_offenders(&sboms.spdx_2_3, &purls);
    let spdx3 = spdx3_offenders(&sboms.spdx_3, &purls);

    let mut by_purl: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (format, set) in [("cdx", cdx), ("spdx23", spdx23), ("spdx3", spdx3)] {
        for p in set {
            by_purl.entry(p).or_default().push(format);
        }
    }
    let Some((first, formats)) = by_purl.iter().next() else {
        return CellOutcome::Pass;
    };
    CellOutcome::Fail(vec![Violation {
        kind: KIND_RUNTIME,
        count: by_purl.len(),
        // Sorted by PURL, so the example is stable across runs.
        example: Some(format!("{first} ({})", formats.join(", "))),
    }])
}
