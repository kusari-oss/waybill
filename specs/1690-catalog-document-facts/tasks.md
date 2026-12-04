# Tasks: Document-scope facts in the cataloger output, and three more readers on the interface

**Input**: `specs/1690-catalog-document-facts/` (spec.md, plan.md, research.md, data-model.md, contracts/facts.md, quickstart.md)
**Tests**: required by the spec (Testing section).

Paths are relative to the repository root. `PDB` = `waybill-cli/src/scan_fs/package_db`, `CAT` = `waybill-cli/src/scan_fs/catalog`, `M` = `specs/1690-catalog-document-facts/measurements`, `FIX` = `waybill-cli/tests/fixtures/catalog_facts`.

Rules for every task: no `+toolchain`; never pipe a check through `head`; revert a mutation with `cp` and confirm with `cmp`; fixtures use `waybill-fixture-*` names; goldens are regenerated, never hand-edited; environment variables in tests are set on the child process, never on the test process.

## Phase 1: Measure (no production code)

- [X] T001 Record the side outputs in `M/side-outputs.md` (FR-001). For haskell, pants_jvm, gradle and git_submodule: each side output, its type and derives; every place it is written and read between the reader and the three emitters (file:line), including `cli/scan_cmd.rs`'s later steps; the catalog row or rows it becomes (from `docs/reference/sbom-format-mapping.md`); the rule `scan_fs/archive/merge.rs` applies; and its class (document fact only, input to other code, or both). For gradle: every path through `finalize` and whether each writes `diagnostics.gradle_scan_summary`, and every other use of `diagnostics` there. For pants: whether `PantsResolveSummary::merge` gives the same result for either order of parts. State why git_submodule is out. If haskell, pants_jvm or gradle turns out to have a side output this feature cannot carry, mark it out and stop to re-plan.
- [X] T002 Record gradle's options in `M/gradle-options.md` (FR-002): each variable `gradle/mod.rs` reads; where `cli/scan_cmd.rs` sets it and from which flag; the parsing and default; and which are not flag-set (the test-only cache variable, `GRADLE_USER_HOME`, `HOME`, `PATH`).
- [X] T003 Find which committed goldens carry each reader's document row (`grep -rl` for the row's property name under `waybill-cli/tests/fixtures`), and record the list per reader in `M/baseline.md`. Record the base commit SHA and the bench is not re-run (no performance requirement in this spec).
- [X] T004 Write `waybill-cli/tests/catalog_facts_byte_identity.rs` (file-scope `#![cfg(unix)]`), following `tests/cataloger_byte_identity.rs`: (a) per reader, a synthetic `waybill-fixture-*` tree whose document carries that reader's row (a `.cabal` project with an unreadable dependency entry and a `package.yaml`; a Pants repository with a Python and a JVM lockfile and `pants.toml`; a Gradle project with a lockfile), scanned in all three formats with `assert_parity`, with whatever flags T001 shows are needed for the row to appear (the flags are part of the test and are recorded in `M/baseline.md`); (a2) for haskell, a second tree with a root `cabal.project` whose `packages:` list leaves one package's directory out, so the summary is amended after the reader and its member directories are read (FR-011), with a control that the document shows the dropped package's manifest in the row; (b) for each, the same tree packed in a tar inside a parent tree that also exercises the reader (the merged-archive case); (c) malformed inputs for the three readers, document plus sorted `WARN` lines. Each compares the masked documents (tool name and version removed, as in spec 1689) with files under `FIX/`, and writes them when `WAYBILL_UPDATE_CATALOG_FACTS_BASELINE` is set. Each test has a control asserting the reader's row is present in the document, so a fixture that does not exercise the reader fails.
- [X] T005 Write `waybill-cli/tests/gradle_options_context.rs` (file-scope `#![cfg(unix)]`): for each gradle option, scan the repository's mock-wrapper fixture (its `gradlew` wrapped to log its arguments) once with the flag and once with only the hand-set variable (set on the child process). By flag: the masked CycloneDX document and the logged wrapper invocations equal the files under `FIX/gradle_options/`. By variable alone: no wrapper invocation and the no-option document (measured: the variables have no effect by hand). A control run with no option. Writes the files when the update variable is set.
- [X] T006 Run T004 and T005 at the base commit with the update variable set; commit nothing yet; confirm `git status --short` shows only the new test files and `FIX/`; re-run without the variable and confirm they pass. Record in `M/baseline.md` that the saved files were written before any production change, with the file list.

