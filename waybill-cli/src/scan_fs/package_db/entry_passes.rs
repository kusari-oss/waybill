//! Spec 1704 (#1483 item 5): the central reader function's cross-reader
//! passes, declared on the pass interface (`scan_fs::catalog::passes`).
//!
//! Each runs the function it always ran, unchanged, over [`EntryPassState`].
//! `ENTRY_PASSES` lists them in the order `read_all_with` called them, and
//! `admit` derives exactly that order from their declarations
//! (`built_in_passes_sort_to_their_own_order`). What each reads and writes
//! was measured: `specs/1704-cataloger-pass-hooks/measurements/passes.md`.

use std::collections::HashSet;
use std::path::PathBuf;

use super::cmake::fetches::FetchCoverage;
use super::{GoModWhyOutcome, PackageDbEntry, ScanDiagnostics};
use crate::scan_fs::catalog::passes::{Anchor, Pass, PassError, PassId, PassState, Place, Resource, Step};
use crate::scan_fs::ScanMode;

/// What the central reader function's passes run over. `read_all_with`
/// fills it from the values it already takes, runs the passes, and takes
/// back the entries, the diagnostics and the CMake fetch accounting.
pub(crate) struct EntryPassState {
    pub(crate) entries: Vec<PackageDbEntry>,
    pub(crate) diagnostics: ScanDiagnostics,
    /// The Go reader's signals (`Resource::GoSignals`): its main modules,
    /// and the imports its sources make, in production and in tests only.
    pub(crate) go_main_modules: HashSet<String>,
    pub(crate) go_production_imports: HashSet<String>,
    pub(crate) go_test_only_imports: HashSet<String>,
    pub(crate) go_binary_main_modules: HashSet<String>,
    pub(crate) go_binary_count: usize,
    pub(crate) include_dev: bool,
    pub(crate) scan_mode: ScanMode,
    pub(crate) root: PathBuf,
    pub(crate) cmake_fetches: FetchCoverage,
    /// Written by Part C, read by Part B.
    pub(crate) go_mod_why: GoModWhyOutcome,
    /// Spec 1723: the scan's document facts, which `pass:go-mod-why` adds
    /// its outcome to.
    pub(crate) document_facts: crate::scan_fs::catalog::facts::DocumentFacts,
}

/// The written resources a failing pass is restored from.
#[derive(Default)]
pub(crate) struct Saved {
    entries: Option<Vec<PackageDbEntry>>,
    diagnostics: Option<ScanDiagnostics>,
    cmake_fetches: Option<FetchCoverage>,
    go_mod_why: Option<GoModWhyOutcome>,
    document_facts: Option<crate::scan_fs::catalog::facts::DocumentFacts>,
}

impl PassState for EntryPassState {
    const PLACE: Place = Place::Entries;
    /// Every resource but Part C's outcome is filled before the passes.
    const START: &'static [Resource] = &[
        Resource::Entries,
        Resource::Diagnostics,
        Resource::GoSignals,
        Resource::GoBinaryMainModules,
        Resource::GoBinaryCount,
        Resource::IncludeDev,
        Resource::ScanMode,
        Resource::Root,
        Resource::CmakeFetches,
        Resource::DocumentFacts,
    ];
    type Saved = Saved;

    fn save(&self, writes: &[Resource]) -> Saved {
        let has = |r: Resource| writes.contains(&r);
        Saved {
            entries: has(Resource::Entries).then(|| self.entries.clone()),
            diagnostics: has(Resource::Diagnostics).then(|| self.diagnostics.clone()),
            cmake_fetches: has(Resource::CmakeFetches).then(|| self.cmake_fetches.clone()),
            go_mod_why: has(Resource::GoModWhy).then(|| self.go_mod_why.clone()),
            document_facts: has(Resource::DocumentFacts).then(|| self.document_facts.clone()),
        }
    }

    fn restore(&mut self, saved: Saved) {
        if let Some(v) = saved.entries {
            self.entries = v;
        }
        if let Some(v) = saved.diagnostics {
            self.diagnostics = v;
        }
        if let Some(v) = saved.cmake_fetches {
            self.cmake_fetches = v;
        }
        if let Some(v) = saved.go_mod_why {
            self.go_mod_why = v;
        }
        if let Some(v) = saved.document_facts {
            self.document_facts = v;
        }
    }
}

