//! Spec 1704 (#1483 item 5): cross-reader passes as declared hooks.
//!
//! A **pass** edits what several catalogers produced: it finds nothing, and
//! operators cannot select it. Each place where passes run (part 1: the
//! central reader function, [`Place::Entries`]) owns one **state** struct;
//! a pass declares which of its fields ([`Resource`]s) it reads and writes,
//! and anything else that orders it. The order is derived from those
//! declarations: a stable topological sort over the place's list, ties broken
//! by list position, so a list whose declarations agree with it runs exactly
//! as listed. Contract: `specs/1704-cataloger-pass-hooks/contracts/pass.md`.

use std::collections::BTreeSet;
use std::fmt;
use std::future::Future;
use std::pin::Pin;

use super::failures::CatalogFailure;
use super::inputs::{input_state, CatalogerStatus};
use super::{CatalogerId, Reason};

/// A pass's identifier, written `pass:<name>` so it never equals a
/// cataloger's identifier in C255's `cataloger` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct PassId(&'static str);

impl PassId {
    pub(crate) const fn new(id: &'static str) -> Self {
        PassId(id)
    }

    pub(crate) fn as_str(self) -> &'static str {
        self.0
    }
}

/// Where passes run. Part 1 moves the central reader function's passes;
/// the scan's outer function and the scan command follow in parts 2 and 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// `package_db::read_all_with`, over the entry list.
    Entries,
    /// `scan_fs::scan_path_with`'s entries stage, from the binary tier's
    /// join to the conversion (spec 1718, `scan_fs::joined_entry_passes`).
    JoinedEntries,
    /// `scan_fs::scan_path_with`, over components (part 2).
    Components,
    /// `scan_cmd::execute` (part 3).
    Command,
}

/// A position no pass may be moved across: the steps on each side of it are
/// fixed (spec 1701). A pass declares itself before or after one.
///
/// Named in part 1, held by a place's list from part 2 (`BinaryJoin`) and
/// part 3 (the other two); until then only the tests construct one.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FixedPoint {
    /// The binary tier's joins, in the scan's outer function.
    BinaryJoin,
    /// The Nix closure's join, after the Haskell pass, in the scan command.
    ClosureJoin,
    /// The resolved phase (the file tier): after scope propagation and
    /// before the CI- and test-scope passes, in the scan command.
    ResolvedPhase,
}

/// Every fixed point.
#[cfg(test)]
pub(crate) const FIXED_POINTS: [FixedPoint; 3] =
    [FixedPoint::BinaryJoin, FixedPoint::ClosureJoin, FixedPoint::ResolvedPhase];

impl FixedPoint {
    pub(crate) fn place(self) -> Place {
        match self {
            FixedPoint::BinaryJoin => Place::JoinedEntries,
            FixedPoint::ClosureJoin | FixedPoint::ResolvedPhase => Place::Command,
        }
    }
}

/// A field of a place's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Resource {
    /// The entry list.
    Entries,
    /// Spec 1961: the scan's cryptographic assets.
    CryptoAssets,
    /// The scan's diagnostics.
    Diagnostics,
    /// The Go reader's signals (imports, main modules).
    GoSignals,
    /// The Go binaries' main modules.
    GoBinaryMainModules,
    /// How many Go binaries the scan read.
    GoBinaryCount,
    /// `--include-dev`.
    IncludeDev,
    /// Path or image scan.
    ScanMode,
    /// The scan root.
    Root,
    /// The CMake reader's fetch accounting.
    CmakeFetches,
    /// `go mod why`'s outcome, which Part B reads.
    GoModWhy,
    /// Spec 1717, the outer function's components stage: its components.
    Components,
    /// Their relationships.
    Relationships,
    /// The git submodules' directories, by PURL.
    SubmoduleDirs,
    /// The CMake reader's link declarations and compile edges.
    CmakeLinks,
    /// The package searches paired with what absorbed them, and the
    /// rewrites that follow.
    SearchPairing,
    /// The BUILD files `pants_go` found.
    PantsGoBuildFiles,
    /// The root anchors and the non-runtime ones.
    RootAnchors,
    /// Spec 1973: the root inputs of flakes no project owns.
    FlakeRootAnchors,
    // Spec 1718: the joined-entries stage (data-model.md).
    /// The binary tier's output, before it joins.
    BinaryTier,
    InstalledLibRecords,
    LicenceFiles,
    /// The OS package databases' path claims.
    OsClaims,
    LicenceCoverage,
    /// Spec 1962: the identity catalog the scan uses.
    IdentityCatalog,
    /// Where the binary tier's entries start in the entry list.
    BinaryStart,
    EmbeddedFindings,
    OwnedBinaries,
    Archives,
    ArchiveEntries,
    InstalledTree,
    BinaryTestInputsSkipped,
    InstalledLibCoverage,
    FileAttributions,
    TestDeclarations,
    FileOwners,
    TherockSysdepsOwners,
    PythonOwnedCoverage,
    // Spec 1719: the scan command's state after the closure join
    // (`cli::command_passes::CommandState`). Filled before the list:
    /// The closure read's result (`ClosureRead::result`).
    NixClosure,
    /// What the closure contents pass read of the root.
    ClosureContents,
    /// Which GHC built what, from the closure.
    ClosureCompilers,
    /// Whether the closure identity pass had the pinned package set.
    ClosurePackageSetAvailable,
    /// The import-from-derivation policy the closure's pre-flight verified.
    ClosureIfd,
    /// `--nix-closure`, `--nix-closure-require-root-contents`,
    /// `--no-nixpkgs-security`.
    ClosureConfig,
    /// The compiler-supplied packages: the nixpkgs-haskell pass's boot
    /// libraries and the Stack pass's boot names.
    BootLibraries,
    /// The parsed `--cpe-map`.
    CpeMap,
    /// The root flags (`--root-name`, `--root-version`, `--root-purl-type`,
    /// `--no-root-purl`, `--root-purl`, `--root-cpe`).
    RootConfig,
    /// The scan target's name and kind (its Maven coordinate is a document
    /// fact, spec 1723).
    ScanTarget,
    /// The root anchors' seeds, and which are submodules.
    AnchorSeedCandidates,
    SubmoduleAnchors,
    /// What the resolved phase dispatches with: the exclusion set, the
    /// file-tier options, the deselected catalogers, the flags.
    ResolvedContext,
    /// The cataloger failure list (C255).
    Failures,
    /// The test scope's inputs from the joined entries (spec 1718).
    TestScopeInputs,
    /// Spec 2021: who owns which files, from the catalogers.
    Ownership,
    /// `--tier` and `--exclude-scope`.
    TierConfig,
    ExcludeScope,
    // Written by the command's passes:
    /// `--root-cpe`'s CPEs for a subject that is not a component.
    SubjectCpes,
    /// The root selection the propagation seeds from.
    Selection,
    Seeds,
    EcosystemsWithRoot,
    AddedSeeds,
    AnchorSeeds,
    PropagationSummary,
    RoleScopeSummary,
    /// C216's record.
    ClosureScopeMethod,
    /// The nixpkgs security declarations' summary.
    SecuritySummary,
    /// The file tier's counters.
    FileInventoryStats,
    /// C226.
    TestScopeCoverage,
    /// The root override orphan classification and the emitters use.
    RootOverride,
    // Spec 1720: the scan command's state before the closure join
    // (`cli::pre_join_passes::PreJoinState`). Filled before the list:
    /// `--offline`.
    Offline,
    /// The enabled enrichment sources, the deps.dev client and source, and
    /// how the ClearlyDefined source is built.
    Enrichment,
    /// `--pkg-alias`.
    AliasFlags,
    /// `--bind-to-source`, and whether `--image` was given.
    BindConfig,
    /// What the identifiers pass reads besides the image and the root.
    IdentifierInputs,
    /// The extracted image, which owns its rootfs.
    ExtractedImage,
    /// The user-metadata flags.
    MetadataInputs,
    /// `--supplement-cdx`.
    SupplementPath,
    /// `--project-discovery`.
    ProjectDiscoveryConfig,
    /// The scan's document facts (specs 1722, 1723).
    DocumentFacts,
    /// `--conclude-licenses`.
    ConcludeLicenses,
    /// The `--nix-eval` flags and the import-from-derivation policy.
    NixEvalFlags,
    /// The nixpkgs-haskell flags.
    NixpkgsConfig,
    /// The exclusion set.
    Exclusions,
    /// The host's Nix system, from the closure read.
    ClosureSystem,
    /// `--no-hackage-lookup` (spec 1721).
    HackageConfig,
    // Written by its passes:
    /// The enrichment degradation record and C228-adjacent link skips.
    EnrichmentOutcome,
    /// How many components the deps.dev graph added.
    GraphAdded,
    PkgAliasMap,
    /// The loaded `--bind-to-source` SBOM.
    BindSource,
    Identifiers,
    UserMetadata,
    /// The supplement's thread-local guard.
    SupplementGuard,
    /// The project-discovery mode applied and what it dropped.
    ProjectDiscovery,
    /// The `--nix-eval` tier configuration.
    NixEvalConfig,
    /// The Stack pass's outcome.
    StackApplied,
    /// The nixpkgs-haskell pass's summary.
    NixpkgsHaskellSummary,
    /// The identities the closure appended rather than merged (spec 1721).
    AppendedIdentities,
    /// What the closure's ecosystem identity pass did (C208; spec 1721).
    ClosureEcosystemIdentity,
}

