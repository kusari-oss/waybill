//! I14 — when the project compiler's output ships, its whole boot-library set
//! is in the document, and what was added for it reads as installed.
//!
//! Spec 1674 (#1709). Measured on the three library closure targets, the
//! project GHC's output is in the runtime closure, so every library it ships
//! is installed whether or not anything links it. Before the spec, 6 to 8 of
//! them per target were not components (`specs/1674-whole-boot-set/
//! measurements/whole-set.md`).
//!
//! **Identified independently of the producer.** The project compiler comes
//! from C219's `project`; its closure member is the component carrying a C182
//! closure role at `pkg:generic/<name>@<version>`, the coordinate the closure
//! tier emits for it; the set comes from the two committed tables, read here
//! as files. The producer joins the member by store path and reads the
//! tables through the binary's parser. C203 is read only to find what the
//! producer says it added, never to decide what should be there.
//!
//! **Two kinds.** `whole-boot-set-incomplete`: the member ships and a library
//! of the set is not a component carrying the project compiler's C218 label.
//! `compiler-output-present-misplaced`: a component carries C203
//! `compiler-output-present` while the member does not ship, under another
//! label, or with a non-runtime marker in any format. CycloneDX 1.6 scopes an
//! installed component `required`, so any marker is false of it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::super::{CellOutcome, Violation};
use super::{cdx_carries_non_runtime_marker, cdx_components, cdx_doc_prop, cdx_prop};

pub const KIND_INCOMPLETE: &str = "whole-boot-set-incomplete";
pub const KIND_MISPLACED: &str = "compiler-output-present-misplaced";
pub const KINDS: &[&str] = &[KIND_INCOMPLETE, KIND_MISPLACED];

const C182: &str = "waybill:closure-role";
const C203: &str = "waybill:scope-classification-source";
const C218: &str = "waybill:boot-library-compiler";
const C219: &str = "waybill:ghc-boot-libraries";
const PRESENT: &str = "compiler-output-present";

fn table_rows(file: &str) -> Vec<Vec<String>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/scan_fs/package_db/nix/haskell_packages").join(file);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("ghc\t") && !l.is_empty())
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect()
}

/// `release`'s whole set as PURLs: every library with a dependency-table
/// row, at the version the version table gives for `system`. A library with
/// no version for the system is left out, as the producer leaves it out.
pub fn table_set(release: &str, system: &str) -> BTreeSet<String> {
    let windows = system.contains("windows");
    let versions: BTreeMap<String, String> = table_rows("ghc_boot_libraries.tsv")
        .into_iter()
        .filter(|r| r.len() >= 5 && r[0] == release && (r[4] == "all" || (windows && r[4] == "windows")))
        .map(|r| (r[1].clone(), r[2].clone()))
        .collect();
    table_rows("ghc_boot_dependencies.tsv")
        .into_iter()
        .filter(|r| r.len() >= 2 && r[0] == release)
        .filter_map(|r| versions.get(&r[1]).map(|v| format!("pkg:hackage/{}@{v}", r[1])))
        .collect()
}

fn spdx23_marked(spdx: &serde_json::Value, purls: &BTreeSet<&str>) -> BTreeSet<String> {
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
    let mut out = BTreeSet::new();
    for r in spdx.get("relationships").and_then(|v| v.as_array()).into_iter().flatten() {
        let ty = r.get("relationshipType").and_then(|v| v.as_str()).unwrap_or("");
        if !["BUILD_", "DEV_", "TEST_", "OPTIONAL_"].iter().any(|p| ty.starts_with(p)) {
            continue;
        }
        for end in ["spdxElementId", "relatedSpdxElement"] {
            if let Some(p) = r.get(end).and_then(|v| v.as_str()).and_then(|i| id_to_purl.get(i)) {
                if purls.contains(p) {
                    out.insert(p.to_string());
                }
            }
        }
    }
    out
}

