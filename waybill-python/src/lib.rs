//! waybill's readers for the Python family (Constitution Principle VI, layer 5).
//!
//! `pip` reads Python's own manifests and lockfiles. The Pants modules read
//! Pants' build files and lockfiles for each backend; they are here, not in a
//! crate of their own, because Pants' Python lockfiles are read with pip's
//! uv.lock parser and extras, and `pants_jvm` and `pants_shell` build on
//! `pants`.

#![deny(clippy::unwrap_used)]

pub mod pants;
pub mod pants_common;
pub mod pants_go;
pub mod pants_jvm;
pub mod pants_shell;
pub mod pip;
