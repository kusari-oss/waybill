# Tasks: Cataloger pass hooks, part 2a: the outer function's component passes

**Input**: `specs/1717-outer-pass-hooks/` (spec, plan, research R1–R9, data-model, contracts/component-passes.md, quickstart).
**Base**: `main` at `e361764e`; its production code equals `38180b53`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-005 are tests.

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only. Baselines are saved at the base commit, before any production code changes.
- **Predictions first:** write every count and document change down before its run, then mark it held or failed.
- **Never build while a suite runs.** Integration tests launch `target/debug/waybill`. Copy each release binary to a named file (`waybill-base-1717`, `waybill-after-1717`) before using it.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp`, and check with `cmp`.
- **Code:**
  - exhaustive matches on `CatalogerStatus`, `InputState` and `Reason`;
  - no new `unwrap` outside `#[cfg(test)]`;
  - no new dependency;
  - `scan_cmd.rs` is not touched (FR-010).
- **Before each commit:** check that `git ls-files --others --ignored --exclude-standard waybill-cli/src waybill-cli/tests specs/1717-outer-pass-hooks` lists nothing new except `*.actual.json`.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run; its result goes in the PR description.

## Phase 1: Setup (measurements on the base commit's production code)

- [ ] T001 Write `specs/1717-outer-pass-hooks/measurements/steps.md` (FR-001):
  - **Classify every step of `scan_path_with`** (`waybill-cli/src/scan_fs/mod.rs:467` to the end of the function) as pass, join, copy, entry order, conversion or reading, or other. Give each its line, what it reads and what it writes.
  - **Check R1's 14 components-stage steps line by line.** Mark any step R1 missed as new, and record any correction to R1.
  - **List the entries stage's steps** (after `db_entries.extend(binary_tier.entries)`) for part 2b, unmoved.
- [ ] T002 The probe (FR-007, SC-004). In `waybill-cli/src/scan_fs/package_db/pants_go/mod.rs::enrich`, add one DEBUG event, target `waybill::pants_go::enrich`, with these fields:
  - `source`: `cataloger` when a list was passed, `fallback` when `discover_build_files` ran;
  - `found`: the number of BUILD files;
  - `elapsed_ms`: for the fallback walk.

  Build release and copy it to `target/release/waybill-base-1717`; the event changes no document. The fallback can only find a file in a tree that contains one, so the probe set (FR-007) is:
  - **committed fixture directories** under `waybill-cli/tests/fixtures/` that contain a file named `BUILD` (`find … -name BUILD`);
  - **trees tests build** that write a file named `BUILD`: search `waybill-cli/tests/*.rs` and the `#[cfg(test)]` modules for the string `"BUILD"`. Commit the search's output as the set's control, and scan each such tree by building it with its test's own helper or a copy of it;
  - **the 18 corpus targets** cached under `~/.cache/waybill/corpus/`;
  - **the nine uncached git targets** (`nix-closure-shellcheck`, `-slack-web`, `-openai`, `-slacklinker`, `hpack-hs-opentelemetry` with its variant, `hpack-hs-temporal-sdk`, `hpack-ogmios` with its variant). For each, list the files named `BUILD` at the pinned commit (a blobless fetch, then `git ls-tree -r --name-only <sha>`). A target with none needs no run; one with any is cloned and scanned;
  - **`image-postgres16`**, scanned as the harness scans it;
  - **the ROCm SDK.**

  Run each with `RUST_LOG=waybill::pants_go::enrich=debug`.

  Write `measurements/fallback-walk.md`:
  - per tree: `source`, `found` and `elapsed_ms`;
  - the number of scans with `source=fallback`, which is SC-004's starting figure; on trees without a `BUILD` file the fallback still runs, and finds nothing;
  - **every scan where the fallback found more than 0 files.**

  **If any has `found > 0` with `source=fallback`, stop. Report it to the user and amend the spec before T006.**
- [ ] T003 [P] Pin the dispatcher's input rule before it is factored. In `waybill-cli/src/scan_fs/catalog/dispatch.rs`'s tests, one unit test per row of data-model.md's `input_state` table, built with stand-in catalogers:
  - producer `Ran` with and without its fact;
  - `Degraded`;
  - `Lost` (failing, refused at registration);
  - `Deselected`;
  - `DeselectedDegraded`;
  - kept out by a flag (not registered).

  Each asserts the consumer's `Input` state and the C255 entry. Record the table, as measured, in `measurements/input-rule.md`.
