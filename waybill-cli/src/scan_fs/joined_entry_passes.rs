//! Spec 1718 (#1483 item 5, part 2b): the scan's outer function's entries
//! stage, as declared passes.
//!
//! Contract: `specs/1718-entries-pass-hooks/contracts/joined-entry-passes.md`.
//!
//! The stage runs from the binary tier's join to the conversion, over
//! [`JoinedEntryState`], at [`Place::JoinedEntries`]. Each pass wraps what
//! the outer function did, in the base commit's order
//! (`measurements/steps.md`, research R1).
//!
//! A cataloger's output enters the stage at one pass, which alone declares
//! that cataloger (clarification 1): `binary-join` for the binary tier,
//! `installed-lib-resolve` for the installed-library records, and
//! `licence-attach` for the licence files. Every later pass reads the
//! stage's state, never a cataloger, so a missing producer is recorded once.
//! Summaries of the finished state (C228, the coverage wire forms, the
//! test-scope inputs, the inventory evidence) are not passes; the outer
//! function computes them after the list runs (clarification 2).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

use super::archive::ArchiveFindings;
use super::binary;
use super::binary::embedded_paths::EmbeddedPathFinding;
use super::catalog::inputs::{input_state, Availability, CatalogerStatus};
use super::catalog::passes::{Anchor, FixedPoint, Pass, PassError, PassId, PassState, Place, Resource, Step};
use super::catalog::CatalogerId;
use super::library_identity;
use super::package_db;
use super::package_db::installed_lib::resolve::{FilePackageOwners, OsClaims};
use super::package_db::PackageDbEntry;
use super::test_scope::{InstalledTree, TestDeclarations};
use super::walk_registry::ReaderId;
use super::ScanMode;

/// What the entries stage reads and writes. The outer function moves its
/// locals in before the list runs and takes them back after.
#[derive(Debug)]
pub(crate) struct JoinedEntryState {
    pub(crate) entries: Vec<PackageDbEntry>,
    /// The binary tier's output; `binary-join` takes it.
    pub(crate) binary_tier: binary::TierResult,
    /// `installed_lib::RECORDS`; `installed-lib-resolve` takes it.
    pub(crate) installed_lib_records: package_db::installed_lib::Phase1,
    /// `licence_files::FILES`; `licence-attach` takes it.
    pub(crate) licence_files: Vec<package_db::licence_files::LicenceFile>,
    pub(crate) root: PathBuf,
    pub(crate) scan_mode: ScanMode,
    pub(crate) os_claimed_paths: HashSet<PathBuf>,
    #[cfg(unix)]
    pub(crate) os_claimed_inodes: HashSet<(u64, u64)>,
    /// C264, holding Homebrew's counts when the stage starts.
    pub(crate) licence_coverage: package_db::licence_files::attach::Coverage,
    /// What became of each cataloger in this scan's dispatch.
    pub(crate) statuses: BTreeMap<CatalogerId, CatalogerStatus>,
    /// Spec 1962: the identity catalog the scan uses (library names).
    pub(crate) identity: &'static crate::scan_fs::binary::identity::IdentityCatalog,
    // Written by the passes.
    pub(crate) binary_start: usize,
    pub(crate) installed_tree: InstalledTree,
    pub(crate) binary_test_inputs_skipped: Vec<PathBuf>,
    pub(crate) embedded_findings: BTreeMap<String, EmbeddedPathFinding>,
    pub(crate) owned_binaries: Vec<binary::owned::OwnedBinary>,
    pub(crate) archives: ArchiveFindings,
    pub(crate) archive_entries: Vec<PackageDbEntry>,
    pub(crate) installed_lib_coverage: Option<package_db::installed_lib::resolve::Coverage>,
    /// Spec 2008 (#2156): what `pass:installed-lib-resolve` recorded as lost.
    /// It runs after the pilot's sink was attached, so `scan_path` attaches
    /// this one after the passes.
    pub(crate) installed_lib_losses: crate::scan_fs::catalog::losses::Sink,
    pub(crate) file_attributions: BTreeMap<String, BTreeSet<String>>,
    pub(crate) test_declarations: TestDeclarations,
    pub(crate) file_owners: FilePackageOwners,
    pub(crate) therock_sysdeps_owners: Vec<((String, String), Vec<String>)>,
    pub(crate) python_owned_coverage: Option<binary::owned::OwnedBinaryCoverage>,
}

