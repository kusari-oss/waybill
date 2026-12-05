# Tasks: The root does not change because a reader was lost

**Input**: `specs/1695-root-when-reader-lost/` (spec.md, plan.md, research.md, data-model.md, contracts/root-selection.md, quickstart.md)

**Paths**: `CLI` = `waybill-cli`, `RS` = `CLI/src/generate/root_selector.rs`, `M` = `specs/1695-root-when-reader-lost/measurements`, `FX` = `CLI/tests/fixtures/root_when_reader_lost`, `T` = `CLI/tests/root_when_reader_lost.rs`.

**Tests**: requested by the spec (Testing section).

**Rules for every task**: fixtures use `waybill-fixture-*` names; no network (`--offline`, empty `PATH`); Python runs as `python3 -I -B`; a mutation is reverted with `cp` and checked with `cmp`; a test run that executes zero tests is a failure; no check is piped through `head`; a name filter and a `--test` selector are never combined in one nextest command. A script that reads waybill's output reads the document only, never re-parses what waybill parses.

## Phase 1: Measure (before any production change; SC-000)

- [X] T001 Write `M/locations.md` (FR-001): for every reader that emits a main module (find them with `grep -rn '"main-module"' CLI/src/scan_fs`), what it records as the module's location, and whether the project's own directory is derived correctly from it by the rule `scan_fs/mod.rs::tag_main_modules_with_workspace_root` uses (a `path+file://<dir>` marker is the directory; any other path gives its parent). Method: classify every reader by reading what it records (two shapes are known: a directory marker and a manifest path). Then verify by a scan, with the project placed in `sub/proj/` and the document's `waybill:source-files` read: cargo; each reader used as a survivor in T004's fixtures; and every reader that records something other than the two shapes. A table with one row per reader: recorded value, derived directory, right or wrong, and whether the row was read from the code or run. List the readers for which it is wrong
- [X] T002 Write `M/callers.md` (FR-005): the 11 places that consult the ladder, the component list each passes, and whether any two can pass different lists on one scan (in particular the three in `CLI/src/cli/scan_cmd.rs`, `--split`, `--project-discovery` and the override path that drops or demotes main modules); and for each, whether annotations on components survive to it. State how `--split` chooses each split document's root: whether it consults the ladder's inferring rules, and with which components. Also FR-004: which C255 reasons occur with a file and which without, read from `CLI/src/scan_fs/catalog` and the two readers that return an error, and what the file is inside an archive
- [X] T003 Write `M/census.sh` and `M/census.md` (FR-002, research R6): for each git corpus target in the local corpus cache, scan with no named root, `--offline`, CycloneDX only, and print the target, the root's PURL and the `waybill:root-selection-heuristic` value (read from the document with `python3 -I -B`). Run at base commit `b3f0b0a0`; save the table; list targets not in the cache as unmeasured and image and Nix-closure targets as told-subject, not scanned. State how many targets reach each rule
- [X] T004 Write `T` (file-scope `#![cfg(unix)]`, helpers in the pattern of `CLI/tests/five_readers.rs`, including its scan-root mask; update variable `WAYBILL_UPDATE_ROOT_WHEN_READER_LOST_BASELINE`) with these trees, each written by the test, and save documents and warnings to `FX/` at the base commit. Survivors are non-npm projects (a Python project with `pyproject.toml`, a Go module, a cargo crate), because a version 1 `package-lock.json` removes every npm project. (a) the reproduction: cargo in `rust/`, npm in `web/`, and `legacy/` with a v1 lockfile; and its control without `legacy/`. (b) single-project rule: one Python project in `app/`, a v1 lockfile in `other/`; control without `other/`. (c) stray beneath, at the root: one Python project at the scan root, a v1 lockfile in `third_party/x/`. (d) stray beneath, one down: the project in `app/`, the lockfile in `app/third_party/x/`. (e) stray in the project's own directory: the lockfile beside `app/pyproject.toml`. (f) cargo at the root with a stray lockfile beneath (the case research R3 is about). (g) one tree per tiebreaker in which the tiebreaker picks a project today and a v1 lockfile lies outside the pick: repo-root, ecosystem-priority, longest-common-prefix; each with its control. For (g), first confirm from the control's document which rule fired; a tree that does not reach the intended rule is rebuilt. (h) the reproduction scanned with `--split`: the whole-scan document and every split document
- [X] T005 In `T` add, per baseline, the control assertions on the document compared: the root's PURL, the root-selection record, and C255. Record in `M/baseline.md` a table of every tree: root and rule at the base commit, and for each tree whose root is wrong today (kind 3 in research R7) the **predicted** root and record after the change, written now, before any production code. Add the baseline file hashes and the base commit. Run `T` without the update variable; confirm nothing under `CLI/src` changed; commit phase 1 alone

