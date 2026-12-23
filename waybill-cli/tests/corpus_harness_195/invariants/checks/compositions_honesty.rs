//! I15 — CycloneDX `compositions` covers every component and never claims an
//! ecosystem's inventory complete while the document's own completeness reason
//! says members may be missing.
//!
//! Spec 1677 (#1765, #1766). Measured before the spec
//! (`specs/1677-cdx-compositions/measurements/compositions.md`): 25 of 28
//! corpus documents had components in no composition (10,899 in all, every
//! Hackage component among them), and `npm-express` marked npm `complete` over
//! 43 unresolved declarations while its reason said
//! `transitive-edges-unresolvable: npm`.
//!
//! **Identified from the document alone**, never through the producer:
//! - the root is `metadata.component`;
//! - a component's group is its PURL type; file-tier components (`type:
//!   file`) are skipped by the second kind, which is about package ecosystems;
//! - the reason codes are parsed from `waybill:graph-completeness-reason`;
//! - `transitive-edges-unresolvable` counts against `assemblies` only when a
//!   design-tier component of the ecosystem has no same-package
//!   `source`/`deployed`/`build` twin, as the producer's classifier decides
//!   it. An analyzed-tier naming (a Go binary's BuildInfo) is about edges.
//!
//! **Two kinds.** `component-in-no-composition`: a non-root component listed in
//! no record's `assemblies`. `assemblies-complete-over-unresolved`: an
//! ecosystem whose components sit in an `aggregate: complete` record's
//! `assemblies` while the reason names it through an unresolved declaration,
//! `manifest-unread` or `project-discovery-scope`, or while a closure read gap
//! (`closure-declarations-unconsulted`, `closure-contents-unread`) is reported,
//! which names every ecosystem.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::super::{CellOutcome, Violation};
use super::{cdx_doc_prop, cdx_prop};

pub const KIND_UNCOVERED: &str = "component-in-no-composition";
pub const KIND_OVERCLAIM: &str = "assemblies-complete-over-unresolved";
pub const KINDS: &[&str] = &[KIND_UNCOVERED, KIND_OVERCLAIM];

fn all_components(cdx: &serde_json::Value) -> Vec<&serde_json::Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&serde_json::Value> = cdx["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn ecosystem(purl: &str) -> Option<&str> {
    purl.strip_prefix("pkg:")?.split('/').next()
}

/// Ecosystems a reason code names as possibly missing members, and whether a
/// closure read gap names them all.
fn inventory_reasons(reason: &str) -> (BTreeMap<String, String>, bool) {
    let mut named = BTreeMap::new();
    let mut every = false;
    for part in reason.split("; ").filter(|p| !p.is_empty()) {
        let (code, detail) = part.split_once(": ").unwrap_or((part, ""));
        let list = |s: &str| s.split(", ").map(str::to_string).collect::<Vec<_>>();
        match code {
            "transitive-edges-unresolvable" => {
                for e in list(detail) {
                    named.insert(e, code.to_string());
                }
            }
            "manifest-unread" => {
                // `<count> <ecosystem[, …]> manifest(s) found but not read`
                if let Some(rest) = detail.split_once(' ').map(|(_, r)| r) {
                    if let Some(ecos) = rest.split(" manifest(s)").next() {
                        for e in list(ecos) {
                            named.insert(e, code.to_string());
                        }
                    }
                }
            }
            "project-discovery-scope" => {
                if let Some(ecos) = detail.split(" dropped from ").nth(1) {
                    for e in list(ecos) {
                        named.insert(e, code.to_string());
                    }
                }
            }
            "declarations-unread" => {
                // Spec 1981: `<n> <reader>[, <n> <reader>]`. Spec 1995
                // (#2126): the reader's ecosystem by the producer's own
                // table (a Gradle gap is `maven`, a pip gap `pypi`).
                for item in list(detail) {
                    if let Some((_, reader)) = item.split_once(' ') {
                        let eco = waybill_common::types::vocab::reader_ecosystem(reader);
                        named.insert(eco.to_string(), code.to_string());
                    }
                }
            }
            "declared-dependencies-unresolved" => {
                // Spec 1992: `<n> <ecosystem>[, <n> <ecosystem>]`.
                for item in list(detail) {
                    if let Some((_, eco)) = item.split_once(' ') {
                        named.insert(eco.to_string(), code.to_string());
                    }
                }
            }
            "closure-declarations-unconsulted" | "closure-contents-unread" => every = true,
            _ => {}
        }
    }
    (named, every)
}

