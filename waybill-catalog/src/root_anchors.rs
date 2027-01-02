//! Spec 2025: moved from `waybill-sbom/src/supplement/mod.rs`.

use crate::facts::{Across, DocumentFact};

/// Spec 1530 (#1515), research R5 — PURLs a *reader* needs anchored to the
/// chosen root whatever other edges it has: top-level git submodules, and
/// requirements declared at the scan root. Spec 1722: a document fact,
/// written by `pass:reader-root-anchors`, where it was a thread-local cell.
/// No row of its own; the emitters and graph completeness read it through
/// `supplement::root_anchors`. Separate from the supplement's cell, so either can be
/// present without the other.
pub static READER_ROOT_ANCHORS_DOC: DocumentFact<Vec<String>> =
    DocumentFact {
        id: "reader-root-anchors",
        keys: &[],
        rows: |_| Vec::new(),
        across: Across::Union(union_anchors),
        rebase: None,
    };

// `&Vec`: `Across::Union` over `Vec<String>` fixes the signature.
#[allow(clippy::ptr_arg)]
fn union_anchors(a: &Vec<String>, b: &Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = a.iter().chain(b).cloned().collect();
    out.sort();
    out.dedup();
    out
}
