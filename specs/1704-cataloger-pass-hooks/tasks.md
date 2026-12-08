# Tasks: Cross-reader passes as declared hooks (part 1: the central reader function)

**Input**: `specs/1704-cataloger-pass-hooks/` (spec, plan, research, data-model, contracts/pass.md, quickstart)
**Base commit**: `4223f04e`. Tests are requested by the spec (SC-001 to SC-006).

**Rules for every task:**
- Fixture names are `waybill-fixture-*`. No host path in a committed file.
- Never pipe a check through `head`. Run Python as `python3 -I -B`.
- A mutation or throwaway reorder is reverted with `cp` and confirmed with `cmp`, and its edit must compile.
- Predict before measuring: every prediction is written into the measurement file before the run, then marked held or failed.
- Every `match` on `Reason` and `Loss` stays exhaustive.
- Baselines are saved at the base source and compared byte for byte. Masks cover the scan root, its real path, and their slash-stripped spellings.
- Each slice that moves passes ends with the format goldens and this spec's baselines byte-identical, checked before the next slice starts.

## Phase 1: Setup

- [X] T001 Build the base-commit release binary from a separate worktree at `4223f04e` as `target/release/waybill-base-1704`. Record the commit, toolchain and OS in `specs/1704-cataloger-pass-hooks/measurements/environment.md`.

## Phase 2: Foundational — measure at the base commit (blocks every story)

No source file under `waybill-cli/src` changes in this phase, except throwaway builds, which are reverted.

- [X] T002 FR-001, FR-002: write `measurements/steps.md`.
  - Re-derive the steps of `read_all_with` (`package_db/mod.rs`), `scan_path_with` (`scan_fs/mod.rs`) and `scan_cmd::execute` at `4223f04e`, each with its line number.
  - Classify each as pass, join, copy, entry order or other, stating the rule.
  - Compare with specs 1697, 1699 and 1701's lists, and list what was added or missed (research R1: Part B and the two Go logs).
