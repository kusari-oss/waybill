# Tasks: format parity (#1653, #1854, #1984)

**Conventions**: `$M` = `specs/2002-format-parity/measurements`; `$B` = main's debug binary (`$S/b2/waybill-main` is `90c29ff`; rebuilt as `$S/b3/waybill-main` at `9eac1c5`).

## Phase 1: Setup

- [X] T001 Main's CI at the base; the full suite on main's source (`$M/baselines.md`, `$M/tests-base.txt`).
- [X] T002 [P] `$M/probe.sh $B` equals `$M/specify-time.md`.
- [X] T003 [P] Census: committed documents with an Erlang main module, a `mix.lock` with non-empty dependency lists, a `rebar.lock` beside profile dependencies; corpus, quality, bench reach.
- [X] T004 [P] The tests that pin the changed behaviour (file:line).
- [X] T005 `$M/predictions.md` before any source change.

## Phase 2: Foundational

- [X] T006 `waybill-cli/tests/format_parity.rs`, a module of `it`.

## Phase 3: US1 (P1)

- [X] T007 [US1] `dataset_DatasetPackage` in the SPDX 3 walker and edge maps; `declared_url_credentials`' workaround removed.

## Phase 4: US2, US3 (P2)

- [X] T008 [US2] B2 optional edges (SPDX 2.3, SPDX 3 `optional_iris`).
- [X] T009 [US3] SPDX 3 service annotations; mapping rows C279, C310.
- [X] T010 Close #1844, #1775 (fixed by 1992).

## Phase 6: Polish

- [X] T011 Full suite against T005; regenerate only the predicted goldens; check each changed line.
- [X] T012 Probe on the head: `$M/after.md`.
- [X] T013 [P] Docs: `docs/ecosystems.md`, `CHANGELOG.md`, `docs/development/spec-notes.md`.
- [X] T014 Corpus diff, quality, bench: `$M/quality-bench.md`.
- [X] T015 File the follow-up: C279/C310 symmetric parity (#2170).
- [X] T016 Gate.
- [ ] T017 Commit, push, PR with "Decisions for review"; every CI job.
- [ ] T018 Mutations (`$M/mutations/`), reverted with a copy.
- [ ] T019 `swansong pr review` on the final head.
- [ ] T020 The final read-only corpus run on the PR's head, in the PR description. Stays unticked.