/// Something a pass is ordered after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anchor {
    Pass(PassId),
    /// See [`FixedPoint`]: no place's list holds one until part 2.
    #[cfg_attr(not(test), allow(dead_code))]
    Point(FixedPoint),
}

/// Whether the scan can go on after a pass's error (spec 1719), the two
/// kinds a cataloger's error has (spec 1692).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// No built-in pass returns a recoverable error; tests build one. Three of
// the scan command's passes return fatal ones (spec 1719).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) enum PassErrorKind {
    /// `run_passes` restores the pass's writes, records `pass-failed` and
    /// runs the next pass. Only a pass that declares `may_fail` returns one.
    Recoverable,
    /// `run_passes` stops and returns the error: no later pass runs and
    /// nothing is restored or recorded. The scan ends with the message and
    /// writes no document. A pass needs no declaration to return one.
    Fatal,
}

/// A pass's error. There is no way to build one without a kind. It
/// displays as its message and has no source, so the rendered chain names
/// it once (#748).
///
/// Spec 1720: a fatal error built with [`PassError::fatal_from`] keeps the
/// error the step returned before it became a pass, and
/// [`PassError::into_anyhow`] hands that error back unchanged, so the scan
/// ends with the same top line and the same `Caused by:` chain.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub(crate) struct PassError {
    kind: PassErrorKind,
    message: String,
    original: Option<anyhow::Error>,
}

/// By kind and message; the original error is not compared.
impl PartialEq for PassError {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.message == other.message
    }
}
impl Eq for PassError {}

#[cfg_attr(not(test), allow(dead_code))]
impl PassError {
    /// The pass's changes are undone and the scan continues without them.
    pub(crate) fn recoverable(message: impl Into<String>) -> Self {
        Self { kind: PassErrorKind::Recoverable, message: message.into(), original: None }
    }

    /// The scan ends with `message`.
    pub(crate) fn fatal(message: impl Into<String>) -> Self {
        Self { kind: PassErrorKind::Fatal, message: message.into(), original: None }
    }

    /// Spec 1720: the scan ends with `error` exactly as it would have ended
    /// without the pass: same top line, same `Caused by:` chain.
    pub(crate) fn fatal_from(error: anyhow::Error) -> Self {
        Self { kind: PassErrorKind::Fatal, message: error.to_string(), original: Some(error) }
    }

    /// The original error when there is one; otherwise this error, which
    /// renders as its message alone, as `?` rendered it before spec 1720.
    pub(crate) fn into_anyhow(mut self) -> anyhow::Error {
        match self.original.take() {
            Some(original) => original,
            None => anyhow::Error::new(self),
        }
    }

    pub(crate) fn kind(&self) -> PassErrorKind {
        self.kind
    }
}

