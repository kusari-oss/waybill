//! Catalogers: one interface for everything that contributes components to
//! a scan (spec 1689, #1483 slice 1).
//!
//! Contract: `specs/1689-cataloger-trait/contracts/cataloger.md`. In short:
//!
//! - A [`Cataloger`] has a stable identifier, a shared-walker registration,
//!   and one `finalize` step that returns a [`CatalogOutput`].
//! - The dispatcher ([`dispatch`]) registers every cataloger, runs one walk,
//!   calls `finalize` in list order, stamps each output with its
//!   cataloger's identifier. A recoverable error costs the cataloger its
//!   whole output, is logged once and is recorded in the document; a fatal
//!   one ends the scan (spec 1692,
//!   `specs/1692-cataloger-errors/contracts/errors.md`).
//! - A cataloger names only the kinds of result it produces. The output's
//!   fields are private to this module, so adding a kind later touches no
//!   existing cataloger (FR-008a).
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
/// Spec 1957: one cataloger's output as a serialised document.
pub(crate) mod document;
pub(crate) mod facts;
pub(crate) mod import;
pub(crate) mod failures;
pub(crate) mod inputs;
pub(crate) use waybill_catalog::losses;
pub(crate) mod passes;
pub(crate) mod plugin;
pub(crate) mod selection;
#[cfg(test)]
mod tag_consistency;
pub(crate) use waybill_catalog::tags;

pub(crate) use tags::Tag;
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
    pub scan_mode: crate::scan_fs::ScanMode,
    pub include_declared_deps: bool,
    pub scan_target_name: Option<&'a str>,
    pub exclude_set: &'a ExclusionSet,
    /// Spec 1718: the scan's flags. `kept_out_by` is the one definition of
    /// the catalogers a flag keeps out (FR-001).
    pub(crate) flags: selection::FlagState,
    /// Spec 1690: the gradle reader's options.
    pub gradle: &'a crate::scan_fs::package_db::gradle::GradleOptions,
    /// Spec 1690: `--offline`.
    pub offline: bool,
    /// Spec 1693: `--include-vendored` (the CMake reader).
    pub include_vendored: bool,
    /// Spec 1693: what this cataloger declared it reads from others. Empty
    /// outside `finalize`.
    pub inputs: &'a inputs::Inputs<'a>,
    /// Spec 1694: the `.rpm` file reader's configuration (`--max-rpm-bytes`,
    /// `--rpm-distro`).
    pub rpm: &'a super::package_db::rpm_file::RpmReaderConfig,
    /// Spec 1694: the Go reader's options that flags set.
    pub go: &'a super::package_db::golang::GoOptions,
    /// Spec 1697: the Helm reader's options (`--helm-render`, the render
    /// timeout).
    pub helm: &'a super::package_db::helm::HelmOptions,
    /// Spec 1976: the operator's per-crate cargo build configurations.
    pub cargo: &'a super::package_db::cargo::configured::CargoOptions,
    /// Spec 1694: the scanned tree's distribution version. Callers pass
    /// `None`; `read_all` reads it from the tree's `os-release` and runs
    /// the catalogers with a copy of the context that holds it.
    pub distro_version: Option<&'a str>,
    /// Spec 1696: the scanned tree's `os-release` `ID`, lowercased; `None`
    /// when missing or empty. Set as `distro_version` is. Each OS-package
    /// reader applies its own default.
    pub os_id: Option<&'a str>,
    /// Spec 1696: the claims of every cataloger that finalized before
    /// this one. Empty unless the cataloger declares
    /// [`Cataloger::reads_claims`], and outside `finalize`.
    pub claims: &'a PathClaims,
    /// Spec 1699: of those, the claims of installed operating-system
    /// packages (a subset of `claims`). Empty when `claims` is.
    pub os_claims: &'a PathClaims,
    /// Spec 1960 (clarification 5): of those, the claims of imported
    /// documents and plugins (a subset of `claims`). A reader of claims
    /// does not report a file in it. Empty when `claims` is.
    pub imported_claims: &'a PathClaims,
    /// Spec 1699: `--include-test-binaries` (the binary tier's skip of
    /// binaries under test-input directories).
    pub include_test_binaries: bool,
    /// Spec 1700: the file tier's options (`--file-inventory` and its
    /// companions), validated once before the scan.
    pub file_tier: &'a crate::scan_fs::file_tier::FileTierOptions,
    /// Spec 1700: what the scan holds when a [`Phase::Resolved`] cataloger
    /// runs. Empty in the tree phase.
    pub resolved: &'a ResolvedSet<'a>,
    /// Spec 1701: the Nix closure read's options.
    pub nix_closure: &'a crate::scan_fs::package_db::nix::closure::ClosureOptions,
    /// Spec 1703: catalogers of the default set the operator chose not to
    /// run (`--catalogers`). Not registered, and recorded as `deselected`;
    /// their consumers as `input-deselected`.
    pub deselected: &'a std::collections::BTreeSet<CatalogerId>,
    /// Spec 1957: where a scan asked to dump collects each cataloger's
    /// document. `None` unless `--dump-catalogers` was given, and always for
    /// an archive member's scan.
    pub dump: Option<&'a document::DumpSink>,
    /// Spec 1962: the identity catalog in use: the curated libraries the
    /// binary tier identifies.
    pub identity: &'static crate::scan_fs::binary::identity::IdentityCatalog,
}

