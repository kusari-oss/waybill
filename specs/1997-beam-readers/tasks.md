# Tasks: Erlang and Elixir readers (#1873, #1298, #1299)

**Conventions**: `$M` = `specs/1997-beam-readers/measurements`; `$B` = main's debug binary (`$S/b2/waybill-main` is `90c29ff`; rebuilt as `$S/b3/waybill-main` at `9eac1c5`).

## Phase 1: Setup

- [X] T001 Main's CI at the base; the full suite on main's source (`$M/baselines.md`, `$M/tests-base.txt`).
- [X] T002 [P] `$M/probe.sh $B` equals `$M/specify-time.md`.
- [X] T003 [P] Census: committed documents with an Erlang main module, a `mix.lock` with non-empty dependency lists, a `rebar.lock` beside profile dependencies; corpus, quality, bench reach.
- [X] T004 [P] The tests that pin the changed behaviour (file:line).
- [X] T005 `$M/predictions.md` before any source change.

## Phase 2: Foundational

- [X] T006 `waybill-cli/tests/beam_readers.rs` over the probe's trees, built in code.

## Phase 3: US1 (P1)

- [X] T007 [US1] `derive_workspace_root`: `<dir>/src/<name>.app.src` → `<dir>`. Unit test; integration: `erl-umbrella` fields and `--split` `source_dir`.

## Phase 4: US2 (P1)

- [X] T008 [US2] `elixir.rs`: parse the dependency list; `depends` per R2. Unit tests (a real-shaped entry; optional present and absent); integration: `mix-edges` edges and `lint_core`'s scope.

## Phase 5: US3 (P2)

- [X] T009 [US3] `erlang.rs` Pass 3: profile dependencies the lock lacks. Integration: `rebar-profile` holds `testdep` with `rebar-nolock`'s scope.

## Phase 6: Polish

- [X] T010 Full suite against T005; regenerate only the predicted goldens; check each changed line.
- [X] T011 Probe on the head: `$M/after.md`.
- [X] T012 [P] Docs: `docs/ecosystems.md`, `CHANGELOG.md`, `docs/development/spec-notes.md`.
- [X] T013 Corpus diff, quality, bench: `$M/quality-bench.md`.
- [ ] T014 Comment #1299's measurement (the maintainer's decision); the PR refs it.
- [X] T015 Gate.
- [ ] T016 Commit, push, PR with "Decisions for review"; every CI job.
- [ ] T017 Mutations (`$M/mutations/`), reverted with a copy.
- [ ] T018 `swansong pr review` on the final head.
- [ ] T019 The final read-only corpus run on the PR's head, in the PR description. Stays unticked.
