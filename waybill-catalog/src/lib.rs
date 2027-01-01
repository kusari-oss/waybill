//! The cataloger interface every waybill reader implements, and the helpers
//! readers share: layer 6 of Constitution Principle VI
//! (`docs/architecture/crates.md`). Nothing here may depend on a reader, the
//! scanner, the document writers or the command line.
#![deny(clippy::unwrap_used)]

pub mod also_detected;
pub mod archive_members;
pub mod authors;
pub mod bounded;
pub mod cargo_scope;
pub mod catalog;
pub mod census;
pub mod copyright;
pub mod counts;
pub mod declared_license;
pub mod dependency_hints;
pub mod embedded_contents;
pub mod entry;
pub mod env_guard;
pub mod exclude_path;
pub mod facts;
pub mod file_digests;
#[cfg(any(test, feature = "testing"))]
pub mod fixtures;
pub mod forge;
pub mod git_describe;
pub mod git_submodule_identity;
pub mod hasher;
pub mod host_cache_facts;
pub mod identifiers;
pub mod identity_records;
pub mod imported_by;
pub mod licence_coverage;
pub mod licence_text;
pub mod lock_scope;
pub mod losses;
pub mod macho;
pub mod name_validation;
pub mod options;
pub mod os_release;
pub mod os_source_package;
pub mod pants_resolve;
pub mod placeholder_version;
pub mod produces_binaries;
pub mod project_roots;
pub mod pypi_name;
pub mod record_owners;
pub mod registry;
pub mod root_anchors;
pub mod root_path;
pub mod sbom_path;
pub mod scope_merge;
pub mod scratch;
pub mod source_shape;
pub mod subject_slug;
pub mod submodule_dirs;
pub mod tags;
pub mod unsupported_ecosystems;
pub mod vcs_source;
pub mod version_requirement;
pub mod walk;
pub mod walk_registry;
pub mod workspace;