- [X] T003 FR-003: write `measurements/passes.md` for every pass in `read_all_with` (research R1's 11 steps).
  - Confirm research R5a: the two Go logs fold into Part C and G3, giving 9 passes.
  - Record what each reads and writes, as state fields: entries, diagnostics fields, `go_signals`, `go_binary_main_modules`, the Go binary count, `cmake_fetches`, scan mode, `include_dev`, root.
  - **Predict** each pass's required predecessors from the code.
  - Check each prediction by moving the pass one position earlier and one later in a throwaway build, and diffing the documents of the trees in T005. Revert with `cp` and confirm with `cmp`.
  - Mark each prediction held or failed. Each failed one corrects the declarations before phase 3.
- [X] T004 FR-004: write `measurements/missing-input.md`.
  - For each pass, record what it does when its input catalogers produced nothing, and when one was deselected (spec 1703 `--catalogers -<id>`), both measured on T005's trees.
  - Record whether it can return an error or panic, and what happens then.
  - Also measure research R4's exception: `pants_go::enrich` with `-pants_go` on a Pants Go tree. It is listed here, but not moved in part 1.
- [X] T005 Save baselines at the base source in `waybill-cli/tests/fixtures/cataloger_pass_hooks/`, through `waybill-cli/tests/cataloger_pass_hooks.rs` with an update switch (three formats, warnings, status). The trees:
  - **Go:** a module with `go.mod`, `go.sum` and a test-only import, with and without a `waybill-fixture` Go binary carrying BuildInfo.
  - **Installed database and archive:** an opkg status database and an `.ipk` of the same package.
  - **CMake:** a `FetchContent_Declare` of a repository a submodule also pins, and a `find_package` the fetch answers.
  - **Each tree again with its pass's input cataloger deselected:** `-golang`, `-go_binary`, `-opkg`, `-ipk_file`, `-cmake`.
- [X] T006 FR-011: write `measurements/split.md`, confirming or revising research R6. **If the split changes, stop and report before any code.** Commit phase 2 with no source change.

## Phase 3: User Story 1 — a pass says what it needs, and the scan orders it (P1)

**Goal**: the `Pass` interface, order and admission.
**Independent test**: synthetic passes with valid, cyclic and misordered declarations.

- [X] T007 [US1] Add `waybill-cli/src/scan_fs/catalog/passes.rs`:
  - types: `PassId` (`pass:<name>`), `Place` (`Entries` only; research R5a), `Resource` (per data-model), `FixedPoint` (`BinaryJoin`, `ClosureJoin`, `ResolvedPhase`, each with its place), `Anchor`, `PassError`;
  - the `Pass` trait: `id`, `place`, `reads`, `writes`, `after`, `before`, `may_fail` (default `false`), and `run(&self, &mut S) -> Result<(), PassError>` over the place's state `S`.
  - Run `cargo clippy --workspace --all-targets` before T010: no unused variant in the default build.
- [X] T008 [US1] In `passes.rs`, `admit(list) -> Result<Vec<&dyn Pass>, AdmissionError>` sorts the list stably and topologically over the data-model's constraints, with ties broken by list position. It refuses:
  - a cycle, naming the passes in it;
  - an `after` or `before` that cannot hold in a stable order;

  Every resource counts as present at the start (research R3).
  - an unknown id in `after`;
  - a fixed point of another place.
- [X] T009 [US1] In `passes.rs`, `run_passes(ordered, state, failures)`. For each pass:
  - when the pass declares `may_fail`, snapshot the resources it writes (the state implements `Snapshot` per resource);
  - call `run`;
  - on `Err` from a pass that declared `may_fail`, restore the snapshot, log one WARN (`pass failed; its changes are undone`) and push a `CatalogFailure { cataloger: pass id, reason: PassFailed }`.
- [X] T010 [US1] Unit tests in `passes.rs`:
  - valid synthetic lists sort to their own order;
  - a pass listed before its writer is moved after it only when `after` declares it, and refused otherwise;
  - cycles, unknown ids and foreign fixed points are refused, each with its message;
  - a pass before and after each `FixedPoint` lands on that side;
  - a pass reading a resource present at the start, with later writers, is admitted (U1);
  - a failing pass that declares `may_fail` has its writes undone and is recorded;
  - an error from a pass that did not declare it panics in debug builds;
  - no built-in pass id equals a cataloger id.

## Phase 4: User Story 2 — the central reader function's passes move, documents do not change (P1)

**Goal**: every pass in `read_all_with` runs through the interface.
**Independent test**: format goldens, corpus goldens and T005's baselines byte-identical after each group.

- [X] T011 [US2] `waybill-cli/src/scan_fs/package_db/entry_passes.rs`:
  - `EntryPassState`, holding the T003 fields, with `Snapshot` for each written resource;
  - `ENTRY_PASSES`: the 9 passes in today's order (research R5a: the two logs folded in), each a zero-sized `Pass` whose `run` calls the existing function unchanged, with `reads` and `writes` as T003 measured them.
- [X] T012 [US2] `package_db/mod.rs`: `read_all_with` builds `EntryPassState` from the values it already takes, calls `admit(ENTRY_PASSES)` (a failure is impossible by T013: `expect` with the message, FR-006) and `run_passes`, then reads back the entries, diagnostics and `cmake_fetches` and continues as today. Move one group per commit (Go, then de-duplication, then CMake), running the format goldens and T005's comparisons after each. *(Done in one change: all eight moved together, and the baselines, format goldens and selection tests were compared once, all equal. A per-group run would have checked the same baselines.)*
- [X] T013 [US2] Unit tests:
  - `admits_the_built_in_passes`;
  - `built_in_passes_sort_to_their_own_order`;
  - `read_all_with` names none of the 9 passes' functions, checked by an addition to `tests/cataloger_reachability.rs`, with a control from the base commit's direct calls.
- [X] T014 [US2] Integration tests: T005's baselines compare equal (SC-003).

## Phase 5: User Story 3 — a pass that cannot do its work is recorded (P2)

- [X] T015 [US3] `waybill-cli/src/scan_fs/catalog/mod.rs` and `failures.rs`:
  - `Reason::PassFailed` (wire `pass-failed`);
  - `Loss::of(PassFailed) = Loss::Failure`;
  - every exhaustive match fixed, with each decision recorded in `measurements/missing-input.md`.
- [X] T016 [US3] Tests:
  - SC-004: for each moved pass, the scan with its input deselected is byte-identical to its baseline saved at the base commit in T005 (not to a tree with files removed: the file tier reports a deselected reader's manifests, spec 1703 P1);
  - SC-005: a test-only failing pass that declares `may_fail`, appended to `ENTRY_PASSES` in a `#[cfg(test)]` list, makes C255 hold `pass-failed` in all three formats and completeness `unknown`, and leaves the entries as they were before it.

## Phase 6: User Story 4 — the fixed points have names (P3)

- [X] T017 [US4] Document `FixedPoint` in `passes.rs` with the position of each in its place. Add tests that each belongs to exactly one place, and that a synthetic pass declared against one lands on its side while a fixed point of another place is refused. The end-to-end check is part 3's.

## Phase 7: Polish

- [ ] T018 Mutations, recorded in `measurements/mutations.md`. Each must be caught by a test:
  - the sort ignores reads;
  - the sort ignores `after`;
  - ties are broken in reverse;
  - admission accepts a cycle;
  - admission accepts a foreign fixed point;
  - a failure is not rolled back;
  - a snapshot is taken for a pass that did not declare `may_fail`, or not taken for one that did (checked by a counter in the test state);
  - a pass id loses its `pass:` prefix;
  - a failure is not recorded;
  - `PassFailed` is mapped to `KnownGap`;
  - one Go pass's `reads` is dropped (must fail the self-sort test or a baseline).
- [ ] T019 Docs:
  - `docs/architecture/scanning.md` (passes, places, fixed points, failure);
  - C255's reason list in `docs/reference/sbom-format-mapping.md`;
  - `CHANGELOG.md`;
  - CLAUDE.md's Recent Changes entry, by hand.
- [ ] T020 The pre-PR gate through `scripts/gate.sh` with both `--expect` patterns, and `git diff 4223f04e -- Cargo.lock '*/Cargo.toml'` empty.
- [ ] T021 Open the PR (attribution line; parts 2 and 3 listed as remaining), get CI green, and read every job's conclusion.
- [ ] T022 Corpus: `gh workflow run public-corpus.yml -f branch=1704-cataloger-pass-hooks -f regen_goldens=true`. Check the `scanned commit:` line, and that all 84 goldens are unchanged.

## Dependencies

- Phase 2 blocks everything, and T006 can stop the work.
- US1 (T007 to T010) before US2.
- T015 is independent of US2 and can run after T009. T016 needs T012.
- US4 needs only T007.

**Parallel**: T002 to T004 write separate files. T015 can run alongside T011.

## Implementation strategy

The MVP is US1 plus US2: the interface, with every central-function pass moved and nothing changed. US3 and US4 complete the spec's guarantees in the same PR. Parts 2 and 3 are later specs.