impl JoinedEntryState {
    /// The state as the stage starts: the read inputs in, every value a
    /// pass writes empty.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        entries: Vec<PackageDbEntry>,
        binary_tier: binary::TierResult,
        installed_lib_records: package_db::installed_lib::Phase1,
        licence_files: Vec<package_db::licence_files::LicenceFile>,
        root: PathBuf,
        scan_mode: ScanMode,
        os_claimed_paths: HashSet<PathBuf>,
        #[cfg(unix)] os_claimed_inodes: HashSet<(u64, u64)>,
        licence_coverage: package_db::licence_files::attach::Coverage,
        statuses: BTreeMap<CatalogerId, CatalogerStatus>,
        identity: &'static crate::scan_fs::binary::identity::IdentityCatalog,
    ) -> Self {
        JoinedEntryState {
            entries,
            binary_tier,
            installed_lib_records,
            licence_files,
            root,
            scan_mode,
            os_claimed_paths,
            #[cfg(unix)]
            os_claimed_inodes,
            licence_coverage,
            statuses,
            identity,
            binary_start: 0,
            installed_tree: InstalledTree::NotRecognised,
            binary_test_inputs_skipped: Vec::new(),
            embedded_findings: BTreeMap::new(),
            owned_binaries: Vec::new(),
            archives: ArchiveFindings::default(),
            archive_entries: Vec::new(),
            installed_lib_coverage: None,
            installed_lib_losses: crate::scan_fs::catalog::losses::Sink::default(),
            file_attributions: BTreeMap::new(),
            test_declarations: TestDeclarations::default(),
            file_owners: FilePackageOwners::new(),
            therock_sysdeps_owners: Vec::new(),
            python_owned_coverage: None,
        }
    }

    fn os_claims(&self) -> OsClaims<'_> {
        OsClaims {
            paths: &self.os_claimed_paths,
            #[cfg(unix)]
            inodes: &self.os_claimed_inodes,
        }
    }

    /// Whether a declared producer's output can be read (`input_state`).
    fn readable(&self, producer: CatalogerId) -> bool {
        matches!(input_state(self.status(producer)).0, Availability::Readable)
    }
}

impl PassState for JoinedEntryState {
    const PLACE: Place = Place::JoinedEntries;
    const START: &'static [Resource] = &[
        Resource::Entries,
        Resource::BinaryTier,
        Resource::InstalledLibRecords,
        Resource::LicenceFiles,
        Resource::Root,
        Resource::ScanMode,
        Resource::OsClaims,
        Resource::LicenceCoverage,
        Resource::IdentityCatalog,
    ];
    const INPUTS: &'static [CatalogerId] = &[ReaderId::BINARY_TIER, ReaderId::INSTALLED_LIB, ReaderId::LICENCE_FILES];
    /// No entries-stage pass may fail (FR-010, `measurements/steps.md`):
    /// none returns an error, so nothing is ever saved or restored.
    type Saved = ();
    fn save(&self, _writes: &[Resource]) -> Self::Saved {}
    fn restore(&mut self, _saved: Self::Saved) {}
    fn status(&self, producer: CatalogerId) -> Option<CatalogerStatus> {
        self.statuses.get(&producer).copied()
    }
}

/// A pass whose declarations are constants and whose body is a function.
struct Simple {
    id: &'static str,
    reads: &'static [Resource],
    writes: &'static [Resource],
    inputs: &'static [CatalogerId],
    after: &'static [Anchor],
    run: fn(&mut JoinedEntryState),
}

impl Pass<JoinedEntryState> for Simple {
    fn id(&self) -> PassId {
        PassId::new(self.id)
    }
    fn reads(&self) -> &'static [Resource] {
        self.reads
    }
    fn writes(&self) -> &'static [Resource] {
        self.writes
    }
    fn inputs(&self) -> &'static [CatalogerId] {
        self.inputs
    }
    fn after(&self) -> &'static [Anchor] {
        self.after
    }
    fn run(&self, state: &mut JoinedEntryState) -> Result<(), PassError> {
        (self.run)(state);
        Ok(())
    }
}

