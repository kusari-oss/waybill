# Tasks: Helm subcharts (#2154, #1870, #1869, #1871, #2156)

**Conventions**: `$M` = `specs/1996-helm-subcharts/measurements`; `$S` = the session scratchpad; `$B` = main's debug binary (`$S/b2/waybill-main`, main `90c29ff`).

## Phase 1: Setup

- [X] T001 Main's CI at the base (every job). The full suite on main's source: `Summary` in `$M/baselines.md`, passing names in `$M/tests-base.txt`.
- [X] T002 [P] `$M/probe.sh $B` equals `$M/specify-time.md`.
- [X] T003 [P] Census in `$M/baselines.md`: committed documents with a `pkg:npm` component from a `charts/*.tgz`, a `waybill-helm-subchart-` path or `<subchart>` mask, a directory subchart, a Helm component at all; corpus, quality and bench Helm reach.
- [X] T004 [P] The tests that pin the changed behaviour (file:line), including code-built Helm trees (`last_four_readers.rs`, `helm_reader.rs`, `component_names.rs`, `truthful_claims.rs`).
- [X] T005 `$M/predictions.md` before any source change.

## Phase 2: Foundational

- [X] T006 `waybill-cli/tests/helm_subcharts.rs` over `tests/fixtures/helm_subcharts/` (the packaged subchart built at test time from its directory form).

## Phase 3: US1 - no npm double (P1)

- [X] T007 [US1] `scan_fs/mod.rs`: the artifact walk skips `helm::is_subchart_archive` paths. Tests: `packed`, `bad` have no npm component; `npm-tgz` keeps its own.

## Phase 4: US2 - scan-root names (P1)

- [X] T008 [US2] `helm.rs` `read_chart_at`/`process_subchart_tgz` take `named` and build every path from it. Unit test of the names; integration: two scans of `packed` identical, 0 temporary paths, the subchart's `Chart.yaml` named `charts/waybill-fixture-packed-0.2.0.tgz!/waybill-fixture-packed/Chart.yaml`.

## Phase 5: US3 - directory subcharts and subchart images (P2)

- [X] T009 [US3] `read_chart_at` reads `charts/<name>/Chart.yaml` directories; failures are `unreadable-entry`; dependencies stay `ChartYaml`.
- [X] T010 [US3] Subchart images collected in `read_chart_at`, appended in the unrendered mode only.
- [X] T011 [US3] Tests: `dir` and `packed` hold the subchart component and the subimage; `plain` unchanged.

## Phase 6: US4 - an unreadable template (P3)

- [X] T012 [US4] `collect_image_refs_recursive` pushes the loss. Test: `tpl`'s C255.

## Phase 7: Polish

- [X] T013 Full suite against T005; regenerate only the predicted goldens; check each changed line against `contracts/wire.md`.
- [X] T014 Probe on the head against T002, whole and masked: `$M/after.md`.
- [X] T015 [P] Docs: `docs/ecosystems.md` (Helm), `CHANGELOG.md`, `docs/development/spec-notes.md`.
- [X] T016 Corpus diff, quality and bench, base against head: `$M/quality-bench.md`; corpus result in `after.md`.
- [X] T017 Gate (`scripts/gate.sh … pre-pr.sh`).
- [ ] T018 Commit, push, PR with "Decisions for review"; every CI job.
- [ ] T019 Mutations (`$M/mutations/`), reverted with a copy.
- [ ] T020 `swansong pr review` on the final head.
- [ ] T021 The final read-only corpus run on the PR's head, in the PR description. Stays unticked.
