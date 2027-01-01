//! Spec 2025: what the Cargo reader records for `resolve::cargo_scope`, the
//! pass that derives each `pkg:cargo` component's scope. Both read these, and
//! a family crate may not depend on the scanner.

use std::collections::BTreeSet;

/// The internal annotation marking a proc-macro crate (research R4).
pub const PROC_MACRO_KEY: &str = "waybill:cargo-proc-macro";

/// C61's key, and its value for a crate an applied configuration leaves out
/// (research R7). Spec 2025: moved from `waybill-cli/src/resolve/cargo_scope.rs`.
pub const BUILD_INCLUSION_DERIVATION_KEY: &str = "waybill:build-inclusion-derivation";
/// See [`BUILD_INCLUSION_DERIVATION_KEY`].
pub const DERIVATION_CARGO_CONFIGURATION: &str = "cargo-configuration";

/// Cargo's own sets for one configured crate, as package URLs (research R1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfiguredRoot {
    /// The configured crate itself.
    pub purl: String,
    /// `cargo tree -e normal,no-proc-macro`.
    pub image: BTreeSet<String>,
    /// In `-e normal`, not in the image: proc-macros and what only they use.
    pub proc_macro: BTreeSet<String>,
    /// In `-e normal,build`, not in `-e normal`.
    pub build: BTreeSet<String>,
    /// In `-e normal,build,dev`, not in `-e normal,build`.
    pub dev: BTreeSet<String>,
}