use Resource::{
    ArchiveEntries, Archives, BinaryStart, BinaryTestInputsSkipped, BinaryTier, EmbeddedFindings, Entries,
    FileAttributions, FileOwners, IdentityCatalog, InstalledLibCoverage, InstalledLibRecords, InstalledTree as InstalledTreeRes,
    LicenceCoverage, LicenceFiles, OsClaims as OsClaimsRes, OwnedBinaries, PythonOwnedCoverage, Root,
    ScanMode as ScanModeRes, TestDeclarations as TestDeclarationsRes, TherockSysdepsOwners,
};

/// Spec 1699: the binary tier's output joins the entries, where it always
/// has. Its entries follow the readers'; its facts become the stage's
/// state; its archives' own entries are held back to the end (spec 1683).
/// A missing tier is an empty one (FR-005).
static BINARY_JOIN: Simple = Simple {
    id: "pass:binary-join",
    reads: &[Entries, BinaryTier, InstalledLibRecords, Root, ScanModeRes, OsClaimsRes],
    writes: &[
        Entries,
        BinaryStart,
        EmbeddedFindings,
        OwnedBinaries,
        Archives,
        ArchiveEntries,
        InstalledTreeRes,
        BinaryTestInputsSkipped,
    ],
    inputs: &[ReaderId::BINARY_TIER],
    after: &[Anchor::Point(FixedPoint::BinaryJoin)],
    run: |s| {
        let tier = std::mem::take(&mut s.binary_tier);
        let tier = if s.readable(ReaderId::BINARY_TIER) { tier } else { binary::TierResult::default() };
        s.binary_start = s.entries.len();
        s.installed_tree = match &tier.test_inputs {
            Some(outcome) => outcome.installed_tree,
            // The tier did not run (`--no-binary-scan=all`). The
            // test-scope pass still needs to know what the tree is.
            None => binary::installed_tree(s.scan_mode, &s.installed_lib_records, &s.root, &s.os_claims()),
        };
        if let Some(outcome) = tier.test_inputs {
            s.binary_test_inputs_skipped = outcome.skipped;
        }
        s.embedded_findings = tier.embedded_findings;
        s.owned_binaries = tier.owned;
        s.entries.extend(tier.entries);
        s.archives = tier.archives;
        s.archive_entries = std::mem::take(&mut s.archives.components);
        if !s.binary_test_inputs_skipped.is_empty() {
            tracing::info!(
                target: "waybill::scan_fs",
                skipped = s.binary_test_inputs_skipped.len(),
                "binary scan: skipped binaries under test-input directories \
                 (test, tests, unittests, Inputs); --include-test-binaries reads them (#1524)"
            );
        }
    },
};

/// Spec 1531 (#1531, research R2/R4): installed-library entries. They need
/// the OS-package claims (FR-015) and the binary file components (FR-010).
/// They go in ahead of the binary entries so that an identical
/// embedded-version match merges into them, keeping their tier and source
/// mechanism. Missing records are none (FR-005).
static INSTALLED_LIB_RESOLVE: Simple = Simple {
    id: "pass:installed-lib-resolve",
    reads: &[Entries, BinaryStart, InstalledLibRecords, Root, OsClaimsRes, EmbeddedFindings, IdentityCatalog],
    writes: &[Entries, InstalledLibCoverage, FileAttributions, TestDeclarationsRes],
    inputs: &[ReaderId::INSTALLED_LIB],
    after: &[],
    run: |s| {
        let records = std::mem::take(&mut s.installed_lib_records);
        let records =
            if s.readable(ReaderId::INSTALLED_LIB) { records } else { package_db::installed_lib::Phase1::default() };
        let (resolved, losses) = crate::scan_fs::catalog::losses::during(|| {
            package_db::installed_lib::resolve::resolve(
                records,
                &s.root,
                &s.os_claims(),
                &s.entries[s.binary_start..],
                &s.embedded_findings,
                s.identity,
            )
        });
        s.installed_lib_coverage = resolved.coverage;
        s.installed_lib_losses = losses;
        s.entries.splice(s.binary_start..s.binary_start, resolved.entries);
        s.file_attributions = resolved.file_attributions;
        s.test_declarations = resolved.tests;
    },
};

/// Spec 1645 (#1662): a curated match and a record naming one library
/// differently become one component.
static LIBRARY_IDENTITY: Simple = Simple {
    id: "pass:library-identity",
    reads: &[Entries, IdentityCatalog],
    writes: &[Entries],
    inputs: &[],
    after: &[],
    run: |s| {
        library_identity::reconcile(&mut s.entries, false, s.identity);
    },
};