**Checkpoint**: measurements, census and baselines committed; predictions written.

## Phase 2: Foundational (location; nothing observable changes)

- [ ] T006 In `RS` add `own_directory(component) -> Option<String>` (data-model.md), moving the derivation out of `scan_fs/mod.rs::tag_main_modules_with_workspace_root`, which then calls it; unit tests for a marker, a manifest path, a root-level file (`""`), an absolute path under the root, a path written with backslashes, and a component with neither field. Baselines and `M/census.sh` output identical
- [ ] T007 In `CLI/src/scan_fs/package_db/cargo.rs` record each cargo main module's `Cargo.toml` directory, relative to the scan root, in the internal annotation `waybill:manifest-dir`; add the key to `is_internal_emission_key` in `RS`; `own_directory` prefers it, except on a component whose recorded source path is inside an archive (`!/`), where the hint is relative to the inner scan and is ignored. Unit tests: a single crate at the root (`""`), a workspace member (its own directory, not the lockfile's), a crate in a subdirectory, a crate inside an opened archive (hint ignored). Test in `T` that the key appears in no document of any baseline. Baselines, format goldens and census identical
- [ ] T008 For each reader T001 listed as wrong other than cargo: `own_directory` returns `None` for its main modules (state in the code which readers and why), and draft one follow-up issue naming them in `M/locations.md`. If T001 lists none, record that

**Checkpoint**: no document changed; `cargo nextest run -p waybill --color never --test root_when_reader_lost` passes against the phase 1 baselines.

## Phase 3: User Story 1 - A lost sibling does not hand the root to a survivor (P1)

**Goal**: the reproduction's root is the placeholder again.

**Independent test**: trees (a), (b), (g) in `T`.

- [ ] T009 [US1] Failing unit tests in `RS` for `mark_uncontained(components, failures)` (contracts/root-selection.md): a known gap at `legacy/x.json` marks a module in `rust/` and not one at the root; marks one in `legacy/sub/` (the loss is above it) and not one in `legacy/`; a path `a/b.tar!/inner/x.json` locates the loss at `a/`; a module with no derivable directory is marked; the mark's value is the sorted, unique cataloger identifiers; no known gap and no failure writes nothing
- [ ] T010 [US1] Implement `mark_uncontained` in `RS` with the unseen-project table (research R2) through `failures::Loss`, matched exhaustively; add `waybill:root-uncontained-losses` to `is_internal_emission_key`
- [ ] T011 [US1] Failing unit tests in `RS` for the ladder: with a marked sole main module the result is the placeholder, the marked module is among the projects not chosen, and `lost_catalogers` holds the mark; the same for the repo-root, ecosystem-priority and longest-common-prefix rules when their pick is marked; with a marked and an unmarked module the unmarked one is chosen and `lost_catalogers` is empty; the Maven-coordinate fallback carries `lost_catalogers`; an operator override, an explicit image, a tagged Nix package and a workspace root at the scan root ignore marks; with no mark every existing ladder test passes unchanged
- [ ] T012 [US1] Implement: `root_candidates` drops marked modules; `RootSelectionResult.lost_catalogers`; the fallbacks list dropped modules among the projects not chosen (research R4)
- [ ] T013 [US1] Call `mark_uncontained` once in `CLI/src/cli/scan_cmd.rs`, inside `execute`, as the statement after `archive::descend` returns (failures are final there, and no selection has run). Two of that file's three selections are in helper functions defined later in the file (`apply_root_cpes`, `warn_if_root_heuristic_outranked`), so a check on source order shows nothing; check behaviour instead, in `T`, on tree (a): the root component the documents name is the placeholder, no CPE seeded for the cargo crate as root appears on it, and the scan's log has no outranked-heuristic warning naming the cargo crate as the pick. Record in `M/callers.md` what each of the three scan-command selections does with its result, so the assertions name real effects
- [ ] T014 [US1] If T002 found that `--split` chooses a split document's root through the ladder's inferring rules, make that selection ignore the mark, so a subproject stays the root of its own document (spec FR-009), with a unit test. Then regenerate the kind-3 baselines of trees (a), (b), (g) and of (h)'s whole-scan document, and compare each with T005's prediction field by field; (h)'s split documents must be byte-identical; record matches and any mismatch in `M/baseline.md` before accepting; every control and every kind-1 and kind-2 baseline byte-identical

