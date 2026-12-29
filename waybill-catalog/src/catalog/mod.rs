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

use crate::exclude_path::ExclusionSet;
use crate::entry::PackageDbEntry;
use crate::walk_registry::{ReaderId, ReaderRegistration};

pub mod document;
pub mod failures;
pub mod inputs;
pub mod flags;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub use crate::facts;
pub use crate::losses;
pub use crate::tags::{self, Tag};

/// A cataloger's identifier. The shared walker's reader identifier, so
/// there is one identifier space and `ReaderRegistryBuilder::build`
/// already rejects a duplicate.
pub type CatalogerId = ReaderId;

/// The scan-wide inputs a cataloger may read. Built once per scan.
#[derive(Clone, Copy)]
pub struct CatalogContext<'a> {
    pub root: &'a Path,
    pub include_dev: bool,
    pub scan_mode: crate::options::ScanMode,
    pub include_declared_deps: bool,
    pub scan_target_name: Option<&'a str>,
    pub exclude_set: &'a ExclusionSet,
    /// Spec 1718: the scan's flags. `kept_out_by` is the one definition of
    /// the catalogers a flag keeps out (FR-001).
    pub flags: flags::FlagState,
    /// Spec 1690: the gradle reader's options.
    pub gradle: &'a crate::options::GradleOptions,
    /// Spec 1690: `--offline`.
    pub offline: bool,
    /// Spec 1693: `--include-vendored` (the CMake reader).
    pub include_vendored: bool,
    /// Spec 1693: what this cataloger declared it reads from others. Empty
    /// outside `finalize`.
    pub inputs: &'a inputs::Inputs<'a>,
    /// Spec 1694: the `.rpm` file reader's configuration (`--max-rpm-bytes`,
    /// `--rpm-distro`).
    pub rpm: &'a crate::options::RpmReaderConfig,
    /// Spec 1694: the Go reader's options that flags set.
    pub go: &'a crate::options::GoOptions,
    /// Spec 1697: the Helm reader's options (`--helm-render`, the render
    /// timeout).
    pub helm: &'a crate::options::HelmOptions,
    /// Spec 1976: the operator's per-crate cargo build configurations.
    pub cargo: &'a crate::options::CargoOptions,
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
    pub file_tier: &'a crate::options::FileTierOptions,
    /// Spec 1700: what the scan holds when a [`Phase::Resolved`] cataloger
    /// runs. Empty in the tree phase.
    pub resolved: &'a ResolvedSet<'a>,
    /// Spec 1701: the Nix closure read's options.
    pub nix_closure: &'a crate::options::ClosureOptions,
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
    /// Data only the scanner's own catalogers read (spec 2025): today the
    /// binary identity catalog, `waybill-cli`'s
    /// `scan_fs::binary::identity::IdentityCatalog`, which the binary
    /// catalogers take back with `downcast_ref` in one place. A reader never
    /// reads it, and the interface crate doesn't depend on binary analysis.
    pub identity: &'static (dyn std::any::Any + Send + Sync),
}

/// Spec 1703: no cataloger deselected. Every context built outside a scan.
pub static NONE_DESELECTED: std::collections::BTreeSet<CatalogerId> = std::collections::BTreeSet::new();

/// Spec 1703: a cataloger's ecosystem tags: what a deselection of it leaves
/// out of the document (`measurements/emissions.md`).
pub fn ecosystem_tags(cataloger: &dyn Cataloger) -> Vec<&'static str> {
    cataloger.tags().iter().filter_map(|t| if let Tag::Ecosystem(e) = t { Some(*e) } else { None }).collect()
}



/// When a cataloger is finalized (spec 1700).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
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
    pub paths: HashSet<PathBuf>,
    #[cfg(unix)]
    pub inodes: HashSet<(u64, u64)>,
}

impl PathClaims {
    /// No claims: a context built outside the dispatcher.
    pub fn none() -> &'static PathClaims {
        static NONE: std::sync::LazyLock<PathClaims> = std::sync::LazyLock::new(PathClaims::default);
        &NONE
    }

    pub fn is_empty(&self) -> bool {
        #[cfg(unix)]
        let no_inodes = self.inodes.is_empty();
        #[cfg(not(unix))]
        let no_inodes = true;
        self.paths.is_empty() && no_inodes
    }

    /// Whether `path` is claimed, as given, resolved, or (on Unix) by
    /// inode. False at once for an empty set, so a scan without the claims
    /// does no extra work (spec 1960).
    pub fn holds(&self, path: &Path) -> bool {
        !self.is_empty()
            && is_path_claimed(
                path,
                &self.paths,
                #[cfg(unix)]
                &self.inodes,
            )
    }

    pub fn extend_from(&mut self, other: &PathClaims) {
        self.paths.extend(other.paths.iter().cloned());
        #[cfg(unix)]
        self.inodes.extend(other.inodes.iter().copied());
    }

    pub fn extend(&mut self, other: PathClaims) {
        self.paths.extend(other.paths);
        #[cfg(unix)]
        self.inodes.extend(other.inodes);
    }
}