/// Spec 1685 (#1527): a bundled-library fingerprint on a file a record lists
/// joins the record's component (FR-003, FR-013).
static LIBRARY_FINGERPRINTS: Simple = Simple {
    id: "pass:library-fingerprints",
    reads: &[Entries, IdentityCatalog],
    writes: &[Entries],
    inputs: &[],
    after: &[],
    run: |s| {
        library_identity::reconcile_fingerprints(&mut s.entries, s.identity);
    },
};

/// Spec 1705 (#1894), spec 1714 FR-018: the packages that own each
/// attributed file, after the reconciliations above have settled its PURL.
/// They contain it (`contain-listed`, after pip ownership); no `dependsOn`
/// edge is added.
static FILE_PACKAGE_OWNERS: Simple = Simple {
    id: "pass:file-package-owners",
    reads: &[Entries, FileAttributions, InstalledLibCoverage],
    writes: &[FileOwners, InstalledLibCoverage],
    inputs: &[],
    after: &[],
    run: |s| {
        let (owners, containment) =
            package_db::installed_lib::resolve::file_package_owners(&s.entries, &s.file_attributions);
        s.file_owners = owners;
        if let Some(c) = s.installed_lib_coverage.as_mut() {
            c.file_package_containment = containment;
        }
    },
};

/// Spec 1705 (#1541): TheRock's manifest, joined to the binaries and records
/// above. Nothing happens without the manifest.
static THEROCK_JOIN: Simple = Simple {
    id: "pass:therock-join",
    reads: &[Entries, EmbeddedFindings, Root],
    writes: &[Entries, TherockSysdepsOwners],
    inputs: &[],
    after: &[],
    run: |s| {
        let therock = package_db::therock::join::join(&mut s.entries, &s.embedded_findings, &s.root);
        s.therock_sysdeps_owners = therock.map(|o| o.sysdeps_owners).unwrap_or_default();
    },
};

/// Spec 1705 (#1820): a bundled tree joins a same-named record only when the
/// record lists the binary it is compiled into.
static JOIN_BUNDLED: Simple = Simple {
    id: "pass:join-bundled",
    reads: &[Entries, Root],
    writes: &[Entries],
    inputs: &[],
    after: &[],
    run: |s| {
        package_db::installed_lib::resolve::join_bundled(&mut s.entries, &s.root);
    },
};

/// Spec 1536 (#1567): each binary only a `RECORD` claims goes under its
/// package, with its identifications and edges (C230).
static OWNED_BINARIES: Simple = Simple {
    id: "pass:owned-binaries",
    reads: &[Entries, OwnedBinaries],
    writes: &[Entries, PythonOwnedCoverage],
    inputs: &[],
    after: &[],
    run: |s| {
        s.python_owned_coverage = binary::owned::attach(&mut s.entries, &s.owned_binaries);
    },
};

/// Spec 1714 (#1914) US3: a binary built wholly from one vendored tree is
/// owned by the project that vendors it, when nothing above owns it.
static VENDORED_OWNERS: Simple = Simple {
    id: "pass:vendored-owners",
    reads: &[Entries, EmbeddedFindings, FileOwners, Root],
    writes: &[Entries, FileOwners],
    inputs: &[],
    after: &[],
    run: |s| {
        let vendored = package_db::installed_lib::vendored::vendored_owners(
            &mut s.entries,
            &s.embedded_findings,
            &mut s.file_owners,
            &s.root,
        );
        if vendored != package_db::installed_lib::vendored::VendoredCoverage::default() {
            tracing::info!(
                target: "waybill::scan_fs",
                owned = vendored.owned,
                no_record = vendored.no_record,
                ambiguous = vendored.ambiguous,
                already_owned = vendored.already_owned,
                not_a_library = vendored.not_a_library,
                "vendored-tree builds (spec 1714)"
            );
        }
    },
};

/// Spec 1714 (FR-011, FR-018): TheRock's renamed system libraries are
/// contained in their upstream, not linked to it by an edge.
static THEROCK_SYSDEPS_OWNERS: Simple = Simple {
    id: "pass:therock-sysdeps-owners",
    reads: &[FileOwners, TherockSysdepsOwners],
    writes: &[FileOwners],
    inputs: &[],
    after: &[],
    run: |s| {
        for (key, owners) in std::mem::take(&mut s.therock_sysdeps_owners) {
            s.file_owners.entry(key).or_insert(owners);
        }
    },
};