/// Spec 1703: no cataloger deselected. Every context built outside a scan.
pub(crate) static NONE_DESELECTED: std::collections::BTreeSet<CatalogerId> = std::collections::BTreeSet::new();

/// Spec 1703: a cataloger's ecosystem tags: what a deselection of it leaves
/// out of the document (`measurements/emissions.md`).
pub(crate) fn ecosystem_tags(cataloger: &dyn Cataloger) -> Vec<&'static str> {
    cataloger.tags().iter().filter_map(|t| if let Tag::Ecosystem(e) = t { Some(*e) } else { None }).collect()
}

impl<'a> CatalogContext<'a> {
    /// The context of a resolved-phase run (spec 1700). Only the four
    /// values a resolved-phase cataloger reads are taken; every
    /// tree-phase field holds its default, which no resolved-phase
    /// cataloger reads.
    pub(crate) fn for_resolved_phase(
        root: &'a Path,
        exclude_set: &'a ExclusionSet,
        file_tier: &'a crate::scan_fs::file_tier::FileTierOptions,
        resolved: &'a ResolvedSet<'a>,
    ) -> Self {
        CatalogContext {
            root,
            include_dev: false,
            scan_mode: crate::scan_fs::ScanMode::Path,
            include_declared_deps: false,
            scan_target_name: None,
            exclude_set,
            flags: selection::FlagState::DEFAULT,
            gradle: &crate::scan_fs::package_db::gradle::OPTIONS_OFF,
            offline: false,
            include_vendored: false,
            inputs: &inputs::Inputs::NONE,
            rpm: &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT,
            go: &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF,
            helm: &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF,
            cargo: &crate::scan_fs::package_db::cargo::configured::CARGO_OPTIONS_OFF,
            distro_version: None,
            os_id: None,
            claims: PathClaims::none(),
            os_claims: PathClaims::none(),
            imported_claims: PathClaims::none(),
            include_test_binaries: false,
            file_tier,
            resolved,
            nix_closure: crate::scan_fs::package_db::nix::closure::closure_options_off(),
            deselected: &NONE_DESELECTED,
            dump: None,
            identity: crate::scan_fs::binary::identity::embedded(),
        }
    }
}

/// When a cataloger is finalized (spec 1700).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// After the shared walk, inside the scan's outer function, with the
    /// other package readers. Every cataloger before spec 1700.
    Tree,
    /// After the components it depends on exist, with them in
    /// [`CatalogContext::resolved`]: after the scan command's passes, and
    /// after each opened archive's scan. Its output holds components and
    /// facts only, and no main module.
    Resolved,
}

