//! Feature 229 US3: effective waybill version string, honoring the
//! `WAYBILL_VERSION` build-time env override.
//!
//! **Mechanism**: `waybill-version/build.rs` reads the shell env var,
//! validates SemVer shape (fail-closed on invalid), and writes the
//! effective value to `$OUT_DIR/waybill_version.rs`. This file is
//! `include!()`ed here so the const's value comes from cargo's OUT_DIR
//! machinery, which IS properly cache-invalidated by
//! `cargo:rerun-if-env-changed=WAYBILL_VERSION` (unlike `option_env!()`
//! which cargo does NOT auto-fingerprint).
//!
//! Falls back to `env!("CARGO_PKG_VERSION")` in build.rs when the env
//! var is unset — which is every developer build and every
//! tag-triggered stable release.
//!
//! Reference: feature 229 FR-005, FR-012.

// The generated file at `$OUT_DIR/waybill_version.rs` defines exactly:
//   pub const VERSION: &str = "<effective version>";
include!(concat!(env!("OUT_DIR"), "/waybill_version.rs"));

/// What golden test documents state in place of the build's version
/// (spec 1691). With it, a version bump changes no committed fixture.
pub const PLACEHOLDER: &str = "0.0.0-placeholder";

/// The switch that makes a debug build state [`PLACEHOLDER`]. It carries
/// no value: no setting makes any build state an arbitrary version.
const PLACEHOLDER_SWITCH: &str = "WAYBILL_PLACEHOLDER_VERSION";

/// The version a document produced by this run states for waybill itself.
///
/// [`VERSION`], except in a debug build run with the switch set, which
/// states [`PLACEHOLDER`]. A release build ignores the switch, so a
/// released waybill cannot be made to misstate the tool that wrote a
/// document. `--version` and user-agent strings use [`VERSION`] directly.
pub fn stated() -> &'static str {
    choose(cfg!(debug_assertions), std::env::var_os(PLACEHOLDER_SWITCH).is_some())
}

/// The gate, as a pure function so that every combination is tested on
/// every change, including the release-build one.
fn choose(debug_build: bool, switch_set: bool) -> &'static str {
    if debug_build && switch_set {
        PLACEHOLDER
    } else {
        VERSION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_debug_build_with_the_switch_states_the_placeholder() {
        assert_eq!(choose(true, true), PLACEHOLDER);
        assert_eq!(choose(true, false), VERSION);
        assert_eq!(choose(false, true), VERSION, "a release build ignores the switch");
        assert_eq!(choose(false, false), VERSION);
        assert_ne!(PLACEHOLDER, VERSION);
    }
}
