//! I13 — a package only the bootstrap compiler built carries a non-runtime
//! marker in every format.
//!
//! Spec 1672 (#1751). A closure that builds GHC from source holds the
//! project's compiler and the bootstrap one (`ghc-binary-*`) that built it.
//! Every Haskell library depends on its compiler's `base`, so a component
//! with a dependency on some bootstrap boot library (I12's subjects) and on
//! no project-compiler boot library was compiled by the bootstrap compiler
//! alone. Nothing the project ships links it.
//!
//! Measured before the fix: `os-string@2.0.10` on nix-closure-moat and
//! -shellcheck, required in every format. Static linking had lifted
//! confirmed packages' declared edges onto both builds of `hashable`, and
//! the bootstrap build propagates `os-string`
//! (`specs/1672-bootstrap-edge-merge/measurements/os-string-builds.md`).
//!
//! A component built by both compilers has edges into both compilers' boot
//! libraries (milestone 966) and is out of scope. Identified from the
//! CycloneDX dependency graph and C218, not from the C203 value the producer
//! writes, so the row and the producer do not read one source.
//!
//! **Per format.** CycloneDX: `scope` `excluded` or `optional`. SPDX 2.3: no
//! `DEPENDS_ON` into it. SPDX 3: no `dependsOn` into it without a scope or
//! with `scope: runtime`.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{CellOutcome, Violation};
use super::{cdx_carries_non_runtime_marker, cdx_components, cdx_prop};

pub const KIND_RUNTIME: &str = "bootstrap-only-build-read-as-runtime";
pub const KINDS: &[&str] = &[KIND_RUNTIME];

const C218: &str = "waybill:boot-library-compiler";

/// The components only a bootstrap compiler built, by PURL.
pub fn bootstrap_only(cdx: &serde_json::Value) -> BTreeSet<String> {
    let components = cdx_components(cdx);
    let compiler: BTreeMap<&str, &str> = components
        .iter()
        .filter_map(|c| Some((c.get("purl")?.as_str()?, cdx_prop(c, C218)?)))
        .collect();
    let haskell: BTreeSet<&str> = components
        .iter()
        .filter(|c| cdx_prop(c, C218).is_none())
        .filter_map(|c| c.get("purl")?.as_str())
        .filter(|p| p.starts_with("pkg:hackage/"))
        .collect();
    let mut out = BTreeSet::new();
    for d in cdx.get("dependencies").and_then(|v| v.as_array()).into_iter().flatten() {
        let Some(from) = d.get("ref").and_then(|v| v.as_str()).filter(|r| haskell.contains(r)) else {
            continue;
        };
        let (mut boot, mut project) = (false, false);
        for t in d.get("dependsOn").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|t| t.as_str()) {
            match compiler.get(t) {
                Some(l) if l.starts_with("ghc-binary-") => boot = true,
                Some(_) => project = true,
                None => {}
            }
        }
        if boot && !project {
            out.insert(from.to_string());
        }
    }
    out
}

fn spdx23_runtime_into(spdx: &serde_json::Value) -> BTreeSet<String> {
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
    spdx.get("relationships")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter(|r| r.get("relationshipType").and_then(|v| v.as_str()) == Some("DEPENDS_ON"))
        .filter_map(|r| id_to_purl.get(r.get("relatedSpdxElement")?.as_str()?))
        .map(|p| p.to_string())
        .collect()
}

fn spdx3_runtime_into(spdx: &serde_json::Value) -> BTreeSet<String> {
    let graph = spdx.get("@graph").and_then(|g| g.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    let iri_to_purl: BTreeMap<&str, &str> = graph
        .iter()
        .filter_map(|e| Some((e.get("spdxId")?.as_str()?, e.get("software_packageUrl")?.as_str()?)))
        .collect();
    let mut out = BTreeSet::new();
    for e in graph {
        if e.get("relationshipType").and_then(|v| v.as_str()) != Some("dependsOn") {
            continue;
        }
        if !matches!(e.get("scope").and_then(|v| v.as_str()), None | Some("runtime")) {
            continue;
        }
        for to in e.get("to").and_then(|t| t.as_array()).into_iter().flatten() {
            if let Some(p) = to.as_str().and_then(|t| iri_to_purl.get(t)) {
                out.insert(p.to_string());
            }
        }
    }
    out
}

pub fn check(sboms: &super::EmittedSboms) -> CellOutcome {
    let subjects = bootstrap_only(&sboms.cdx);
    if subjects.is_empty() {
        return CellOutcome::NotApplicable {
            reason: "no component that only a bootstrap compiler built".to_string(),
        };
    }
    let cdx: BTreeSet<String> = cdx_components(&sboms.cdx)
        .iter()
        .filter(|c| c.get("purl").and_then(|p| p.as_str()).is_some_and(|p| subjects.contains(p)))
        .filter(|c| !cdx_carries_non_runtime_marker(c))
        .filter_map(|c| c.get("purl")?.as_str().map(str::to_string))
        .collect();
    let spdx23: BTreeSet<String> = spdx23_runtime_into(&sboms.spdx_2_3).intersection(&subjects).cloned().collect();
    let spdx3: BTreeSet<String> = spdx3_runtime_into(&sboms.spdx_3).intersection(&subjects).cloned().collect();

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
