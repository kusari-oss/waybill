# Tasks: Cataloger pass hooks, part 3b-1: the scan command's passes before the closure join

**Input**: `specs/1720-pre-join-pass-hooks/` (spec with 4 clarifications, plan, research R1–R11, data-model, contracts/pre-join-passes.md, quickstart).
**Base**: `main` at `9620aa56`. The branch's commits before T006 change only `specs/` and the new test suite.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-006 are tests.

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only. Baselines are saved at the base commit, before any production code changes.
- **Predictions first:** write every expected change into `measurements/predictions.md` before its run, then mark it held or failed. The expectation is no document change.
- **No adjacent-swap sweep** (agreed 2026-12-11). Order is established by reading the code (T014). A swap is used only if a golden diff looks like an ordering problem.
- **Never build while a suite or a timing round runs.** Integration tests launch `target/debug/waybill`. Copy each release binary to a named file (`waybill-base-1720`, `waybill-after-1720`) before using it.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp` and check with `cmp`; never `git checkout` a file under test.
- **Loops over words:** write them in a bash script with arrays, never in the zsh tool shell.
- **Network:** no test reaches deps.dev, ClearlyDefined or Hackage. Network passes are tested against `wiremock` only (research R6).
- **Code:**
  - exhaustive matches on `PassErrorKind`;
  - no new `unwrap` outside `#[cfg(test)]`;
  - no new dependency;
  - each moved helper keeps its logic where it lives, and the passes only call it. The two signature changes (T009) are the exception.
- **Before each commit:** check that `git ls-files --others --ignored --exclude-standard waybill-cli/src waybill-cli/tests specs/1720-pre-join-pass-hooks` lists nothing new except `*.actual.json`.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run; its result goes in the PR description.

## Phase 1: Setup (on the base commit's production code)