## Phase 2: Foundational - the fact channel (blocks every story)

- [X] T007 Create `CAT/facts.rs`: `FactDecl<T>` (`id`, `rule`, `to_json`), `Rule<T>` (`KeepFirst`, `Combine(fn(T, T) -> T)`, `KeepAll`), and `DECLARED_FACTS: &[&str]` (empty for now). Add `pub(crate) mod facts;` to `CAT/mod.rs`.
- [X] T008 In `CAT/mod.rs`: `CatalogOutput` gains a private facts list of `(id, Box<dyn Any + Send>, to_json fn)` and `with_fact<T: Send + 'static>(self, decl: &'static FactDecl<T>, value: T) -> Self`. A second value for one declaration in one output replaces the first (debug assertion against it).
- [X] T009 In `CAT/dispatch.rs`: `finalize_all` treats an output holding a fact whose identifier is not in the declared list as a failed cataloger (one WARN naming the cataloger and the identifier, nothing kept); `CatalogOutputs::take_fact(&FactDecl<T>) -> Vec<(CatalogerId, T)>`, `resolve(&FactDecl<T>) -> Option<T>` applying the rule, and `Remainder.facts: Vec<(CatalogerId, &'static str, serde_json::Value)>` from `finish()`. The declared list is a parameter of `finalize_all` (production passes `DECLARED_FACTS`) so a test can declare a synthetic fact without editing production.
- [X] T010 In `PDB/mod.rs`: `DbScanResult` gains `catalog_facts` filled from `finish()`; `read_all_with` takes the declared list beside the catalogers. `waybill-cli/src/scan_fs/mod.rs` debug-asserts it empty beside the existing component assertion.
- [X] T011 Extend `CAT/testing.rs`: two synthetic declarations (`waybill-fixture-fact` with `Combine` adding two counts, `waybill-fixture-first` with `KeepFirst`), an undeclared one, and `Behaviour` variants that return them.
- [X] T012 Unit tests in `CAT/dispatch.rs`: (a) a fact comes back with its producer and value; (b) two catalogers returning the `Combine` fact resolve to the sum, in dispatch order; (c) `KeepFirst` resolves to the first cataloger's value; (d) `take_fact` on a `KeepAll`-style read returns every value in order; (e) an output with an undeclared fact is discarded whole, and the next cataloger is intact; (f) a failed cataloger's facts are absent; (g) a fact nobody takes is in `Remainder.facts` with its `to_json` value; (h) a cataloger from spec 1689 (entries only) has no facts.
- [X] T013 Test in `CAT/facts.rs`: `DECLARED_FACTS` has no duplicate. (The completeness half, every built-in declaration listed, is T024.)
- [X] T014 Checkpoint: `cargo clippy --workspace --all-targets`; `cargo nextest run -p waybill --no-fail-fast --color never`; T004 and T005 pass against `FIX/`; `./scripts/regen-goldens.sh` leaves `git status --short waybill-cli/tests/fixtures` showing only `FIX/`.

## Phase 3: User Story 3 - gradle's options reach it through the context (P2, done first because US1's gradle migration needs it)

**Goal**: the gradle reader takes its configuration from the context.
**Independent test**: T005 passes; the reader's source reads no flag-set variable.

