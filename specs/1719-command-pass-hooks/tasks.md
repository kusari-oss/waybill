# Tasks: Cataloger pass hooks, part 3a: the scan command's passes after the closure join

**Input**: `specs/1719-command-pass-hooks/` (spec, plan, research R1–R9, data-model, contracts/command-passes.md, quickstart).
**Base**: `main` at `d94b93ab`. The branch's commits before T005 change only `specs/` and the new test suite.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-005 are tests.

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only. Baselines are saved at the base commit, before any production code changes.
- **Predictions first:** write every expected change into `measurements/predictions.md` before its run, then mark it held or failed. The expectation is none.
- **No adjacent-swap sweep** (agreed 2026-12-11). Order is established by reading the code (T012). A swap is used only if a golden diff looks like an ordering problem.
- **Never build while a suite or a timing round runs.** Integration tests launch `target/debug/waybill`. Copy each release binary to a named file (`waybill-base-1719`, `waybill-after-1719`) before using it.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp` and check with `cmp`; never `git checkout` a file under test.
- **Loops over words:** write them in a bash script with arrays, never in the zsh tool shell.
- **Code:**
  - exhaustive matches on `PassErrorKind`;
  - no new `unwrap` outside `#[cfg(test)]`;
  - no new dependency;
  - the moved helpers keep their logic where they live; the wrappers only call them.
- **Before each commit:** check that `git ls-files --others --ignored --exclude-standard waybill-cli/src waybill-cli/tests specs/1719-command-pass-hooks` lists nothing new except `*.actual.json`.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run; its result goes in the PR description.

## Phase 1: Setup (on the base commit's production code)

- [x] T001 Write `specs/1719-command-pass-hooks/measurements/steps.md`: the group in `waybill-cli/src/cli/scan_cmd.rs`, lines 5456–6365 at `d94b93ab`.
  - **Every step,** with its lines, what it reads, what it writes, and which of research R1's 24 passes or R8's summaries it becomes. Record any correction to R1.
  - **For each summary that moves (R8),** the passes between its old and new positions, and a line from each showing that pass does not write what the summary reads. Specifically, confirm that `classify_orphans_pre_emit` never touches `external_references` (search its module, saving the full output).
  - **The three fatal steps (R3):**
    - the exact message text of each;
    - that `apply_root_cpes` builds its errors only with `anyhow!` and `bail!`, with no `context`;
    - that the file tier's `finalize` (`waybill-cli/src/scan_fs/file_tier/mod.rs`) has no error path.
  - **Which committed test exercises each pass** (R9). This is the targeted subset `mutate.py` runs for that pass (T015).
  - **Every site that constructs `PassError` or calls `run_passes`,** in `src` and `tests`, each search's full output saved to a file with its count read.
