//! Shared test helpers for the `graph_completeness/` submodule
//! tests. `#[cfg(test)]`-only.
//!
//! Kept in a dedicated file so `bfs.rs` and `mod.rs` don't have to
//! duplicate the ~40-line `ResolvedComponent` boilerplate.

#![cfg(test)]
#![allow(clippy::unwrap_used)]

use waybill_common::resolution::{EnrichmentProvenance, Relationship, RelationshipType, ResolvedComponent};
use serde_json::json;

use crate::generate::root_selector::{ResolvedRootSubject, RootSelectionResult};

pub(crate) use waybill_catalog::fixtures::mk_component;

pub(crate) fn mk_main_module(purl_str: &str) -> ResolvedComponent {
    let mut c = mk_component(purl_str);
    c.extra_annotations.insert(
        "waybill:component-role".to_string(),
        json!("main-module"),
    );
    c
}

pub(crate) fn mk_workspace_root(purl_str: &str) -> ResolvedComponent {
    let mut c = mk_main_module(purl_str);
    c.extra_annotations
        .insert("waybill:is-workspace-root".to_string(), json!(true));
    c
}

pub(crate) fn mk_rel(from: &str, to: &str) -> Relationship {
    Relationship {
        from: from.to_string(),
        to: to.to_string(),
        relationship_type: RelationshipType::DependsOn,
        provenance: EnrichmentProvenance {
            source: "test-support".to_string(),
            data_type: "dependency-graph".to_string(),
        },
    }
}

pub(crate) fn selection_with_main_module(idx: usize) -> RootSelectionResult {
    RootSelectionResult {
        subject: ResolvedRootSubject::MainModule(idx),
        heuristic: None,
        losers: Vec::new(),
        lost_catalogers: Vec::new(),
    }
}

/// Milestone 192 test helper — build a `RootSelectionResult` for the
/// operator-override branch. Used by tests that exercise the m192
/// per-ecosystem placeholder synthesis path.
pub(crate) fn selection_with_operator_override() -> RootSelectionResult {
    RootSelectionResult {
        subject: ResolvedRootSubject::OperatorOverride,
        heuristic: None,
        losers: Vec::new(),
        lost_catalogers: Vec::new(),
    }
}
