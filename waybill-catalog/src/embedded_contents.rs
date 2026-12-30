//! What the binary tier's embedded-contents reader
//! (`waybill-cli/src/scan_fs/binary/embedded.rs`, milestone 1378) finds under
//! one path: the modules compiled into its binaries, and what each binary says
//! it is. The types are here so the Nix closure tier, which asks it of each
//! closure member's output, can take the reader as an argument.

use std::path::PathBuf;

use crate::entry::PackageDbEntry;

/// Which ecosystem a binary's self-description belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SelfEcosystem {
    Golang,
    Cargo,
}

/// What a binary says about its own module or crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfDescription {
    pub ecosystem: SelfEcosystem,
    /// Go module path or crate name.
    pub name: String,
    /// `None` when the binary does not know: Go writes `(devel)` for a build
    /// outside version control, which is every nixpkgs build.
    pub version: Option<String>,
    pub binary: PathBuf,
}

/// What the two readers found under one path.
#[derive(Debug, Default)]
pub struct EmbeddedContents {
    /// Go dependency and `stdlib` entries and non-root crates, as the
    /// standalone readers build them, deduplicated by PURL across binaries.
    pub modules: Vec<PackageDbEntry>,
    pub self_descriptions: Vec<SelfDescription>,
    pub binaries_examined: usize,
    /// A discovered binary could not be read. Distinct from "read and found
    /// nothing", which is the ordinary case and not a failure.
    pub failed: bool,
}