- [x] T001 Write `specs/1720-pre-join-pass-hooks/measurements/steps.md`: the group in `waybill-cli/src/cli/scan_cmd.rs`, lines 4161–5209 at `9620aa56`.
  - **Every step,** with its lines, what it reads and writes, and what it becomes: one of research R1's 24 passes, or R2's configuration, summary or constant that stays in `execute`. Record any correction to R1 or R2.
  - **Three confirmations:**
    - no step in the group can fail and let the scan continue (FR-010): name each error path;
    - after 5209, `_extracted` is only held, never read (save the search's full output);
    - pass 16 (`layer-digest`) reads only `layer_path_map`. This decides whether the state carries `ExtractedImage` or a `LayerPaths` resource (data-model).
  - **The eight scan-ending sites (R5):** for each, the exact error type its `?` produces today, and a CLI invocation that reaches it, taken from the suites named below. A site no invocation can reach (for example, a merge error that the interleaving check always pre-empts) is recorded with its reason and dropped from T002.
  - **Which committed test exercises each pass (R10).** Search with `grep -rlE` and save the full output; never pipe through `head`. This is the targeted subset `mutate.py` runs for that pass (T018).
  - **Every site that constructs or compares a `PassError`,** or calls `run_passes`, in `src` and `tests`, with each search's full output saved and its count read.

  Also write `specs/1720-pre-join-pass-hooks/measurements/awaits.md` (FR-003): for each of the four network steps, the call chain to each `.await` and each `JoinSet::spawn`, with file and line. This makes R3's reading reproducible.
- [x] T002 Write `waybill-cli/tests/pre_join_passes.rs`, with baselines in `waybill-cli/tests/fixtures/pre_join_passes/`, written when `WAYBILL_UPDATE_PRE_JOIN_PASSES` is set. Save them now, at the base.
  - **What each case saves:**
    - `.status.txt`;
    - `.stderr.txt`, holding the stderr lines that are not log lines (the error and its `Caused by:` chain), with temp paths masked;
    - `.files.txt` (the output directory's file names);
    - for cases that write documents, the three formats and `.log.txt` (the INFO and WARN lines, sorted, without timestamps).
  - Each case scans once. Every invocation passes `--no-deps-dev --no-clearly-defined`, plus `--offline` where the case needs it. Each runs with `HOME` set to a per-test temp directory, as `tests/command_passes.rs` does, because an offline deps.dev or ClearlyDefined pass still reads its disk cache under `$HOME`.
  - **The eight sites,** per T001's invocations, each asserting at the base: exit 1, no file written, and stderr containing its top line:
    - `pkg-alias-conflict`;
    - `bind-to-source-missing`;
    - `annotator-interleaving`;
    - `metadata-file-missing`;
    - `metadata-merge-error`;
    - `supplement-missing`;
    - `supplement-merge-error`;
    - `nix-eval-system-bad`.

    The four with a cause (`bind-to-source-missing`, `metadata-file-missing`, `supplement-missing`, `supplement-merge-error`) also assert a `Caused by:` line.
  - **The control, `operator-inputs-valid`:** one tree, with a valid `--supplement-cdx`, `--bind-to-source` (a path scan, so its WARN), `--pkg-alias`, `--creator`, `--metadata-file`, `--conclude-licenses`, `--project-discovery=root-only` and `--tier source-only`. It writes all three documents.
  - **An image case, `image-bound`** (*added at T002*, `steps.md`): a synthetic image with one ELF, `--bind-to-source` and `--pkg-alias`. It pins pass 16 (`waybill:layer-digest`), which no local suite does, and the image branch of passes 11 and 12.
  - **Two closure cases,** against the stub `nix` (`tests/common/nix_stub.rs`'s `NixStub`), each also saving `.nix-calls.txt`:
    - `closure-deselected`: `--nix-closure --catalogers=-nix_closure`. Assert at the base that no closure component is present;
    - `nix-eval`: `--nix-eval` on a tree the pass enriches. Use `tests/nix_eval_tier.rs`'s stub set-up. Assert at the base that the call log names an `eval`.
- [x] T003 Build release at the base and copy it to `target/release/waybill-base-1720`, for T017 and T021. Nothing may run meanwhile.
- [x] T004 Write `specs/1720-pre-join-pass-hooks/measurements/predictions.md`, before any code changes:
  - **documents:** none change, neither in any committed baseline, format golden or corpus golden nor in any T002 baseline;
  - **C255 and C105:** no entry;
  - **log lines:** every `.log.txt` unchanged, and no log line moves relative to another (R2);
  - **stderr, status and files:** unchanged on the eight sites;
  - **stub `nix` call logs:** unchanged;
  - **tests:**
    - `cataloger_reachability.rs::the_resolved_phase_runs_after_the_marking_and_before_the_status` changes, because `mark_uncontained(` leaves `scan_cmd.rs` and `failures: cataloger_failures` may appear twice. It changes to follow the marking into `cli/pre_join_passes.rs` and to show that the pre-join list runs before part 3a's;
    - `cataloger_reachability.rs::s1719_execute_calls_no_post_join_pass_by_name` changes: it expects `apply_tier_filter(` once in `execute`, the call this spec moves, and will expect it 0 times;
    - compile-level changes at the `PassError` sites T001 lists;
    - no other assertion changes.

## Phase 2: Foundational, the interface (blocks US1 and US2)

- [x] T005 Tests first, in `waybill-cli/src/scan_fs/catalog/passes.rs` (`tests`):
  - `s1720_into_anyhow_returns_the_original_chain`: a `PassError::fatal_from` over `anyhow!("inner").context("outer")`. `format!("{:?}", e.into_anyhow())` equals `format!("{:?}", <the same error built directly>)`, and contains `Caused by:`;
  - `s1720_a_message_only_error_renders_as_before`: `PassError::fatal("stop").into_anyhow()` renders exactly as `anyhow::Error::from(PassError::fatal("stop"))` does today;
  - `s1720_display_is_the_top_line`: `fatal_from(..).to_string()` is `outer`.
- [x] T006 Implement in `waybill-cli/src/scan_fs/catalog/passes.rs`:
  - `PassError.original: Option<anyhow::Error>`;
  - `fatal_from` and `into_anyhow`;
  - drop `Clone`;
  - `PartialEq` by hand over kind and message, with `Eq`.

  Update the sites T001 listed. Run the full suite: 0 differences. Commit.
- [x] T007 Tests first, in `waybill-cli/src/scan_fs/catalog/passes.rs` (`tests`), with a test state `AsyncLog` (`ASYNC = true`) and an async test pass that awaits `tokio::task::yield_now()`:
  - `s1720_an_async_pass_is_refused_in_a_sync_state`: `admit` over `Log` (`ASYNC = false`) holding the async pass returns `AsyncPassAtSyncPlace`;
  - ~~`s1720_an_async_pass_never_runs_synchronously`~~ *Moved at T007:* over a test pass it would test only itself. `s1720_run_passes_async_runs_in_order` shows `run_passes_async` reaches an async pass only through `run_async`; the production network passes' own `run` is tested in T010;
  - `s1720_run_passes_async_runs_in_order`: sync and async passes interleaved, run in list order, trail checked;
  - `s1720_run_passes_async_stops_on_a_fatal_error` and `s1720_run_passes_async_restores_and_records_a_recoverable_one`. Each mirrors the existing `run_passes` test of the same behaviour, which is its control.
- [x] T008 Implement in `waybill-cli/src/scan_fs/catalog/passes.rs`, per contracts/pre-join-passes.md:
  - `PassState::ASYNC`, `Pass::is_async`, `Pass::run_async`, `PassFuture`;
  - the `admit` check and `AdmissionError::AsyncPassAtSyncPlace` (with its `Display`);
  - `run_passes_async`, with `run_passes` moved onto the same private helpers: input records, the save, and settling a result.

  Run the full suite: 0 differences. Commit.
- [x] T009 In `waybill-cli/src/scan_fs/catalog/passes.rs`, add the new `Resource` variants (data-model; 27 or 28 per T001). In `waybill-cli/src/cli/scan_cmd.rs`:
  - `warn_if_root_heuristic_outranked` takes `&command_passes::RootConfig` instead of `&ScanArgs`;
  - `build_pkg_alias_map` takes the `--pkg-alias` values instead of `&ScanArgs`, and still reads `WAYBILL_PKG_ALIAS` itself.

  Both call sites still pass the same values. Every place's admission tests must still pass.

## Phase 3: User Story 1, the steps before the closure join are declared, not called (P1)

**Goal:** 24 passes and the `ClosureJoin` point in `PreJoinState`; `execute` calls none of them by name.
**Independent test:** the full suite and T002's suite are byte-identical (documents, stderr, status, files, sorted log lines, `nix` calls). The reachability search finds the base's calls in its control and none on the branch.

- [x] T010 [US1] Tests first, in the `#[cfg(test)]` module of the new `waybill-cli/src/cli/pre_join_passes.rs`:
  - the built-in list is admitted in exactly its order and ends with `Point(ClosureJoin)`;
  - no pass is `may_fail`; no pass declares an input; `INPUTS` is empty;
  - the async passes are exactly the four network passes;
  - every pass id is unique across the five lists: `ENTRY_PASSES`, `JOINED_ENTRY_PASSES`, `COMPONENT_PASSES`, `COMMAND_PASSES` and `PRE_JOIN_PASSES`;
  - each network pass's own `run` returns a fatal error naming it (moved here from T007);
  - each network pass's `switches` names a long option of `sbom scan`, read from `ScanArgs`'s clap command, with its effect (`Skips` or `StopsRequests`) as the contract's table gives it;
  - **each anchor holds** (R8). The admitted order equals the list, so an anchor is invisible in the built-in list. For each anchored pass, a test list places it before its anchor target, and that list is admitted with the pass after the target. Each `before: [ClosureJoin]` pass, listed after the point in a test list, is admitted before it; with its `before` removed, it stays after.
- [x] T011 [US1] Implement `PreJoinState` in `waybill-cli/src/cli/pre_join_passes.rs`:
  - `PassState` with `PLACE = Command`, `ASYNC = true`, `START` as data-model, `INPUTS = []` and `Saved = ()`;
  - a constructor that moves the values in, and a `finish` that moves them back.

  Then, in the same file:
  - the 24 passes in research R1's order, with their anchors (R8);
  - `PRE_JOIN_PASSES`, and `list()` with a test thread's `TEST_PASSES`.

  Declare the module in `waybill-cli/src/cli/mod.rs`. The passes:
  - **The moved calls are unchanged,** including each log line's text, payload and condition (FR-011), and the two `eprintln!` warnings.
  - **The eight sites map their error with `PassError::fatal_from`,** using exactly the error their `?` produces today.
  - **Pass 4** builds its source through `EnrichmentInputs::clearly_defined`, only when enabled.
  - **Passes 14 and 15** write their guards into the state.
  - **Visibility:** helpers private to `scan_cmd.rs` that the passes call become `pub(super)` and stay where they are. List each in the commit message.
- [x] T012 [US1] In `waybill-cli/src/cli/scan_cmd.rs`, replace the group (R1's lines) with:
  - the configuration of R2, kept where it is;
  - building `PreJoinState`;
  - `admit(&pre_join_passes::list())`, panicking on refusal as the other places do;
  - `run_passes_async(&order, &mut state, &mut recorded).await.map_err(PassError::into_anyhow)?`;
  - `state.finish()`, binding the two guards to locals held to the end and taking back `extracted_image`, `exclude_set` and the deps.dev client and source;
  - `non_closure_compilers`, then appending `recorded` to the failure list.

  The closure join stays inline and unchanged, followed by part 3a's list.

  **Run the full suite and `tests/pre_join_passes.rs`.** Expect only the test changes `predictions.md` names. Any other failure is a bug: stop and fix it, never refresh it. Mark each prediction held or failed. Commit.
- [x] T013 [US1] Extend `waybill-cli/tests/cataloger_reachability.rs`:
  - `SPEC_1720_PASS_CALLS`: the call needles of the 24 passes' helpers, from the base's lines (T001). Examples: `mark_uncontained(`, `warn_if_root_heuristic_outranked(`, `enrich_components(`, `cd_enrich_components(`, `enrich_dep_graph(`, `deduplicate(`, `canonicalize_source_files_by_purl(`, `reconcile_design_source_tiers(`, `build_pkg_alias_map(`, `SourceSbomContext::load(`, `attach_bindings_to_components(`, `resolve_identifiers(`, `merge_file_and_flags(`, `supplement::load(`, `supplement::merge(`, `install_reader_root_anchors(`, `tag_components_with_layer_digest(`, `tag_components_with_workspace_member(`, `apply_scope_filter(`, `apply_operator_asserted_conclusions(`, `ClosureCompilers::from_closure(`, `stack_compiler::apply(`, `nhp::enrich(`, `apply_renames(`;
  - `s1720_execute_calls_no_pre_join_pass_by_name`. `execute` keeps only the closure join's calls and the second `warn_if_root_heuristic_outranked(` (spec 1721's); every other needle is 0. Before that, `apply_tier_filter(` drops from 1 to 0 in `scan_cmd.rs`; spec 1719's test expects 1 and is updated with its reason;
  - `s1720_the_pre_join_search_finds_every_call_there_was`, with the base's lines copied in as a constant.
- [x] T014 [US1] Write `specs/1720-pre-join-pass-hooks/measurements/order.md` (FR-009). Check research R8's table against the code on the branch:
  - each stated constraint is expressed as data flow (both passes share a resource, and the list order holds) or as an anchor;
  - each anchor's doc comment states the constraint and its source;
  - each pair the code calls order-free is not anchored.

  Record any constraint found while reading that R8 missed, and how it is expressed.

## Phase 4: User Story 2, network enrichment and operator input behave as today (P1)

**Goal:** the same requests under the same conditions; the same errors, cause chains included, at the same point; the guards held where the emitters read them.
**Independent test:** T002's eight sites and control; the unit tests below; T017's comparison of the two binaries.

- [x] T015 [US2] Unit tests in `waybill-cli/src/cli/pre_join_passes.rs`, each over a state built to fail as T001's invocation does:
  - *Amended at T015:* the interleaving check reads the process's own argv, so it cannot be built into a state; `tests/pre_join_passes.rs` is its only check. The other seven sites are compared here;
  - **the five fatal passes:** `pkg-alias`, `bind-to-source`, `user-metadata` (three states), `supplement` (load and merge) and `nix-eval-config`. Each returns kind `Fatal`, and its `into_anyhow()`'s `{:?}` equals the text T002 saved at the base for that site (minus `Error: `);
  - a test pass listed after a failing one does not run;
  - after `supplement` succeeds, the supplement's thread-local is set on the test thread, and dropping the state clears it. The same holds for `reader-root-anchors`.
- [x] T016 [US2] Mock-server tests (SC-004) in `waybill-cli/src/cli/pre_join_passes.rs`: `#[tokio::test]`, with `wiremock` servers for deps.dev and ClearlyDefined. The deps.dev source's disk cache is off (`with_disk_cache(false, ..)`). The ClearlyDefined constructor is pointed at its mock with `CdDiskCache::disabled()`; `ClearlyDefinedSource::with_parts` becomes `pub(crate)` for this. No test touches a cache directory. They run the admitted list's four network passes over a two-component npm fixture.
  - **deps.dev on, ClearlyDefined off:** pass 3 makes its batch request; pass 4 makes none.
  - **ClearlyDefined on:** pass 4 makes its requests.
  - **A graph that adds a component:** pass 7 requests that component. A graph that adds none: pass 7 makes no request.
  - **`--offline`:** no request reaches either server.
  - **Each source disabled by its switch:** no request to it.

  Compare requests as a set within a pass (method, path, body), and the passes in order. Write `specs/1720-pre-join-pass-hooks/measurements/moves.md`: for each network pass, its body against its base lines, with every difference listed (field renames only).
- [x] T017 [US2] Write `specs/1720-pre-join-pass-hooks/measurements/scan_ending.sh` (spec 1719's, adapted) and `scan_ending.md`. Run `waybill-base-1720` and the branch's release binary on the eight sites and the control. Compare non-log stderr byte for byte, cause chains included, plus the exit status and the files written. Expected: identical.

## Phase 5: Polish & cross-cutting

- [ ] T018 Write `specs/1720-pre-join-pass-hooks/measurements/mutate.py` and `mutations.md` (SC-006). Each mutation runs only the targeted subset T001 named, plus the T015 and T016 unit tests. The mutations:
  - each of the 24 passes made a no-op, one at a time;
  - each fatal site's `fatal_from` replaced by `fatal(message)`, which drops the chain. Expected: T015 and T002's stderr baselines fail;
  - `run_passes_async` continuing after a fatal error;
  - each anchor removed **in T010's reordered test list**. Removed from the built-in list alone, an anchor changes nothing (R8), so that mutation is equivalent by construction and is not run;
  - a guard dropped inside its pass instead of being written to the state;
  - `extracted_image` not taken back (expected: an image test fails, or explain).

  Each survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- [ ] T019 [P] Update `docs/architecture/scanning.md`'s account of the pass interface: async passes and where they are allowed, fatal errors that carry a cause, and the pre-join list ending at `ClosureJoin` with the join still inline until spec 1721.
- [ ] T020 Dispatch `public-corpus.yml` on the branch and confirm the regenerated corpus files are identical (0 predicted). The result goes in the PR description, not in a commit.
- [ ] T021 Timing (SC-007). Write `specs/1720-pre-join-pass-hooks/measurements/timing.sh` (spec 1719's, adapted): bash, with arrays; 3 rounds; the order alternating; each line naming the binary that ran. Time `waybill-base-1720` against `waybill-after-1720` with nothing building, on the ROCm SDK and on a stub closure tree with its stub `nix` on `PATH`. Write the result to `measurements/sdk-after.md`. Predicted: within noise.
- [ ] T022 Add the CHANGELOG `[Unreleased]` entry and the hand-written CLAUDE.md "Recent Changes" entry; do not run `update-agent-context.sh`. Amend any spec, plan or research statement the measurements proved false, with a note.
- [ ] T023 Run the gate: `scripts/gate.sh` with both `--expect` patterns. Record the `Summary` line. Check FR-013: `git diff main -- '*Cargo.toml' Cargo.lock` is empty.
- [ ] T024 Open the PR (`Refs #1483`): predictions against results, the order check, the scan-ending comparison, the network tests, mutations, timing, the corpus result, and the attribution line. After the land: sync main, delete the branch, and comment on #1483 (part 3b-1 done; 3b-2, the closure join, next as spec 1721).

## Dependencies

- **Phase 1:** T001–T004, on the base code. T001 and T002 touch different files, but T002 needs T001's invocations. T003 is a release build, so nothing runs meanwhile. T004 needs T001.
- **Phase 2:** T005, T006 (commit), T007, T008 (commit), T009. All of it depends on Phase 1.
- **US1:** depends on Phase 2. T010 and T011, then T012, then T013 and T014.
- **US2:** depends on T011 (the passes) and on T012 for T017's branch binary. T015, T016, then T017.
- **Polish:**
  - T018 after T014, T015 and T016;
  - T019 at any time after T011;
  - T020 after T012;
  - T021 with nothing building;
  - then T022, T023, T024.

## Parallel opportunities

- T001's `awaits.md` and `steps.md` are reading only. Either can be written while T002's baselines are generated.
- T019 (docs) can be written while any suite runs, because it builds nothing.
- T013 (reachability) and T014 (order notes) touch different files. They run together only while no suite is running.
- T015 and T016 touch the same file, so they run in sequence.
- Builds never overlap a suite run or a timing round, which serialises most of the rest.

## Implementation strategy

- **The interface, Phase 2, ships within the branch first.** T006 and T008 each commit with the full suite byte-identical, and nothing uses either yet.
- **US1 and US2 land together.** The move (US1) is what puts the network and operator-input passes in the list; US2 verifies they behave as today.
- **Stop points:**
  - T006, T008 or T012: any document, stderr, status, log-line or call-log difference;
  - T012: any test failure `predictions.md` does not name, which is a bug and is never refreshed;
  - T017: any scan-ending difference between the two binaries;
  - T018: a pass whose removal no targeted suite notices, unless it is explained.