/// What the scan holds at a resolved-phase run (spec 1700).
pub struct ResolvedSet<'a> {
    /// The components in hand.
    pub components: &'a [ResolvedComponent],
    /// Paths accounted for without a component: the binaries the binary
    /// tier skipped as test inputs (C223).
    pub accounted: &'a [PathBuf],
}

impl ResolvedSet<'static> {
    /// Nothing: the tree phase.
    pub const EMPTY: ResolvedSet<'static> = ResolvedSet { components: &[], accounted: &[] };
}

/// Paths a cataloger claims as owned by what it found, so later tiers do
/// not report them again.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PathClaims {
    pub(crate) paths: HashSet<PathBuf>,
    #[cfg(unix)]
    pub(crate) inodes: HashSet<(u64, u64)>,
}

impl PathClaims {
    /// No claims: a context built outside the dispatcher.
    pub fn none() -> &'static PathClaims {
        static NONE: std::sync::LazyLock<PathClaims> = std::sync::LazyLock::new(PathClaims::default);
        &NONE
    }

    pub(crate) fn is_empty(&self) -> bool {
        #[cfg(unix)]
        let no_inodes = self.inodes.is_empty();
        #[cfg(not(unix))]
        let no_inodes = true;
        self.paths.is_empty() && no_inodes
    }

    /// Whether `path` is claimed, as given, resolved, or (on Unix) by
    /// inode. False at once for an empty set, so a scan without the claims
    /// does no extra work (spec 1960).
    pub(crate) fn holds(&self, path: &Path) -> bool {
        !self.is_empty()
            && crate::scan_fs::binary::is_path_claimed(
                path,
                &self.paths,
                #[cfg(unix)]
                &self.inodes,
            )
    }

    fn extend_from(&mut self, other: &PathClaims) {
        self.paths.extend(other.paths.iter().cloned());
        #[cfg(unix)]
        self.inodes.extend(other.inodes.iter().copied());
    }

    fn extend(&mut self, other: PathClaims) {
        self.paths.extend(other.paths);
        #[cfg(unix)]
        self.inodes.extend(other.inodes);
    }
}

/// What kind of path claims a cataloger returns (spec 1696,
/// `specs/1696-os-readers-claimed-paths/contracts/claims.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClaimKind {
    /// It claims nothing.
    None,
    /// Files an installed operating-system package owns. They reach both
    /// claim sets.
    Os,
    /// Any other claim. It reaches the shared set only.
    Other,
    /// Spec 1960: an imported document's or plugin's claims. They reach
    /// the shared set and the imported set, whose files no reader of
    /// claims reports (clarification 5).
    Imported,
}

/// The claim sets a scan ends with: what OS packages own, what imports
/// claim (spec 1960), and every claim. The first two are subsets of the
/// last. Spec 2021: beside them, who owns which files, which suppresses
/// nothing.
#[derive(Debug, Default)]
pub(crate) struct ClaimUnions {
    pub(crate) os: PathClaims,
    pub(crate) imported: PathClaims,
    pub(crate) all: PathClaims,
    pub(crate) ownership: Ownership,
}

/// Spec 2021: the package that owns some files, as the reader knew it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Owner {
    /// An OS package, by its database's name (and dpkg/opkg architecture).
    Package { ecosystem: &'static str, name: String, arch: Option<String> },
    /// A language package, by the file its entry was read from (absolute,
    /// as the entry's `source_path`).
    Source(PathBuf),
    /// A language package, by its PURL: an installed package whose entry
    /// the reader folded into another of the same PURL (a gemspec behind a
    /// `Gemfile.lock` entry) is still found.
    Purl(waybill_common::types::purl::Purl),
}

/// Spec 2021: the files an [`Owner`] owns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Owned {
    /// Paths as the package database wrote them, rootfs-relative or with a
    /// leading `/`.
    Files(Vec<String>),
    /// Every file under `dir`, except below a directory named in
    /// `skip_dirs`. Walked only by a reader of ownership, so a scan that
    /// does not need it walks nothing.
    Under { dir: PathBuf, skip_dirs: &'static [&'static str] },
}