use Resource::{
    CmakeFetches, DocumentFacts, Entries, GoBinaryCount, GoBinaryMainModules, GoModWhy, GoSignals, IncludeDev, Root,
    ScanMode as Mode,
};

/// G3: when a scan has `pkg:golang` source-tier entries from go.sum and
/// analyzed-tier entries from a binary's BuildInfo, go.sum entries the
/// BuildInfo does not confirm are tagged not linked. go.sum includes test
/// transitives and anything `go mod tidy` fetched; BuildInfo lists what the
/// linker embedded. With no Go binary the filter does nothing.
pub(crate) struct GoLinked;
impl Pass<EntryPassState> for GoLinked {
    fn id(&self) -> PassId {
        PassId::new("pass:go-linked")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries]
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        super::apply_go_linked_filter(&mut s.entries);
        Ok(())
    }
}

/// G4 (milestone 049): test-only Go entries are tagged dev, and dropped
/// without `--include-dev`. With no Go source parsed it does nothing.
pub(crate) struct GoProductionSet;
impl Pass<EntryPassState> for GoProductionSet {
    fn id(&self) -> PassId {
        PassId::new("pass:go-production-set")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries, GoSignals, IncludeDev]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries]
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        super::apply_go_production_set_filter(
            &mut s.entries,
            &s.go_production_imports,
            &s.go_test_only_imports,
            s.include_dev,
        );
        Ok(())
    }
}

/// G5: the project's own main modules, from go.mod `module` directives and
/// from binaries' BuildInfo, are dropped from the dependency list.
pub(crate) struct GoMainModule;
impl Pass<EntryPassState> for GoMainModule {
    fn id(&self) -> PassId {
        PassId::new("pass:go-main-module")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries, GoSignals, GoBinaryMainModules]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries]
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        let main_modules: HashSet<String> =
            s.go_main_modules.iter().chain(s.go_binary_main_modules.iter()).cloned().collect();
        super::apply_go_main_module_filter(&mut s.entries, &main_modules);
        Ok(())
    }
}

const AFTER_GO_FILTERS: &[Anchor] = &[
    Anchor::Pass(PassId::new("pass:go-linked")),
    Anchor::Pass(PassId::new("pass:go-production-set")),
    Anchor::Pass(PassId::new("pass:go-main-module")),
];

/// Part C (milestone 112): `go mod why -m -vendor` build-graph
/// classification over the entries G3 to G5 left. Runs when `go` is on
/// `PATH`; every failure degrades to Part B and is recorded in its
/// document fact (`GO_MOD_WHY_DOC`). Its dependence on G3 to G5 cannot be checked
/// by a hermetic scan (no `go`), so it is declared.
pub(crate) struct GoModWhyPass;
impl Pass<EntryPassState> for GoModWhyPass {
    fn id(&self) -> PassId {
        PassId::new("pass:go-mod-why")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries, DocumentFacts, GoModWhy]
    }
    fn after(&self) -> &'static [Anchor] {
        AFTER_GO_FILTERS
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        s.go_mod_why = super::apply_go_mod_why_classification(&mut s.entries);
        if let Some(status) = s.go_mod_why.status() {
            s.document_facts.insert(&super::GO_MOD_WHY_DOC, status);
        }
        Ok(())
    }
}

