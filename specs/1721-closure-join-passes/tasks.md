# Tasks: Cataloger pass hooks, part 3b-2: the closure join

**Input**: `specs/1721-closure-join-passes/` (spec with 2 clarifications, plan, research R1–R9, data-model, contracts/closure-join-passes.md, quickstart).
**Base**: `main` at `7aa8cc3`. The branch's commits before T006 change only `specs/`, `tests/` and `#[cfg(test)]` modules.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-006 are tests.

**Rules for every task** (spec 1720's, plus what it taught):
- **Fixtures:** synthetic `waybill-fixture-*` trees only. Baselines are saved at the base commit, before any production code changes.
- **Baselines must be host-independent.** Mask temp paths without their trailing separator, `tempfile` and `waybill-image-` random names, and `bytes=` (spec 1720's harness, whose Linux failures came from missing these). Before committing a baseline, grep it for `/var/folders`, `/Users/`, `/private/` and `/tmp/`.
- **Predictions first:** write every expected change into `measurements/predictions.md` before its run, then mark it held or failed. Search for affected tests by **every** moved call, not only the ones expected to matter (spec 1720 T4).
- **No adjacent-swap sweep** (agreed 2026-12-11). Order is established by reading the code (T013).
- **Never build while a suite or a timing round runs.** Copy each release binary to a named file (`waybill-base-1721`, `waybill-after-1721`).
- **Clippy:** run `cargo clippy --workspace --all-targets -- -D warnings` after adding tests, not only after production code (spec 1720's gate caught `type_complexity` in a test).
- **Python** as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp` and check with `cmp`.
- **Mutations:** a struct pattern's `field: _` does not move the field out. A mutation meant to drop a value must bind it and `drop` it (spec 1720's e1).
- **Network:** nothing reaches Hackage or deps.dev. Hackage goes to a `wiremock` at `WAYBILL_HACKAGE_URL`; deps.dev confirmation is tested in process.
- **Code:**
  - no new `unwrap` outside `#[cfg(test)]`;
  - no new dependency;
  - each helper keeps its logic where it lives;
  - moved log lines keep `target: "waybill::cli::scan_cmd"`.
- **Before each commit:** `git ls-files --others --ignored --exclude-standard waybill-cli/src waybill-cli/tests specs/1721-closure-join-passes` lists nothing new except `*.actual.json`.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run; its result goes in the PR description.

## Phase 1: Setup (on the base commit's production code)

- [x] T001 Write `specs/1721-closure-join-passes/measurements/steps.md`: the join in `waybill-cli/src/cli/scan_cmd.rs`, lines 4462–4759 at `7aa8cc3`.
  - **Every step,** with its lines, reads and writes, and which of research R1's 8 passes it becomes, or that it stays in `execute` (the boot-library set). Record any correction to R1.
  - **Four confirmations:**
    - no join step can fail (FR-009): name each fallible call and how it degrades;
    - R5's switches, read from the code: where `HackageLookup` is chosen, and where `confirmation` is passed;
    - R2's gap, by a probe: a unit test in `waybill-cli/src/scan_fs/catalog/dispatch.rs` that runs `run_unwalked` with one deselected synthetic cataloger and asserts `take_statuses()` has no entry for it. It is committed as the T005 control, then inverted;
    - the deselected closure's current C255 value in `tests/fixtures/pre_join_passes/closure-deselected.cdx.json`.
  - **The suites that pin each pass:** spec 1720's `find_suites.sh`, adapted, with each pass's full list saved in `sites/` and its count read.
  - **Every test that names a join call or a value the join writes,** searched by every call in R1's table, the full output saved. This feeds T004.
  - **What the contents pass asks deps.dev about,** read from `run_closure_contents` and `closure/contents.rs`. Find which store content makes a member askable, and whether `contents.rs`'s own test fixtures produce one. This decides T016's contents case.
- [x] T002 Add R8's three cases to `waybill-cli/tests/pre_join_passes.rs` and save their baselines at the base (`WAYBILL_UPDATE_PRE_JOIN_PASSES`). Each saves three formats, `.log.txt`, `.stderr.txt`, `.files.txt`, `.status.txt` and `.nix-calls.txt`:
  - **`closure-hackage-online`:** scanned exactly as `tests/closure_haskell_overlay.rs` scans: `common::nix_stub::NixStub` with that test's project, `closure.json`, its `package_set` (`hackage-packages.nix`, so the identity pass has the package set it needs to ask Hackage) and `hackage_url` set to a `wiremock`. Not the suite's own stub, which seeds an empty package set. It also saves `.hackage-requests.txt` (method and path, sorted). Assert at the base that the mock received at least one request;
  - **`closure-hackage-opted-out`:** the same with `--no-hackage-lookup`. Assert at the base that the mock received none;
  - ~~`closure-degraded`~~ *Dropped at T002:* `nix_closure_cataloger.rs` already pins degraded closures byte for byte (`closure-eval-error`, `closure-no-nix`, `closure-ifd-refused`, warnings included). See `steps.md`.

  Drop any case T001 found already pinned byte for byte, with the reason. The two Hackage cases go through `NixStub`, with the suite's masking and saving applied to its output. All other cases keep the suite's stub and `http://127.0.0.1:9`.
- [x] T003 Build release at the base and copy it to `target/release/waybill-base-1721`, for T021. Nothing may run meanwhile.
- [x] T004 Write `specs/1721-closure-join-passes/measurements/predictions.md`, before any code changes, from research R7 and T001's search:
  - **Documents:**
    - after T006 and T011, none change;
    - after T015, only `closure-deselected`'s three documents change, gaining `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}` in C255, and C105 does not change;
  - **every log file and stub `nix` call log:** unchanged;
  - **each test change,** named.

## Phase 2: Foundational, the closure read's status (blocks US1 and US2)

- [x] T005 Tests first, in `waybill-cli/src/scan_fs/catalog/dispatch.rs` (`tests`): invert T001's probe into `s1721_a_deselected_unwalked_cataloger_has_a_status`. It asserts the status is `Deselected` and the C255 `deselected` entry is unchanged (same fields, one entry, not two). A lost one is still `Lost`, which is the control.
- [x] T006 Implement, in `waybill-cli/src/scan_fs/catalog/dispatch.rs`:
  - `CatalogOutputs::set_status` (`pub(super)`);
  - `finalize_unwalked` calling it for each cataloger it filters as deselected.

  In `waybill-cli/src/scan_fs/mod.rs`:
  - `ScanResult.nix_closure_status: Option<CatalogerStatus>`, taken from the scan-wide outputs before `finish()`;
  - the archive merge keeps the parent's (`waybill-cli/src/scan_fs/archive/merge.rs`; its field destructure is exhaustive, so the compiler names the place).

  Run the full gate: 0 differences. Commit.

## Phase 3: User Story 1, the closure join is declared, and item 5 is complete (P1)

**Goal:** the join as 8 passes in the pre-join list; `execute` calls no cross-reader step by name.
**Independent test:** the full suite and every baseline are byte-identical. That includes `closure-deselected`, since nothing declares the input in this phase. The reachability search finds the base's join calls in its control, and none on the branch.

- [x] T007 [US1] Tests first, in `waybill-cli/src/cli/pre_join_passes.rs` (`tests`), updating spec 1720's as predicted:
  - the list is admitted in its order: spec 1720's 24, R1's 8, then `Point(ClosureJoin)`;
  - the async passes are exactly six (spec 1720's four, `closure-ecosystem-identity`, `closure-contents`), and `closure-identity` is a network pass that is not async;
  - no pass is `may_fail`;
  - **each join pass listed before its data predecessor** (R6's table) is refused (`Unprovided` or `Cycle`) or moved back after it. This replaces `s1720_the_last_haskell_pass_precedes_the_join`;
    *As measured:* refused only where the predecessor is the sole writer (3 rows) or an anchor contradicts it (1 row, the new anchor on `closure-merge`); otherwise admitted as listed. The test pins each row's outcome (`order.md`).
  - each join pass leaves a state whose closure is `None` unchanged. `closure-merge` on `Some(Err(_))` changes nothing either (its WARN is checked in the baselines). `closure-root-heuristic-warning` keeps its own condition, `--nix-closure` and online, and changes no state.
    *Not written as a unit test:* five of the join passes can act only through the resolved closure's value, so their guards cannot be removed. The backport pass's guard is unobservable without a closure: `qualify_backport_identities` finds nothing, and the census logs only when it counts some. The warning's condition is pinned instead by `tests/pre_join_passes.rs::s1721_the_deferred_root_warning_fires_once`: one online `--nix-closure` scan with two projects and no root name, giving exactly one warning, as the base binary does (`steps.md`).
- [x] T008 [US1] In `waybill-cli/src/scan_fs/catalog/passes.rs`, add `HackageConfig`, `AppendedIdentities` and `ClosureEcosystemIdentity`. In `waybill-cli/src/cli/scan_cmd.rs`, make `merge_closure_components`, `run_closure_ecosystem_identity`, `run_closure_contents` and the types they return `pub(super)`.
- [x] T009 [US1] In `waybill-cli/src/cli/pre_join_passes.rs`:
  - `Runner` (`Async`, `Blocking`), and `Network` built on it (data-model);
  - the new `PreJoinState` fields;
  - R1's 8 passes, with each body moved unchanged and each log target kept;
  - spec 1720's four `before: [ClosureJoin]` anchors removed (R3);
  - `PRE_JOIN_PASSES` extended.
- [x] T010 [US1] In `waybill-cli/src/cli/scan_cmd.rs`, replace the join with the take-back:
  - fill the new state fields;
  - after `run_passes_async`, take back the scan-target kind, `nix_closure`, the closure contents, ecosystem identity and package-set availability, and the nixpkgs-haskell summary;
  - derive the boot-library set as before, then part 3a.

  **Run the full suite and `tests/pre_join_passes.rs`.** Expect only the test changes `predictions.md` names, and every baseline identical, `closure-deselected` included. Any other failure is a bug: stop, never refresh. Mark predictions. Commit.
- [x] T011 [US1] Extend `waybill-cli/tests/cataloger_reachability.rs`:
  - `SPEC_1721_PASS_CALLS`: R1's calls (`closure::emit::components(`, `merge_closure_components(`, `load_package_set(`, `boot_set(`, `closure_identity::reclassify(`, `twin_merge::merge(`, `run_closure_ecosystem_identity(`, `run_closure_contents(`, `qualify_backport_identities(`, `log_backport_census(`, `closure::graph::relationships(`, `warn_if_root_heuristic_outranked(`);
  - `s1721_execute_calls_no_join_step_by_name`, expecting 0;
  - `s1721_the_join_search_finds_every_call_there_was`, with the base's lines copied in;
  - spec 1720's `s1720_execute_calls_no_pre_join_pass_by_name`, now expecting 0, and spec 1701's `the_nix_passes_and_joins_keep_their_order`, following the join into the list. Each change is shown to still fail under a reordering.
- [x] T012 [US1] Write `specs/1721-closure-join-passes/measurements/order.md` (FR-008): R6's table checked against the code, each constraint expressed as data flow or an anchor, and the removed anchors with the data flow that replaces each.

## Phase 4: User Story 2, what happened to the closure is said where it is used (P1)

**Goal:** `pass:closure-compilers` declares `nix_closure`; a deselected closure is recorded there.
**Independent test:** `closure-deselected` gains exactly the predicted entry; every other baseline is identical.

- [x] T013 [US2] Tests first, in `waybill-cli/src/cli/pre_join_passes.rs` (`tests`): `run_passes_async` over the built-in list with `nix_closure_status` set to each state:
  - `Deselected`: one `input-deselected` entry naming `pass:closure-compilers`;
  - `Lost`: one `input-unavailable` entry;
  - `Ran`, `KeptOut` and `None`: nothing.

  Also: only `closure-compilers` declares an input, and `PreJoinState::INPUTS` is `[nix_closure]`.
- [x] T014 [US2] Implement:
  - `PreJoinState::INPUTS` and `status()`;
  - `CLOSURE_COMPILERS.inputs()`;
  - `execute` filling `nix_closure_status` from `ScanResult`.
- [x] T015 [US2] Regenerate only `closure-deselected` (`WAYBILL_UPDATE_PRE_JOIN_PASSES=1`, its test alone). Show with a normalized diff that its three documents changed only in C255, by the predicted entry, and that its log, stderr, files, status and call log are unchanged. Run the full suite: every other baseline identical. Mark predictions. Commit.

## Phase 5: User Story 3, network lookups behave as today (P2)

**Goal:** the same Hackage and deps.dev lookups under the same switches.
**Independent test:** T002's Hackage baselines (requests included) match. The deps.dev mock tests ask exactly under the base conditions.

- [ ] T016 [US3] Mock-server tests in `waybill-cli/src/cli/pre_join_passes.rs`, with deps.dev at a `wiremock` and its disk cache off. The classified closure is built from fixture JSON, as `closure/contents.rs`'s test helper `classified` builds one (`RawClosure::parse`, `classify`, `graph::project`), with no stub `nix`.
  - **`closure-ecosystem-identity`:** the closure holds a member the pass confirms, as `closure/ecosystem_identity.rs`'s tests do. It asks `versionbatch` when deps.dev is enabled and online, and nothing under `--offline` or with deps.dev disabled.
  - **`closure-contents`:** the same, over a temp store holding what T001 found makes a member askable.
  - **If no askable member can be built,** record why in `measurements/moves.md`, and amend SC-004 to say which of the two passes the in-process check covers. The tests may not fall back to checking the condition silently.
- [ ] T017 [US3] The switch test (spec 1720's `s1720_each_switch_is_an_option_of_sbom_scan`) becomes table-driven, each pass with its own effects (R5): every join switch stops requests.
  - Extend `measurements/moves.py` to the join's two async passes and `closure-identity`. Write `moves.md`.

## Phase 6: Polish & cross-cutting

- [ ] T018 Write `specs/1721-closure-join-passes/measurements/mutate.py` (spec 1720's, adapted) and `mutations.md`. Each mutation runs on the targeted subset only:
  - each of the 8 passes made a no-op;
  - the input declaration removed;
  - `nix_closure_status` not carried, by passing `None`;
  - `set_status` not called;
  - `closure-identity`'s runner made `Async`, and an async pass's made `Blocking` (expected: the async-set test);
  - a join pass moved before its predecessor in the list (expected: refused).

  Each survivor is explained, recorded as unexercised with its reason, or gets a test.
- [ ] T019 [P] Update `docs/architecture/scanning.md`:
  - the pre-join list now holds the join and ends at `ClosureJoin`;
  - the closure is declared at `pass:closure-compilers`;
  - #1483 item 5 is complete.
- [ ] T020 Dispatch `public-corpus.yml` on the branch and confirm 45 of 45, the five nix-closure targets included. On a `corpus-infra` failure, dispatch again before reading it as a result. The result goes in the PR description, not in a commit.
- [ ] T021 Timing (SC-006), with spec 1720's `timing.sh` adapted: 3 alternating rounds on the SDK and a stub closure scan. If the sides differ, run a second set with the order reversed, and write `measurements/sdk-after.md`.
- [ ] T022 Add the CHANGELOG `[Unreleased]` entry and the hand-written CLAUDE.md "Recent Changes" entry; do not run `update-agent-context.sh`. Amend any spec, plan or research statement the measurements proved false, with a note.
- [ ] T023 Run the gate: `scripts/gate.sh` with both `--expect` patterns. Record the `Summary` line. Check FR-012: `git diff main -- '*Cargo.toml' Cargo.lock` is empty.
- [ ] T024 Open the PR (`Refs #1483`): predictions against results, the order check, the network tests, mutations, timing, the corpus result, and the attribution line. After the land: sync main, delete the branch, update the project memory, and tell the user #1483 item 5 is done.

## Dependencies

- **Phase 1:** T001–T004 on the base code. T002 needs T001's case decisions. T003 is a release build, so nothing runs meanwhile. T004 needs T001.
- **Phase 2:** T005, then T006 (commit). Both depend on Phase 1.
- **US1** depends on Phase 2: T007, T008, T009, then T010 (commit), then T011 and T012.
- **US2** depends on US1, since the declaration needs the state's status and the list: T013, T014, then T015 (commit).
- **US3** depends on US1 (the passes): T016, then T017.
- **Polish:**
  - T018 after US2 and US3;
  - T019 at any time after T009;
  - T020 after the last code commit;
  - T021 with nothing building;
  - then T022, T023, T024.

## Parallel opportunities

- T001's search and its `sites/` lists can be written while T002's baselines are generated.
- T019 (docs) can be written while any suite runs, because it builds nothing.
- T011 and T012 touch different files. They run together only while no suite is running.

## Implementation strategy

- **The status, Phase 2, lands first,** byte-identical.
- **US1 is a pure move.** Every baseline stays identical, so any difference is a bug.
- **US2 is the one predicted document change,** isolated in its own commit so the diff shows only it.
- **US3 adds network tests.**
- **Stop points:**
  - T006 or T010: any difference at all;
  - T015: any difference beyond the predicted entry;
  - T018: a pass whose removal no targeted suite notices, unless explained.
