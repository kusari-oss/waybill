//! waybill's scanner (spec 2025, Constitution Principle VI, layer 4).
//! It is filled a step at a time, each step measured. So far it holds the
//! binary tier (`binary`), the archives' types, detection and extraction
//! (`archive`), the installed-library reader (`installed_lib`), TheRock's
//! submodule join (`therock`), the test-scope rules (`test_scope`), the
//! file tier (`file_tier`), CPE synthesis (`cpe`, `cpe_table`) and the
//! conversion of a scanned entry into a component (`entry_component`),
//! which name each other, resolution (`resolve`, with `ci_scope`) and, with
//! the `oci-registry` feature, the OCI registry image pull (`oci_pull`).
//! `waybill-cli` re-exports each at its old path.

#![deny(clippy::unwrap_used)]

pub mod archive;
pub mod binary;
pub mod ci_scope;
pub mod cpe;
pub mod cpe_table;
pub mod entry_component;
pub mod file_tier;
pub mod installed_lib;
#[cfg(feature = "oci-registry")]
pub mod oci_pull;
pub mod resolve;
pub mod test_scope;
pub mod therock;