/// Part B (milestone 112), last of the Go passes: fallback-discovered
/// source-tier Go entries no stronger signal confirms are marked
/// `BuildInclusion::Unknown`; Part C's classified set is exempt. Then the
/// FR-013 summary line, and the milestone 050 hint for a `--path` scan with
/// go.mod and no Go binary, both of which report on the Go entries after
/// every Go pass.
pub(crate) struct GoUnknownMarkers;
impl Pass<EntryPassState> for GoUnknownMarkers {
    fn id(&self) -> PassId {
        PassId::new("pass:go-unknown-markers")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries, GoModWhy, GoSignals, GoBinaryCount, Mode]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries]
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        let unknown_marked = super::apply_go_build_inclusion_unknown_markers(&mut s.entries, &s.go_mod_why.classified);
        let outcome = &s.go_mod_why;
        if outcome.go_workspaces_found {
            tracing::info!(
                "go-mod-why classification: analyzed={} prod={} test={} \
                 not_needed={} unresolved={} unknown_marked={} \
                 workspace_modules={} skipped={} elapsed_ms={} \
                 preflight_invocations={}",
                outcome.analyzed,
                outcome.prod,
                outcome.test,
                outcome.not_needed,
                outcome.unresolved,
                unknown_marked,
                outcome.workspace_modules,
                outcome.skipped.unwrap_or("none"),
                outcome.elapsed_ms,
                outcome.preflight_invocations,
            );
        }
        if !s.go_main_modules.is_empty()
            && s.go_binary_count == 0
            && matches!(s.scan_mode, crate::scan_fs::ScanMode::Path)
        {
            let go_sum_components = s
                .entries
                .iter()
                .filter(|e| e.purl.ecosystem() == "golang" && e.sbom_tier == Some(waybill_common::types::vocab::SbomTier::Source))
                .count();
            tracing::info!(
                go_modules = s.go_main_modules.len(),
                go_sum_components,
                "no Go binary found alongside go.mod — every go.sum \
                 entry is emitted unmarked. Run `go build` and re-scan \
                 to annotate non-linked entries with waybill:not-linked.",
            );
        }
        Ok(())
    }
}

/// Milestone 169 (FR-016): when an installed-database package and the same
/// package read from an archive file collide on one PURL, the installed one
/// wins (rpm database against cached `.rpm`, opkg status against `.ipk`).
pub(crate) struct InstalledDbOverArchive;
impl Pass<EntryPassState> for InstalledDbOverArchive {
    fn id(&self) -> PassId {
        PassId::new("pass:installed-db-over-archive")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries]
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        s.entries = super::dedup_installed_db_over_archive_file(std::mem::take(&mut s.entries));
        Ok(())
    }
}

/// Spec 1538 (#1519, research R9): a conditional CMake fetch of a
/// repository another component already stands for is recorded on that
/// component. Every reader's entries are in the list by now.
pub(crate) struct CmakeFetchMerge;
impl Pass<EntryPassState> for CmakeFetchMerge {
    fn id(&self) -> PassId {
        PassId::new("pass:cmake-fetch-merge")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries, CmakeFetches, Root]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries, CmakeFetches]
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        super::cmake::fetches::merge_into_existing(&mut s.entries, &mut s.cmake_fetches, &s.root);
        Ok(())
    }
}

/// Spec 1614 (research R7.1): a search a fetch answers joins that fetch's
/// evidence, after the merge has read the fetches' declaration sites.
pub(crate) struct CmakeSearchEvidence;
impl Pass<EntryPassState> for CmakeSearchEvidence {
    fn id(&self) -> PassId {
        PassId::new("pass:cmake-search-evidence")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries, CmakeFetches]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries, CmakeFetches]
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        for (purl, file, requirement) in std::mem::take(&mut s.cmake_fetches.search_evidence) {
            if let Some(e) = s.entries.iter_mut().find(|e| e.purl.as_str() == purl) {
                if e.source_path != file && !e.extra_source_paths.contains(&file) {
                    e.extra_source_paths.push(file);
                }
                // Spec 1999 (#1551): the search's requirement is the fetch's
                // too, sorted and once each, as a search's own ranges are.
                if let Some(r) = requirement {
                    if !e.requirement_ranges.contains(&r) {
                        e.requirement_ranges.push(r);
                        e.requirement_ranges.sort();
                    }
                }
            }
        }
        Ok(())
    }
}