/// Spec 2021 (owned, not claimed): who owns which files. Unlike a claim it
/// suppresses nothing.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Ownership(pub(crate) Vec<(Owner, Owned)>);

impl Ownership {
    pub(crate) fn push(&mut self, owner: Owner, owned: Owned) {
        self.0.push((owner, owned));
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
    /// Spec 1696: claims on files an installed OS package owns.
    os_claims: PathClaims,
    /// Spec 2021: who owns which files.
    ownership: Ownership,
    /// Spec 1690: document-scope facts.
    facts: Vec<facts::Fact>,
    /// Spec 1961: cryptographic assets, beside the components (no package
    /// URL; research R6).
    crypto_assets: Vec<waybill_common::crypto::CryptoAsset>,
    /// Spec 1960 (research R9): an import's own document facts, by their
    /// emitted keys, for the dump. They reach the SBOM with the imported
    /// document (C326), not through the dispatcher.
    plugin_facts: Vec<(&'static str, serde_json::Value)>,
    /// Spec 1698: files this cataloger could not read while returning the
    /// rest of its output.
    known_gaps: Vec<(KnownGap, PathBuf)>,
    /// Spec 1994 (#1864): parts of an input this cataloger read the rest of.
    partial_losses: Vec<(PartialLoss, PathBuf)>,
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
    /// producer that builds them directly (the file tier, spec 1700).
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
    pub(crate) fn with_fact<T: Send + Sync + 'static>(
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

    /// Relationships between components, by package URL (spec 1960).
    pub(crate) fn with_relationships(mut self, relationships: Vec<Relationship>) -> Self {
        self.relationships = relationships;
        self
    }

    /// Cryptographic assets (spec 1961).
    pub(crate) fn with_crypto_assets(mut self, assets: Vec<waybill_common::crypto::CryptoAsset>) -> Self {
        self.crypto_assets = assets;
        self
    }

    /// An import's own document facts, for the dump (spec 1960).
    pub(crate) fn with_plugin_facts(mut self, facts: Vec<(&'static str, serde_json::Value)>) -> Self {
        self.plugin_facts = facts;
        self
    }

    /// Paths this cataloger's findings own. The cataloger declares
    /// [`ClaimKind::Other`] or [`ClaimKind::Imported`].
    pub(crate) fn with_claims(mut self, claims: PathClaims) -> Self {
        self.claims = claims;
        self
    }

    /// Spec 2021: who owns which files. Any cataloger may report it; it is
    /// not a claim.
    pub(crate) fn with_ownership(mut self, ownership: Ownership) -> Self {
        self.ownership = ownership;
        self
    }

    /// Paths an installed operating-system package owns (spec 1696). The
    /// cataloger declares [`ClaimKind::Os`].
    pub(crate) fn with_os_claims(mut self, claims: PathClaims) -> Self {
        self.os_claims = claims;
        self
    }

    /// "This is my output, and I could not read this file" (spec 1698).
    /// The output is kept and the document records the file under the
    /// gap's reason. Repeatable. Only a known gap can be reported this
    /// way; a part of an input lost is [`Self::with_partial_loss`].
    pub(crate) fn with_known_gap(mut self, gap: KnownGap, file: impl Into<PathBuf>) -> Self {
        self.known_gaps.push((gap, file.into()));
        self
    }

    /// Spec 1994 (#1864): "this is my output, and this part of an input I
    /// read is not in it". The output is kept, and the document records the
    /// file under the loss's reason and lowers its completeness. Repeatable.
    /// Spec 2005: one more item of a `Vec` fact, beside any the cataloger
    /// returned.
    /// The fact is rebuilt, so a serialised form stays the value's.
    pub(crate) fn append_unnamed<T: Send + Sync + 'static>(&mut self, decl: &'static facts::FactDecl<Vec<T>>, item: T) {
        let mut items = match self.facts.iter().position(|f| f.id == decl.id) {
            Some(i) => match self.facts.remove(i).value.downcast::<Vec<T>>() {
                Ok(v) => *v,
                Err(_) => {
                    debug_assert!(false, "fact {} read as the wrong type", decl.id);
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
        items.push(item);
        self.facts.push(facts::Fact::new(decl, items));
    }

    pub(crate) fn with_partial_loss(mut self, loss: PartialLoss, file: impl Into<PathBuf>) -> Self {
        self.partial_losses.push((loss, file.into()));
        self
    }

    /// The kind of claims this output carries that `declared` does not
    /// allow, if any.
    fn undeclared_claims(&self, declared: ClaimKind) -> bool {
        (!self.claims.is_empty() && !matches!(declared, ClaimKind::Other | ClaimKind::Imported))
            || (!self.os_claims.is_empty() && declared != ClaimKind::Os)
    }
}

/// Whether the scan can go on without this cataloger's results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ErrorKind {
    /// The scan continues; the cataloger's whole output is discarded and
    /// the document says so.
    Recoverable,
    /// The scan stops with the error's message and writes no document.
    Fatal,
}

/// Why a cataloger's results are not in the document. A closed set: a new
/// reason is listed in the catalog row C255 (`waybill:cataloger-failures`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reason {
    /// A lockfile's format version is one the reader does not read.
    UnsupportedLockfileVersion,
    /// Spec 1998 (#2031): a lockfile beside the one the reader read, in the
    /// same project directory, that it did not read.
    LockfileNotRead,
    /// The output carried a fact no declaration lists (spec 1690).
    UndeclaredFact,
    /// The shared-walker registration could not be built, or the cataloger
    /// names a producer that is not listed before it (spec 1693).
    RegistrationFailed,
    /// The cataloger ran, and its results are in the document, but a
    /// cataloger it reads from was lost (spec 1693).
    InputUnavailable,
    /// Spec 1696: a package database is there and could not be read.
    UnreadableInput,
    /// Spec 1696: a package database is in a format the reader does not
    /// read (a Berkeley DB rpm database).
    UnsupportedDatabaseFormat,
    /// Spec 1703: in the default set, and the operator chose not to run it
    /// (`--catalogers`). Nothing failed and nothing was lost: the document
    /// does not hold what it would have found.
    Deselected,
    /// Spec 1703: the cataloger ran, and its results are in the document,
    /// without the output of a cataloger the operator deselected.
    InputDeselected,
    /// Spec 1704: a cross-reader pass (identified `pass:<name>`) returned an
    /// error; its changes were undone. What it would have done is missing.
    PassFailed,
    /// Spec 1994 (#1864): one entry of an input the cataloger otherwise
    /// read could not be read (a Homebrew receipt, a pacman `desc`, a
    /// `Chart.lock`, a packaged subchart). Its other results are there.
    UnreadableEntry,
    /// Spec 1994 (#1864): a database read stopped part-way (its time
    /// budget, or an error), so its later records are missing.
    IterationIncomplete,
    /// Spec 1994 (#1864): an rpm database's non-empty write-ahead log,
    /// which the reader does not apply, so records written there are missing.
    WalUnread,
    /// Spec 1994 (#1864): a requested `--helm-render` failed and the chart
    /// was read unrendered.
    RenderFailed,
    /// Spec 2004 (#2040): a file the cataloger reads, under a `build`,
    /// `dist`, `target` or `out` directory the scan's skip set did not enter.
    DirectorySkipped,
    /// Spec 2007 (#2156): content the cataloger saw and did not read because
    /// of a limit it applies: a nested-archive depth or size cap, a subchart
    /// depth cap.
    LimitReached,
}

impl Reason {
    /// The string the document carries.
    pub(crate) fn wire(self) -> &'static str {
        match self {
            Reason::UnsupportedLockfileVersion => "unsupported-lockfile-version",
            Reason::LockfileNotRead => "lockfile-not-read",
            Reason::UndeclaredFact => "undeclared-fact",
            Reason::RegistrationFailed => "registration-failed",
            Reason::InputUnavailable => "input-unavailable",
            Reason::UnreadableInput => "unreadable-input",
            Reason::UnsupportedDatabaseFormat => "unsupported-database-format",
            Reason::Deselected => "deselected",
            Reason::InputDeselected => "input-deselected",
            Reason::PassFailed => "pass-failed",
            Reason::UnreadableEntry => "unreadable-entry",
            Reason::IterationIncomplete => "iteration-incomplete",
            Reason::WalUnread => "wal-unread",
            Reason::RenderFailed => "render-failed",
            Reason::DirectorySkipped => "directory-skipped",
            Reason::LimitReached => "limit-reached",
        }
    }
}

/// A reason that is a known gap (spec 1698). The only values are the
/// constants below, so [`CatalogOutput::with_known_gap`] cannot be given a
/// failure; a unit test holds each constant to [`Reason::is_known_gap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KnownGap(Reason);

impl KnownGap {
    /// A lockfile at a format version the reader does not read.
    pub(crate) const UNSUPPORTED_LOCKFILE_VERSION: KnownGap = KnownGap(Reason::UnsupportedLockfileVersion);
    /// Spec 1998 (#2031): a second lockfile in a project's directory.
    pub(crate) const LOCKFILE_NOT_READ: KnownGap = KnownGap(Reason::LockfileNotRead);

    pub(crate) fn reason(self) -> Reason {
        self.0
    }
}

/// Spec 1994 (#1864): a reason that is a partial loss. The only values are
/// the constants below, so [`CatalogOutput::with_partial_loss`] cannot be
/// given a whole loss; a unit test holds each to `Loss::Partial`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PartialLoss(Reason);

impl PartialLoss {
    pub(crate) const UNREADABLE_ENTRY: PartialLoss = PartialLoss(Reason::UnreadableEntry);
    pub(crate) const ITERATION_INCOMPLETE: PartialLoss = PartialLoss(Reason::IterationIncomplete);
    pub(crate) const WAL_UNREAD: PartialLoss = PartialLoss(Reason::WalUnread);
    pub(crate) const RENDER_FAILED: PartialLoss = PartialLoss(Reason::RenderFailed);
    /// Spec 2007 (#2156).
    pub(crate) const LIMIT_REACHED: PartialLoss = PartialLoss(Reason::LimitReached);

    pub(crate) fn reason(self) -> Reason {
        self.0
    }
}

/// Why a cataloger could not finish. The dispatcher adds which cataloger.
///
/// There is no way to build one without a kind and a reason. The message
/// is for the log and the terminal; it never reaches a document.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub(crate) struct CatalogError {
    kind: ErrorKind,
    reason: Reason,
    file: Option<PathBuf>,
    message: String,
}

impl CatalogError {
    /// The scan continues without this cataloger's results.
    pub(crate) fn recoverable(reason: Reason, message: impl Into<String>) -> Self {
        Self { kind: ErrorKind::Recoverable, reason, file: None, message: message.into() }
    }