/// What kind of path claims a cataloger returns (spec 1696,
/// `specs/1696-os-readers-claimed-paths/contracts/claims.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimKind {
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
pub struct ClaimUnions {
    pub os: PathClaims,
    pub imported: PathClaims,
    pub all: PathClaims,
    pub ownership: Ownership,
}

/// Spec 2021: the package that owns some files, as the reader knew it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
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
pub enum Owned {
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
pub struct Ownership(pub Vec<(Owner, Owned)>);

impl Ownership {
    pub fn push(&mut self, owner: Owner, owned: Owned) {
        self.0.push((owner, owned));
    }
}

/// Everything one cataloger found. A cataloger builds it from the kinds it
/// produces; every other kind is empty.
#[derive(Default)]
pub struct CatalogOutput {
    pub entries: Vec<PackageDbEntry>,
    pub components: Vec<ResolvedComponent>,
    pub relationships: Vec<Relationship>,
    pub claims: PathClaims,
    /// Spec 1696: claims on files an installed OS package owns.
    pub os_claims: PathClaims,
    /// Spec 2021: who owns which files.
    pub ownership: Ownership,
    /// Spec 1690: document-scope facts.
    pub facts: Vec<facts::Fact>,
    /// Spec 1961: cryptographic assets, beside the components (no package
    /// URL; research R6).
    pub crypto_assets: Vec<waybill_common::crypto::CryptoAsset>,
    /// Spec 1960 (research R9): an import's own document facts, by their
    /// emitted keys, for the dump. They reach the SBOM with the imported
    /// document (C326), not through the dispatcher.
    pub plugin_facts: Vec<(&'static str, serde_json::Value)>,
    /// Spec 1698: files this cataloger could not read while returning the
    /// rest of its output.
    pub known_gaps: Vec<(KnownGap, PathBuf)>,
    /// Spec 1994 (#1864): parts of an input this cataloger read the rest of.
    pub partial_losses: Vec<(PartialLoss, PathBuf)>,
    /// FR-008a's control: test builds carry one more kind than release
    /// builds, and every cataloger compiles against both unchanged. Test
    /// builds of another crate see it through the `testing` feature.
    #[cfg(any(test, feature = "testing"))]
    pub test_only_kind: Vec<()>,
}

impl CatalogOutput {
    /// Package entries, with dependencies as names to be resolved later.
    pub fn from_entries(entries: Vec<PackageDbEntry>) -> Self {
        Self { entries, ..Self::default() }
    }

    /// Resolved components and the relationships among them, for a
    /// producer that builds them directly (the file tier, spec 1700).
    pub fn with_components(
        mut self,
        components: Vec<ResolvedComponent>,
        relationships: Vec<Relationship>,
    ) -> Self {
        self.components = components;
        self.relationships = relationships;
        self
    }

    /// A fact about the whole scan (spec 1690). One value per declaration.
    pub fn with_fact<T: Send + Sync + 'static>(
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
    pub fn with_relationships(mut self, relationships: Vec<Relationship>) -> Self {
        self.relationships = relationships;
        self
    }

    /// Cryptographic assets (spec 1961).
    pub fn with_crypto_assets(mut self, assets: Vec<waybill_common::crypto::CryptoAsset>) -> Self {
        self.crypto_assets = assets;
        self
    }