pub fn check(sboms: &super::EmittedSboms) -> CellOutcome {
    let cdx = &sboms.cdx;
    let Some(records) = cdx["compositions"].as_array() else {
        return CellOutcome::NotApplicable { reason: "no compositions".to_string() };
    };
    let root = cdx["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default();
    let components: Vec<&serde_json::Value> =
        all_components(cdx).into_iter().filter(|c| c["bom-ref"].as_str() != Some(root)).collect();
    if components.is_empty() {
        return CellOutcome::NotApplicable { reason: "no component besides the root".to_string() };
    }

    let in_assemblies: BTreeMap<&str, Vec<&str>> = {
        let mut m: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for r in records {
            let agg = r["aggregate"].as_str().unwrap_or_default();
            for a in r["assemblies"].as_array().into_iter().flatten().filter_map(|v| v.as_str()) {
                m.entry(a).or_default().push(agg);
            }
        }
        m
    };

    let mut violations = Vec::new();
    let uncovered: BTreeSet<&str> = components
        .iter()
        .filter_map(|c| c["bom-ref"].as_str())
        .filter(|r| !in_assemblies.contains_key(r))
        .collect();
    if !uncovered.is_empty() {
        violations.push(Violation {
            kind: KIND_UNCOVERED,
            count: uncovered.len(),
            example: uncovered.iter().next().map(|s| s.to_string()),
        });
    }

    // `transitive-edges-unresolvable`'s design-tier cause, computed as the
    // producer's classifier computes it (graph_completeness::mod.rs).
    let tier = |c: &serde_json::Value| cdx_prop(c, "waybill:sbom-tier").map(str::to_string);
    let versionless = |p: &str| p.split('@').next().unwrap_or(p).to_string();
    let packages: Vec<(&str, String, Option<String>)> = components
        .iter()
        .filter(|c| c["type"] != "file")
        .filter_map(|c| {
            let purl = c["purl"].as_str()?;
            Some((ecosystem(purl)?, versionless(purl), tier(c)))
        })
        .collect();
    let safe: HashSet<(&str, &str)> = packages
        .iter()
        .filter(|(_, _, t)| matches!(t.as_deref(), Some("source" | "deployed" | "build")))
        .map(|(e, v, _)| (*e, v.as_str()))
        .collect();
    let design_cause: HashSet<&str> = packages
        .iter()
        .filter(|(e, v, t)| t.as_deref() == Some("design") && !safe.contains(&(*e, v.as_str())))
        .map(|(e, _, _)| *e)
        .collect();

    let (named, every) = inventory_reasons(cdx_doc_prop(cdx, "waybill:graph-completeness-reason").unwrap_or_default());
    let mut overclaimed: BTreeSet<String> = BTreeSet::new();
    for c in &components {
        if c["type"] == "file" {
            continue;
        }
        let (Some(r), Some(purl)) = (c["bom-ref"].as_str(), c["purl"].as_str()) else { continue };
        let Some(eco) = ecosystem(purl) else { continue };
        if !in_assemblies.get(r).is_some_and(|aggs| aggs.contains(&"complete")) {
            continue;
        }
        let why = match named.get(eco).map(String::as_str) {
            Some("transitive-edges-unresolvable") if design_cause.contains(eco) => Some("an unresolved declaration"),
            Some("manifest-unread") => Some("manifest-unread"),
            Some("project-discovery-scope") => Some("project-discovery-scope"),
            Some("declarations-unread") => Some("declarations-unread"),
            Some("declared-dependencies-unresolved") => Some("declared-dependencies-unresolved"),
            _ if every => Some("a closure read gap"),
            _ => None,
        };
        if let Some(why) = why {
            overclaimed.insert(format!("{eco} ({why})"));
        }
    }
    if !overclaimed.is_empty() {
        violations.push(Violation {
            kind: KIND_OVERCLAIM,
            count: overclaimed.len(),
            example: overclaimed.into_iter().next(),
        });
    }

    if violations.is_empty() {
        CellOutcome::Pass
    } else {
        CellOutcome::Fail(violations)
    }
}