**Checkpoint**: SC-001, SC-005.

## Phase 4: User Story 2 - A project keeps its root when the loss lies beneath it (P1)

- [ ] T015 [US2] Confirm trees (c), (d), (e), (f) are byte-identical to their phase 1 baselines, and add assertions in `T` that each root is the project and no `lost-catalogers` field is present; and one tree from T004(b) asserting the opposite (the loss beside the project)

**Checkpoint**: SC-004.

## Phase 5: User Story 4 - Every part of the scan agrees (P1)

- [ ] T016 [US4] In `CLI/src/generate/cyclonedx/metadata.rs`, `spdx/annotations.rs` and `spdx/v3_annotations.rs` add `"lost-catalogers"` to the root-selection record when `lost_catalogers` is non-empty (research R5); unit test beside each writer; update the row in `docs/reference/sbom-format-mapping.md`
- [ ] T017 [US4] In `T`, for every tree: the three formats name the same root and carry the same root-selection value (parity for the row), spec 1692's rule holds (no `complete` record lists the root when C255 is present), and three scans are identical

**Checkpoint**: SC-006.

## Phase 6: User Story 3 - A failure is treated as anywhere (P2)

- [ ] T018 [US3] Unit tests in `RS`: a failure with a file beneath a subdirectory project still marks it; a failure marks nothing at the scan root; a known gap with no file behaves as a failure; an `input-unavailable` record marks nothing; mixed known gap and failure. One further test in `RS` builds the records a failed cataloger gives (`Reason::RegistrationFailed`, `UndeclaredFact`) and checks the outcome for a project at the root and one below it

## Phase 7: Verify and document

- [ ] T019 Write `M/mutate.py` and `M/mutations.md` (SC-007), reusing spec 1694's runner: containment always true; containment always false; a failure located at its file; a known gap with no file located at the scan root; `input-unavailable` treated as a loss; a module with no derivable directory treated as containing everything; the cargo hint ignored; `root_candidates` not dropping marked modules; each of the four inferring rules given the unfiltered list in turn; `lost_catalogers` not set; the record's field not written (one mutation per format); the call in `scan_cmd.rs` removed; the cargo hint used for a crate inside an archive; and, if T014 changed split's selection, that change reverted. A survivor means a control is added or the gap is recorded with its reason
- [ ] T020 Run `M/census.sh` on the branch and compare with phase 1's table: same rule and same root on every target (SC-003); record in `M/census.md`
- [ ] T021 [P] Update `docs/architecture/scanning.md` (root selection and lost readers), `CHANGELOG.md` (`### Fixed`: the root of a scan that lost a reader), and add the 1695 line to `CLAUDE.md` by hand (do not run the agent-context script); draft a comment for #1851 with the measured before and after, and for #1483 with any reader listed in T008
- [ ] T022 `cargo clippy --workspace --all-targets`, `./scripts/check-walker-audit.sh`, then the gate from `quickstart.md`; record the summary line in `M/mutations.md`
- [ ] T023 Privacy-check every added line and file name; open the PR; dispatch `public-corpus.yml` on the branch with `regen_goldens=true`, verify the `scanned commit:` line in the run's log and `cmp` all 87 goldens (SC-002); check `git merge-base --is-ancestor origin/main` and every CI lane's conclusion before reporting ready

## Dependencies

- Phase 1 before everything. Phase 2 before Phase 3.
- T009 → T010 → T011 → T012 → T013 → T014. T015 after T013. T016 after T012; T017 after T016. T018 after T010.
- T019 after Phase 6. T020 after T013.

## Parallel opportunities

T021 alongside T019 and T020. The rest share `RS` or the baselines and are sequential.

## Implementation strategy

Phases 1 and 2 change no document. Phase 3 is the one place documents change, and each changed baseline is checked against a prediction written in phase 1. User Story 2's trees are the guard that the fix did not take the root away from projects that should keep it; they are saved before the fix and must not move.