/// Spec 1714 (#1914) FR-002, FR-018: a binary its owners name is contained
/// in them: the components listing it (C227) and the records attributing
/// it. After pip ownership, which keeps its owner, and after every join
/// above, so the listings are final.
static CONTAIN_LISTED: Simple = Simple {
    id: "pass:contain-listed",
    reads: &[Entries, FileOwners, Root],
    writes: &[Entries],
    inputs: &[],
    after: &[],
    run: |s| {
        let contained = package_db::installed_lib::contain::contain_listed(&mut s.entries, &s.file_owners, &s.root);
        if contained != package_db::installed_lib::contain::ContainCoverage::default() {
            tracing::info!(
                target: "waybill::scan_fs",
                by_record = contained.by_record,
                by_listing = contained.by_listing,
                by_both = contained.by_both,
                several_owners = contained.several_owners,
                already_contained = contained.already_contained,
                "owned binaries contained in their owners (spec 1714)"
            );
        }
    },
};

/// Spec 1713 (#1900): each `<P>/share/doc/<name>/` directory's licences, on
/// the one package of that name under `<P>`. After every join above, so the
/// records are entries and their PURLs final. Missing files are none
/// (FR-005).
static LICENCE_ATTACH: Simple = Simple {
    id: "pass:licence-attach",
    reads: &[Entries, LicenceFiles, Root, LicenceCoverage],
    writes: &[Entries, LicenceCoverage],
    inputs: &[ReaderId::LICENCE_FILES],
    after: &[],
    run: |s| {
        let files = std::mem::take(&mut s.licence_files);
        let files = if s.readable(ReaderId::LICENCE_FILES) { files } else { Vec::new() };
        s.licence_coverage.merge(package_db::licence_files::attach::attach(&mut s.entries, files, &s.root));
    },
};

/// Spec 1683: the archives' own file components, after every pass over the
/// binary entries above.
static ARCHIVE_ENTRIES: Simple = Simple {
    id: "pass:archive-entries",
    reads: &[Entries, ArchiveEntries],
    writes: &[Entries],
    inputs: &[],
    after: &[],
    run: |s| {
        let archive_entries = std::mem::take(&mut s.archive_entries);
        s.entries.extend(archive_entries);
    },
};

/// The built-in list, in the base commit's order (research R1). The point
/// comes first: a pass listed before it and declared `before` it runs on
/// the readers' entries alone.
pub(crate) static JOINED_ENTRY_PASSES: &[Step<JoinedEntryState>] = &[
    Step::Point(FixedPoint::BinaryJoin),
    Step::Pass(&BINARY_JOIN),
    Step::Pass(&INSTALLED_LIB_RESOLVE),
    Step::Pass(&LIBRARY_IDENTITY),
    Step::Pass(&LIBRARY_FINGERPRINTS),
    Step::Pass(&FILE_PACKAGE_OWNERS),
    Step::Pass(&THEROCK_JOIN),
    Step::Pass(&JOIN_BUNDLED),
    Step::Pass(&OWNED_BINARIES),
    Step::Pass(&VENDORED_OWNERS),
    Step::Pass(&THEROCK_SYSDEPS_OWNERS),
    Step::Pass(&CONTAIN_LISTED),
    Step::Pass(&LICENCE_ATTACH),
    Step::Pass(&ARCHIVE_ENTRIES),
];

