//! Spec 2025: what the Cargo reader records for `resolve::cargo_scope`, the
//! pass that derives each `pkg:cargo` component's scope. Both read these, and
//! a family crate may not depend on the scanner.

use std::collections::BTreeSet;

/// The internal annotation marking a proc-macro crate (research R4).
pub const PROC_MACRO_KEY: &str = "waybill:cargo-proc-macro";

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