- [X] T015 [US3] In `PDB/gradle/mod.rs`: add `GradleOptions` (`resolve`, `resolve_buildscript`, `daemon`, `timeout_secs`, `extra_configurations`) and `Default` (all off, 300). Create `CAT/context.rs` with `gradle_options_from_env()` and `offline_from_env()` holding the parsing that `finalize` has today, moved without rewriting (including `env_flag`). `finalize` takes `&GradleOptions` and `offline: bool` and builds `GradleLadderConfig` from them; no file under `PDB/gradle/` names `WAYBILL_GRADLE_*` or `WAYBILL_OFFLINE`, in code or in a string.
- [X] T016 [US3] In `CAT/mod.rs`: `CatalogContext` gains `gradle: &'a GradleOptions` and `offline: bool` (it stays `Copy`). Update every place a context is built: `waybill-cli/src/scan_fs/mod.rs` and `waybill-cli/src/report/mod.rs` (after it sets `WAYBILL_OFFLINE`) use `catalog::context::gradle_options_from_env()` and `offline_from_env()`; tests use `Default` and `false`. The pilot passes them to `gradle::finalize`.
- [X] T017 [US3] Run T005 and T004's gradle cases: unchanged against `FIX/`.

## Phase 4: User Story 1 - every document is what it was (P1)

**Goal**: haskell, pants_jvm and gradle run through the trait and return their summaries as facts.
**Independent test**: T004 passes against the base-commit files; format goldens unchanged.

