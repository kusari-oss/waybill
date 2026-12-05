# Tasks: A cataloger can read what an earlier cataloger produced, and git_submodule, cmake, pip and installed_lib run through the interface

**Input**: `specs/1693-cataloger-inputs/` (spec.md, plan.md, research.md, data-model.md, contracts/inputs.md, quickstart.md)

**Tests**: requested by the spec (Testing section); written before the code they cover.

**Rules for every task**: fixtures use `waybill-fixture-*` names; Python runs as `python3 -I -B`; a mutation is reverted with `cp` and checked with `cmp`; a test run that executes zero tests is a failure; no check is piped through `head`.

## Phase 1: Measure (before any production change; SC-000)

- [X] T001 Write `specs/1693-cataloger-inputs/measurements/consumers.md`: for pip, git_submodule, installed_lib and cmake, every value taken from another reader and every consumer of its output between finalize and the emitters, with file:line; every edge between readers; why pip was not moved in spec 1689 or that no reason was found (FR-001, research R10)
- [X] T002 Add `waybill-cli/tests/cataloger_inputs.rs` with a fixture builder (a CMake project that vendors a local-`git init` submodule, a Python project, an installed library record) and a second tree without the submodule; the first tree must also hold a FetchContent declaration that the cross-reader merge joins to another reader's entry, a declared download, and whatever the install record needs to resolve to a component (find the shapes in the existing spec 1531, 1535 and 1538 tests and reuse them); save the three documents and the warnings of each to `waybill-cli/tests/fixtures/cataloger_inputs/` at the base commit `03af5fe5`, masked as `cataloger_errors.rs` masks (FR-002)
- [X] T003 Write `specs/1693-cataloger-inputs/measurements/absent-input.md`: what each of the four emits with its input absent; what cmake and git_submodule emit when `git` is missing from `PATH` and when it exits non-zero (documents and warnings saved as baselines beside T002's); which values the registry-build fallback drops today (FR-003, R10)
- [X] T004 Before accepting the baselines, assert in `waybill-cli/tests/cataloger_inputs.rs` that the first tree's documents carry rows C222, C229 and C231 and at least one component from each of pip, git_submodule, cmake and the install record (the positive control for FR-013; if one is missing, fix the tree and save again). Record in `specs/1693-cataloger-inputs/measurements/baseline.md` the PURL types each of the four emits, read from T002's baseline documents (research R8), the baseline file hashes, and the base commit; commit phase 1 alone

**Checkpoint**: measurements and baselines committed; no file under `waybill-cli/src` changed.

## Phase 2: Foundational (the fact channel carries internal values)

- [X] T005 In `waybill-cli/src/scan_fs/catalog/facts.rs` make `FactDecl::to_json` an `Option<fn(&T) -> Value>` and `Fact.json` an `Option<Value>`; update the four existing declarations (`haskell.rs`, `pants`, `gradle`, `cargo.rs`) to `Some(..)`; in `catalog/dispatch.rs::finish` drop an untaken fact with no JSON instead of listing it; unit tests: an internal fact is readable with `take_fact`/`resolve`, and an untaken one is absent from `Remainder.facts`
- [X] T006 Add `inputs: &'a Inputs<'a>` to `CatalogContext` in `waybill-cli/src/scan_fs/catalog/mod.rs` with `Inputs::NONE`, in new file `waybill-cli/src/scan_fs/catalog/inputs.rs` (types only: `InputDecl`, `Inputs`, `Input<T>`); add `Cataloger::inputs()` defaulting to `&[]`; set `inputs: &Inputs::NONE` at the 9 context construction sites (`report/mod.rs`, `scan_fs/mod.rs`, `scan_fs/package_db/mod.rs`, `catalog/dispatch.rs` tests)
- [X] T007 Run `cargo nextest run -p waybill --color never --test cataloger_inputs --test cataloger_errors --test cataloger_byte_identity` and confirm every baseline is byte-identical

**Checkpoint**: nothing observable has changed.

## Phase 3: User Story 1 - A cataloger reads another cataloger's result (P1)

**Goal**: a declared input reaches its consumer; a cataloger listed before its producer, or naming one that is not registered, is rejected and recorded.

**Independent test**: synthetic producer and consumer in `catalog/dispatch.rs` tests.

- [X] T008 [US1] In `waybill-cli/src/scan_fs/catalog/testing.rs` add `Synthetic::producing(decl, value)` and `Synthetic::reading(producer, decl)` (the reader records the `Input` state it saw in an entry name), and two test facts, one internal
- [X] T009 [US1] Failing unit tests in `waybill-cli/src/scan_fs/catalog/inputs.rs` for `admit()`: producer first is admitted; consumer first, missing producer, self-input are each rejected with a `registration-failed` record and absent from the admitted list; a mutual pair rejects only the first; a three-link chain in order admits all, reversed rejects C and B and admits A; a list with no inputs is returned unchanged
- [X] T010 [US1] Implement `inputs::admit(catalogers) -> (Vec<&dyn Cataloger>, Vec<CatalogFailure>)` with one WARN per rejection (research R4)
- [X] T011 [US1] Failing unit tests in `waybill-cli/src/scan_fs/catalog/dispatch.rs`: the consumer sees `Present` with the producer's value; `NotProduced` when the producer returned no such fact; a present, empty value is `Present`; `get` of an undeclared fact is `NotProduced`; `read_all`-style `resolve` of the same fact still returns it after the consumer ran; entries keep output order when taken in a different order than list order
- [X] T012 [US1] In `finalize_all` build each cataloger's `Inputs` from the outputs collected so far and pass a copied context (research R2); add `CatalogOutputs::peek_fact(producer, &DECL) -> Option<&T>` (borrows, does not remove) and build `Inputs` from it; implement `Inputs::get` with no assertion on an undeclared fact
- [X] T013 [US1] Call `admit()` at the top of `run_shared_walker_pilot` in `waybill-cli/src/scan_fs/package_db/mod.rs`; pass the admitted list to `build_pilot_registry` and `finalize_all`; add the rejections to the catalog's failures; `read_all_with` test: a consumer listed first yields a `registration-failed` failure and the producer's entries
- [X] T014 [US1] Unit test in `waybill-cli/src/scan_fs/catalog/builtin.rs`: `admit(BUILTIN_CATALOGERS)` rejects nothing (FR-005)

**Checkpoint**: US1's scenarios 1 to 5 pass with synthetic catalogers; baselines byte-identical.

## Phase 4: User Story 2 - A consumer whose producer was lost says so (P1)

**Goal**: the consumer runs with the input `Unavailable`, keeps its output, and the document records it.

**Independent test**: a synthetic producer returning a recoverable error and a synthetic consumer; three documents.

- [X] T015 [US2] Failing unit tests in `waybill-cli/src/scan_fs/catalog/dispatch.rs`: producer fails recoverably → consumer sees `Unavailable`, its entries are kept, one failure `{consumer, InputUnavailable, input: producer}` plus the producer's own; producer rejected by `admit` → same; chain A lost → B recorded naming A, C sees `Present` and is recorded naming B; consumer that also errors → both its records; healthy producer → no record; fatal producer → `Err`, consumer not run
- [X] T016 [US2] Add `Reason::InputUnavailable` (wire `input-unavailable`, not a known gap) in `waybill-cli/src/scan_fs/catalog/mod.rs`; add `CatalogFailure.input` in `catalog/failures.rs` with the wire field, the sort key and a third selector so `catalogers_of`/`ecosystems_of` for failures exclude it; fix every exhaustive match and constructor the compiler reports (including `scan_fs/archive/merge.rs`)
- [X] T017 [US2] In `finalize_all` keep the `degraded` set and add the records (research R5 table)
- [X] T018 [US2] Add `ReasonCode::CatalogerInputUnavailable { catalogers, ecosystems }` in `waybill-cli/src/generate/graph_completeness/reason_codes.rs` (wire `cataloger-input-unavailable: …`, completeness `unknown`); emit it from `apply_cataloger_failures` in `graph_completeness/mod.rs`; unit tests for the wire string, for ranking, and that a cataloger with only this record is not under `cataloger-failed`
- [X] T019 [US2] In `waybill-cli/src/generate/cyclonedx/compositions.rs` treat the new code as `CatalogerFailed` is treated (each covered ecosystem `unknown`, `root_loss` → `unknown`); unit tests with a control that has no record and keeps `complete`
- [X] T020 [US2] Beside spec 1692's three-format C255 tests (find them with `grep -rn cataloger_failures waybill-cli/src/generate`), tests that a failure list holding an `input-unavailable` record appears in C255 in CycloneDX, SPDX 2.3 and SPDX 3 with the `input` field, that parity holds for the row, and that an archive-merged record keeps `input`
- [X] T021 [P] [US2] Update `docs/reference/sbom-format-mapping.md`: C255 (the reason, the `input` field, the sort order) and C105 (17 codes)

**Checkpoint**: US2's scenarios pass; baselines byte-identical (no built-in can produce the record yet).

## Phase 5: User Story 3 - The four readers run through the interface (P1)

**Goal**: 24 readers on the trait; every document what it was.

**Independent test**: `cargo nextest run -p waybill --color never --test cataloger_inputs`, after each task.

- [X] T022 [US3] pip: `PipCataloger` in `waybill-cli/src/scan_fs/package_db/pip/mod.rs` (`covers()` from T004); make `registration`/`extract_paths`/`finalize` module-private; append to `BUILTIN_CATALOGERS`; add `ReaderId::PIP` to `PINNED_CATALOGERS`; `read_all` takes its entries where it read `shared_pilot.pip`; remove the field; baselines byte-identical
- [ ] T023 [US3] installed_lib: `InstalledLibCataloger` and internal fact `RECORDS` in `waybill-cli/src/scan_fs/package_db/installed_lib/mod.rs`; list it in `DECLARED_FACTS`; `covers()` from T004; `read_all` resolves it into `DbScanResult.installed_lib_records` (default when absent); remove the field; baselines byte-identical
- [ ] T024 [US3] git_submodule: `GitSubmoduleCataloger`, fact `COVERAGE` (returned only when `Some`) and internal fact `DIRS` (always returned) in `waybill-cli/src/scan_fs/package_db/git_submodule/mod.rs`; `covers()` from T004; `read_all` takes entries and both facts where it read the three fields; remove them; cmake's by-hand call borrows the directories with `peek_fact` for this one commit (empty when absent); baselines byte-identical
- [ ] T025 [US3] cmake: `CmakeCataloger` in `waybill-cli/src/scan_fs/package_db/cmake.rs` with `inputs() = [(GIT_SUBMODULE, DIRS)]`, treating `NotProduced` and `Unavailable` as the empty set; `covers()` from T004; fact `DECLARED_DOWNLOADS` in `cmake_download.rs` (only when `Some`) and internal fact `FETCHES`; `read_all` takes entries and facts where it read the three fields and goes on editing the fetch record; remove the fields and the pilot's by-hand block; baselines byte-identical
- [ ] T026 [US3] `read_all_with` test in `waybill-cli/src/scan_fs/package_db/mod.rs`: with a synthetic git_submodule that fails, cmake's entries are present and the failures hold `{cmake, input-unavailable, git-submodule}`; test that the three internal facts are absent from `DbScanResult.catalog_facts` after a scan of T002's tree
- [ ] T027 [US3] Update `waybill-cli/tests/cataloger_reachability.rs` to 24 readers: none of the four's `registration`/`finalize` is reachable outside the module; every built-in declares `covers()`; every built-in's declared producer is an earlier built-in; `SharedPilotOutput` has 10 fields
- [ ] T028 [US3] Add to `waybill-cli/tests/cataloger_inputs.rs`: three scans of T002's tree are identical; the `git`-missing and `git`-failing baselines of T003 are byte-identical

**Checkpoint**: SC-001, SC-003, SC-004, SC-006.

## Phase 6: Verify and document

- [ ] T029 Write `specs/1693-cataloger-inputs/measurements/mutate.py` and `mutations.md`: mutations on the listed-before-producer check, the missing-producer check, the value reaching its consumer (pass `NotProduced`), the absent/empty distinction (`Unavailable` given as `Present` of a default), the `input-unavailable` record, the new reason code's `unknown`, the internal-fact drop, and cmake's use of the directories; each caught by a named test (SC-007)
- [ ] T030 [P] Update `docs/architecture/scanning.md` (inputs, internal facts, the seven readers left), `CHANGELOG.md` (`[Unreleased]`), `specs/1689-cataloger-trait/contracts/cataloger.md` (pointer to `contracts/inputs.md`), a draft comment for #1483 naming the known limit (later passes that read a lost producer's value are not recorded) and the seven readers left, and add the 1693 line to `CLAUDE.md` by hand (do not run the agent-context script)
- [ ] T031 `cargo clippy --workspace --all-targets`, then the gate from `quickstart.md`; record the summary line in `measurements/mutations.md`
- [ ] T032 Privacy-check every added line; open the PR; dispatch `public-corpus.yml` on the branch with `regen_goldens=true`, verify the `scanned commit:` line and `cmp` all 87 goldens (SC-002); confirm the format goldens are unchanged; check `git merge-base --is-ancestor origin/main` and every CI lane before reporting ready

## Dependencies

- Phase 1 before everything. Phase 2 before US1. US1 before US2 (the dispatcher's inputs) and before US3. US2 before T025/T026 (cmake's lost-producer test needs the record); T022 to T024 need only US1.
- Within US3: T022 and T023 in either order; T024 before T025.

## Parallel opportunities

T021 alongside T015 to T020; T030 alongside T029. Everything else shares `dispatch.rs` or `package_db/mod.rs` and is sequential.

## Implementation strategy

Phases 1 and 2 change nothing observable. US1 and US2 are exercised only by synthetic catalogers, so the baselines stay the control throughout. US3 moves one reader per commit with the baselines run after each; a difference is attributed to one reader.
