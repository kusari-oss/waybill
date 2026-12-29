//! The cataloger interface every waybill reader implements, and the helpers
//! readers share: layer 6 of Constitution Principle VI
//! (`docs/architecture/crates.md`). Nothing here may depend on a reader, the
//! scanner, the document writers or the command line.
#![deny(clippy::unwrap_used)]

pub mod exclude_path;
pub mod tags;
pub mod walk;