fn spdx3_marked(spdx: &serde_json::Value, purls: &BTreeSet<&str>) -> BTreeSet<String> {
    let graph = spdx.get("@graph").and_then(|g| g.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    let iri_to_purl: BTreeMap<&str, &str> = graph
        .iter()
        .filter_map(|e| Some((e.get("spdxId")?.as_str()?, e.get("software_packageUrl")?.as_str()?)))
        .collect();
    let mut out = BTreeSet::new();
    for e in graph {
        let ty = e.get("relationshipType").and_then(|v| v.as_str()).unwrap_or("");
        let scope = e.get("scope").and_then(|v| v.as_str());
        if ty != "usesTool" && scope.is_none_or(|s| s == "runtime") {
            continue;
        }
        for to in e.get("to").and_then(|t| t.as_array()).into_iter().flatten() {
            if let Some(p) = to.as_str().and_then(|t| iri_to_purl.get(t)) {
                if purls.contains(p) {
                    out.insert(p.to_string());
                }
            }
        }
    }
    out
}

pub fn check(sboms: &super::EmittedSboms) -> CellOutcome {
    let na = |reason: &str| CellOutcome::NotApplicable { reason: reason.to_string() };
    let Some(c219) = cdx_doc_prop(&sboms.cdx, C219).and_then(|v| serde_json::from_str::<serde_json::Value>(v).ok())
    else {
        return na("no C219 compiler record");
    };
    let Some(label) = c219.get("project").and_then(|v| v.as_str()) else {
        return na("C219 names no project compiler");
    };
    if c219.pointer(&format!("/compilers/{label}")).and_then(|v| v.as_str()) != Some("in-table") {
        return na("the project compiler is not in the boot-library table");
    }
    let Some((name, release)) = label.rsplit_once('-') else {
        return na("the project compiler's label has no version");
    };
    let system = c219.get("system").and_then(|v| v.as_str()).unwrap_or("");
    let components = cdx_components(&sboms.cdx);
    let member_purl = format!("pkg:generic/{name}@{release}");
    let Some(member) = components
        .iter()
        .find(|c| c.get("purl").and_then(|p| p.as_str()) == Some(member_purl.as_str()) && cdx_prop(c, C182).is_some())
    else {
        return na("the project compiler is not a closure member");
    };
    let ships = !cdx_carries_non_runtime_marker(member);

    let mut violations = Vec::new();
    if ships {
        let held: BTreeSet<&str> = components
            .iter()
            .filter(|c| cdx_prop(c, C218) == Some(label))
            .filter_map(|c| c.get("purl")?.as_str())
            .collect();
        let missing: Vec<String> = table_set(release, system).into_iter().filter(|p| !held.contains(p.as_str())).collect();
        if let Some(first) = missing.first() {
            violations.push(Violation { kind: KIND_INCOMPLETE, count: missing.len(), example: Some(first.clone()) });
        }
    }

    let added: Vec<&serde_json::Value> = components.iter().filter(|c| cdx_prop(c, C203) == Some(PRESENT)).collect();
    let purls: BTreeSet<&str> = added.iter().filter_map(|c| c.get("purl")?.as_str()).collect();
    let mut misplaced: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for c in &added {
        let Some(p) = c.get("purl").and_then(|v| v.as_str()) else { continue };
        if !ships {
            misplaced.entry(p.to_string()).or_default().push("compiler-not-shipped");
        }
        if cdx_prop(c, C218) != Some(label) {
            misplaced.entry(p.to_string()).or_default().push("label");
        }
        if cdx_carries_non_runtime_marker(c) {
            misplaced.entry(p.to_string()).or_default().push("cdx");
        }
    }
    for (format, set) in [("spdx23", spdx23_marked(&sboms.spdx_2_3, &purls)), ("spdx3", spdx3_marked(&sboms.spdx_3, &purls))] {
        for p in set {
            misplaced.entry(p).or_default().push(format);
        }
    }
    if let Some((first, why)) = misplaced.iter().next() {
        violations.push(Violation {
            kind: KIND_MISPLACED,
            count: misplaced.len(),
            example: Some(format!("{first} ({})", why.join(", "))),
        });
    }
    if violations.is_empty() {
        CellOutcome::Pass
    } else {
        CellOutcome::Fail(violations)
    }
}