- [ ] T004 Create `waybill-cli/tests/component_passes.rs` (harness after `tests/framework_library_scope.rs`: fixture directory `tests/fixtures/component_passes`, `WAYBILL_UPDATE_COMPONENT_PASSES`). Its trees and runs:
  - `pants_go`: copied from `tests/fixtures/pants_go`, scanned default, with `--catalogers=-pants_go`, with `--no-package-db` and with `--no-binary-scan=all`;
  - `no_build_files`: a small npm and Go tree with no BUILD file;
  - three trees that exercise the components stage, a CMake one, an npm workspace and a cargo workspace, each scanned default, with `--no-package-db` and with `--no-binary-scan=all`.

  Save the baselines **with the base commit's production code** (the T002 event changes no document). Commit them.
- [ ] T005 Write `measurements/predictions.md` (FR-008, C4):
  - every baseline byte-identical, except `pants_go --catalogers=-pants_go`: 13 annotations removed, plus one C255 entry `{"cataloger":"pass:pants-go-enrich","input":"pants_go","reason":"input-deselected"}`, and no reason-code change (R5);
  - the lost case: the pass-level result;
  - SC-004: from T002's count to 0;
  - corpus: 0 changes;
  - SDK timing: the reduction is T002's SDK `elapsed_ms`, give or take noise.

**Checkpoint:** commit T001–T005 (`Spec 1717 T001-T005: inventory, probe, input rule, base baselines, predictions`).

## Phase 2: Foundational (blocks both stories)

- [ ] T006 In `waybill-cli/src/scan_fs/catalog/inputs.rs`, add `CatalogerStatus` (`Ran`, `Degraded`, `Lost`, `Deselected`, `DeselectedDegraded`) and `input_state(status: Option<CatalogerStatus>, fact_present: bool) -> (InputState, Option<Reason>)`, the table in data-model.md.
  - `finalize_all` (`catalog/dispatch.rs`) computes each consumer's state and reasons through it, replacing its inline logic.
  - It records each cataloger's final status in `CatalogOutputs` (`fn statuses(&self) -> &BTreeMap<CatalogerId, CatalogerStatus>`).

  T003's tests must pass unchanged.
- [ ] T007 Carry the statuses out:
  - `package_db::read_all_with` → `DbScanResult.cataloger_statuses` → `scan_fs::scan_path_with`;
  - the statuses stay per call. Each opened archive member's scan runs its own pass list with its own statuses, so `archive/merge.rs` does not merge them; a test asserts `ScanResult` does not carry them.

  No document change: run the full suite with nothing else building, and expect 0 failures.
- [ ] T008 In `waybill-cli/src/scan_fs/catalog/passes.rs`:
  - add `Pass::inputs(&self) -> &'static [CatalogerId]`, defaulting to `&[]`;
  - add `PassState::INPUTS: &'static [CatalogerId]` (the producers a state carries) and `fn status(&self, producer) -> Option<CatalogerStatus>`;
  - `admit` refuses a pass whose inputs the state does not carry (`AdmissionError::UnknownInput`);
  - `run_passes`, before each pass, appends the reason `input_state` returns for each declared input, as `CatalogFailure { cataloger: pass id, reason, input: Some(producer), ecosystems: [] }`;
  - add the new `Resource` variants for data-model.md's state.

  Unit tests:
  - an undeclared input refused;
  - each status recorded as the table says;
  - nothing recorded for an input kept out by a flag;
  - `EntryPassState` (part 1) unaffected, with `INPUTS = &[]`.

**Checkpoint:** commit T006–T008. Full suite: 0 failures, every baseline unchanged.

## Phase 3: User Story 1 - The components stage's passes are declared, not called (P1)

**Goal:** the 14 steps run as passes in `Place::Components`, and documents are unchanged.
**Independent test:** the full suite and T004's baselines are byte-identical, and the reachability search finds none of the 14 entry points called from `scan_path_with`.

