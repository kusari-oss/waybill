# Tasks: yocto, pants_go, golang, rpm_file and ipk_file run through the interface

**Input**: `specs/1694-five-readers-on-trait/` (spec.md, plan.md, research.md, data-model.md, contracts/walk-entries.md, quickstart.md)

**Paths**: `CLI` = `waybill-cli`, `CAT` = `CLI/src/scan_fs/catalog`, `PDB` = `CLI/src/scan_fs/package_db`, `M` = `specs/1694-five-readers-on-trait/measurements`, `FX` = `CLI/tests/fixtures/five_readers`.

**Tests**: requested by the spec (Testing section).

**Rules for every task**: fixtures use `waybill-fixture-*` names; no network (`--offline`); Python runs as `python3 -I -B`; a mutation is reverted with `cp` and checked with `cmp`; a test run that executes zero tests is a failure; no check is piped through `head`; a name filter and a `--test` selector are never combined in one nextest command.

## Phase 1: Measure (before any production change; SC-000)

- [X] T001 Write `M/consumers.md` (FR-001): for yocto, pants_go, golang, rpm_file and ipk_file, every scan-wide value taken and where it comes from; every consumer of its output between the walk and the emitters; its registration position in `build_pilot_registry` and its output position in `read_all`; and every reader `read_all` runs between the pilot's return and each of yocto's, pants_go's and golang's current call, with a statement for each of whether the moving reader reads anything it writes. Also (FR-013): every place in the five where a whole reader's result is dropped after a logged failure with nothing in the document, found with the method of `specs/1692-cataloger-errors/measurements/silent-drops.md`, with a count and file:line for each; none is fixed here. File and line throughout. Base commit `9eddd9d5`
- [X] T002 Write `CLI/tests/five_readers.rs` (file-scope `#![cfg(unix)]`, helpers in the pattern of `CLI/tests/cataloger_inputs.rs`, update variable `WAYBILL_UPDATE_FIVE_READERS_BASELINE`) with four trees written by the test: (a) a Go module with a `go.mod`, a `go.sum`, one production import and one test-only import, and a second module; (b) a Yocto layer with `conf/layer.conf`, a `.bb` recipe and a `.bbappend`; (c) a Pants Go project (`pants.toml` with `[golang] expected_version`, a BUILD file with a `go_mod` target, and what `pants_go::enrich` needs to change a component: find the shape in the existing Pants Go tests and reuse it); (d) a tree holding one `.rpm` and one `.ipk` built by the test (reuse the builders in the existing `rpm_file`/`ipk_file` tests) plus an `etc/os-release`; (e) tree (d) inside a tar at the root of an otherwise empty tree, so the inner scan runs the two readers (spec 1683). Save the three documents and sorted warnings of each to `FX/`. Decide from a first run whether `PATH` must be pinned for tree (a) so a host `go` cannot change the document, and record the decision in `M/baseline.md`
- [X] T003 In `CLI/tests/five_readers.rs` add the positive controls, asserted on the documents the baselines compare (FR-003): tree (a) has a `pkg:golang/` component, the Go graph-completeness row, and a component whose scope comes from the test-only import set; tree (b) a recipe component; tree (c) the toolchain-pin component and a component `enrich` changed; tree (d) one `pkg:rpm/` and one `pkg:opkg/` component, the rpm one carrying the distribution version from `os-release`. A control that fails means the tree is fixed and the baselines saved again
- [X] T004 Write `M/fallback-walk.md` (FR-002): when yocto's and golang's "an empty list is passed as none" second walk runs, and when it finds something the shared walk did not. Method: read both walks' depth limits and skip rules; build one tree where the second walk runs (no matching file within the shared walk's reach) and scan it; add that tree to `five_readers.rs` as a baseline. State whether any document depends on the rule
- [X] T005 Write `M/environment.md` (FR-004): every environment variable the five read (research R4's table, re-derived with `grep` over `PDB/golang`, `PDB/yocto`, `PDB/pants_go`, `PDB/rpm_file.rs`, `PDB/ipk_file.rs`, `PDB/mod.rs`), who sets it, and for the six that move, the exact accepted spellings from the code and one scan each showing the effect; and whether a hand-set `WAYBILL_MAX_RPM_BYTES` survives `scan_path`. Add to `five_readers.rs` a baseline of tree (d) scanned with the rpm size cap set below the fixture's size and with a distribution override
- [X] T006 Write `M/timing.md` (SC-007, research R9): name the largest Go corpus target, and record the scan time of it at the base commit, three runs with warm caches and `--offline`, as min, median and max, with the exact command. If the target cannot be scanned locally, say why and use the largest Go target that can
- [X] T007 Record in `M/baseline.md` the PURL types each of the five emits (read from the baseline documents, for `covers()`), the per-reader census counts `waybill repo report` gives for tree (d) at the base commit (the exact command, and the counts for `rpm_file` and `ipk_file`), the baseline file hashes and the base commit; run `five_readers.rs` without the update variable; confirm `git status` shows nothing under `CLI/src`; commit phase 1 alone

**Checkpoint**: measurements and baselines committed; no production file changed.

## Phase 2: Foundational (the mechanism; nothing observable changes)

- [X] T008 In `CAT/testing.rs` add `Behaviour::PushesDuringWalk` to the synthetic cataloger: its file callback calls `ctx.push(id, entry)` for each matched file, and its `finalize` returns one further entry
- [X] T009 Failing unit tests in `CAT/dispatch.rs`: a cataloger's pushed entries come first, then its returned ones, in the order collected; they are taken by `take_entries` at its pinned position; a cataloger that fails recoverably keeps neither; an undeclared fact discards them too; entries pushed under an identifier that is not in the list are left in the returned map; a cataloger that pushes nothing is unchanged
- [X] T010 In `CAT/dispatch.rs` give `finalize_all` the walk's per-reader output as `&mut HashMap<CatalogerId, Vec<PackageDbEntry>>`, remove each cataloger's vector from it and prepend it to that cataloger's output (research R1, `contracts/walk-entries.md`); what belongs to no cataloger stays in the map; update the pilot in `PDB/mod.rs` to pass `walker.finish()` and to take `ipk`/`rpm` from what is left (unchanged behaviour until they move)
- [X] T011 Add `rpm: &RpmReaderConfig`, `go: &GoOptions` and `distro_version: Option<&str>` to `CatalogContext` in `CAT/mod.rs`; define `GoOptions` beside the Go reader; add `rpm_config_from_env()` and `go_options_from_env()` to `CAT/context.rs` with exactly the spellings recorded in T005, and a unit test per variable for each accepted and each rejected spelling; set the fields at every context construction site (`CLI/src/scan_fs/mod.rs`, `CLI/src/report/mod.rs`, the tests in `PDB/mod.rs` and `CAT/dispatch.rs`); in `scan_path` the rpm configuration MUST be read after the lines that set the two rpm variables from its arguments (`scan_fs/mod.rs:580`–`585`), or a scan would use the previous scan's values: T005's cap and override baselines and tree (e) are the check; in `read_all` run the pilot with a copy of the context holding `distro_version`
- [X] T012 Run `cargo nextest run -p waybill --color never --test five_readers`, then the same for `cataloger_inputs`, `cataloger_errors`, `cataloger_byte_identity` and `catalog_facts_byte_identity`, each as its own command; every baseline byte-identical

**Checkpoint**: mechanism in place, no reader moved.

## Phase 3: User Story 2 - The five run only through the interface (P1)

**Goal**: 29 readers on the trait; the pilot carries 3 fields by hand.

**Independent test**: `cargo nextest run -p waybill --color never --test five_readers` after each task; `--test cataloger_reachability` at the end.

- [X] T013 [US2] yocto: `YoctoCataloger` in `PDB/yocto/mod.rs` (`covers()` from T007); `finalize` builds the three `Option` lists exactly as `read_all` does today and calls `recipe::read`; make `registration`/`extract_paths` module-private; append to `BUILTIN_CATALOGERS`; pin `ReaderId::YOCTO_LAYERS`; `read_all` takes its entries on the line it calls `recipe::read` today; remove the three fields and the by-hand blocks; baselines byte-identical
- [X] T014 [US2] pants_go: `PantsGoCataloger` and internal fact `BUILD_FILES` in `PDB/pants_go/mod.rs` (`covers()` from T007); `finalize` returns `read`'s entries and the fact (always); list the fact in `DECLARED_FACTS`; `read_all` takes the entries on the line it calls `pants_go::read` today and resolves the fact into `DbScanResult.pants_go_build_files` before the catalog's remainder is closed; remove the field and the by-hand block; baselines byte-identical
- [X] T015 [US2] golang options: first list in `M/environment.md` every caller of each function that reads one of the four variables (the three in `PDB/golang/legacy.rs` and the one at `PDB/golang/graph_resolver.rs:1174`); a read reached by a caller that has no context stays an environment read, and FR-009's list and research R4 are corrected to say so. Then give `golang::read` a `&GoOptions` parameter and `ctx.offline`; replace the three reads in `PDB/golang/legacy.rs` and the one in `PDB/golang/graph_resolver.rs` with them, parsing each raw value where it is parsed today; update the in-module tests that set those variables; baselines byte-identical (the reader is still called by hand in this commit)
- [X] T016 [US2] golang: `GolangCataloger` and internal fact `SIGNALS` in `PDB/golang/legacy.rs` (`covers()` from T007); `finalize` builds the `Option` path list as today and calls `read`; list the fact; `read_all` takes the entries and resolves the signals (default when absent) on the lines it calls `golang::read` today, leaving every use of `go_signals` after that as it is; pin `ReaderId::GOLANG`; remove the field and the by-hand block; baselines byte-identical
- [X] T017 [US2] rpm_file and ipk_file: `RpmFileCataloger` in `PDB/rpm_file.rs` and `IpkFileCataloger` in `PDB/ipk_file.rs` (`covers()` from T007); `registration` reads `ctx.rpm` and `ctx.distro_version` (ipk passes `IpkReaderConfig::default()` as today); `finalize` returns an empty output; pin both; `read_all` takes their entries on the two lines it reads the fields today; remove the two fields, the configuration built in `read_all`, and the pilot's `ipk_config`/`rpm_config`/`distro_version` parameters; baselines byte-identical, including T005's cap and override baselines
- [X] T018 [US2] Update `CLI/tests/cataloger_reachability.rs`: 29 readers; the search for calls around the interface names each of the five's real call paths, which are not all `<module>::<function>(`: `yocto::registration(`, `yocto::extract_paths(`, `yocto::recipe::read(`; `pants_go::registration(`, `pants_go::extract_paths(`, `pants_go::read(`; `golang::read(`, `golang::legacy::read(`, `golang::legacy::registration(`, `golang::legacy::extract_paths(`; `rpm_file::registration(`; `ipk_file::registration(`. Control, run before T013 and recorded in `M/baseline.md`: at the base commit the search finds every one of today's by-hand calls (10 lines in `PDB/mod.rs`); a path it does not find is a wrong needle. Allowed by name and listed in the test: `pants_go::enrich` and `yocto::manifest::read`. `SharedPilotOutput` has 3 fields; no file under `PDB/golang` reads (`env::var("NAME"` or `env::var_os("NAME"`) a variable listed as moved in `M/environment.md`, with the control that `CAT/context.rs` does (a test's `set_var`/`remove_var` is not a read); the built-in list order test in `PDB/mod.rs` names the five
- [X] T019 [US2] `read_all_with` test in `PDB/mod.rs`: with a synthetic cataloger registered under `ReaderId::RPM_FILE` that pushes during the walk and then fails, no rpm entry is in the result and the failure is recorded; the census counts for tree (d) are what they were at the base commit (record them in `M/baseline.md` in T007 and compare here)

**Checkpoint**: SC-003, SC-004.

## Phase 4: User Story 1 - Every document is what it was (P1)

- [X] T020 [US1] Add to `CLI/tests/five_readers.rs`: three scans of each tree are identical (SC-005); a tree with none of the five ecosystems carries nothing from them (the control for US3 scenario 3)
- [X] T021 [US1] Run the format golden tests and confirm `git status` shows no golden changed

## Phase 5: User Story 3 - Later steps still get what they read (P1)

- [X] T022 [US3] Write `M/mutate.py` and `M/mutations.md` (SC-006), reusing spec 1693's runner: each of the five readers' entries not taken by `read_all` (five mutations); golang's signals replaced by the default at the point `read_all` resolves them; then, one at a time, each use of the signals after that point given an empty value (graph completeness, transitive coverage, fallback count, cache warming, workspace mode, toolchain roots, production imports, test-only imports, main modules); the Pants Go paths not resolved; the rpm size cap, the distribution override and the distribution version each replaced by its default in the context; the dispatcher not prepending walked entries. Every mutation must be caught by a named test; one that survives means a control is added to `five_readers.rs` (tree changed, baseline saved again from the base commit's behaviour) or the gap is recorded with its reason

## Phase 6: Verify and document

- [X] T023 Repeat T006's timing on the branch, three runs, and record min, median and max beside the base figures in `M/timing.md`; state whether the branch median lies within the base range (SC-007)
- [X] T024 [P] Update `docs/architecture/scanning.md` (29 readers; walk-time entries; the three context fields; the two left by hand), `CHANGELOG.md` (`[Unreleased]`, the internal entry), and add the 1694 line to `CLAUDE.md` by hand (do not run the agent-context script); draft a comment for #1483 with what remains (maven, go_binary, the three producers) and any silent whole-reader drop found in these five (FR-013)
- [X] T025 `cargo clippy --workspace --all-targets`, `./scripts/check-walker-audit.sh`, then the gate from `quickstart.md`; record the summary line in `M/mutations.md`
- [X] T026 Privacy-check every added line and file name; open the PR; dispatch `public-corpus.yml` on the branch with `regen_goldens=true`, verify the `scanned commit:` line in the run's log and `cmp` all 87 goldens (SC-002); check `git merge-base --is-ancestor origin/main` and every CI lane's conclusion before reporting ready

## Dependencies

- Phase 1 before everything. Phase 2 before Phase 3.
- T013 and T014 need only T011; T015 before T016; T017 needs T010 and T011. T018 and T019 after T017.
- T022 after Phase 3. T023 after T016.

## Parallel opportunities

T024 alongside T022 and T023. Everything else shares `PDB/mod.rs` or `CAT/dispatch.rs` and is sequential.

## Implementation strategy

Phases 1 and 2 change nothing observable. Phase 3 moves one reader per commit with the baselines run after each, so a difference is attributed to one reader; golang's environment change is a commit of its own before golang moves. The mutations in T022 are what show that the baselines cover each value a later step reads; where one does not, the baseline is extended, not the claim.
