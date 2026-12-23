# Tasks: completeness claims II (#2146, #1207, #1584, #2126)

**Input**: `spec.md`, `plan.md`, `research.md`, `data-model.md`, `contracts/wire.md`
**Conventions**: `$M` = `specs/1995-completeness-claims/measurements`; `$S` = the session scratchpad; `$B` = main's debug binary (`$S/b1/waybill-main`, main `7168698`).

## Phase 1: Setup

- [X] T001 Check main's CI at the branch's base (every job's conclusion). Run the full suite on main's source; record the `Summary` line in `$M/baselines.md` and the passing names (prefix-stripped) in `$M/tests-base.txt`.
- [X] T002 [P] Run `$M/probe.sh $B <dir>` and confirm its rows equal `$M/specify-time.md`; keep the documents as the base.
- [X] T003 [P] Census, in `$M/baselines.md`: committed documents and corpus goldens with (a) gem C115 under `complete`, (b) file-tier components with no edge under `complete`, (c) a vcpkg or Conan component beside another ecosystem's project, (d) a C105 `declarations-unread` naming `pip`; the bench fixtures holding any of them.
- [X] T004 [P] List the tests that read those documents (file:line) in `$M/baselines.md`.
- [X] T005 Write `$M/predictions.md` before any source change: per test, committed golden, corpus golden, quality target and bench fixture.

## Phase 2: Foundational

- [X] T006 Create `waybill-cli/tests/completeness_claims.rs` over trees in `waybill-cli/tests/fixtures/completeness_claims/` (built as the probe builds them; the gem tree copied from the fixtures cache), with the controls' whole-document checks. Tests fail on main where the spec says the document changes.

## Phase 3: User Story 1 - an unresolved gem dependency (Priority: P1)

- [X] T007 [US1] `UNRESOLVED_COUNTED = ["gem", "npm"]` in `graph_completeness/mod.rs`, with its doc comment stating why the others wait (R1). Unit test: gem counted, pypi not.
- [X] T008 [US1] Tests: `gem-c115` reads `partial` with `declared-dependencies-unresolved: 2 gem` in all three formats; `uv-c115` unchanged.
- [X] T009 [US1] Story run: the suite subset, then regenerate only the goldens T005 predicted.

## Phase 4: User Story 2 - unattached file components (Priority: P1)

- [X] T010 [US2] `ReasonCode::FileComponentsUnattached { count }` and its string; the count in `compute_graph_completeness` before the file-tier filter (R2); the explicit arms in `compositions.rs`; the comment rewritten (FR-004). Unit tests: an isolated file component lowers `complete`; an anchored one does not; `unknown` stays.
- [X] T011 [US2] Tests: `cargo-scripts` `partial` with `file-components-unattached: 2`; `cargo-plain` unchanged.
- [X] T012 [US2] Story run, and the predicted goldens.

## Phase 5: User Story 3 - native manifests (Priority: P2)

- [X] T013 [US3] `is_native_declaration` in `scan_fs/cmake_fetch_attach.rs` with `VcpkgManifest` and `ConanRecipe`, and the provenance kinds (R3). Unit tests with an `OwnerIndex`.
- [X] T014 [US3] Tests: `vcpkg-root`, `conan-root` attach; a `vcpkg.json` in a subdirectory project attaches to that project, not the root; `vcpkg-alone`, `conan-alone`, `fetch-root`, `fetch-alone` unchanged.
- [X] T015 [US3] Story run.

## Phase 6: User Story 4 - the corpus check's table (Priority: P3)

- [X] T016 [US4] Move `unread_reader_ecosystem` to `waybill_common::types::vocab::reader_ecosystem`; `compositions.rs` and `compositions_honesty.rs` read it. Unit test in the check for `pip` and `gradle`.

## Phase 7: Polish

- [X] T017 Probe on the head against T002, whole and masked, every format: `$M/after.md`.
- [X] T018 [P] Docs: `docs/reference/sbom-format-mapping.md` (C105), `docs/ecosystems.md` (vcpkg, Conan), `CHANGELOG.md`, `docs/development/spec-notes.md`.
- [X] T019 `scripts/corpus-diff-local.sh`, the quality targets and the bench documents, base against head: `$M/corpus-local.md`, `$M/quality-bench.md`.
- [X] T020 Draft follow-ups in `$S/m1995/followups.md` (at least: C115 names marker-excluded pypi and virtual deb/opkg dependencies) and file them (standing approval).
- [X] T021 Gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest Summary regex>' prepr -- ./scripts/pre-pr.sh`.
- [ ] T022 Commit (`Assisted-by: Claude:claude-opus-5-5`), push, open the PR with "Decisions for review" at the top; watch every CI job.
- [ ] T023 Mutations in `$M/mutations/` (reuse spec 1994's runner): each decision point, reverted with `cp`.
- [ ] T024 Regenerate the predicted corpus goldens with `public-corpus.yml` `regen_goldens` (`-f branch=`), and check each changed line.
- [ ] T025 `swansong pr review` on the final head (standing approval); fix real findings before the final corpus run.
- [ ] T026 The final read-only corpus run on the PR's head, recorded in the PR description. No commit follows it, so this task stays unticked.

## Dependencies

Phase 1 → Phase 2 → US1–US4 (independent; US2 and US1 share `graph_completeness/mod.rs`, so run them in sequence) → Phase 7. T024 before T025 before T026.
