# Tasks: pip II (#2103, #2110, #1551)

**Conventions**: `$M` = `specs/1999-pip-truth-ii/measurements`; `$B` = main's debug binary (`$S/b2/waybill-main` is `90c29ff`; rebuilt as `$S/b3/waybill-main` at `9eac1c5`).

## Phase 1: Setup

- [X] T001 Main's CI at the base; the full suite on main's source (`$M/baselines.md`, `$M/tests-base.txt`).
- [X] T002 [P] `$M/probe.sh $B` equals `$M/specify-time.md`.
- [X] T003 [P] Census: committed documents with an Erlang main module, a `mix.lock` with non-empty dependency lists, a `rebar.lock` beside profile dependencies; corpus, quality, bench reach.
- [X] T004 [P] The tests that pin the changed behaviour (file:line).
- [X] T005 `$M/predictions.md` before any source change.

## Phase 2: Foundational

- [X] T006 `waybill-cli/tests/pip_truth_ii.rs` over the probe's trees, built in code.

## Phase 3: US1, US2 (P1)

- [X] T007 [US1] An unresolved identity is design tier (`pip/requirements_txt.rs`). Tests.
- [X] T008 [US2] Editable local paths read as path lines (`pip/requirements_txt.rs`). Tests.

## Phase 4: US3 (P2)

- [X] T009 [US3] The reconciler keeps a hit's ranges without a manifest (`resolve/reconciler.rs`); unit test.
- [X] T010 [US3] A paired CMake search's range on the fetch (`cmake.rs`, `cmake/fetches.rs`, `entry_passes.rs`).

## Phase 5

(no P3 story)

## Phase 6: Polish

- [X] T011 Full suite against T005; regenerate only the predicted goldens; check each changed line.
- [X] T012 Probe on the head: `$M/after.md`.
- [X] T013 [P] Docs: `docs/ecosystems.md`, `CHANGELOG.md`, `docs/development/spec-notes.md`.
- [X] T014 Corpus diff, quality, bench: `$M/quality-bench.md`.
- [X] T015 Follow-ups the spec found: #2164 (editable VCS or URL lines).
- [X] T016 Gate.
- [ ] T017 Commit, push, PR with "Decisions for review"; every CI job.
- [ ] T018 Mutations (`$M/mutations/`), reverted with a copy.
- [ ] T019 `swansong pr review` on the final head.
- [ ] T020 The final read-only corpus run on the PR's head, in the PR description. Stays unticked.