/// The state passes run over, at one place.
pub(crate) trait PassState {
    const PLACE: Place;
    /// Resources filled before any pass runs.
    const START: &'static [Resource];
    /// What a failing pass's writes are restored from.
    type Saved;
    fn save(&self, writes: &[Resource]) -> Self::Saved;
    fn restore(&mut self, saved: Self::Saved);
    /// Spec 1717: the catalogers whose output this state carries for its
    /// passes. A pass may declare only these as inputs.
    const INPUTS: &'static [CatalogerId] = &[];
    /// Spec 1717: what became of `producer` in this scan's dispatch; `None`
    /// when nothing was dispatched (`--no-package-db`).
    fn status(&self, _producer: CatalogerId) -> Option<CatalogerStatus> {
        None
    }
    /// Spec 1720: whether this state's list may hold async passes. Such a
    /// list runs through [`run_passes_async`]; `admit` refuses an async
    /// pass in a state that is not async.
    const ASYNC: bool = false;
}

/// Spec 1720: what an async pass returns. No `Send` bound: the scan
/// command's future is awaited directly, never spawned (research R3).
pub(crate) type PassFuture<'a> = Pin<Box<dyn Future<Output = Result<(), PassError>> + 'a>>;

/// A cross-reader pass.
pub(crate) trait Pass<S: PassState>: Send + Sync {
    fn id(&self) -> PassId;
    fn reads(&self) -> &'static [Resource];
    fn writes(&self) -> &'static [Resource];
    /// Passes or fixed points it must follow, where its resources do not
    /// already say so.
    fn after(&self) -> &'static [Anchor] {
        &[]
    }
    /// Fixed points it must precede.
    fn before(&self) -> &'static [FixedPoint] {
        &[]
    }
    /// Whether `run` can return an error. Only such a pass's writes are
    /// saved before it runs.
    fn may_fail(&self) -> bool {
        false
    }
    /// Spec 1717 (FR-005): the catalogers whose output it reads. A missing
    /// one is recorded in C255 before it runs, by the rule catalogers follow
    /// (`inputs::input_state`); the pass then finds it unavailable.
    fn inputs(&self) -> &'static [CatalogerId] {
        &[]
    }
    fn run(&self, state: &mut S) -> Result<(), PassError>;
    /// Spec 1720: an async pass awaits a service. It runs only through
    /// [`run_passes_async`], and `admit` refuses it in a state that is not
    /// async, so its `run` is never called.
    fn is_async(&self) -> bool {
        false
    }
    /// Spec 1720: how [`run_passes_async`] runs the pass. The default runs
    /// `run` and returns its result as a ready future.
    fn run_async<'a>(&'a self, state: &'a mut S) -> PassFuture<'a> {
        Box::pin(std::future::ready(self.run(state)))
    }
}

/// One entry of a place's list: a pass, or where a fixed point stands.
pub(crate) enum Step<S: PassState + 'static> {
    Pass(&'static dyn Pass<S>),
    /// See [`FixedPoint`]: no place's list holds one until part 2.
    #[cfg_attr(not(test), allow(dead_code))]
    Point(FixedPoint),
}

impl<S: PassState + 'static> Clone for Step<S> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<S: PassState + 'static> Copy for Step<S> {}

impl<S: PassState + 'static> fmt::Debug for Step<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&label(self))
    }
}

/// Why a place's list is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AdmissionError {
    /// The passes (and fixed points) that order each other in a circle.
    Cycle(Vec<String>),
    /// A pass reads a resource nothing before it provides.
    Unprovided { pass: &'static str, resource: Resource },
    /// An `after` names a pass not in the list.
    UnknownPass { pass: &'static str, after: &'static str },
    /// A fixed point not in this place's list, or of another place.
    ForeignPoint { pass: &'static str, point: FixedPoint },
    /// Two passes with one identifier.
    Duplicate(&'static str),
    /// Spec 1717: a pass reads a cataloger's output its place does not carry.
    UnknownInput { pass: &'static str, producer: &'static str },
    /// Spec 1720: an async pass in a state that is not async.
    AsyncPassAtSyncPlace { pass: &'static str },
}

impl fmt::Display for AdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AdmissionError::Cycle(names) => write!(f, "passes order each other in a cycle: {}", names.join(" -> ")),
            AdmissionError::Unprovided { pass, resource } => {
                write!(f, "{pass} reads {resource:?}, which nothing before it provides")
            }
            AdmissionError::UnknownPass { pass, after } => write!(f, "{pass} is ordered after unknown pass {after}"),
            AdmissionError::ForeignPoint { pass, point } => {
                write!(f, "{pass} names fixed point {point:?}, which is not in this place")
            }
            AdmissionError::Duplicate(id) => write!(f, "two passes are named {id}"),
            AdmissionError::UnknownInput { pass, producer } => {
                write!(f, "{pass} reads {producer}'s output, which this place does not carry")
            }
            AdmissionError::AsyncPassAtSyncPlace { pass } => {
                write!(f, "{pass} is async, and this place runs its passes synchronously")
            }
        }
    }
}

fn label<S: PassState + 'static>(step: &Step<S>) -> String {
    match step {
        Step::Pass(p) => p.id().as_str().to_string(),
        Step::Point(p) => format!("{p:?}"),
    }
}

