# Tasks: Cataloger pass hooks, part 2b: the outer function's entries stage

**Input**: `specs/1718-entries-pass-hooks/` (spec, plan, research R1–R9, data-model, contracts/joined-entry-passes.md, quickstart).
**Base**: `main` at `5d6bb9b0`. The branch's commits before T005 change only `specs/`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-005 are tests.

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only. Baselines are saved at the base commit, before any production code changes.
- **Predictions first:** write every document and assertion change into `measurements/predictions.md` before its run, then mark it held or failed.
- **Never build while a suite or a timing round runs.** Integration tests launch `target/debug/waybill`. Copy each release binary to a named file (`waybill-base-1718`, `waybill-after-1718`) before using it.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp` and check with `cmp`; never `git checkout` a file under test.
- **Loops over words:** write them in a bash script with arrays, never in the zsh tool shell.
- **Code:**
  - exhaustive matches on `CatalogerStatus` and `Reason`;
  - no new `unwrap` outside `#[cfg(test)]`;
  - no new dependency;
  - in `scan_cmd.rs`, only the `FlagState` hoist and passing it on.
- **Before each commit:** check that `git ls-files --others --ignored --exclude-standard waybill-cli/src waybill-cli/tests specs/1718-entries-pass-hooks` lists nothing new except `*.actual.json`.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run; its result goes in the PR description.

## Phase 1: Setup (on the base commit's production code)

- [x] T001 Write `specs/1718-entries-pass-hooks/measurements/steps.md`, the entries stage of `waybill-cli/src/scan_fs/mod.rs` (lines 821–979 at `5d6bb9b0`):
  - **Every step,** with its lines, what it reads, what it writes, and which of research R1's 13 passes or 5 summaries it becomes. Record any correction to R1.
  - **For each summary that moves (R6),** the passes between its old and new positions, and a line from each showing that pass does not write what the summary reads: it takes `&` of it, or never names it.
  - **Can any step fail?** Each helper's return type, confirming R5.
  - **Every encoding of `--no-binary-scan`** (research R3). List every reader of `no_binary_scan` and of `BinaryScanMode`, and every caller of `binary::read`, saving each search's full output to a file and reading the count, never `head`. Confirm or correct that `binary/mod.rs:512` cannot run from a scan.
  - **Which committed suite exercises each pass.** For TheRock, Python-owned binaries and claims-producer deselections, name the suite and tree (FR-012). T017's removal mutations then check the claim.
- [x] T002 Write `waybill-cli/tests/joined_entry_passes.rs` with baselines in `waybill-cli/tests/fixtures/joined_entry_passes/`, written when `WAYBILL_UPDATE_JOINED_ENTRY_PASSES` is set. Save them now, at the base:
  - **tree `installed`**, using `tests/common/installed_lib.rs` and `tests/common/archives.rs::elf()`. It holds:
    - a pkg-config or CMake installed-library record named `waybill-fixture-libalpha` that lists `lib/libwaybill-fixture-alpha.so.1`, and that file as an ELF;
    - a second ELF no record lists;
    - `share/doc/waybill-fixture-libalpha/LICENSE`;
    - an ELF under a test-input directory (`tests/`);
    - a library built from one vendored tree, made the way `tests/listed_binary_ownership.rs`'s US3 tree makes it (copy its builder);
  - **tree `archive`**, using `tests/common/archives.rs`: the `installed` tree plus a `.tar` holding an ELF;
  - **variants of both trees:** default, `--no-binary-scan=all`, `--no-binary-scan=go`, `--no-package-db`, `--catalogers=-binary` and `--catalogers=-licence_files`; plus `--catalogers=-installed-lib` on `installed`.

  Each baseline is the three formats plus `.status.txt` and `.warnings.txt`, masked as `tests/component_passes.rs` masks them, plus an `.info.txt` (FR-011). That file holds the stderr lines carrying the stage's three INFO messages: "skipped binaries under test-input directories", "vendored-tree builds (spec 1714)" and "owned binaries contained in their owners (spec 1714)", masked the same way. In the default variant of `installed`, assert that all three fire. Assert at the base, against the documents, that each tree exercises its passes:
  - `installed`: C225 is present and the record's component lists its library;
  - `archive`: C252 or an archive file component is present;
  - default: a licence (C263) is present.
