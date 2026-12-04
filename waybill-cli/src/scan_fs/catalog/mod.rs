//! Catalogers: one interface for everything that contributes components to
//! a scan (spec 1689, #1483 slice 1).
//!
//! Contract: `specs/1689-cataloger-trait/contracts/cataloger.md`. In short:
//!
//! - A [`Cataloger`] has a stable identifier, a shared-walker registration,
//!   and one `finalize` step that returns a [`CatalogOutput`].
//! - The dispatcher ([`dispatch`]) registers every cataloger, runs one walk,
//!   calls `finalize` in list order, stamps each output with its
//!   cataloger's identifier, and on an error logs one warning, keeps
//!   nothing from that cataloger and continues.
//! - A cataloger names only the kinds of result it produces. The output's
//!   fields are private to this module, so adding a kind later touches no
//!   existing cataloger (FR-008a).
//!
//! Not carried yet, by decision: document-scope facts (#1834) and
//! diagnostics (#1483 slice 2). Until a cataloger error is recorded in the
//! emitted document, no built-in cataloger may return one (FR-010c).
//!
//! This is an internal interface with no stability promise.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use waybill_common::resolution::{Relationship, ResolvedComponent};

use super::package_db::exclude_path::ExclusionSet;
use super::package_db::PackageDbEntry;
use super::walk_registry::{ReaderId, ReaderRegistration};

pub(crate) mod builtin;
pub(crate) mod context;
pub(crate) mod dispatch;
pub(crate) mod facts;
#[cfg(test)]
pub(crate) mod testing;

/// A cataloger's identifier. The shared walker's reader identifier, so
/// there is one identifier space and `ReaderRegistryBuilder::build`
/// already rejects a duplicate.
pub(crate) type CatalogerId = ReaderId;

/// The scan-wide inputs a cataloger may read. Built once per scan.
#[derive(Clone, Copy)]
pub struct CatalogContext<'a> {
    pub root: &'a Path,
    pub include_dev: bool,
    pub include_legacy_rpmdb: bool,
    pub scan_mode: crate::scan_fs::ScanMode,
    pub include_declared_deps: bool,
    pub scan_target_name: Option<&'a str>,
    pub exclude_set: &'a ExclusionSet,
    pub no_binary_scan: Option<crate::cli::scan_cmd::BinaryScanMode>,
    /// Spec 1690: the gradle reader's options.
    pub gradle: &'a crate::scan_fs::package_db::gradle::GradleOptions,
    /// Spec 1690: `--offline`.
    pub offline: bool,
}

/// Paths a cataloger claims as owned by what it found, so later tiers do
/// not report them again.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct PathClaims {
    pub(crate) paths: HashSet<PathBuf>,
    #[cfg(unix)]
    pub(crate) inodes: HashSet<(u64, u64)>,
}

impl PathClaims {
    fn extend(&mut self, other: PathClaims) {
        self.paths.extend(other.paths);
        #[cfg(unix)]
        self.inodes.extend(other.inodes);
    }
}

/// Everything one cataloger found. A cataloger builds it from the kinds it
/// produces; every other kind is empty.
#[derive(Default)]
pub(crate) struct CatalogOutput {
    entries: Vec<PackageDbEntry>,
    components: Vec<ResolvedComponent>,
    relationships: Vec<Relationship>,
    claims: PathClaims,
    /// Spec 1690: document-scope facts.
    facts: Vec<facts::Fact>,
    /// FR-008a's control: test builds carry one more kind than release
    /// builds, and every cataloger compiles against both unchanged.
    #[cfg(test)]
    test_only_kind: Vec<()>,
}

impl CatalogOutput {
    /// Package entries, with dependencies as names to be resolved later.
    pub(crate) fn from_entries(entries: Vec<PackageDbEntry>) -> Self {
        Self { entries, ..Self::default() }
    }

    /// Resolved components and the relationships among them, for a
    /// producer that builds them directly.
    #[allow(dead_code)] // produced by test catalogers until #1483 slice 3
    pub(crate) fn with_components(
        mut self,
        components: Vec<ResolvedComponent>,
        relationships: Vec<Relationship>,
    ) -> Self {
        self.components = components;
        self.relationships = relationships;
        self
    }

    /// A fact about the whole scan (spec 1690). One value per declaration.
    pub(crate) fn with_fact<T: Send + 'static>(
        mut self,
        decl: &'static facts::FactDecl<T>,
        value: T,
    ) -> Self {
        debug_assert!(
            self.facts.iter().all(|f| f.id != decl.id),
            "fact {} returned twice by one cataloger",
            decl.id
        );
        self.facts.retain(|f| f.id != decl.id);
        self.facts.push(facts::Fact::new(decl, value));
        self
    }

    /// Paths this cataloger's findings own.
    #[allow(dead_code)] // produced by test catalogers until #1483 slice 3
    pub(crate) fn with_claims(mut self, claims: PathClaims) -> Self {
        self.claims = claims;
        self
    }
}

/// Why a cataloger could not finish. The dispatcher adds which cataloger.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub(crate) struct CatalogError {
    message: String,
    #[source]
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl CatalogError {
    /// In this feature only test catalogers call this (FR-010c); the
    /// reachability test fails if a reader module does.
    #[allow(dead_code)]
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), source: None }
    }
}

/// A contributor of components to a scan.
pub(crate) trait Cataloger: Send + Sync {
    /// Constant, and unique among registered catalogers.
    fn id(&self) -> CatalogerId;

    /// The shared-walker registration: patterns, callbacks, state. Called
    /// once per scan, before the walk.
    fn registration(&self, ctx: &CatalogContext<'_>) -> anyhow::Result<ReaderRegistration>;

    /// Called once per scan, after the walk, with the registration
    /// `registration` returned (the walker left this cataloger's state in
    /// it).
    fn finalize(
        &self,
        ctx: &CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<CatalogOutput, CatalogError>;
}
