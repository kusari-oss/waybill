# Tasks: root and subject (#2149, #1867, #1585)

**Conventions**: `$M` = `specs/2000-root-and-subject/measurements`; `$B` = main's debug binary (`$S/b2/waybill-main` is `90c29ff`; rebuilt as `$S/b3/waybill-main` at `9eac1c5`).

## Phase 1: Setup

- [X] T001 Main's CI at the base; the full suite on main's source (`$M/baselines.md`, `$M/tests-base.txt`).
- [X] T002 [P] `$M/probe.sh $B` equals `$M/specify-time.md`.
- [X] T003 [P] Census: committed documents with an Erlang main module, a `mix.lock` with non-empty dependency lists, a `rebar.lock` beside profile dependencies; corpus, quality, bench reach.
- [X] T004 [P] The tests that pin the changed behaviour (file:line).
- [X] T005 `$M/predictions.md` before any source change.

## Phase 2: Foundational

- [X] T006 `waybill-cli/tests/root_and_subject.rs`, a module of `it`.

## Phase 3: US1 (P1)

- [X] T007 [US1] The completeness seed by package URL (`graph_completeness/mod.rs`); unit test.

## Phase 4: US2, US3 (P2)

- [X] T008 [US2] `pick_by_lcp` by own directory. Tests.
- [X] T009 [US3] `mark_in_submodule`, its pass and internal key; `root_candidates`. Tests.
- [X] T010 Close #1851 (fixed by 1695) with the measurement.

## Phase 6: Polish

- [X] T011 Full suite against T005; regenerate only the predicted goldens; check each changed line.
- [X] T012 Probe on the head: `$M/after.md`.
- [X] T013 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, and `docs/reference/sbom-format-mapping.md` C69, where the subject rules are (first named here as `docs/ecosystems.md`, which has none; C69 was updated after the land).
- [X] T014 Corpus diff, quality, bench: `$M/quality-bench.md`.
- [X] T015 Comment #1585's remaining half (the `tools/` case) for the maintainer.
- [X] T016 Gate.
- [ ] T017 Commit, push, PR with "Decisions for review"; every CI job.
- [X] T018 Mutations (`$M/mutations/`), reverted with a copy.
- [ ] T019 `swansong pr review` on the final head.
- [ ] T020 The final read-only corpus run on the PR's head, in the PR description. Stays unticked.