    /// An import's own document facts, for the dump (spec 1960).
    pub fn with_plugin_facts(mut self, facts: Vec<(&'static str, serde_json::Value)>) -> Self {
        self.plugin_facts = facts;
        self
    }

    /// Paths this cataloger's findings own. The cataloger declares
    /// [`ClaimKind::Other`] or [`ClaimKind::Imported`].
    pub fn with_claims(mut self, claims: PathClaims) -> Self {
        self.claims = claims;
        self
    }

    /// Spec 2021: who owns which files. Any cataloger may report it; it is
    /// not a claim.
    pub fn with_ownership(mut self, ownership: Ownership) -> Self {
        self.ownership = ownership;
        self
    }

    /// Paths an installed operating-system package owns (spec 1696). The
    /// cataloger declares [`ClaimKind::Os`].
    pub fn with_os_claims(mut self, claims: PathClaims) -> Self {
        self.os_claims = claims;
        self
    }

    /// "This is my output, and I could not read this file" (spec 1698).
    /// The output is kept and the document records the file under the
    /// gap's reason. Repeatable. Only a known gap can be reported this
    /// way; a part of an input lost is [`Self::with_partial_loss`].
    pub fn with_known_gap(mut self, gap: KnownGap, file: impl Into<PathBuf>) -> Self {
        self.known_gaps.push((gap, file.into()));
        self
    }

    /// Spec 1994 (#1864): "this is my output, and this part of an input I
    /// read is not in it". The output is kept, and the document records the
    /// file under the loss's reason and lowers its completeness. Repeatable.
    /// Spec 2005: one more item of a `Vec` fact, beside any the cataloger
    /// returned.
    /// The fact is rebuilt, so a serialised form stays the value's.
    pub fn append_unnamed<T: Send + Sync + 'static>(&mut self, decl: &'static facts::FactDecl<Vec<T>>, item: T) {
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

    pub fn with_partial_loss(mut self, loss: PartialLoss, file: impl Into<PathBuf>) -> Self {
        self.partial_losses.push((loss, file.into()));
        self
    }

    /// The kind of claims this output carries that `declared` does not
    /// allow, if any.
    pub fn undeclared_claims(&self, declared: ClaimKind) -> bool {
        (!self.claims.is_empty() && !matches!(declared, ClaimKind::Other | ClaimKind::Imported))
            || (!self.os_claims.is_empty() && declared != ClaimKind::Os)
    }
}

/// Whether the scan can go on without this cataloger's results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The scan continues; the cataloger's whole output is discarded and
    /// the document says so.
    Recoverable,
    /// The scan stops with the error's message and writes no document.
    Fatal,
}

/// Why a cataloger's results are not in the document. A closed set: a new
/// reason is listed in the catalog row C255 (`waybill:cataloger-failures`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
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
    pub fn wire(self) -> &'static str {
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
pub struct KnownGap(Reason);

impl KnownGap {
    /// A lockfile at a format version the reader does not read.
    pub const UNSUPPORTED_LOCKFILE_VERSION: KnownGap = KnownGap(Reason::UnsupportedLockfileVersion);
    /// Spec 1998 (#2031): a second lockfile in a project's directory.
    pub const LOCKFILE_NOT_READ: KnownGap = KnownGap(Reason::LockfileNotRead);

    pub fn reason(self) -> Reason {
        self.0
    }
}

/// Spec 1994 (#1864): a reason that is a partial loss. The only values are
/// the constants below, so [`CatalogOutput::with_partial_loss`] cannot be
/// given a whole loss; a unit test holds each to `Loss::Partial`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialLoss(Reason);

impl PartialLoss {
    pub const UNREADABLE_ENTRY: PartialLoss = PartialLoss(Reason::UnreadableEntry);
    pub const ITERATION_INCOMPLETE: PartialLoss = PartialLoss(Reason::IterationIncomplete);
    pub const WAL_UNREAD: PartialLoss = PartialLoss(Reason::WalUnread);
    pub const RENDER_FAILED: PartialLoss = PartialLoss(Reason::RenderFailed);
    /// Spec 2007 (#2156).
    pub const LIMIT_REACHED: PartialLoss = PartialLoss(Reason::LimitReached);

    pub fn reason(self) -> Reason {
        self.0
    }
}

/// Why a cataloger could not finish. The dispatcher adds which cataloger.
///
/// There is no way to build one without a kind and a reason. The message
/// is for the log and the terminal; it never reaches a document.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct CatalogError {
    pub kind: ErrorKind,
    pub reason: Reason,
    pub file: Option<PathBuf>,
    pub message: String,
}

impl CatalogError {
    /// The scan continues without this cataloger's results.
    pub fn recoverable(reason: Reason, message: impl Into<String>) -> Self {
        Self { kind: ErrorKind::Recoverable, reason, file: None, message: message.into() }
    }

