//! The cataloger interface every waybill reader implements, and the helpers
//! readers share: layer 6 of Constitution Principle VI
//! (`docs/architecture/crates.md`). Nothing here may depend on a reader, the
//! scanner, the document writers or the command line.
#![deny(clippy::unwrap_used)]

pub mod catalog;
pub mod census;
pub mod dependency_hints;
pub mod entry;
pub mod exclude_path;
pub mod facts;
pub mod forge;
pub mod identifiers;
pub mod licence_coverage;
pub mod losses;
pub mod options;
pub mod os_release;
pub mod os_source_package;
pub mod project_roots;
pub mod root_path;
pub mod source_shape;
pub mod tags;
pub mod walk;
pub mod walk_registry;
