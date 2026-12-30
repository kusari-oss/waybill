//! Spec 1983 and milestone 052: the scope of a component that several
//! declarations name. The deduplicator, the pip reader's cross-project merge
//! and the Maven reader merge scopes with these, so each rule lives once.

use waybill_common::resolution::LifecycleScope;

/// The scope of one component declared twice (milestone 052, R8): production
/// wins over any non-runtime scope; `None` merges with a non-runtime scope
/// without overriding it; `Build > Development > Test`; and two `Optional`
/// declarations stay `Optional` (spec 1613). The deduplicator merges with
/// this, and so does the pip reader's cross-project merge, so a pair merged
/// early gets the scope the deduplicator would give it.
pub fn merge_lifecycle_scope(
    a: Option<LifecycleScope>,
    b: Option<LifecycleScope>,
) -> Option<LifecycleScope> {
    match (a, b) {
        (Some(LifecycleScope::Runtime), _) | (_, Some(LifecycleScope::Runtime)) => {
            Some(LifecycleScope::Runtime)
        }
        (Some(LifecycleScope::Build), _) | (_, Some(LifecycleScope::Build)) => {
            Some(LifecycleScope::Build)
        }
        (Some(LifecycleScope::Development), _) | (_, Some(LifecycleScope::Development)) => {
            Some(LifecycleScope::Development)
        }
        (Some(LifecycleScope::Test), _) | (_, Some(LifecycleScope::Test)) => {
            Some(LifecycleScope::Test)
        }
        // Spec 1613 (#1610): two Optional declarations stay Optional.
        // Without this arm they fell to `None`, which reads as
        // runtime, so a package pinned in two non-runtime files (a
        // CI and a docs requirements file) became runtime. `Optional`
        // with `None` stays `None`: an unscoped requirements file is
        // a runtime declaration, and it wins (FR-006).
        (Some(LifecycleScope::Optional), Some(LifecycleScope::Optional)) => {
            Some(LifecycleScope::Optional)
        }
        _ => None,
    }
}

/// Spec 1983 (A8, #2098): [`merge_lifecycle_scope`] for a component of
/// `ecosystem`, with one Maven difference. `<optional>` restricts
/// transitivity, not scope: the declaring module needs the dependency at run
/// time, so for a Maven coordinate optional ranks just below runtime, above
/// build, development and test. Elsewhere optional ranks below them (pip's
/// optional is a CI or docs requirements file, spec 1613). The Maven reader
/// merges its own declarations with this too, so the rank lives once.
pub fn merge_scope_for(
    ecosystem: &str,
    a: Option<LifecycleScope>,
    b: Option<LifecycleScope>,
) -> Option<LifecycleScope> {
    use LifecycleScope::{Build, Development, Optional, Test};
    match (a, b) {
        (Some(Optional), Some(Build | Development | Test)) | (Some(Build | Development | Test), Some(Optional))
            if ecosystem == "maven" =>
        {
            Some(Optional)
        }
        _ => merge_lifecycle_scope(a, b),
    }
}