/// Spec 1978 (#2038): template manifests are set aside before any other
/// pass sees their entries, and listed in C342 (`templates::set_aside`).
pub(crate) struct TemplateManifests;
impl Pass<EntryPassState> for TemplateManifests {
    fn id(&self) -> PassId {
        PassId::new("pass:template-manifests")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Entries, Root, Resource::DocumentFacts]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Entries, Resource::DocumentFacts]
    }
    fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
        let found = super::templates::set_aside(&mut s.entries, &s.root);
        if !found.is_empty() {
            let mut all = s.document_facts.get(&super::identity_records::TEMPLATE_MANIFESTS_DOC).cloned().unwrap_or_default();
            all.extend(found);
            s.document_facts.insert(&super::identity_records::TEMPLATE_MANIFESTS_DOC, super::identity_records::normalised(all));
        }
        Ok(())
    }
}

/// The central reader function's passes, in the order it always ran them.
pub(crate) const ENTRY_PASSES: &[Step<EntryPassState>] = &[
    Step::Pass(&TemplateManifests),
    Step::Pass(&GoLinked),
    Step::Pass(&GoProductionSet),
    Step::Pass(&GoMainModule),
    Step::Pass(&GoModWhyPass),
    Step::Pass(&GoUnknownMarkers),
    Step::Pass(&InstalledDbOverArchive),
    Step::Pass(&CmakeFetchMerge),
    Step::Pass(&CmakeSearchEvidence),
];

