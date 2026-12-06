# Tasks: Three fixes after the reader moves

**Input**: `specs/1698-post-move-reader-fixes/` (spec, plan, research, data-model, contracts/fixes.md, quickstart)
**Base commit**: `5da4d0a5`. Tests are requested by the spec (baselines, controls, mutations).

Rules for every task: fixture names are `waybill-fixture-*`; no host path in a committed file; never pipe a check through `head`; Python as `python3 -I -B`; a mutation is reverted with `cp` and confirmed with `cmp`; zero tests run is an error; a nextest name filter is never combined with `--test`.

## Phase 1: Setup

- [X] T001 Record the environment (commit, toolchain, OS, nextest version) in `specs/1698-post-move-reader-fixes/measurements/environment.md`
- [X] T002 Build the base-commit binary used for every baseline (`cargo build -p waybill`) and note its reported version in `measurements/environment.md`

## Phase 2: Foundational — measure and save baselines at the base commit (blocks every story)

No source file under `waybill-cli/src` changes in this phase.

- [X] T003 Write the tree builders and the scan helper (three formats, WARN lines as a sorted set, exit status; `--offline --no-deep-hash`, temporary `HOME`, fixed timestamp, placeholder version, named root; masks for the scan root) in `waybill-cli/tests/post_move_reader_fixes.rs`, with an `#[ignore]`d writer test that saves baselines to `waybill-cli/tests/fixtures/post_move_reader_fixes/`
- [X] T004 Trees (research R5): `npm-v3-then-v1` and `npm-v1-then-v3` (directory names chosen so each project sorts first once), `npm-v1-alone`, `npm-v1-with-yarn`, `npm-v1-workspace`, `npm-two-v1`, each also in a `-removed` twin with the version 1 `package-lock.json` deleted; `erlang-sub-with-loss` (an Erlang project at `sub/erl/` with `src/<name>.app.src`, and at `sub/erl/assets/` a lone version 1 `package-lock.json` with no `package.json`, so the loss is inside the project, outside `src/`, and produces no npm component), `erlang-umbrella`, `erlang-flat` (a `*.app.src` not under `src/`), `erlang-config-only`; `other` (none of these). In `waybill-cli/tests/post_move_reader_fixes.rs`
- [X] T005 FR-002, FR-003: scan every npm tree and its `-removed` twin three times at the base commit; record per tree what each format holds, the warnings and the C255 value in `measurements/npm-v1.md`. State what a project with no lockfile contributes
- [X] T006 FR-004: search the cached corpus checkouts (28 targets) and the cached census targets (17) for a `package-lock.json` with `lockfileVersion` 1; record the command, the count and each path found in `measurements/npm-v1.md`. If any is found, state which goldens will change and how
- [X] T007 FR-001: for each Erlang tree record the main modules' recorded source paths and the directory each of the four places derives (root inference, `waybill:workspaces-detected`, declared-dependency attachment, `--split` `source_dir`), and the root of `erlang-sub-with-loss` today, in `measurements/erlang-directories.md`. Confirm first that the tree's lockfile yields no npm component and no npm main module, and that the same tree with the lockfile removed has the Erlang project as root; if either fails, change the loss before using the tree. Ask the binary (documents, `--split` manifest); do not re-derive in a script
- [X] T008 FR-005: record every exit status of `sbom scan` and its meaning, with a command that produces each (0; 1 on a fatal error such as an unsupported `Cargo.lock`; 2 on a usage error; 124 with `--timeout`), and the status of a scan recording a known gap, a failure and `input-unavailable`, alone and under `--split`, in `measurements/exit-statuses.md`. Confirm 3 is unused
- [X] T009 FR-006: search committed goldens, baselines and test-built trees for a version 1 `package-lock.json` or an Erlang project (`tests/fixtures/cataloger_errors/`, `tests/fixtures/root_when_reader_lost/`, `tests/polyglot_legacy_lockfile_robustness.rs`, format goldens, `tests/fixtures/public_corpus/`); list each in `measurements/baseline.md` with whether it will change
- [X] T010 Search for every consumer that reads C255 entries or `CatalogFailure`s (`failures::catalogers_of`, `ecosystems_of`, `graph_completeness::apply_cataloger_failures`, `compositions::root_loss`, `root_selector::unseen_project`, `report/`, `archive/merge.rs`) and record in `measurements/npm-v1.md` what each does when npm has both entries and an entry in the list
- [X] T011 Save the baselines (T003's writer) and write `measurements/baseline.md` (trees, masks, what each shows)
- [X] T012 FR-017: write `measurements/predictions.md` before any code: for every tree and every committed baseline from T009, the predicted document, warning set and exit status after the change. For an npm tree the prediction is its `-removed` twin plus the C255 entries, the reason code and the withheld completeness claims, spelled out per format. For each committed baseline that holds a lone version 1 project, state the predicted root explicitly (it may change from a placeholder to the npm project, which now has a main module and contains its own loss)
- [X] T013 Commit phase 2 (baselines, measurements, predictions) with no source change

**Checkpoint**: every number the stories rely on is measured, and every change is predicted.

## Phase 3: User Story 1 — one old lockfile does not hide the other npm projects (P1)

**Goal**: a version 1 `package-lock.json` skips only its own project.
**Independent test**: `npm-v3-then-v1` holds the version 3 project's dependency and names `legacy/package-lock.json` in C255.

- [X] T014 [US1] Add `KnownGap` (private constructor), `Reason::as_known_gap(self) -> Option<KnownGap>` as an exhaustive match beside `is_known_gap`, and `CatalogOutput::with_known_gap(gap, file)` (private field, repeatable) in `waybill-cli/src/scan_fs/catalog/mod.rs`; a unit test that `as_known_gap().is_some() == is_known_gap()` for every reason
- [X] T015 [US1] In `finalize_all`, for a kept output append one `CatalogFailure { cataloger, reason, file relative to the root }` per record; keep entries, facts and claims; do not add the cataloger to `lost` or `degraded`; an output discarded for another reason records only that reason. In `waybill-cli/src/scan_fs/catalog/dispatch.rs`
- [X] T016 [US1] Unit tests `s1698_*` in `waybill-cli/src/scan_fs/catalog/dispatch.rs`: output kept with one record; two records in order; a consumer's input from the cataloger is `Present`
- [X] T017 [US1] npm reader: remove the early return; on `lockfileVersion` 1 push the lockfile path to `skipped_v1`, skip the package-lock branch of tier A for that project and continue; `finalize` returns `NpmRead { entries, skipped_v1 }`; remove `NpmError`; update the module doc and the test-only `read`; a unit test that a `package-lock.json` that is not valid JSON, or has no `lockfileVersion`, is still not treated as version 1. In `waybill-cli/src/scan_fs/package_db/npm/mod.rs`
- [X] T018 [US1] npm cataloger `finalize`: one WARN per skipped lockfile under target `waybill::scan_fs::package_db` naming the project (not "for this scan"), and `with_known_gap(gap, path)` per lockfile. In `waybill-cli/src/scan_fs/package_db/npm/mod.rs`
- [X] T019 [US1] Tests in `waybill-cli/tests/post_move_reader_fixes.rs`: each npm tree equals its `-removed` twin in three formats apart from the C255 entries, the reason code and the completeness claims (FR-009); both walk orders hold the version 3 dependency (SC-001); `npm-two-v1` names both files; no document names a skipped lockfile and states npm complete (SC-002); one warning per lockfile
- [X] T020 [US1] Control: a test that a tree with no version 1 lockfile has no C255 value and states npm as it did (the `-removed` twin of `npm-v3-then-v1` against its base baseline), in `waybill-cli/tests/post_move_reader_fixes.rs`
- [X] T021 [US1] Compare every changed committed baseline from T009 with `predictions.md`; regenerate those predicted to change (`tests/fixtures/cataloger_errors/`, `tests/fixtures/root_when_reader_lost/`) and record each mismatch in `measurements/predictions.md` before editing anything to fit
- [X] T022 [US1] Run `tests/polyglot_legacy_lockfile_robustness.rs` unchanged (SC-009); if an assertion other than the exit status fails, stop and record why in `measurements/npm-v1.md`
- [X] T023 [US1] C255's definition gains the sentence from data-model.md in `docs/reference/sbom-format-mapping.md`; npm version 1 wording in `docs/ecosystems.md`

**Checkpoint**: US1 passes alone.

## Phase 4: User Story 2 — exit status (P2)

**Goal**: `--fail-on-lost-reader` gives status 3 when a reader's results are missing.
**Independent test**: clean tree 0, `npm-v1-alone` with the flag 3 and a document on disk, a fatal error 1.

- [X] T024 [US2] Add `--fail-on-lost-reader` (env `WAYBILL_FAIL_ON_LOST_READER`, `1`/`true`) to the scan arguments with help text stating status 3, in `waybill-cli/src/cli/scan_cmd.rs`
- [X] T025 [US2] A pure function `lost_reader_status(failures, flag) -> u8` with an exhaustive match on `failures::Loss` (`Failure`, `KnownGap` → 3; `InputUnavailable` → no effect), with `s1698_*` unit tests for each case, for a known gap and a failure together (3, once) and for the flag off, in `waybill-cli/src/cli/scan_cmd.rs`
- [X] T026 [US2] `scan_cmd::execute` returns the status, computed after every document (single and `--split`) is written; `sbom_cmd.rs` passes it through. In `waybill-cli/src/cli/scan_cmd.rs` and `waybill-cli/src/cli/sbom_cmd.rs`
- [X] T027 [US2] Tests in `waybill-cli/tests/post_move_reader_fixes.rs`: clean 0 with and without the flag; known gap 3 with, 0 without; a failure (a tree from spec 1696 or 1697 that records one, e.g. an unparsable Helm `Chart.yaml`) 3 with, 0 without; fatal error 1 with the flag and no document; `--split` 3 with every document written; the variable equals the flag; documents are byte-identical with and without the flag; a tar holding a version 1 lockfile, scanned with the flag, gives 3 (the loss is recorded inside an opened archive); `repo report` rejects the flag
- [X] T028 [US2] Document the flag, the variable and the table of exit statuses in `docs/user-guide/cli-reference.md` and `docs/user-guide/configuration.md`

**Checkpoint**: US2 passes alone (it needs a tree that records a loss, which exists at the base commit).

## Phase 5: User Story 3 — Erlang project directory (P3)

**Goal**: for root inference, `<p>/src/<name>.app.src` is in project `<p>`.
**Independent test**: `erlang-sub-with-loss` has the Erlang project as root.

- [X] T029 [US3] Set `root_selector::MANIFEST_DIR_KEY` to `path+file://<p>` on a main module whose `*.app.src` parent directory is named `src`, in `waybill-cli/src/scan_fs/package_db/erlang.rs`; unit test `s1698_*` for under-`src` and not-under-`src`
- [X] T030 [US3] Tests in `waybill-cli/tests/post_move_reader_fixes.rs`: `erlang-sub-with-loss` root is the Erlang project (SC-004); `erlang-umbrella`, `erlang-flat`, `erlang-config-only` and every Erlang tree without a loss are byte-identical to their base baselines; the hint is in no document
- [X] T031 [US3] File an issue for each of the three other derivations T007 found wrong (text drafted in `measurements/erlang-directories.md`; filed after the PR is open), or state that none is wrong

**Checkpoint**: US3 passes alone.

## Phase 6: Polish

- [X] T032 Baselines as tests: every tree, three formats, warnings and exit status against the saved files, with the predicted `-after` baselines saved beside the base ones; three scans identical; three formats hold the same packages (SC-005, SC-007), in `waybill-cli/tests/post_move_reader_fixes.rs`
- [X] T033 Mutations in `specs/1698-post-move-reader-fixes/measurements/mutate.py` (spec 1697's script as the model), results in `measurements/mutations.md`: the early return restored; the package-lock branch not skipped; no record returned; the record's file dropped; the dispatcher discarding the output; the dispatcher marking the cataloger lost; each arm of `lost_reader_status`; the status computed before the documents are written; the flag ignored; the variable ignored; the Erlang hint not set; the hint set to the `src` directory. Every survivor gets a test or a written reason
- [X] T034 [P] `CHANGELOG.md` entry under `[Unreleased]`
- [X] T035 [P] `CLAUDE.md` "Recent Changes" line, by hand (do not run `update-agent-context.sh`)
- [X] T036 `cargo clippy --workspace --all-targets` and `./scripts/check-walker-audit.sh`
- [X] T037 Privacy check of every added line and file name; no host path in a committed file; `git diff 5da4d0a5 -- Cargo.lock '*Cargo.toml'` is empty (FR-018)
- [X] T038 The gate: `./scripts/gate.sh` with both `--expect` patterns (quickstart.md); read `target/gate/prepr.log`
- [X] T039 Open the PR (Refs #1848, #1850, #1866, #1483); wait for every CI lane
- [X] T040 Corpus: `gh workflow run public-corpus.yml -f branch=1698-post-move-reader-fixes -f regen_goldens=true`; verify `Scanned commit:`; `cmp` all 87 goldens; compare any difference with T006's prediction; post the result on the PR
- [X] T041 Verify each task's claim against the tree, add an "As done" section here, and confirm `git merge-base --is-ancestor origin/main origin/1698-post-move-reader-fixes`

## Dependencies

- Phase 2 blocks everything. T012 (predictions) precedes every source change.
- US1: T014 → T015 → T016; T017 → T018; T019 to T023 after T018.
- US2 depends on no US1 task (a recorded loss exists at the base commit); its known-gap test uses `npm-v1-alone`, which records one before and after US1.
- US3 depends on nothing in US1 or US2 for its code; its test tree's loss is a version 1 lockfile, recorded before and after US1.
- T021 and T032 run after all three stories. T033 after T032. T038 after T033 to T037.

## Parallel opportunities

T005 to T010 are independent measurements. T034 and T035. The three stories touch different source files except `scan_cmd.rs` (US2 only) and the shared test file.

## Implementation strategy

US1 is the MVP: it is the only story that adds missing packages. US2 and US3 are small and independent. One gate, one PR.

## As done

Each task's claim was checked against the tree. Where the work differs from the task's text:

- **T011, T032 (baselines).** Changed trees keep their names; there are no `-after` files. All 19 trees were saved at the base commit (commit `0ab13169`); the seven this change alters were saved again after it, each compared first with its prediction. The other twelve are the bytes saved at the base commit.
- **T014.** `KnownGap` has constants, not a conversion `Reason::as_known_gap`: nothing outside tests called the conversion. The unit test holds the constant to `Reason::is_known_gap`.
- **T016.** Three dispatcher tests and one consumer test; no source-search test (the type makes it unnecessary, as the analysis decided).
- **T019.** A tree is compared with its twin in packages and edges, not byte for byte: the twin can hold a file component for a `package.json` with no lockfile beside it (`predictions.md`, mismatch 1). FR-009 was reworded.
- **T021.** `cataloger_errors/v1-lockfile` as predicted. `root_when_reader_lost` was predicted byte-identical and was not: eight warning files changed with the warning text, and the `a-lost` tree was rebuilt (`predictions.md`, mismatch 3).
- **T022.** `polyglot_legacy_lockfile_robustness.rs` passes unchanged; the new warning keeps the phrase it looks for.
- **T031.** Filed as #1873.
- **T033.** 24 mutations, not 12; one survived the first run and got a test.
- **T038.** The gate passed on its second run (`10139 tests run: 10139 passed, 56 skipped`). The first failed `cataloger_reachability`'s constructor-search control, which named npm as the reader that builds a recoverable error; it names Helm now.
- **T040.** Run 47665182092 at `c6b034fe`: 87 goldens compared, 0 differing.
- Not in any task: the changes to `tests/root_when_reader_lost.rs`, `tests/cataloger_errors.rs` and `tests/cataloger_reachability.rs`, each described in the PR.