- [ ] T009 [US1] Create `waybill-cli/src/scan_fs/component_passes.rs`:
  - `ComponentPassState` (data-model.md), implementing `PassState` with `PLACE = Place::Components`, its `START` resources, `INPUTS = &[ReaderId::PANTS_GO]`, and `save`/`restore`;
  - `COMPONENT_PASSES`: the 14 steps of contract C1, in order, as thin wrappers over the existing functions;
  - `owner-edges` keeps the block's internal order exactly (research R2);
  - `list()` appends a test thread's `TEST_PASSES`;
  - all 14 declare `may_fail` false (FR-009), unless T001 found a way for one to fail. If it did, record the reason in `steps.md` and declare that pass able to fail.

  Unit tests:
  - `admit(&COMPONENT_PASSES)` succeeds. This test guards the panic in T010;
  - a list where a pass reads `SearchPairing` before `cmake-search-pair` writes it is refused (US1 scenario 3).

  At this task `pants-go-enrich` still calls `enrich` as the base commit did (US2 changes it).
- [ ] T010 [US1] In `waybill-cli/src/scan_fs/mod.rs::scan_path_with`, right after the conversion (the base's line 1753):
  - build the state from the locals;
  - `admit(&component_passes::list())`, then `run_passes`;
  - move the fields back: components, relationships, the scan-target coordinate, the root anchors, the two coverages, and the failures appended to `cataloger_failures`.

  Delete the 14 direct calls. On an admission failure, panic, as part 1 does (contract C2); T009's test admits the built-in list.
- [ ] T011 [US1] Run the full suite with nothing building. Expect 0 failures: every committed baseline, the format goldens and T004's baselines unchanged. Any difference is a bug in T009–T010, not a baseline to refresh.
- [ ] T012 [US1] Swaps (FR-004, SC-005), recorded in `measurements/swaps.md`. For each of the 13 adjacent pairs in `COMPONENT_PASSES`:
  - write the prediction (changes a document or not, and why);
  - swap the two entries;
  - run the full suite, and record the failing tests by name;
  - restore with `cp` and check with `cmp`.

  A pair whose swap fails nothing is order-independent on the committed trees: record it, and add no anchor. **A pair that swaps clean but should not (by reading the code) needs a test tree that shows it:** add it to `tests/component_passes.rs`.
- [ ] T013 [US1] Extend `waybill-cli/tests/cataloger_reachability.rs`:
  - each of the 14 entry points (the functions the passes wrap) is not called from `scan_path_with`'s body;
  - `pants_go/mod.rs` does not call `discover_build_files`.

  The control is the base commit's 14 call lines, copied from `e361764e`'s `scan_fs/mod.rs` into the test as a constant, as the file's existing controls are (`cataloger_reachability.rs:297`); the search must find every entry point there (SC-001). The test reads no git history, because CI's checkout is shallow. A second control: `pants_go/mod.rs`'s base `discover_build_files` call line, copied likewise.

**Checkpoint:** commit T009–T013.

## Phase 4: User Story 2 - A deselected or lost cataloger's output is not re-created (P1)

**Goal:** `--catalogers=-pants_go` gives no `waybill:pants-target`, with the pass's C255 entry (#1889), and nothing walks the tree for BUILD files.
**Independent test:** T004's `pants_go` baselines change exactly as T005 predicts; the lost case holds at the pass level; T002's probe reports `source=fallback` 0 times.
**Depends on:** Phases 2 and 3; `pants-go-enrich` is in the list.

- [ ] T014 [US2] In `waybill-cli/src/scan_fs/package_db/pants_go/mod.rs`, `enrich` takes `&Input<Vec<PathBuf>>`:
  - `Present(files)` enriches from `files`;
  - `NotProduced` and `Unavailable` return with no change.

  Remove its `discover_build_files` call. Keep T002's DEBUG event with `source=cataloger` only, so SC-004 stays checkable. `pants-go-enrich` declares `inputs() = &[ReaderId::PANTS_GO]`, and the state's `pants_go_build_files` is resolved by `input_state` from the statuses and the fact.
- [ ] T015 [US2] Regenerate `tests/component_passes.rs`'s baselines (`WAYBILL_UPDATE_COMPONENT_PASSES=1`). Check every difference against T005: only the deselected `pants_go` documents change, and exactly as predicted. Then add assertions in all three formats:
  - **default:** 13 annotations;
  - **deselected:** 0, `pants_go`'s `deselected` entry, and the pass's `input-deselected` entry; reason codes as the base commit;
  - **no BUILD files:** byte-identical;
  - **the flag variants:** byte-identical.
- [ ] T016 [US2] Unit tests in `waybill-cli/src/scan_fs/component_passes.rs`, running `pants-go-enrich` on a built state:
  - `pants_go` `Lost`: no `waybill:pants-target`, one `input-unavailable` entry;
  - `Deselected`: `input-deselected`;
  - `Present(empty)`: no change and no entry;
  - `NotProduced`: no change and no entry.

  Also a component-level check of research R5: `apply_cataloger_failures` on the lost case adds `cataloger-input-unavailable` naming `pass:pants-go-enrich`, and the verdict is unchanged.
- [ ] T017 [US2] Rerun T002's probe set with `waybill-after-1717` (built after T014, copied to a named file). Expect `source=fallback` 0 times; with T013's assertion that `pants_go` no longer calls the walk, this is SC-004. Record the result in `measurements/fallback-walk.md`.
- [ ] T018 [P] [US2] In `docs/reference/sbom-format-mapping.md`'s C255 row, add one sentence (FR-012, contract C5): a pass reading a missing cataloger output is recorded as `pass:<name>` with `input` and `input-deselected` or `input-unavailable`.

**Checkpoint:** commit T014–T018.

## Phase 5: Polish & cross-cutting

- [ ] T019 Write `measurements/mutate.py` (after spec 1716's script: exact-string edits, nextest's failed count, restore by `cp` and check with `cmp`) and run it. Record the results in `measurements/mutations.md`. Each mutation must be killed by a named test:
  - (a) swap one pair T012 found dependent;
  - (b) `run_passes` does not record input entries;
  - (c) `input_state` gives `Present` for `Deselected`;
  - (d) `input-deselected` recorded as `input-unavailable`;
  - (e) an entry recorded for an input kept out by a flag;
  - (f) `admit` accepts an undeclared input;
  - (g) `enrich` walks the tree again when its input is not `Present`;
  - (h) `source-files-union` removed from the list;
  - (i) `owner-edges` loses its snapshot (computed after the first edges).
- [ ] T020 Push, then dispatch `public-corpus.yml` on the branch with `regen_goldens=true`. Download the regenerated goldens, compare every file with the committed ones, and confirm the run scanned the branch's head SHA. Prediction: 0 changes.
- [ ] T021 SDK timing (SC-006): `waybill-base-1717` against `waybill-after-1717`, 3 rounds, interleaved, **alternating which runs first each round**. Record min, median and max of wall, user and sys in `measurements/sdk-after.md`, against T005's prediction.
- [ ] T022 Write the `CHANGELOG.md` `[Unreleased]` entry and the hand-written `CLAUDE.md` "Recent Changes" entry. Do not run `update-agent-context.sh`. Re-read `spec.md` and amend any statement the run made false, with a note.
- [ ] T023 Run the gate (`scripts/gate.sh` with both `--expect` patterns). Show the `Summary` and doctest lines.
- [ ] T024 Open the PR (`Refs #1483`, `Fixes #1889`) with:
  - predictions against results, and the corpus result;
  - the swap table's summary;
  - the attribution line at the end.

  After the user lands it: sync `main`, delete the branch, and comment on #1483 (part 2a done; part 2b, the entries stage, is next) and #1889.

## Dependencies

- **Phase 1:** T001–T005, on the base code. T003 and T004 can run in parallel with each other, but neither while T002's release build is running.
- **Phase 2:** depends on Phase 1. T006, then T007, then T008.
- **US1:** depends on Phase 2. T009, then T010 and T011, then T012 and T013.
- **US2:** depends on US1, because `pants-go-enrich` is one of the list's passes. T014, then T015–T017; T018 at any time.
- **Polish:** depends on both stories. T019, then T020; T021 needs nothing building; T022, then T023, then T024.

## Parallel opportunities

- T003 (unit tests in `dispatch.rs`) and T004 (a new test file and baselines) touch different files.
- T018 (docs) runs alongside T015–T017.
- Builds never overlap a suite run (rule above), which serialises most of the rest.

## Implementation strategy

- **MVP is US1 + US2 together.** US2's fix needs US1's list, and US1 alone changes no document.
- **Stop points:**
  - T002, if the fallback ever finds files;
  - T011, any difference (a bug, never a refresh);
  - T012, a dependent pair with no test showing it.