- [X] T018 [US1] haskell: in `PDB/haskell.rs` add `pub(crate) static PARSE_SUMMARY: FactDecl<HaskellParseSummary>` (`KeepFirst`; `to_json` from the fields the row is built from) and its line in `DECLARED_FACTS`; `HaskellCataloger` whose `finalize` returns the entries and, when the summary is `Some`, the fact. Add it first in `BUILTIN_CATALOGERS` and to `PINNED_CATALOGERS`. In the pilot: register through `pinned(..)` at position 1, delete the haskell block and its two `SharedPilotOutput` uses. In `read_all`: `diagnostics.haskell_parse_summary = shared_pilot.catalog.resolve(&haskell::PARSE_SUMMARY)` where the pilot set it, and `take_entries(ReaderId::HASKELL)` at its splice. Make `registration`, `extract_paths`, `finalize` private. Run T004's haskell cases and haskell's own tests.
- [X] T019 [US1] pants_jvm: in `PDB/pants/mod.rs` add `pub(crate) static RESOLVE_PART: FactDecl<ResolveSummaryPart>` (`KeepAll`) and its `DECLARED_FACTS` line; `PantsJvmCataloger` in `PDB/pants_jvm/mod.rs` returning the entries and the part as a fact. Add it between nuget and pants_shell in `BUILTIN_CATALOGERS`, and to `PINNED_CATALOGERS`. In the pilot: `pinned(..)` at its position; delete its block and the two fields. In `read_all`: the merge chains the pants reader's own part (it is not a cataloger) with `take_fact(&pants::RESOLVE_PART)`'s values, in that order, through `PantsResolveSummary::merge` as today; `take_entries(ReaderId::PANTS_JVM)` at its splice. Private functions. Run T004's Pants cases.
- [X] T020 [US1] gradle: in `PDB/gradle/mod.rs` add `pub(crate) static SCAN_SUMMARY: FactDecl<GradleScanSummary>` (`KeepFirst`) and its `DECLARED_FACTS` line; `finalize` returns `(Vec<PackageDbEntry>, Option<GradleScanSummary>)` and no longer takes `&mut ScanDiagnostics`, returning the summary on exactly the paths T001 recorded as writing it; `GradleCataloger` reads `ctx.gradle` and `ctx.offline`. Add it between kotlin_dsl and gem in `BUILTIN_CATALOGERS`, and to `PINNED_CATALOGERS`. Pilot: `pinned(..)`, delete its block and field. `read_all`: `diagnostics.gradle_scan_summary = shared_pilot.catalog.resolve(&gradle::SCAN_SUMMARY)` before anything that reads it; `take_entries(ReaderId::GRADLE)` at its splice. Private functions. Run T004's and T005's gradle cases.
- [X] T021 [US1] Update `the_builtin_list_is_in_the_old_finalize_order` in `PDB/mod.rs` to the 18 identifiers in order (haskell, erlang, scala, kotlin_dsl, gradle, gem, nuget, pants_jvm, pants_shell, cocoapods, composer, dart, nix, elixir, swift, vcpkg, conan, bazel), and extend `pinned_readers_keep_their_output_order` with a tree holding a Gradle lockfile, a gem lockfile and a `.cabal` file: gradle's entries before gem's before haskell's.
- [X] T022 [US1] Test in `PDB/mod.rs` `catalog_tests`: for a tree with a `.cabal` file holding one unreadable entry, `read_all`'s `diagnostics.haskell_parse_summary` is `Some` with `skipped_entries` at least 1; for a tree without Haskell it is `None`. The same shape for the pants summary (a JVM lockfile only: `Some`; none: `None`) and gradle's (per T001's paths).
- [X] T023 [US1] Record in `M/side-outputs.md` the `SharedPilotOutput` field count before and after (SC-008).

**Checkpoint**: 18 readers on the trait; every saved document unchanged.

## Phase 5: User Story 2 - a cataloger can state a fact about the document (P1)

**Goal**: an unpinned cataloger's fact reaches `read_all`'s result.
**Independent test**: the synthetic cataloger's fact is on `DbScanResult.catalog_facts` with no production edit.

- [X] T024 [US2] Test in `CAT/facts.rs`: every built-in declaration's identifier (`haskell::PARSE_SUMMARY`, `pants::RESOLVE_PART`, `gradle::SCAN_SUMMARY`) is in `DECLARED_FACTS`, and each `to_json` returns a JSON object for a sample value built in the test.
- [X] T025 [US2] Tests in `PDB/mod.rs` `catalog_tests`, passing the synthetic cataloger and the synthetic declarations to `read_all_with`: (a) its fact is in `catalog_facts` with its cataloger's identifier and value (US2 scenario 1); (b) two synthetic catalogers returning the `Combine` fact: `catalog_facts` holds both, and resolving them through the rule in the test gives the sum (scenario 2); (c) the undeclared fact: nothing of that cataloger reaches the result, and the built-ins' entries equal a run without it (scenario 3); (d) a failing cataloger: no fact (scenario 4); (e) with no synthetic cataloger, `catalog_facts` is empty for a tree that exercises all three migrated readers (their facts were taken).
- [X] T026 [US2] Record in `M/side-outputs.md` (SC-005): the production files T025 needed edited (expected: none), and what declaring a real fact needs (a `static` in its module and one line in `DECLARED_FACTS`).

## Phase 6: Verify and finish

- [X] T027 Update `waybill-cli/tests/cataloger_reachability.rs`: the expected list is the 18; add a test that no file under `PDB/gradle/` contains `WAYBILL_GRADLE_` or `WAYBILL_OFFLINE` in a string literal (a comment may name them), with a control that the search finds one in `CAT/context.rs` (SC-007); keep the FR-010c check.
- [X] T028 Write `M/mutate.py` (as spec 1689's) and run it; record in `M/mutations.md` the test each mutation failed: (M1) `Combine` returns its first argument; (M2) `resolve` with `KeepFirst` returns the last; (M3) `finalize_all` keeps an output with an undeclared fact; (M4) `HaskellCataloger` does not return its fact; (M5) `read_all` does not read gradle's fact into `diagnostics`; (M6) the pants merge ignores the channel's parts; (M7) `GradleCataloger` passes `GradleOptions::default()` instead of `ctx.gradle`; (M8) `gradle_options_from_env` ignores `WAYBILL_GRADLE_RESOLVE`; (M9) gradle and gem swapped in `BUILTIN_CATALOGERS`; (M10) a declaration removed from `DECLARED_FACTS`.
- [X] T029 Format goldens: `./scripts/regen-goldens.sh`; `git status --short waybill-cli/tests/fixtures` shows only `FIX/` (SC-001).
- [X] T030 Gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`, default features. Run `cargo clippy --workspace --all-targets` first and fix it before starting the gate.
- [X] T031 Docs: extend the "Catalogers" section of `docs/architecture/scanning.md` (18 readers; returning a fact; declaring one; gradle's options through the context); update the `1690-catalog-document-facts` line under "Recent Changes" in `CLAUDE.md` by hand; CHANGELOG: extend the `### Changed` entry under `[Unreleased]`.
- [X] T032 Follow-ups: post the spec's Follow-ups table rows on #1834 (emitters read facts from the channel), #1483 (git_submodule joins slice 2c; slices 2b and 2c), #1833 (the scan command's `set_var` calls remain; passing options through `scan_path`), each with the attribution line. Record the URLs in `M/side-outputs.md`.
- [X] T033 Privacy check on every added line and file (the standing pattern list, not written into any file); commit with the `Assisted-by:` trailer; push; open the PR ("Refs #1834, #1483, #1833, #1545"). Branch from, or merge in, `main` as it is when the PR is opened so it contains `main`.
- [X] T034 Corpus goldens: `gh workflow run public-corpus.yml -f branch=1690-catalog-document-facts -f regen_goldens=true`; confirm `scanned commit:` is the commit holding the code change and `test result: ok`; `cmp` all 87; record `files 87, differing 0` in `M/baseline.md` (SC-002).

## Dependencies

- Phase 1 → Phase 2 → US3 → US1 → US2 → Phase 6. US3 comes before US1 because the gradle migration (T020) needs the context fields.
- T004 and T005 must run at the base commit (T006) before any production edit.
- T018 → T019 → T020 are sequential (all edit `PDB/mod.rs` and `CAT/builtin.rs`).
- T034 needs the pushed branch.

## Parallel opportunities

T001 with T002 and T003. T004 with T005 (different files). T024 with T022. Nothing in Phase 4 is parallel.

## Implementation strategy

- **MVP**: Phases 1 to 4.
- Stop and report if T001 finds a side output this feature cannot carry, or if any saved document changes at T014, T017 or after a migration.
- One gate, one PR. #1840 lands before this PR is opened.

## Counts

34 tasks: Phase 1: 6, Phase 2: 8, US3: 3, US1: 6, US2: 3, Phase 6: 8.

## Implementation notes (2026-12-04)

- **T004: two fixtures were redesigned at the base commit,** before any production change, because their controls failed: the haskell membership case (a `cabal.project` that leaves a package out yields no summary row at all; the amendment needs `--project-discovery=root-only`), split into `haskell-scope-dropped` and `haskell-declared-member`; and the malformed case, which skips `assert_parity` because of an existing parity gap (#1844).
- **T005 corrected the spec.** A hand-set `WAYBILL_GRADLE_*` variable has no effect at the base commit; the spec's US3 scenario 2 and FR-015 were rewritten to that, and the test asserts it.
- **T015: gradle's `read` and `build_and_run` were deleted.** Both were `#[allow(dead_code)]` with no caller and took `&mut ScanDiagnostics`.
- **T016:** `GradleOptions::OFF` is a `const`; tests borrow a `static OPTIONS_OFF` (a `const` holding a `Vec` cannot be borrowed for `'static`).
- **T018 to T020: the diagnostics fields for haskell and gradle are set in the walker pass,** where they were set before, from the channel; pants's in `read_all`, where its merge is.
- **T025:** at the `read_all` level facts are serialised, so "two producers combine" is checked there as "both values present" and the rule itself in the dispatcher's unit tests.
- **T028:** 13 mutations, not 10 (M11 to M13 added). The first run left four untested; see `measurements/mutations.md`.
- **Filed while implementing:** #1843, #1844.
- **T032:** follow-ups posted on #1834, #1483 and #1833 (URLs in `measurements/side-outputs.md`).
- **T034:** the corpus run scanned `1685ca6f`, the commit with every code change; the commit after it touches only `specs/`.