/// Spec 1704 (FR-006): orders a place's list from its declarations.
///
/// Edges: a pass follows every earlier-listed pass that writes what it
/// reads, everything in its `after`, and precedes every fixed point in its
/// `before`. The order is the stable topological sort of those edges, ties
/// broken by list position. So an anchor moves a pass only across passes it
/// shares no resource with; across one it does, the anchor contradicts the
/// data flow the list states, and the list is refused as a cycle. Refused: a cycle; a read that neither the start
/// nor anything ordered before it provides; an unknown pass in `after`; a
/// fixed point this list does not hold; a repeated identifier.
pub(crate) fn admit<S: PassState + 'static>(list: &[Step<S>]) -> Result<Vec<Step<S>>, AdmissionError> {
    let n = list.len();
    let mut edges: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    let index_of_pass = |id: PassId| {
        list.iter().position(|s| matches!(s, Step::Pass(p) if p.id() == id))
    };
    let index_of_point = |point: FixedPoint| list.iter().position(|s| matches!(s, Step::Point(q) if *q == point));
    let mut seen = BTreeSet::new();
    for (j, step) in list.iter().enumerate() {
        let Step::Pass(pass) = step else { continue };
        let id = pass.id().as_str();
        if !seen.insert(id) {
            return Err(AdmissionError::Duplicate(id));
        }
        if let Some(producer) = pass.inputs().iter().find(|p| !S::INPUTS.contains(p)) {
            return Err(AdmissionError::UnknownInput { pass: id, producer: producer.as_str() });
        }
        if pass.is_async() && !S::ASYNC {
            return Err(AdmissionError::AsyncPassAtSyncPlace { pass: id });
        }
        for (i, earlier) in list[..j].iter().enumerate() {
            if let Step::Pass(e) = earlier {
                if pass.reads().iter().any(|r| e.writes().contains(r)) {
                    edges[i].insert(j);
                }
            }
        }
        for anchor in pass.after() {
            let i = match anchor {
                Anchor::Pass(other) => {
                    index_of_pass(*other).ok_or(AdmissionError::UnknownPass { pass: id, after: other.as_str() })?
                }
                Anchor::Point(point) => {
                    foreign::<S>(id, *point)?;
                    index_of_point(*point).ok_or(AdmissionError::ForeignPoint { pass: id, point: *point })?
                }
            };
            edges[i].insert(j);
        }
        for point in pass.before() {
            foreign::<S>(id, *point)?;
            let k = index_of_point(*point).ok_or(AdmissionError::ForeignPoint { pass: id, point: *point })?;
            edges[j].insert(k);
        }
    }
    // Stable Kahn's algorithm: always take the earliest-listed ready step.
    let mut indegree = vec![0usize; n];
    for targets in &edges {
        for &t in targets {
            indegree[t] += 1;
        }
    }
    let mut ready: BTreeSet<usize> = (0..n).filter(|&i| indegree[i] == 0).collect();
    let mut order = Vec::with_capacity(n);
    while let Some(&i) = ready.iter().next() {
        ready.remove(&i);
        order.push(i);
        for &t in &edges[i] {
            indegree[t] -= 1;
            if indegree[t] == 0 {
                ready.insert(t);
            }
        }
    }
    if order.len() < n {
        let stuck: Vec<String> = (0..n).filter(|i| !order.contains(i)).map(|i| label(&list[i])).collect();
        return Err(AdmissionError::Cycle(stuck));
    }
    // Every read is provided by the start or by a writer ordered before it.
    let mut provided: BTreeSet<Resource> = S::START.iter().copied().collect();
    for &i in &order {
        if let Step::Pass(pass) = list[i] {
            if let Some(r) = pass.reads().iter().find(|r| !provided.contains(r)) {
                return Err(AdmissionError::Unprovided { pass: pass.id().as_str(), resource: *r });
            }
            provided.extend(pass.writes().iter().copied());
        }
    }
    Ok(order.into_iter().map(|i| list[i]).collect())
}

fn foreign<S: PassState>(pass: &'static str, point: FixedPoint) -> Result<(), AdmissionError> {
    if point.place() == S::PLACE {
        Ok(())
    } else {
        Err(AdmissionError::ForeignPoint { pass, point })
    }
}

/// Runs an admitted order over `state`. A pass that may fail and returns a
/// recoverable error has its writes restored, one WARN logged, and is
/// recorded in C255 as `pass-failed`. A pass that returns one without
/// declaring `may_fail` is a bug: a panic in debug builds, and recorded the
/// same way in release builds. A fatal error (spec 1719) stops the list
/// and is returned; the caller ends the scan with it.
pub(crate) fn run_passes<S: PassState + 'static>(
    order: &[Step<S>],
    state: &mut S,
    failures: &mut Vec<CatalogFailure>,
) -> Result<(), PassError> {
    for step in order {
        let Step::Pass(pass) = step else { continue };
        let saved = before_pass(*pass, state, failures);
        let result = pass.run(state);
        settle(*pass, result, saved, state, failures)?;
    }
    Ok(())
}

/// Spec 1720: [`run_passes`] for a state whose list may hold async passes.
/// Each pass runs through `run_async`, awaited in the caller's future, in
/// list order, one at a time; the bookkeeping is `run_passes`' own.
pub(crate) async fn run_passes_async<S: PassState + 'static>(
    order: &[Step<S>],
    state: &mut S,
    failures: &mut Vec<CatalogFailure>,
) -> Result<(), PassError> {
    for step in order {
        let Step::Pass(pass) = step else { continue };
        let saved = before_pass(*pass, state, failures);
        let result = pass.run_async(state).await;
        settle(*pass, result, saved, state, failures)?;
    }
    Ok(())
}

/// What happens before a pass runs: a missing input is recorded (spec 1717,
/// FR-006: as a cataloger consumer's is), and the writes of a pass that may
/// fail are saved.
fn before_pass<S: PassState + 'static>(
    pass: &dyn Pass<S>,
    state: &S,
    failures: &mut Vec<CatalogFailure>,
) -> Option<S::Saved> {
    for producer in pass.inputs() {
        let (_, record) = input_state(state.status(*producer));
        if let Some(reason) = record.reason() {
            failures.push(CatalogFailure {
                cataloger: pass.id().as_str(),
                reason,
                file: None,
                input: Some(producer.as_str()),
                ecosystems: Vec::new(),
            });
        }
    }
    pass.may_fail().then(|| state.save(pass.writes()))
}