#[cfg(test)]
thread_local! {
    /// Passes a test appends to this thread's list (SC-005).
    pub(crate) static TEST_PASSES: std::cell::RefCell<Vec<Step<EntryPassState>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The list `read_all_with` admits: `ENTRY_PASSES`, and in a test build
/// whatever the running test appended.
pub(crate) fn list() -> Vec<Step<EntryPassState>> {
    #[allow(unused_mut)]
    let mut steps = ENTRY_PASSES.to_vec();
    #[cfg(test)]
    TEST_PASSES.with(|extra| steps.extend(extra.borrow().iter().copied()));
    steps
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::catalog::passes::admit;

    /// Clears the entries, then fails: a scan must undo the clearing.
    struct ClearsThenFails;
    impl Pass<EntryPassState> for ClearsThenFails {
        fn id(&self) -> PassId {
            PassId::new("pass:test-clears-then-fails")
        }
        fn reads(&self) -> &'static [Resource] {
            &[Entries]
        }
        fn writes(&self) -> &'static [Resource] {
            &[Entries]
        }
        fn may_fail(&self) -> bool {
            true
        }
        fn run(&self, s: &mut EntryPassState) -> Result<(), PassError> {
            s.entries.clear();
            Err(PassError::recoverable("synthetic failure"))
        }
    }
    static CLEARS_THEN_FAILS: ClearsThenFails = ClearsThenFails;

    fn scan(root: &std::path::Path) -> crate::scan_fs::ScanResult {
        crate::scan_fs::scan_path(
            root,
            None,
            1 << 20,
            true,
            false,
            false,
            crate::scan_fs::ScanMode::Path,
            true,
            None,
            None,
            None,
            &Default::default(),
            None,
        )
        .unwrap()
    }

    fn purls(r: &crate::scan_fs::ScanResult) -> Vec<String> {
        let mut v: Vec<String> = r.components.iter().map(|c| c.purl.as_str().to_string()).collect();
        v.sort();
        v
    }

    /// SC-005: a failing pass is undone and recorded, and the verdict it
    /// leads to is `unknown`. The three formats render C255 from the same
    /// record (`failures::wire`), checked for parity by row C255.
    #[test]
    fn s1704_a_failing_pass_in_a_scan_is_undone_and_recorded() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("requirements.txt"), "waybill-fixture-py==2.0.0\n").unwrap();
        let clean = scan(dir.path());
        assert!(clean.cataloger_failures.is_empty());
        TEST_PASSES.with(|p| p.borrow_mut().push(Step::Pass(&CLEARS_THEN_FAILS)));
        let failed = scan(dir.path());
        TEST_PASSES.with(|p| p.borrow_mut().clear());
        assert_eq!(purls(&failed), purls(&clean), "the failing pass's clearing was not undone");
        assert!(!purls(&clean).is_empty());
        let recorded: Vec<(&str, &str)> =
            failed.cataloger_failures.iter().map(|f| (f.cataloger, f.reason.wire())).collect();
        assert_eq!(recorded, [("pass:test-clears-then-fails", "pass-failed")]);
        let wire = crate::scan_fs::catalog::failures::wire(&failed.cataloger_failures).unwrap();
        assert_eq!(wire, r#"[{"cataloger":"pass:test-clears-then-fails","reason":"pass-failed"}]"#);
        assert_eq!(
            crate::scan_fs::catalog::failures::Loss::of(crate::scan_fs::catalog::Reason::PassFailed),
            crate::scan_fs::catalog::failures::Loss::Failure
        );
    }

    fn ids(list: &[Step<EntryPassState>]) -> Vec<&'static str> {
        list.iter()
            .map(|s| match s {
                Step::Pass(p) => p.id().as_str(),
                Step::Point(_) => "point",
            })
            .collect()
    }

    #[test]
    fn admits_the_built_in_passes() {
        admit(ENTRY_PASSES).unwrap();
    }

    #[test]
    fn built_in_passes_sort_to_their_own_order() {
        assert_eq!(ids(&admit(ENTRY_PASSES).unwrap()), ids(ENTRY_PASSES));
    }

    #[test]
    fn no_built_in_pass_may_fail() {
        for step in ENTRY_PASSES {
            if let Step::Pass(p) = step {
                assert!(!p.may_fail(), "{}", p.id().as_str());
            }
        }
    }

    #[test]
    fn no_pass_id_is_a_cataloger_id() {
        let catalogers: Vec<&str> =
            crate::scan_fs::catalog::builtin::ALL_CATALOGERS.iter().map(|c| c.id().as_str()).collect();
        for step in ENTRY_PASSES {
            if let Step::Pass(p) = step {
                let id = p.id().as_str();
                assert!(id.starts_with("pass:"), "{id}");
                assert!(!catalogers.contains(&id), "{id}");
            }
        }
    }

    /// Part C's dependence on G3 to G5 cannot be observed without `go`
    /// (`measurements/passes.md`), so its declaration is pinned instead.
    #[test]
    fn part_c_is_declared_after_the_three_go_filters() {
        let after: Vec<&str> = GoModWhyPass
            .after()
            .iter()
            .filter_map(|a| if let Anchor::Pass(id) = a { Some(id.as_str()) } else { None })
            .collect();
        assert_eq!(after, ["pass:go-linked", "pass:go-production-set", "pass:go-main-module"]);
    }

    #[test]
    fn part_b_listed_before_part_c_is_refused() {
        // With the three filters Part C is declared after, so the only
        // thing wrong is Part B reading Part C's outcome before it exists.
        let swapped = [
            Step::Pass(&GoLinked),
            Step::Pass(&GoProductionSet),
            Step::Pass(&GoMainModule),
            Step::Pass(&GoUnknownMarkers),
            Step::Pass(&GoModWhyPass),
        ];
        assert_eq!(
            admit(&swapped).unwrap_err(),
            crate::scan_fs::catalog::passes::AdmissionError::Unprovided {
                pass: "pass:go-unknown-markers",
                resource: GoModWhy,
            }
        );
    }
}