- [x] T003 Build release at the base and copy it to `target/release/waybill-base-1718`, for T020. Nothing may run meanwhile.
- [x] T004 Write `specs/1718-entries-pass-hooks/measurements/predictions.md` from research R7, before any code changes:
  - **each of the 42 committed files** (14 scans) with the exact C255 entries added and, for `input-unavailable` scans, the new C105 reason text;
  - **each `tests/joined_entry_passes.rs` variant:**
    - `-binary`: `pass:binary-join` (`binary`, `input-deselected`);
    - `-licence_files`: `pass:licence-attach`;
    - `-installed-lib`: `pass:binary-join` and `pass:installed-lib-resolve`;
    - the others: unchanged;
  - **the 9 cases of `cataloger_selection.rs::s1703_deselecting_a_producer_records_its_consumers_without_alarm`**, with the entries each gains;
  - **US1:** no document changes;
  - **the corpus:** 0 changes.

## Phase 2: Foundational (blocks US1)

- [x] T005 Carry `FlagState` (research R3, data-model):
  - **Constructor.** Add `FlagState::new(no_binary_scan, no_package_db, file_tier_off, closure_requested)` in `waybill-cli/src/scan_fs/catalog/selection.rs`. Use it in `waybill-cli/src/cli/scan_cmd.rs`, hoisted out of the selection block so that one value serves the selection and the scan.
  - **Fields.** Add `flags` to `ScanRequest` (`waybill-cli/src/scan_fs/mod.rs:327`; `for_member` keeps it) and as a `scan_path_with` parameter. In `CatalogContext` (`waybill-cli/src/scan_fs/catalog/mod.rs`), `flags` **replaces** `no_binary_scan`. Its reader (`binary/mod.rs:394`) and the test contexts at `package_db/mod.rs:4406` and `:4546` move to `flags`. Make the fields `pub(crate)` if `FlagState`'s visibility requires it.
  - **Other sites.** `scan_path` (test-only) builds its value with `FlagState::new` from its own arguments. `waybill-cli/src/report/mod.rs` and the test contexts use `FlagState::DEFAULT`.
  - **No behaviour change yet.** Run the full suite: 0 differences.

## Phase 3: User Story 1, a cataloger a flag keeps out reads as not produced (P1)

**Goal:** a consumer of `go_binary` under `--no-binary-scan=go|all`, or of the binary tier under `=all`, reads `NotProduced` and nothing is recorded.
**Independent test:** dispatcher unit tests, each with a deselected control. Every committed document is byte-identical.

- [x] T006 [US1] Tests first, in `waybill-cli/src/scan_fs/catalog/dispatch.rs` (`tests::inputs`) and `waybill-cli/src/scan_fs/catalog/inputs.rs`:
  - `s1718_a_kept_out_producer_is_not_produced_to_its_consumer`: `go_binary` with flags `go`, and the binary tier with `all`. The consumer reads `NotProduced`, no C255 entry exists, and the producer has status `KeptOut`;
  - `s1718_a_deselected_producer_still_reads_unavailable`, the control: the same producer deselected reads `Unavailable` and records `input-deselected`;
  - the `input_state` table test gains the `KeptOut` row.

  Spec 1717's `s1717_an_unregistered_producer_is_lost_to_its_consumer` stays unchanged: an unregistered producer that is neither deselected nor kept out is still `Lost`.
- [x] T007 [US1] Implement:
  - `CatalogerStatus::KeptOut`, mapped to `(Readable, Nothing)` in `input_state` (`waybill-cli/src/scan_fs/catalog/inputs.rs`);
  - in `finalize_all`'s unregistered branch (`waybill-cli/src/scan_fs/catalog/dispatch.rs:213`), the order `Deselected`, then `KeptOut` when `ctx.flags.kept_out_by(c)` is `Some`, then `Lost`;
  - in `build_pilot_registry` (`waybill-cli/src/scan_fs/package_db/mod.rs:2406`), skip a cataloger when `ctx.flags.kept_out_by(c).is_some()`. Remove `skip_go_binary`, `skip_binary_tier` and their parameters (lines 2694–2719);
  - in `waybill-cli/src/scan_fs/binary/mod.rs`, remove `read`'s mode parameter and its `all` early return (line 512), if T001 confirmed it cannot run from a scan. Otherwise the return reads `kept_out_by` instead.
- [x] T008 [US1] Run the full suite. Expect T006's tests to pass and every other test to pass unchanged. Mark the US1 prediction held or failed in `predictions.md`. Commit.

## Phase 4: User Story 2, the entries stage's passes are declared, not called (P1)

**Goal:** 13 passes at `Place::JoinedEntries`; `scan_path_with` names none of them.
**Independent test:** the full suite is byte-identical except `predictions.md`'s changes; the reachability search finds 0 calls, against a base control.