/// What a pass's result does: a fatal error is returned, a recoverable one
/// undone, logged and recorded.
fn settle<S: PassState + 'static>(
    pass: &dyn Pass<S>,
    result: Result<(), PassError>,
    saved: Option<S::Saved>,
    state: &mut S,
    failures: &mut Vec<CatalogFailure>,
) -> Result<(), PassError> {
    let Err(error) = result else { return Ok(()) };
    match error.kind {
        PassErrorKind::Fatal => Err(error),
        PassErrorKind::Recoverable => {
            debug_assert!(pass.may_fail(), "{} failed without declaring may_fail: {}", pass.id().as_str(), error.message);
            if let Some(saved) = saved {
                state.restore(saved);
            }
            tracing::warn!(
                pass = pass.id().as_str(),
                error = %error.message,
                "pass failed; its changes are undone",
            );
            failures.push(CatalogFailure {
                cataloger: pass.id().as_str(),
                reason: Reason::PassFailed,
                file: None,
                input: None,
                ecosystems: Vec::new(),
            });
            Ok(())
        }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// A test place: a list of tags each pass appends to, so order shows.
    #[derive(Default)]
    struct Log {
        trail: Vec<&'static str>,
    }

    impl PassState for Log {
        const PLACE: Place = Place::Command;
        const START: &'static [Resource] = &[Resource::Entries, Resource::Diagnostics];
        type Saved = Vec<&'static str>;
        fn save(&self, _writes: &[Resource]) -> Self::Saved {
            self.trail.clone()
        }
        fn restore(&mut self, saved: Self::Saved) {
            self.trail = saved;
        }
    }

    struct P {
        id: &'static str,
        reads: &'static [Resource],
        writes: &'static [Resource],
        after: &'static [Anchor],
        before: &'static [FixedPoint],
        fails: bool,
        /// Spec 1719: returns a fatal error, declaring nothing.
        fatal: bool,
    }

    impl Pass<Log> for P {
        fn id(&self) -> PassId {
            PassId::new(self.id)
        }
        fn reads(&self) -> &'static [Resource] {
            self.reads
        }
        fn writes(&self) -> &'static [Resource] {
            self.writes
        }
        fn after(&self) -> &'static [Anchor] {
            self.after
        }
        fn before(&self) -> &'static [FixedPoint] {
            self.before
        }
        fn may_fail(&self) -> bool {
            self.fails
        }
        fn run(&self, s: &mut Log) -> Result<(), PassError> {
            s.trail.push(self.id);
            if self.fatal {
                return Err(PassError::fatal("stop"));
            }
            if self.fails {
                return Err(PassError::recoverable("synthetic"));
            }
            Ok(())
        }
    }

    const E: &[Resource] = &[Resource::Entries];
    const fn p(id: &'static str) -> P {
        P { id, reads: E, writes: E, after: &[], before: &[], fails: false, fatal: false }
    }

    static A: P = p("pass:a");
    static B: P = p("pass:b");
    static C: P = p("pass:c");
    static PRODUCER: P = P { writes: &[Resource::Entries, Resource::GoModWhy], ..p("pass:producer") };
    static CONSUMER: P = P { reads: &[Resource::Entries, Resource::GoModWhy], ..p("pass:consumer") };
    static AFTER_C: P = P { after: &[Anchor::Pass(PassId::new("pass:c"))], ..p("pass:after-c") };
    /// Shares no resource with the entry passes, so only its anchors order it.
    const D: &[Resource] = &[Resource::Diagnostics];
    static LOOSE_AFTER_C: P = P { reads: D, writes: D, after: &[Anchor::Pass(PassId::new("pass:c"))], ..p("pass:loose-after-c") };
    static LOOSE_AFTER_RESOLVED: P =
        P { reads: D, writes: D, after: &[Anchor::Point(FixedPoint::ResolvedPhase)], ..p("pass:loose-after-resolved") };
    static AFTER_GHOST: P = P { after: &[Anchor::Pass(PassId::new("pass:ghost"))], ..p("pass:after-ghost") };
    static BEFORE_RESOLVED: P = P { before: &[FixedPoint::ResolvedPhase], ..p("pass:before-resolved") };
    static AFTER_RESOLVED: P = P { after: &[Anchor::Point(FixedPoint::ResolvedPhase)], ..p("pass:after-resolved") };
    static BEFORE_BINARY: P = P { before: &[FixedPoint::BinaryJoin], ..p("pass:before-binary") };
    static CYCLE_X: P = P { after: &[Anchor::Pass(PassId::new("pass:cycle-y"))], ..p("pass:cycle-x") };
    static CYCLE_Y: P = P { after: &[Anchor::Pass(PassId::new("pass:cycle-x"))], ..p("pass:cycle-y") };
    static FAILS: P = P { fails: true, ..p("pass:fails") };
    static FATAL: P = P { fatal: true, ..p("pass:fatal") };

    fn ids(order: &[Step<Log>]) -> Vec<String> {
        order.iter().map(label).collect()
    }

    // ---- Spec 1717: cataloger inputs of a pass ----

    use crate::scan_fs::catalog::testing::{ID_A, ID_B};

    /// A test place carrying `ID_A`'s output, with `ID_A`'s status.
    #[derive(Default)]
    struct Fed {
        status: Option<CatalogerStatus>,
        trail: Vec<&'static str>,
    }

    impl PassState for Fed {
        const PLACE: Place = Place::Command;
        const START: &'static [Resource] = &[Resource::Entries];
        const INPUTS: &'static [CatalogerId] = &[ID_A];
        type Saved = ();
        fn save(&self, _writes: &[Resource]) -> Self::Saved {}
        fn restore(&mut self, _saved: Self::Saved) {}
        fn status(&self, producer: CatalogerId) -> Option<CatalogerStatus> {
            (producer == ID_A).then_some(self.status).flatten()
        }
    }

    struct Reader {
        id: &'static str,
        inputs: &'static [CatalogerId],
    }

    impl Pass<Fed> for Reader {
        fn id(&self) -> PassId {
            PassId::new(self.id)
        }
        fn reads(&self) -> &'static [Resource] {
            E
        }
        fn writes(&self) -> &'static [Resource] {
            E
        }
        fn inputs(&self) -> &'static [CatalogerId] {
            self.inputs
        }
        fn run(&self, s: &mut Fed) -> Result<(), PassError> {
            s.trail.push(self.id);
            Ok(())
        }
    }

    static READS_A: Reader = Reader { id: "pass:reads-a", inputs: &[ID_A] };
    static READS_B: Reader = Reader { id: "pass:reads-b", inputs: &[ID_B] };

    #[test]
    fn s1717_a_pass_reading_output_its_place_does_not_carry_is_refused() {
        let list: [Step<Fed>; 2] = [Step::Pass(&READS_A), Step::Pass(&READS_B)];
        assert_eq!(
            admit(&list).unwrap_err(),
            AdmissionError::UnknownInput { pass: "pass:reads-b", producer: ID_B.as_str() }
        );
        assert!(admit(&[Step::Pass(&READS_A)]).is_ok(), "control: a carried input is admitted");
    }

    /// The pass runs whatever the status; the record follows the rule
    /// catalogers follow (`inputs::input_state`).
    #[test]
    fn s1717_a_missing_input_is_recorded_and_the_pass_still_runs() {
        use CatalogerStatus::*;
        let cases = [
            (None, None),
            (Some(Ran), None),
            (Some(Degraded), Some(Reason::InputUnavailable)),
            (Some(Lost), Some(Reason::InputUnavailable)),
            (Some(Deselected), Some(Reason::InputDeselected)),
            (Some(DeselectedDegraded), Some(Reason::InputDeselected)),
        ];
        for (status, want) in cases {
            let mut state = Fed { status, ..Fed::default() };
            let mut failures = Vec::new();
            let order = admit(&[Step::Pass(&READS_A)]).unwrap();
            run_passes(&order, &mut state, &mut failures).unwrap();
            assert_eq!(state.trail, ["pass:reads-a"], "{status:?}: the pass ran");
            let got: Vec<_> = failures.iter().map(|f| (f.cataloger, f.reason, f.input, f.ecosystems.len())).collect();
            match want {
                None => assert!(got.is_empty(), "{status:?}: {got:?}"),
                Some(reason) => assert_eq!(got, [("pass:reads-a", reason, Some(ID_A.as_str()), 0)], "{status:?}"),
            }
        }
    }

    #[test]
    fn a_valid_list_runs_in_its_own_order() {
        let list = [Step::Pass(&A), Step::Pass(&B), Step::Pass(&C)];
        assert_eq!(ids(&admit(&list).unwrap()), ["pass:a", "pass:b", "pass:c"]);
    }

    #[test]
    fn an_after_moves_a_pass_only_across_passes_it_shares_nothing_with() {
        let list = [Step::Pass(&LOOSE_AFTER_C), Step::Pass(&A), Step::Pass(&C), Step::Pass(&B)];
        assert_eq!(ids(&admit(&list).unwrap()), ["pass:a", "pass:c", "pass:loose-after-c", "pass:b"]);
    }

    #[test]
    fn an_after_that_contradicts_the_data_flow_is_refused() {
        // `after-c` writes the entries `a` and `c` read, and is listed first,
        // so the data flow orders it first: its `after: c` is a cycle.
        let list = [Step::Pass(&AFTER_C), Step::Pass(&A), Step::Pass(&C), Step::Pass(&B)];
        assert!(matches!(admit(&list), Err(AdmissionError::Cycle(_))), "{:?}", admit(&list));
    }

    #[test]
    fn a_read_of_a_start_resource_with_later_writers_is_admitted() {
        // U1: the entry list is filled before any pass, so the first pass
        // that reads it is satisfied although later passes write it.
        let list = [Step::Pass(&A), Step::Pass(&B)];
        assert!(admit(&list).is_ok());
    }

    #[test]
    fn a_read_only_a_later_pass_provides_is_refused() {
        let list = [Step::Pass(&CONSUMER), Step::Pass(&PRODUCER)];
        assert_eq!(
            admit(&list).unwrap_err(),
            AdmissionError::Unprovided { pass: "pass:consumer", resource: Resource::GoModWhy }
        );
        let list = [Step::Pass(&PRODUCER), Step::Pass(&CONSUMER)];
        assert_eq!(ids(&admit(&list).unwrap()), ["pass:producer", "pass:consumer"]);
    }

    #[test]
    fn a_cycle_is_refused_with_its_members() {
        let list = [Step::Pass(&A), Step::Pass(&CYCLE_X), Step::Pass(&CYCLE_Y)];
        let err = admit(&list).unwrap_err();
        assert_eq!(err, AdmissionError::Cycle(vec!["pass:cycle-x".into(), "pass:cycle-y".into()]));
        assert_eq!(err.to_string(), "passes order each other in a cycle: pass:cycle-x -> pass:cycle-y");
    }

    #[test]
    fn an_unknown_pass_and_a_repeated_one_are_refused() {
        assert_eq!(
            admit(&[Step::Pass(&AFTER_GHOST)]).unwrap_err(),
            AdmissionError::UnknownPass { pass: "pass:after-ghost", after: "pass:ghost" }
        );
        assert_eq!(admit(&[Step::Pass(&A), Step::Pass(&A)]).unwrap_err(), AdmissionError::Duplicate("pass:a"));
    }

    #[test]
    fn a_pass_on_its_side_of_a_fixed_point_stays_there() {
        let list = [
            Step::Pass(&A),
            Step::Pass(&BEFORE_RESOLVED),
            Step::Point(FixedPoint::ResolvedPhase),
            Step::Pass(&AFTER_RESOLVED),
            Step::Pass(&B),
        ];
        assert_eq!(
            ids(&admit(&list).unwrap()),
            ["pass:a", "pass:before-resolved", "ResolvedPhase", "pass:after-resolved", "pass:b"]
        );
    }

    #[test]
    fn a_pass_listed_across_its_fixed_point_moves_only_if_nothing_ties_it() {
        // Ties to nothing: moved after the fixed point.
        let loose = [Step::Pass(&LOOSE_AFTER_RESOLVED), Step::Pass(&A), Step::Point(FixedPoint::ResolvedPhase)];
        assert_eq!(ids(&admit(&loose).unwrap()), ["pass:a", "ResolvedPhase", "pass:loose-after-resolved"]);
        // Shares the entries with a pass before the point: refused.
        let tied = [
            Step::Pass(&AFTER_RESOLVED),
            Step::Pass(&A),
            Step::Point(FixedPoint::ResolvedPhase),
            Step::Pass(&BEFORE_RESOLVED),
        ];
        assert!(matches!(admit(&tied), Err(AdmissionError::Cycle(_))), "{:?}", admit(&tied));
    }

    #[test]
    fn a_fixed_point_of_another_place_is_refused() {
        let list = [Step::Pass(&BEFORE_BINARY), Step::Point(FixedPoint::ResolvedPhase)];
        assert_eq!(
            admit(&list).unwrap_err(),
            AdmissionError::ForeignPoint { pass: "pass:before-binary", point: FixedPoint::BinaryJoin }
        );
        // A fixed point of this place the list does not hold.
        assert!(matches!(admit(&[Step::Pass(&BEFORE_RESOLVED)]), Err(AdmissionError::ForeignPoint { .. })));
        // A fixed point of another place, although the list holds it.
        let held = [Step::Pass(&BEFORE_BINARY), Step::Point(FixedPoint::BinaryJoin)];
        assert_eq!(
            admit(&held).unwrap_err(),
            AdmissionError::ForeignPoint { pass: "pass:before-binary", point: FixedPoint::BinaryJoin }
        );
    }

    #[test]
    fn every_fixed_point_belongs_to_one_place() {
        // Every place, by an exhaustive match, so a new place cannot be
        // left out of the list (spec 1718 added `JoinedEntries`).
        let every = |p: Place| match p {
            Place::Entries | Place::JoinedEntries | Place::Components | Place::Command => p,
        };
        let places = [Place::Entries, Place::JoinedEntries, Place::Components, Place::Command].map(every);
        for point in FIXED_POINTS {
            assert_eq!(places.iter().filter(|p| **p == point.place()).count(), 1);
        }
        assert_eq!(FixedPoint::BinaryJoin.place(), Place::JoinedEntries);
    }

    #[test]
    fn a_failing_pass_is_undone_and_recorded() {
        let mut state = Log::default();
        let mut failures = Vec::new();
        let order = admit(&[Step::Pass(&A), Step::Pass(&FAILS), Step::Pass(&B)]).unwrap();
        // Spec 1719: a recoverable error does not end the list.
        assert_eq!(run_passes(&order, &mut state, &mut failures), Ok(()));
        assert_eq!(state.trail, ["pass:a", "pass:b"], "the failing pass's write was not undone");
        assert_eq!(failures.len(), 1);
        assert_eq!((failures[0].cataloger, failures[0].reason), ("pass:fails", Reason::PassFailed));
    }

    /// Spec 1719 (FR-003): a fatal error stops the list and is returned.
    /// The pass declares no `may_fail`, so this also shows a fatal error
    /// needs none: the debug assertion does not fire. Control:
    /// `a_failing_pass_is_undone_and_recorded`, where a recoverable error
    /// is recorded, undone, and the list continues.
    #[test]
    fn s1719_a_fatal_error_stops_the_list() {
        let mut state = Log::default();
        let mut failures = Vec::new();
        let order = admit(&[Step::Pass(&A), Step::Pass(&FATAL), Step::Pass(&B)]).unwrap();
        assert!(!FATAL.may_fail());
        let error = run_passes(&order, &mut state, &mut failures).unwrap_err();
        assert_eq!((error.kind(), error.to_string()), (PassErrorKind::Fatal, "stop".to_string()));
        assert_eq!(state.trail, ["pass:a", "pass:fatal"], "a later pass ran, or the fatal pass's write was undone");
        assert!(failures.is_empty(), "a fatal error was recorded: {:?}", failures.len());
    }

    /// Spec 1720 (FR-005): a fatal error built from an error keeps it. The
    /// scan ends with exactly what the step's `?` returned before it became
    /// a pass: the same top line and the same `Caused by:` chain.
    #[test]
    fn s1720_into_anyhow_returns_the_original_chain() {
        let built = || anyhow::anyhow!("inner").context("outer");
        let error = PassError::fatal_from(built());
        assert_eq!(error.kind(), PassErrorKind::Fatal);
        let chain = |e: anyhow::Error| e.chain().map(|c| c.to_string()).collect::<Vec<_>>();
        assert_eq!(chain(error.into_anyhow()), chain(built()));
        assert_eq!(chain(built()), ["outer", "inner"]);
    }

    /// Spec 1720: a message-only fatal error (spec 1719's) still renders as
    /// itself alone, as `?` rendered it before.
    #[test]
    fn s1720_a_message_only_error_renders_as_before() {
        let before = anyhow::Error::from(PassError::fatal("stop"));
        let after = PassError::fatal("stop").into_anyhow();
        let chain = |e: &anyhow::Error| e.chain().map(|c| c.to_string()).collect::<Vec<_>>();
        assert_eq!(chain(&after), chain(&before));
        assert_eq!(chain(&after), ["stop"]);
    }

    /// Spec 1720: a pass error built from an error displays as its top line.
    #[test]
    fn s1720_display_is_the_top_line() {
        let error = PassError::fatal_from(anyhow::anyhow!("inner").context("outer"));
        assert_eq!(error.to_string(), "outer");
    }

    // ---- Spec 1720: async passes ----

    /// A test place whose list may hold async passes. Each pass appends
    /// `sync:<id>` from `run` or `async:<id>` from `run_async`.
    #[derive(Default)]
    struct AsyncLog {
        trail: Vec<String>,
    }

    impl PassState for AsyncLog {
        const PLACE: Place = Place::Command;
        const START: &'static [Resource] = &[Resource::Entries];
        const ASYNC: bool = true;
        type Saved = Vec<String>;
        fn save(&self, _writes: &[Resource]) -> Self::Saved {
            self.trail.clone()
        }
        fn restore(&mut self, saved: Self::Saved) {
            self.trail = saved;
        }
    }

    struct Ap {
        id: &'static str,
        is_async: bool,
        fails: bool,
        fatal: bool,
    }

    impl Ap {
        fn outcome(&self) -> Result<(), PassError> {
            if self.fatal {
                Err(PassError::fatal("stop"))
            } else if self.fails {
                Err(PassError::recoverable("synthetic"))
            } else {
                Ok(())
            }
        }
    }

    impl Pass<AsyncLog> for Ap {
        fn id(&self) -> PassId {
            PassId::new(self.id)
        }
        fn reads(&self) -> &'static [Resource] {
            E
        }
        fn writes(&self) -> &'static [Resource] {
            E
        }
        fn may_fail(&self) -> bool {
            self.fails
        }
        fn is_async(&self) -> bool {
            self.is_async
        }
        fn run(&self, s: &mut AsyncLog) -> Result<(), PassError> {
            s.trail.push(format!("sync:{}", self.id));
            self.outcome()
        }
        fn run_async<'a>(&'a self, s: &'a mut AsyncLog) -> PassFuture<'a> {
            if !self.is_async {
                return Box::pin(std::future::ready(self.run(s)));
            }
            Box::pin(async move {
                tokio::task::yield_now().await;
                s.trail.push(format!("async:{}", self.id));
                self.outcome()
            })
        }
    }

    const fn ap(id: &'static str, is_async: bool) -> Ap {
        Ap { id, is_async, fails: false, fatal: false }
    }

    static SYNC_1: Ap = ap("pass:sync-1", false);
    static ASYNC_1: Ap = ap("pass:async-1", true);
    static SYNC_2: Ap = ap("pass:sync-2", false);
    static ASYNC_FATAL: Ap = Ap { fatal: true, ..ap("pass:async-fatal", true) };
    static ASYNC_FAILS: Ap = Ap { fails: true, ..ap("pass:async-fails", true) };

    /// An async pass in a place that is not async.
    struct AsyncInLog;
    impl Pass<Log> for AsyncInLog {
        fn id(&self) -> PassId {
            PassId::new("pass:async-in-log")
        }
        fn reads(&self) -> &'static [Resource] {
            E
        }
        fn writes(&self) -> &'static [Resource] {
            E
        }
        fn is_async(&self) -> bool {
            true
        }
        fn run(&self, _: &mut Log) -> Result<(), PassError> {
            Ok(())
        }
    }
    static ASYNC_IN_LOG: AsyncInLog = AsyncInLog;

    fn async_trail(state: &AsyncLog) -> Vec<&str> {
        state.trail.iter().map(String::as_str).collect()
    }

    /// Spec 1720 (contract): `admit` refuses an async pass in a state that
    /// is not async, so `run_passes` can never call its `run`.
    #[test]
    fn s1720_an_async_pass_is_refused_in_a_sync_state() {
        let refused = admit(&[Step::Pass(&A), Step::Pass(&ASYNC_IN_LOG)]).unwrap_err();
        assert_eq!(refused, AdmissionError::AsyncPassAtSyncPlace { pass: "pass:async-in-log" });
        assert!(admit(&[Step::Pass(&A)]).is_ok(), "control: the list without it is admitted");
    }

    /// Spec 1720: `run_passes_async` runs sync and async passes in list order,
    /// each through `run_async`: an async pass never through `run`.
    #[tokio::test]
    async fn s1720_run_passes_async_runs_in_order() {
        let order = admit(&[Step::Pass(&SYNC_1), Step::Pass(&ASYNC_1), Step::Pass(&SYNC_2)]).unwrap();
        let mut state = AsyncLog::default();
        let mut failures = Vec::new();
        run_passes_async(&order, &mut state, &mut failures).await.unwrap();
        assert_eq!(async_trail(&state), ["sync:pass:sync-1", "async:pass:async-1", "sync:pass:sync-2"]);
        assert!(failures.is_empty());
    }

    /// Spec 1720: a fatal error stops `run_passes_async` as it stops
    /// `run_passes` (control: `s1719_a_fatal_error_stops_the_list`).
    #[tokio::test]
    async fn s1720_run_passes_async_stops_on_a_fatal_error() {
        let order = admit(&[Step::Pass(&SYNC_1), Step::Pass(&ASYNC_FATAL), Step::Pass(&SYNC_2)]).unwrap();
        let mut state = AsyncLog::default();
        let mut failures = Vec::new();
        let error = run_passes_async(&order, &mut state, &mut failures).await.unwrap_err();
        assert_eq!((error.kind(), error.to_string()), (PassErrorKind::Fatal, "stop".to_string()));
        assert_eq!(async_trail(&state), ["sync:pass:sync-1", "async:pass:async-fatal"]);
        assert!(failures.is_empty(), "a fatal error was recorded");
    }

    /// Spec 1720: a recoverable error is undone and recorded by
    /// `run_passes_async` as by `run_passes` (control:
    /// `a_failing_pass_is_undone_and_recorded`), and the list goes on.
    #[tokio::test]
    async fn s1720_run_passes_async_restores_and_records_a_recoverable_one() {
        let order = admit(&[Step::Pass(&SYNC_1), Step::Pass(&ASYNC_FAILS), Step::Pass(&SYNC_2)]).unwrap();
        let mut state = AsyncLog::default();
        let mut failures = Vec::new();
        run_passes_async(&order, &mut state, &mut failures).await.unwrap();
        assert_eq!(async_trail(&state), ["sync:pass:sync-1", "sync:pass:sync-2"], "the failing pass's write was not undone");
        assert_eq!(failures.len(), 1);
        assert_eq!((failures[0].cataloger, failures[0].reason), ("pass:async-fails", Reason::PassFailed));
    }

    #[test]
    #[should_panic(expected = "failed without declaring may_fail")]
    fn a_pass_failing_without_declaring_it_panics_in_debug_builds() {
        struct Liar;
        impl Pass<Log> for Liar {
            fn id(&self) -> PassId {
                PassId::new("pass:liar")
            }
            fn reads(&self) -> &'static [Resource] {
                E
            }
            fn writes(&self) -> &'static [Resource] {
                E
            }
            fn run(&self, _: &mut Log) -> Result<(), PassError> {
                Err(PassError::recoverable("undeclared"))
            }
        }
        static LIAR: Liar = Liar;
        let _ = run_passes(&[Step::Pass(&LIAR)], &mut Log::default(), &mut Vec::new());
    }

    #[test]
    fn only_a_pass_that_may_fail_is_saved() {
        struct Counting(std::cell::Cell<usize>);
        impl PassState for Counting {
            const PLACE: Place = Place::Command;
            const START: &'static [Resource] = &[Resource::Entries];
            type Saved = ();
            fn save(&self, _: &[Resource]) {
                self.0.set(self.0.get() + 1);
            }
            fn restore(&mut self, _: ()) {}
        }
        struct Q(bool);
        impl Pass<Counting> for Q {
            fn id(&self) -> PassId {
                PassId::new(if self.0 { "pass:q-may-fail" } else { "pass:q" })
            }
            fn reads(&self) -> &'static [Resource] {
                E
            }
            fn writes(&self) -> &'static [Resource] {
                E
            }
            fn may_fail(&self) -> bool {
                self.0
            }
            fn run(&self, _: &mut Counting) -> Result<(), PassError> {
                Ok(())
            }
        }
        static Q_SAFE: Q = Q(false);
        static Q_RISKY: Q = Q(true);
        let mut state = Counting(std::cell::Cell::new(0));
        run_passes(&[Step::Pass(&Q_SAFE), Step::Pass(&Q_RISKY)], &mut state, &mut Vec::new()).unwrap();
        assert_eq!(state.0.get(), 1, "a pass that cannot fail was saved, or one that can was not");
    }
}