    /// The scan stops. The error displays exactly as `source` does and
    /// exposes no `source()`, so the rendered chain names the refusal once
    /// (#748).
    pub(crate) fn fatal(reason: Reason, source: &dyn std::error::Error) -> Self {
        Self { kind: ErrorKind::Fatal, reason, file: None, message: source.to_string() }
    }

    /// The file the error is about, as the cataloger knows it. The
    /// dispatcher makes it relative to the scan root.
    pub(crate) fn at(mut self, file: impl Into<PathBuf>) -> Self {
        self.file = Some(file.into());
        self
    }

    pub(crate) fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub(crate) fn reason(&self) -> Reason {
        self.reason
    }

    pub(crate) fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }
}

/// A contributor of components to a scan.
pub(crate) trait Cataloger: Send + Sync {
    /// Constant, and unique among registered catalogers.
    fn id(&self) -> CatalogerId;

    /// When it is finalized (spec 1700). A cataloger listed for the other
    /// phase is not run, and is recorded as `registration-failed`.
    fn phase(&self) -> Phase {
        Phase::Tree
    }

    /// What it finds, for selection and the listing (spec 1703). No
    /// default: a new cataloger states its tags.
    fn tags(&self) -> &'static [Tag];

    /// The PURL types this cataloger inventories. When it fails, the
    /// document withholds the completeness claim for each (spec 1692,
    /// FR-008): a failed cataloger returned no entries to infer them from.
    fn covers(&self) -> &'static [&'static str] {
        &[]
    }

    /// What this cataloger reads from others (spec 1693). Each producer
    /// must be listed before it.
    fn inputs(&self) -> &'static [inputs::InputDecl] {
        &[]
    }

    /// The kind of path claims this cataloger returns (spec 1696). An
    /// output with claims of another kind is discarded.
    fn claims(&self) -> ClaimKind {
        ClaimKind::None
    }

    /// Whether `finalize` is handed the claims of the catalogers listed
    /// before this one, in `ctx.claims` (spec 1696). Every cataloger that
    /// declares claims must be listed before it.
    fn reads_claims(&self) -> bool {
        false
    }

    /// Spec 1960 (clarification 3): runs where it is listed, but its
    /// entries join after every other cataloger's. An import runs first, so
    /// every reader of claims sees its claims, and its entries still come
    /// last, so built-in findings win de-duplication ties.
    fn entries_last(&self) -> bool {
        false
    }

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

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1700_tests {
    use super::*;

    /// Spec 1700: the resolved phase's context carries exactly what it was
    /// given, and every tree-phase field holds its default. The
    /// destructure has no `..`, so a field added later must be named here.
    #[test]
    fn s1700_the_resolved_phase_context_holds_only_what_it_was_given() {
        let exclude = ExclusionSet::default();
        let options = crate::scan_fs::file_tier::FileTierOptions::OFF;
        let held = [crate::scan_fs::catalog::testing::component("one")];
        let accounted = [PathBuf::from("t/x")];
        let resolved = ResolvedSet { components: &held, accounted: &accounted };
        let ctx = CatalogContext::for_resolved_phase(Path::new("/waybill-fixture-root"), &exclude, &options, &resolved);
        let CatalogContext {
            root,
            include_dev,
            scan_mode,
            include_declared_deps,
            scan_target_name,
            exclude_set,
            flags,
            gradle,
            offline,
            include_vendored,
            inputs,
            rpm,
            go,
            helm,
            distro_version,
            os_id,
            claims,
            os_claims,
            imported_claims,
            include_test_binaries,
            file_tier,
            resolved: got,
            nix_closure,
            deselected,
            dump,
            identity: _,
            cargo: _,
        } = ctx;
        assert!(deselected.is_empty() && dump.is_none());
        assert_eq!(root, Path::new("/waybill-fixture-root"));
        assert!(std::ptr::eq(exclude_set, &exclude) && std::ptr::eq(file_tier, &options));
        assert_eq!((got.components.len(), got.accounted.len()), (1, 1));
        assert!(!include_dev && !include_declared_deps && !offline && !include_vendored && !include_test_binaries);
        assert_eq!(scan_mode, crate::scan_fs::ScanMode::Path);
        assert!(scan_target_name.is_none() && flags == selection::FlagState::DEFAULT && distro_version.is_none() && os_id.is_none());
        assert!(inputs.items.is_empty() && claims.is_empty() && os_claims.is_empty() && imported_claims.is_empty());
        assert!(std::ptr::eq(gradle, &crate::scan_fs::package_db::gradle::OPTIONS_OFF));
        assert!(std::ptr::eq(rpm, &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT));
        assert!(std::ptr::eq(go, &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF));
        assert!(std::ptr::eq(helm, &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF));
        assert!(std::ptr::eq(nix_closure, crate::scan_fs::package_db::nix::closure::closure_options_off()));
        assert!(!nix_closure.requested, "the resolved phase never reads a closure");
    }
}
