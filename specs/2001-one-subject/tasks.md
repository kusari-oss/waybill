# Tasks: one subject across formats (#1634, #1507, #2059, #2060, #1804)

**Conventions**: `$M` = `specs/2001-one-subject/measurements`; `$B` = main's debug binary (`$S/b2/waybill-main` is `90c29ff`; rebuilt as `$S/b3/waybill-main` at `9eac1c5`).

## Phase 1: Setup

- [X] T001 Main's CI at the base; the full suite on main's source (`$M/baselines.md`, `$M/tests-base.txt`).
- [X] T002 [P] `$M/probe.sh $B` equals `$M/specify-time.md`.
- [X] T003 [P] Census: committed documents with an Erlang main module, a `mix.lock` with non-empty dependency lists, a `rebar.lock` beside profile dependencies; corpus, quality, bench reach.
- [X] T004 [P] The tests that pin the changed behaviour (file:line).
- [X] T005 `$M/predictions.md` before any source change.

## Phase 2: Foundational

- [X] T006 `waybill-cli/tests/one_subject.rs`, a module of `it`.

## Phase 3: US1 (P1)

- [X] T007 [US1] No target-name subject in SPDX 2.3 or 3; spec 1654's control test inverted.

## Phase 4: US2, US3 (P2)

- [X] T008 [US2] `RootWarningStage`, `pass:repository-root-warning`; the SPDX name's commit and the warning's two flags. Tests.
- [X] T009 [US3] `image_target_name`. Unit test.
- [X] T010 Record spec 1654 R8's correction in research.

## Phase 6: Polish

- [X] T011 Full suite against T005; regenerate only the predicted goldens; check each changed line.
- [X] T012 Probe on the head: `$M/after.md`.
- [X] T013 [P] Docs: `docs/ecosystems.md`, `CHANGELOG.md`, `docs/development/spec-notes.md`.
- [X] T014 Corpus diff, quality, bench: `$M/quality-bench.md`.
- [X] T015 Follow-ups the spec found, if any.
- [X] T016 Gate.
- [ ] T017 Commit, push, PR with "Decisions for review"; every CI job.
- [ ] T018 Mutations (`$M/mutations/`), reverted with a copy.
- [ ] T019 `swansong pr review` on the final head.
- [ ] T020 The final read-only corpus run on the PR's head, in the PR description. Stays unticked.
