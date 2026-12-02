//! I16 — every library of a bootstrap compiler's set is in a closure
//! document.
//!
//! Spec 1679 (#1759). A closure that builds GHC from source holds the
//! bootstrap `ghc-binary-*` that built the project's compiler. It builds the
//! project GHC, hadrian and about twenty Hackage packages, and its `Cabal`
//! runs their `configure`; before the spec, 56 of its libraries were not
//! components on the five closure goldens, its `Cabal` among them on four
//! (`specs/1679-bootstrap-boot-set/research.md`, R1 and R4).
//!
//! **Identified independently of the producer.** The bootstrap compilers are
//! C219's `compilers` keys with the `ghc-binary-` prefix, `in-table`, other
//! than C219's `project`, on a closure document (C219 has no `source`). The
//! set comes from the two committed tables, read as files through I14's
//! `table_set`. A library is present when any component holds its purl,
//! whatever its C218 label: one version is one component (spec 1655 R1).
//!
//! **One kind**, `bootstrap-boot-set-incomplete`. That the libraries read as
//! build-only in every format is I12's assertion, over every
//! bootstrap-labelled component, and is not repeated here.

use std::collections::BTreeSet;

use super::super::{CellOutcome, Violation};
use super::whole_boot_set::table_set;
use super::{cdx_components, cdx_doc_prop};

pub const KIND_INCOMPLETE: &str = "bootstrap-boot-set-incomplete";
pub const KINDS: &[&str] = &[KIND_INCOMPLETE];

const C219: &str = "waybill:ghc-boot-libraries";

pub fn check(sboms: &super::EmittedSboms) -> CellOutcome {
    let na = |reason: &str| CellOutcome::NotApplicable { reason: reason.to_string() };
    let Some(c219) = cdx_doc_prop(&sboms.cdx, C219).and_then(|v| serde_json::from_str::<serde_json::Value>(v).ok())
    else {
        return na("no C219 compiler record");
    };
    if c219.get("source").is_some() {
        return na("not a closure document (C219 names a non-closure source)");
    }
    let project = c219.get("project").and_then(|v| v.as_str());
    let system = c219.get("system").and_then(|v| v.as_str()).unwrap_or("");
    let bootstrap: Vec<&str> = c219
        .get("compilers")
        .and_then(|v| v.as_object())
        .into_iter()
        .flatten()
        .filter(|(label, state)| {
            label.starts_with("ghc-binary-") && Some(label.as_str()) != project && state.as_str() == Some("in-table")
        })
        .map(|(label, _)| label.as_str())
        .collect();
    if bootstrap.is_empty() {
        return na("C219 names no bootstrap compiler in the boot-library table");
    }
    let held: BTreeSet<&str> = cdx_components(&sboms.cdx)
        .iter()
        .filter_map(|c| c.get("purl")?.as_str())
        .map(|p| p.split('?').next().unwrap_or(p))
        .collect();
    let mut missing: Vec<String> = Vec::new();
    for label in bootstrap {
        let release = &label["ghc-binary-".len()..];
        missing.extend(
            table_set(release, system).into_iter().filter(|p| !held.contains(p.as_str())).map(|p| format!("{p} ({label})")),
        );
    }
    match missing.first() {
        None => CellOutcome::Pass,
        Some(first) => {
            CellOutcome::Fail(vec![Violation { kind: KIND_INCOMPLETE, count: missing.len(), example: Some(first.clone()) }])
        }
    }
}