    /// The scan stops. The error displays exactly as `source` does and
    /// exposes no `source()`, so the rendered chain names the refusal once
    /// (#748).
    pub fn fatal(reason: Reason, source: &dyn std::error::Error) -> Self {
        Self { kind: ErrorKind::Fatal, reason, file: None, message: source.to_string() }
    }

    /// The file the error is about, as the cataloger knows it. The
    /// dispatcher makes it relative to the scan root.
    pub fn at(mut self, file: impl Into<PathBuf>) -> Self {
        self.file = Some(file.into());
        self
    }

    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    pub fn reason(&self) -> Reason {
        self.reason
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }
}

/// A contributor of components to a scan.
pub trait Cataloger: Send + Sync {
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

/// Check whether the walker's discovered path is covered by a claim
/// recorded by any installed-package-db reader.
///
/// Three independent matching layers, checked in order of cheapness:
/// 1. **Raw path match** — works on plain (non-usrmerge) rootfs
/// 2. **Canonical path match** — handles directory-level symlinks
///    (`/bin → usr/bin` in Debian usrmerge)
/// 3. **(device, inode) match** — handles hard links, final-component
///    symlinks, and canonicalize output-form differences
///
/// Layer 3 is the robust invariant: if walker path and any claim
/// point to the same physical file, their `(dev, ino)` match
/// regardless of how the path was constructed.
///
/// All three layers degrade to "not claimed" on `stat`/canonicalize
/// failure. Safe default: worst case a redundant `pkg:generic/`
/// component emits, matching pre-fix behaviour.
pub fn is_path_claimed(
    walker_path: &std::path::Path,
    claimed: &std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
) -> bool {
    // Layer 1: raw form — matches plain directory layouts.
    if claimed.contains(walker_path) {
        return true;
    }
    // Layer 2: canonical form — resolves symlinks on usrmerged rootfs.
    if let Ok(canonical) = std::fs::canonicalize(walker_path) {
        if claimed.contains(&canonical) {
            return true;
        }
    }
    // Layer 3: (device, inode) — handles hard links + any path-form
    // quirk canonicalize didn't normalise to the stored form.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(meta) = std::fs::metadata(walker_path) {
            if claimed_inodes.contains(&(meta.dev(), meta.ino())) {
                return true;
            }
        }
    }
    false
}

/// Cached variant of [`insert_claim_with_canonical`]. Reuses a
/// caller-provided `parent_cache` across successive calls in a tight
/// loop, collapsing redundant `fs::canonicalize()` syscalls for paths
/// that share a parent directory (common: hundreds of `/usr/bin/*` and
/// `/usr/lib/*` entries per package `.list`). Measured on
/// debian:12-slim: dpkg::collect_claimed_paths 91ms → 27ms (-70%).
///
/// The cache entry is `Option<PathBuf>` so both success AND failure
/// canonicalizations are memoized (a missing directory shouldn't get
/// re-canonicalized once per hit inside the same loop).
pub fn insert_claim_with_canonical_cached(
    claimed: &mut std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &mut std::collections::HashSet<(u64, u64)>,
    abs_path: std::path::PathBuf,
    parent_cache: &mut std::collections::HashMap<
        std::path::PathBuf,
        Option<std::path::PathBuf>,
    >,
) {
    if let (Some(parent), Some(basename)) = (abs_path.parent(), abs_path.file_name()) {
        let canonical_parent = parent_cache
            .entry(parent.to_path_buf())
            .or_insert_with(|| std::fs::canonicalize(parent).ok())
            .clone();
        if let Some(canonical_parent) = canonical_parent {
            let canonical = canonical_parent.join(basename);
            if canonical != abs_path {
                claimed.insert(canonical);
            }
        }
    }
    // Record (dev, inode) of both the symlink itself AND its resolved
    // target. If dpkg lists the symlink, walker walking the target
    // still matches via target's inode. If dpkg lists the target,
    // walker walking the symlink still matches via symlink's inode
    // (which in Unix semantics IS the target's inode — symlinks don't
    // have their own inode in the directory-entry sense; `metadata`
    // follows symlinks and `symlink_metadata` reveals the symlink
    // itself, which has its own inode on the filesystem).
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(meta) = std::fs::symlink_metadata(&abs_path) {
            claimed_inodes.insert((meta.dev(), meta.ino()));
        }
        if let Ok(meta) = std::fs::metadata(&abs_path) {
            claimed_inodes.insert((meta.dev(), meta.ino()));
        }
    }
    claimed.insert(abs_path);
}