- [x] T009 [US2] Interface, in `waybill-cli/src/scan_fs/catalog/passes.rs`:
  - `Place::JoinedEntries`;
  - `FixedPoint::BinaryJoin.place()` returns it;
  - the 17 new `Resource` variants (data-model).

  The part 1 tests at `passes.rs:470–665` that name `BinaryJoin` from an entries state must still get `ForeignPoint`. Check that they do, and that no test asserts `BinaryJoin`'s old place.
- [x] T010 [US2] Tests first, in the `#[cfg(test)]` module of the new `waybill-cli/src/scan_fs/joined_entry_passes.rs`:
  - the built-in list is admitted in its order, the point first;
  - no pass is `may_fail`;
  - exactly 3 passes declare inputs (`binary-join`: `binary`; `installed-lib-resolve`: `installed-lib`; `licence-attach`: `licence_files`), and `binary-join` is anchored after `Point(BinaryJoin)`;
  - **the point binds.** A test pass declared `before: [BinaryJoin]` and listed before the point runs before `binary-join`. The same pass listed after `binary-join`, while reading `Entries`, is refused with `Cycle`;
  - **recording.** On a built state, each declaring pass records exactly one C255 entry when its producer is `Deselected` (`input-deselected`), `Lost` (`input-unavailable`) or `DeselectedDegraded`, and none when `KeptOut` or `Ran`. No other pass records anything for the binary tier;
  - **a missing input behaves as an empty one.** For each declaring pass, the state after `Unavailable` equals the state after an empty `Present` value.
- [x] T011 [US2] Implement `JoinedEntryState` (`PassState`: `PLACE`, `START`, `INPUTS = [BINARY_TIER, INSTALLED_LIB, LICENCE_FILES]`, `Saved = ()`, `status()`), the 13 thin wrappers in research R1's order, `JOINED_ENTRY_PASSES` and `list()` (with a test thread's `TEST_PASSES`), in `waybill-cli/src/scan_fs/joined_entry_passes.rs`. Declare `pub(crate) mod joined_entry_passes;` in `waybill-cli/src/scan_fs/mod.rs`. The wrappers move the existing calls unchanged, including the INFO lines' text and conditions (FR-011).
- [x] T012 [US2] In `waybill-cli/src/scan_fs/mod.rs`:
  - **Replace lines 821–979** with: building the state from `scan_result`'s fields; `admit(&joined_entry_passes::list())` (panic on refusal, as part 2a); `run_passes(&order, &mut state, &mut cataloger_failures)`; taking the fields back; then the summaries (C228, the two `.wire()` forms, `test_scope_inputs`, `inventory_evidence`).
  - `cataloger_statuses` is read through the state and stays available to the components stage.
  - **Run the full suite.** Expect failures in exactly the tests `predictions.md` names. Any other failure is a bug: stop and fix it, never refresh it.
- [x] T013 [US2] Regenerate the predicted baselines with each suite's update variable. Grep the variable names with a pattern that allows digits. Then:
  - **compare** each regenerated file's normalised, sorted diff with `predictions.md`; every hunk must be predicted;
  - **update** `waybill-cli/tests/cataloger_selection.rs::s1703_deselecting_a_producer_records_its_consumers_without_alarm`'s expected entries and its doc comment;
  - **record** held or failed for every prediction. Commit.
- [x] T014 [US2] Extend `waybill-cli/tests/cataloger_reachability.rs`:
  - `SPEC_1718_PASS_CALLS`: the 13 helpers' call needles (`installed_lib::resolve::resolve(`, `library_identity::reconcile(`, `reconcile_fingerprints(`, `file_package_owners(`, `therock::join::join(`, `join_bundled(`, `owned::attach(`, `vendored_owners(`, `contain_listed(`, `licence_files::attach::attach(`, `db_entries.extend(binary_tier.entries)`, `db_entries.splice(binary_start`, `db_entries.extend(archive_entries)`);
  - `s1718_scan_path_with_calls_no_entries_stage_pass_by_name`;
  - `s1718_the_entries_stage_search_finds_every_call_there_was`, with the base's lines copied in as a constant.