#[cfg(test)]
thread_local! {
    /// Passes a test appends to the built-in list on its own thread.
    pub(crate) static TEST_PASSES: std::cell::RefCell<Vec<Step<JoinedEntryState>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The list a scan runs: the built-in passes, then a test thread's.
pub(crate) fn list() -> Vec<Step<JoinedEntryState>> {
    #[allow(unused_mut)]
    let mut steps: Vec<Step<JoinedEntryState>> = JOINED_ENTRY_PASSES.to_vec();
    #[cfg(test)]
    TEST_PASSES.with(|extra| steps.extend(extra.borrow().iter().copied()));
    steps
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::catalog::failures::CatalogFailure;
    use crate::scan_fs::catalog::passes::{admit, run_passes, AdmissionError};
    use crate::scan_fs::catalog::Reason;

    fn ids(order: &[Step<JoinedEntryState>]) -> Vec<&'static str> {
        order
            .iter()
            .map(|s| match s {
                Step::Pass(p) => p.id().as_str(),
                Step::Point(_) => "point:binary-join",
            })
            .collect()
    }

    /// Guards the panic in the outer function: the built-in list is
    /// admitted, in its own order, the point first.
    #[test]
    fn s1718_the_built_in_list_is_admitted_in_its_order() {
        let order = admit(&list()).unwrap();
        assert_eq!(
            ids(&order),
            [
                "point:binary-join",
                "pass:binary-join",
                "pass:installed-lib-resolve",
                "pass:library-identity",
                "pass:library-fingerprints",
                "pass:file-package-owners",
                "pass:therock-join",
                "pass:join-bundled",
                "pass:owned-binaries",
                "pass:vendored-owners",
                "pass:therock-sysdeps-owners",
                "pass:contain-listed",
                "pass:licence-attach",
                "pass:archive-entries",
            ]
        );
    }

    /// FR-010: no entries-stage pass may fail.
    #[test]
    fn s1718_no_entries_stage_pass_may_fail() {
        for step in JOINED_ENTRY_PASSES {
            if let Step::Pass(p) = step {
                assert!(!p.may_fail(), "{}", p.id().as_str());
            }
        }
    }

    /// FR-004 (clarification 1): three passes declare a cataloger, each where
    /// its output joins; `binary-join` is anchored after the point.
    #[test]
    fn s1718_three_passes_declare_inputs_where_each_output_joins() {
        let declared: Vec<(&str, &[CatalogerId])> = JOINED_ENTRY_PASSES
            .iter()
            .filter_map(|s| match s {
                Step::Pass(p) if !p.inputs().is_empty() => Some((p.id().as_str(), p.inputs())),
                _ => None,
            })
            .collect();
        assert_eq!(
            declared,
            [
                ("pass:binary-join", &[ReaderId::BINARY_TIER][..]),
                ("pass:installed-lib-resolve", &[ReaderId::INSTALLED_LIB][..]),
                ("pass:licence-attach", &[ReaderId::LICENCE_FILES][..]),
            ]
        );
        assert_eq!(BINARY_JOIN.after(), [Anchor::Point(FixedPoint::BinaryJoin)]);
    }

    /// A test pass declared before the point.
    static BEFORE_BINARY: Simple = Simple {
        id: "pass:test-before-binary",
        reads: &[Entries],
        writes: &[Entries],
        inputs: &[],
        after: &[],
        run: |s| s.entries.push(crate::scan_fs::catalog::testing::entry("waybill-fixture-before")),
    };

    struct Before;
    impl Pass<JoinedEntryState> for Before {
        fn id(&self) -> PassId {
            BEFORE_BINARY.id()
        }
        fn reads(&self) -> &'static [Resource] {
            BEFORE_BINARY.reads
        }
        fn writes(&self) -> &'static [Resource] {
            BEFORE_BINARY.writes
        }
        fn before(&self) -> &'static [FixedPoint] {
            &[FixedPoint::BinaryJoin]
        }
        fn run(&self, s: &mut JoinedEntryState) -> Result<(), PassError> {
            BEFORE_BINARY.run(s)
        }
    }
    static BEFORE: Before = Before;

    /// FR-007: a pass listed before the point and declared `before` it runs
    /// before `binary-join`; listed after `binary-join` while reading what it
    /// writes, the anchor is a cycle and admission refuses it.
    #[test]
    fn s1718_the_point_binds_a_pass_listed_before_it() {
        let mut first: Vec<Step<JoinedEntryState>> = vec![Step::Pass(&BEFORE)];
        first.extend(JOINED_ENTRY_PASSES.iter().copied());
        let order = admit(&first).unwrap();
        let got = ids(&order);
        let at = |id: &str| got.iter().position(|x| *x == id).unwrap();
        assert!(at("pass:test-before-binary") < at("point:binary-join"), "{got:?}");
        assert!(at("point:binary-join") < at("pass:binary-join"), "{got:?}");

        let mut last: Vec<Step<JoinedEntryState>> = JOINED_ENTRY_PASSES.to_vec();
        last.push(Step::Pass(&BEFORE));
        assert!(matches!(admit(&last), Err(AdmissionError::Cycle(_))), "{:?}", admit(&last).map(|o| ids(&o)));
    }

    /// An empty state at `root`, with the given statuses.
    fn state(statuses: &[(CatalogerId, CatalogerStatus)]) -> JoinedEntryState {
        JoinedEntryState::new(
            Vec::new(),
            binary::TierResult::default(),
            package_db::installed_lib::Phase1::default(),
            Vec::new(),
            PathBuf::from("/waybill-fixture-root"),
            ScanMode::Path,
            HashSet::new(),
            #[cfg(unix)]
            HashSet::new(),
            package_db::licence_files::attach::Coverage::default(),
            statuses.iter().copied().collect(),
            crate::scan_fs::binary::identity::embedded(),
        )
    }

    fn recorded(failures: &[CatalogFailure]) -> Vec<(&'static str, Reason, Option<&'static str>)> {
        failures.iter().map(|f| (f.cataloger, f.reason, f.input)).collect()
    }

    /// FR-006 (clarification 1): each declaring pass records its producer
    /// once when the producer is deselected, lost or degraded, and nothing
    /// when it ran or a flag kept it out. No other pass records anything.
    #[test]
    fn s1718_each_declaring_pass_records_its_producer_once() {
        use CatalogerStatus::*;
        let order = admit(&list()).unwrap();
        let declaring = [
            (ReaderId::BINARY_TIER, "pass:binary-join"),
            (ReaderId::INSTALLED_LIB, "pass:installed-lib-resolve"),
            (ReaderId::LICENCE_FILES, "pass:licence-attach"),
        ];
        for (producer, pass) in declaring {
            for (status, want) in [
                (Deselected, Some(Reason::InputDeselected)),
                (Lost, Some(Reason::InputUnavailable)),
                (DeselectedDegraded, Some(Reason::InputDeselected)),
                (Degraded, Some(Reason::InputUnavailable)),
                (KeptOut, None),
                (Ran, None),
            ] {
                let mut s = state(&[(producer, status)]);
                let mut failures = Vec::new();
                run_passes(&order, &mut s, &mut failures).unwrap();
                let want: Vec<_> = want.map(|r| (pass, r, Some(producer.as_str()))).into_iter().collect();
                assert_eq!(recorded(&failures), want, "{producer:?} {status:?}");
            }
        }
    }

    /// FR-005: a declaring pass given an unavailable producer does what it
    /// does with that producer's output empty. Each state holds a non-empty
    /// output marked deselected, against the empty output marked as run.
    #[test]
    fn s1718_a_missing_input_behaves_as_an_empty_one() {
        use crate::scan_fs::package_db::licence_files::LicenceFile;
        let order = admit(&list()).unwrap();
        let fill = |s: &mut JoinedEntryState, producer: CatalogerId| {
            if producer == ReaderId::BINARY_TIER {
                s.binary_tier.entries.push(crate::scan_fs::catalog::testing::entry("waybill-fixture-bin"));
            } else if producer == ReaderId::LICENCE_FILES {
                s.licence_files.push(LicenceFile {
                    path: "share/doc/waybill-fixture-pkg/LICENSE".into(),
                    prefix: String::new(),
                    name: Some("waybill-fixture-pkg".into()),
                    content: Ok(b"SPDX-License-Identifier: MIT\n".to_vec()),
                });
            } else {
                s.installed_lib_records = package_db::installed_lib::Phase1::default();
            }
        };
        for producer in [ReaderId::BINARY_TIER, ReaderId::INSTALLED_LIB, ReaderId::LICENCE_FILES] {
            let mut missing = state(&[(producer, CatalogerStatus::Deselected)]);
            fill(&mut missing, producer);
            let mut empty = state(&[(producer, CatalogerStatus::Ran)]);
            run_passes(&order, &mut missing, &mut Vec::new()).unwrap();
            run_passes(&order, &mut empty, &mut Vec::new()).unwrap();
            missing.statuses.clear();
            empty.statuses.clear();
            assert_eq!(format!("{missing:?}"), format!("{empty:?}"), "{producer:?}");
            // Control: the same output, readable, is used.
            let mut present = state(&[(producer, CatalogerStatus::Ran)]);
            fill(&mut present, producer);
            run_passes(&order, &mut present, &mut Vec::new()).unwrap();
            present.statuses.clear();
            if producer != ReaderId::INSTALLED_LIB {
                assert_ne!(format!("{present:?}"), format!("{empty:?}"), "control: {producer:?}");
            }
        }
    }
}