- [x] T002 Write `waybill-cli/tests/command_passes.rs`, with baselines in `waybill-cli/tests/fixtures/command_passes/`, written when `WAYBILL_UPDATE_COMMAND_PASSES` is set. Save them now, at the base. Each case saves the three formats (when written) and `.status.txt`, `.stderr.txt` (masked as `tests/joined_entry_passes.rs` masks it), `.files.txt` (the output directory's file names) and `.info.txt` (INFO lines, sorted). Closure cases also save `.nix-calls.txt`, using the stub from `tests/common/nix_stub.rs`.
  - **`root-cpe-no-subject`:** a dpkg tree (copy `tests/operator_cpe.rs`'s `dpkg_root`) with `--root-cpe cpe:2.3:a:waybill-fixture:x:1:*:*:*:*:*:*:*`. Assert at the base: exit 1, stderr contains `no named subject`, no file written.
    - **Control `root-cpe-named`:** the same with `--root-name waybill-fixture-x --root-version 1`, which writes all three documents.
  - **`closure-no-nixpkgs-security`:** a stub closure tree, as `tests/nix_closure_cataloger.rs` builds one, with `--nix-closure --no-nixpkgs-security`.
    - **Control `closure-nixpkgs-security`:** the same without `--no-nixpkgs-security`. Assert at the base that the two call logs differ by the declarations' calls.
  - **`filters-with-file-tier`:** a tree with runtime and development-scoped npm packages (lockfile plus `package.json`), a component of a second tier, and a loose file the file tier reports. Run with `--tier <t> --exclude-scope dev --file-inventory orphan`. Choose `<t>` (`source-only`, `design-only` or `source-and-binary`) by running each at the base and recording the result in `steps.md`: the one under which `--tier` removes at least one component and a file-tier component survives. Assert at the base: `--tier` removed something; a `dev`-scoped package is absent; a file-tier component is present. *Corrected at T002:* every value but `all` removes the file-tier component (`steps.md`), so none keeps one. The case uses `source-only` and asserts the property that matters instead: the file tier's `run.sh`, which joins after the first `--tier` call, is removed, so only the second call can have removed it. A control scan without the filters keeps all three components.
  - ~~`lost-reader-split`~~ *Dropped at T002:* `post_move_reader_fixes::a_split_scan_exits_3_with_the_flag` already pins it: exit 3 under `--split`, every document written, and the record in each.
  - **`emit-closure-tree`** (`#[ignore]`): writes the stub closure tree and its stub `nix` to `$WAYBILL_EMIT_DIR`, for T018's timing. It asserts nothing.
- [x] T003 Build release at the base and copy it to `target/release/waybill-base-1719`, for T014 and T018. Nothing may run meanwhile.
- [x] T004 Write `specs/1719-command-pass-hooks/measurements/predictions.md`, before any code changes:
  - **documents:** none change: no committed baseline, format golden, corpus golden or T002 baseline (research R5);
  - **INFO lines:** the three that move (R8) keep text, payload and condition, and every `.info.txt` (sorted) is unchanged;
  - **the stub `nix` call logs:** unchanged;
  - **tests:** only compile-level changes at the `PassError` and `run_passes` sites T001 lists; no assertion changes.

## Phase 2: Foundational, the fatal pass outcome (blocks US1 and US2)

- [ ] T005 Tests first, in `waybill-cli/src/scan_fs/catalog/passes.rs` (`tests`):
  - `s1719_a_fatal_error_stops_the_list`: a pass returning `PassError::fatal("stop")`, then a second pass. `run_passes` returns `Err` with kind `Fatal` and message `stop`. The second pass did not run, nothing was recorded, and the first pass's writes stand;
  - the control is the existing `a_failing_pass_is_undone_and_recorded` (a `may_fail` pass's recoverable error: recorded, restored, the list continues), extended to assert `Ok`. *Amended at T005:* a second test would have duplicated it;
  - the fatal pass in the first test declares no `may_fail`, so the same test shows a fatal error does not trip the debug assertion. *Amended at T005:* this was planned as a third test.
- [ ] T006 Implement, in `waybill-cli/src/scan_fs/catalog/passes.rs`:
  - `PassErrorKind::{Recoverable, Fatal}`, and `PassError { kind, message }` with `recoverable` and `fatal` constructors. Derive `thiserror::Error` with `#[error("{message}")]` and no source.
  - `run_passes` returns `Result<(), PassError>`, and returns a fatal error immediately (data-model).

  Then update every site T001 listed:
  - the three existing `PassError { message }` constructions (`passes.rs:470`, `:734`; `package_db/entry_passes.rs:370`) become `PassError::recoverable`;
  - `waybill-cli/src/scan_fs/package_db/mod.rs:2285` propagates through a new `#[error(transparent)] Pass(#[from] PassError)` variant of `PackageDbError`;
  - `waybill-cli/src/scan_fs/mod.rs:839` and `:1678` propagate with `?`;
  - test calls take the `Result` and assert `Ok`.

  Run the full suite: 0 differences. Commit.
- [ ] T007 In `waybill-cli/src/scan_fs/catalog/passes.rs`, add the 30 new `Resource` variants (data-model). Each place's admission tests must still pass.

## Phase 3: User Story 1, the command's post-join passes are declared, not called (P1)

**Goal:** 24 passes and 2 points at `Place::Command`; `execute` calls none of them by name.
**Independent test:** the full suite and T002's suite are byte-identical (documents, stderr, status, files, sorted INFO lines, `nix` calls). The reachability search finds the base's calls in its control and none on the branch.

- [ ] T008 [US1] Tests first, in the `#[cfg(test)]` module of the new `waybill-cli/src/cli/command_passes.rs`:
  - the built-in list is admitted in its order, `ClosureJoin` first and `ResolvedPhase` immediately before `resolved-phase`;
  - no pass is `may_fail`; no pass declares an input, and `INPUTS` is empty;
  - **the anchors:** `root-contents-verdict` is after `Point(ClosureJoin)`; `resolved-phase` is after `Point(ResolvedPhase)`; `propagate-scope` is `before: [ResolvedPhase]`;
  - **the points bind.** A test pass declared `before: [ResolvedPhase]` and listed before the point runs before `resolved-phase`. The same pass listed after `resolved-phase`, while reading `Components`, is refused with `Cycle`.
- [ ] T009 [US1] Implement `CommandState` (`PassState`: `PLACE = Command`, `START` as data-model, `INPUTS = []`, `Saved = ()`), its constructor that moves the values in, and a `finish` that moves them back. Then the 24 thin wrappers in research R1's order, `COMMAND_PASSES` and `list()` (with a test thread's `TEST_PASSES`), in `waybill-cli/src/cli/command_passes.rs`. Declare the module in `waybill-cli/src/cli/mod.rs`.
  - The wrappers move the existing calls unchanged, including each INFO and DEBUG line's text, payload and condition (FR-012).
  - `root-contents-verdict` and `root-cpes` map their `Err` to `PassError::fatal` with the same message.
  - `resolved-phase` maps a fatal `CatalogError` to `PassError::fatal(error.to_string())`.
  - **Visibility:** the seven helpers the wrappers call that are private to `waybill-cli/src/cli/scan_cmd.rs` become `pub(super)`, visible within `cli` only, and stay where they are: `apply_tier_filter`, `apply_exclude_scope_filter`, `closure_root_contents_verdict`, `fill_missing_cpes`, `apply_cpe_map`, `apply_root_cpes`, `record_closure_cpe_sources`.
- [ ] T010 [US1] In `waybill-cli/src/cli/scan_cmd.rs`:
  - **Keep** `warn_if_root_heuristic_outranked` inline (research R1).
  - **Replace** lines 5468–6219 with:
    - building `CommandState`, which takes `cataloger_failures` as its `Failures` resource;
    - `admit(&command_passes::list())`, panicking on refusal as parts 1, 2a and 2b do;
    - `run_passes(&order, &mut state, &mut recorded)?`, where `recorded` is a fresh local list, so the failure list is not borrowed twice;
    - `state.finish()`, then appending `recorded` to the returned failure list (C255 renders sorted, so order is irrelevant; nothing is predicted there);
    - then R8's summaries, computed from the returned values, the exit status after the append.
  - **Run the full suite and `tests/command_passes.rs`.** Expect only the compile-level test changes `predictions.md` names. Any other failure is a bug: stop and fix it, never refresh it. Mark each prediction held or failed. Commit.
- [ ] T011 [US1] Extend `waybill-cli/tests/cataloger_reachability.rs`:
  - `SPEC_1719_PASS_CALLS`: the call needles of the 24 passes (26 calls, since `scope-seeds` and `role-scope` each wrap two), from the base's lines (`closure_root_contents_verdict(`, `fill_missing_cpes(`, `apply_cpe_map(`, `apply_root_cpes(`, `record_closure_cpe_sources(`, `component_root_seeds(`, `withdraw_compiler_supplied_scope(`, `added_seeds(`, `anchor_seeds(`, `propagate_non_runtime_scope_seeded(`, `apply_lifecycle_scope_to_edges(`, `runtime::evidence(`, `assign_role_scope(`, `withdraw_scope_runtime_evidence_contradicts(`, `closure_resolved_tier::retier(`, `boot_library_edges::apply(`, `bootstrap_boot_scope::apply(`, `type_artifact_absent_edges(`, `declarations::run(`, `run_resolved(`, `ci_scope::apply(`, `test_scope::apply(`, `inherit_nested_scope(`, `apply_tier_filter(`, `apply_exclude_scope_filter(`, `classify_orphans_pre_emit(`);
  - `s1719_execute_calls_no_post_join_pass_by_name`. `execute` keeps exactly the calls of the group before the closure join, which part 3b moves: `apply_tier_filter(` once (its first call); every other needle 0;
  - `s1719_the_post_join_search_finds_every_call_there_was`, with the base's lines copied in as a constant.
- [ ] T012 [US1] Write `specs/1719-command-pass-hooks/measurements/order.md` (FR-010). Check research R7's table against the code on the branch:
  - each stated constraint is expressed as data flow (both passes share a resource, and the list order holds) or as an anchor;
  - each anchor's doc comment states the constraint and where the code stated it;
  - each pair the code calls order-free is not anchored.

  Record any constraint found while reading that R7 missed, and how it is expressed.

## Phase 4: User Story 2, a step that ends the scan ends it as it does today (P1)

**Goal:** the three scan-ending cases give the same message and exit status as today and write nothing; `--fail-on-lost-reader` still exits 3 after writing.
**Independent test:** T002's `root-cpe-no-subject` and `lost-reader-split` baselines, `nix_closure_cataloger`'s `require-root-contents-missing` baselines, and `closure_binary_contents`' no-document assertions all pass unchanged, plus the unit tests below.

- [ ] T013 [US2] Unit tests in `waybill-cli/src/cli/command_passes.rs`:
  - `s1719_a_fatal_resolved_phase_error_ends_the_list`: `resolved-phase` over a state whose resolved catalogers include a synthetic one with `Behaviour::FailFatal` (`waybill-cli/src/scan_fs/catalog/testing.rs`). It returns a fatal `PassError` carrying the `CatalogError`'s message, and a test pass listed after it does not run;
  - `s1719_the_verdict_and_root_cpes_are_fatal`: each over a state built to fail (an unread closure root under `--nix-closure-require-root-contents`; `--root-cpe` with no named subject) returns kind `Fatal` with the base's message text from T001.
- [ ] T014 [US2] Write `specs/1719-command-pass-hooks/measurements/scan_ending.md`. Run `waybill-base-1719` and the branch's release binary on each case: quickstart's `--root-cpe` case, T002's `lost-reader-split` tree, and the stub closure tree with `--nix-closure-require-root-contents` and an unread root. Compare stderr byte for byte, the exit status and the files written. Expected: identical.

## Phase 5: Polish & cross-cutting

- [ ] T015 Write `specs/1719-command-pass-hooks/measurements/mutate.py` and `mutations.md` (SC-005). Each mutation runs only the targeted subset T001 named for what it touches, not the workspace. The mutations:
  - each of the 24 passes made a no-op, one at a time;
  - each fatal pass's error made recoverable (expected: the debug assertion fires, or the scan writes documents);
  - `run_passes` continuing after a fatal error;
  - each of the three anchors removed;
  - the exit status computed before `resolved-phase`;
  - C202 computed before `propagate-scope`.

  Each survivor is explained as equivalent (for example, an anchor already implied by data flow), recorded as unexercised with its reason, or gets a test.
- [ ] T016 [P] Update `docs/architecture/scanning.md`'s account of the pass interface: the `Command` place and its list, the two fixed points, and the fatal outcome against `may_fail`.
- [ ] T017 Dispatch `public-corpus.yml` on the branch and confirm the regenerated corpus files are identical (0 predicted). The result goes in the PR description, not in a commit.
- [ ] T018 Timing (SC-006). Write `specs/1719-command-pass-hooks/measurements/timing.sh`: bash, with arrays; 3 rounds; the order alternating; each line naming the binary that ran. Time `waybill-base-1719` against `waybill-after-1719` with nothing building, on the ROCm SDK and on T002's emitted closure tree with its stub `nix` on `PATH`. Write the result to `measurements/sdk-after.md`. Predicted: within noise.
- [ ] T019 Add the CHANGELOG `[Unreleased]` entry and the hand-written CLAUDE.md "Recent Changes" entry; do not run `update-agent-context.sh`. Amend any spec, plan or research statement the measurements proved false, with a note.
- [ ] T020 Run the gate: `scripts/gate.sh` with both `--expect` patterns. Record the `Summary` line. Check FR-014: `git diff main -- '*Cargo.toml' Cargo.lock` is empty.
- [ ] T021 Open the PR (`Refs #1483`): predictions against results, the order check, the scan-ending comparison, mutations, timing, the corpus result, and the attribution line. After the land: sync main, delete the branch, and comment on #1483 (part 3a done; part 3b next).

## Dependencies

- **Phase 1:** T001–T004, on the base code. T001 and T002 touch different files. T003 is a release build, so nothing runs meanwhile. T004 needs T001.
- **Phase 2:** T005, then T006 (commit), then T007. All of it depends on Phase 1.
- **US1:** depends on Phase 2. T008 and T009, then T010, then T011 and T012.
- **US2:** depends on T009, since its passes are the wrappers, and on T010 for T014's branch binary. T013, then T014.
- **Polish:** T015 after T012 and T013; T016 at any time after T009; T017 after T010; T018 with nothing building; then T019, T020, T021.

## Parallel opportunities

- T001 (`measurements/steps.md`) and T002 (a new test file and baselines) touch different files.
- T016 (docs) can be written while any suite runs, because it builds nothing.
- T011 (reachability) and T012 (order notes) touch different files. They run together only while no suite is running.
- Builds never overlap a suite run or a timing round, which serialises most of the rest.

## Implementation strategy

- **The foundation, Phase 2, ships alone.** The fatal outcome changes no document and is used nowhere yet.
- **US1 and US2 land together.** The move (US1) is what puts the fatal passes in the list; US2 verifies they behave as today.
- **Stop points:**
  - T006 or T010: any document, stderr, status or call-log difference;
  - T010: any test failure `predictions.md` does not name, which is a bug and is never refreshed;
  - T014: any scan-ending difference between the two binaries;
  - T015: a pass whose removal no targeted suite notices, unless it is explained.