- [x] T015 [US2] Write `specs/1718-entries-pass-hooks/measurements/swaps.py` (from spec 1717's, for `JOINED_ENTRY_PASSES`: 12 adjacent pairs, one full suite each, restored by copy and checked with `cmp`). Write the results to `swaps.json` and `swaps.md`, each pair classified as:
  - forced by data (admission refuses the swap, so every scan panics);
  - changes no document;
  - a dependency, pinned by a test in `joined_entry_passes.rs` that runs the base order and, as its control, the swapped order on a built state.
- [x] T016 [US2] Write `specs/1718-entries-pass-hooks/measurements/order_deps.py` and `order_deps.md` (FR-008). *(As built: the three cases are ids `o1`, `o2a`, `o2b` of `mutate.py`, run on the targeted subset; `order_deps.md` records them.)*
  - **(a) splice → append:** records go after the binary entries;
  - **(b1) archives with the binary entries:** `archive-entries` moved to right after `binary-join`;
  - **(b2) archives before containment:** `archive-entries` moved to just before `contain-listed`;
  - one full suite each.

  For each, a test in `joined_entry_passes.rs` that fails on the change and passes on the base order, with the changed order as its control. **If neither (b1) nor (b2) fails anything,** build R8's tree, a record listing an archive file's path, and show `contain-listed` would contain the archive if the archives joined earlier. If even that shows nothing, record in `order_deps.md` that the order is not a document dependency, and amend the spec's Edge Cases.

## Phase 5: Polish & cross-cutting

- [x] T017 Write `specs/1718-entries-pass-hooks/measurements/mutate.py` and `mutations.md` (SC-005), running the full suite once per mutation:
  - `KeptOut` mapped to `Lost`;
  - `finalize_all` checking `kept_out_by` after `Lost`'s fallthrough (kept-out never reached);
  - the registry gate removed for the binary tier;
  - each of the three declarations removed, one at a time;
  - `owned-binaries` also declaring `binary`;
  - `binary-join`'s point anchor removed;
  - C228 computed before `binary-join` (from empty findings);
  - `test_scope_inputs` built with the default `installed_tree`;
  - the splice replaced by an append;
  - archives moved before `contain-listed`;
  - **each of the 13 passes removed from the list, one at a time** (C1). This shows a committed tree exercises each one; spec 1717's removal of `source-files-union` found it redundant this way.

  Each survivor is explained as equivalent, recorded as unexercised with its reason, or gets a tree in `tests/joined_entry_passes.rs` and a test.
- [x] T018 [P] In `docs/reference/sbom-format-mapping.md`'s C255 row, add one sentence naming the three entries-stage passes that can record an input, and saying that a cataloger an operator flag keeps out records nothing.
- [ ] T019 Dispatch `public-corpus.yml` on the branch and confirm the regenerated corpus files are identical (0 predicted). The result goes in the PR description, not in a commit.
- [x] T020 SDK timing (SC-006). Write `specs/1718-entries-pass-hooks/measurements/timing.sh`: bash, with arrays; 3 rounds; the order alternating; each line naming the binary that ran. Time `waybill-base-1718` against `waybill-after-1718` with nothing building, and write the result to `measurements/sdk-after.md`. Predicted: within noise.
- [x] T021 Add the CHANGELOG `[Unreleased]` entry and the hand-written CLAUDE.md "Recent Changes" entry; do not run `update-agent-context.sh`. Amend any spec, plan or research statement the measurements proved false, with a note.
- [x] T022 Run the gate: `scripts/gate.sh` with both `--expect` patterns. Record the `Summary` line.
- [ ] T023 Open the PR (`Refs #1483`): predictions against results, the swap and order-dependency findings, mutations, timing, the corpus result, and the attribution line. After the land: sync main, delete the branch, and comment on #1483 (part 2b done; part 3 next).

## Dependencies

- **Phase 1:** T001–T004, on the base code. T001 and T002 touch different files. T003 is a release build, so nothing runs meanwhile. T004 needs T001.
- **Phase 2:** T005 depends on Phase 1.
- **US1:** depends on T005. T006, then T007, then T008.
- **US2:** depends on US1. Without it, `lost-claimer-no-binary-scan-all` would gain a false `input-unavailable` entry (R7). T009, then T010 and T011, then T012, T013, then T014–T016. T014 can run beside T015 and T016 only when no suite is running.
- **Polish:** T017 after T016; T018 at any time after T011; T019 after T013; T020 with nothing building; then T021, T022, T023.

## Parallel opportunities

- T001 (`measurements/steps.md`) and T002 (a new test file and baselines) touch different files.
- T018 (docs) can be written while any suite runs, because it builds nothing.
- Builds never overlap a suite run or a timing round, which serialises most of the rest.

## Implementation strategy

- **MVP is US1.** It is independently shippable, and changes no document.
- **US2 needs US1.** It carries every predicted document change.
- **Stop points:**
  - T005 or T008: any document difference;
  - T012: any failure `predictions.md` does not name, which is a bug and is never refreshed;
  - T013: any unpredicted hunk;
  - T015 and T016: a dependency with no test showing it.
