# Tasks: truthful claims and flags (#1339, #1864, #1978, #1982, #1876, #1863)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/wire.md](contracts/wire.md), [quickstart.md](quickstart.md)

**Tests**: the spec asks for them. SC-001–SC-006 are each a test, and the probe trees become fixtures.

**Iteration:**
- **Per step:** the build-time subset (`cargo nextest run -p waybill --bins --test truthful_claims`, plus the story's own suites) and `cargo clippy --workspace --all-targets`.
- **Per story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, compared with T001's census and T005's predictions; diff the `FAILED` sets and the passing names, not only the counts.
- **No builds while a suite runs.** Revert experiments with `cp`.

`M` = `specs/1994-truthful-claims/measurements`; `S` = the session scratchpad; `B` = `$S/batch3/waybill-main` (main `ce8275e`).

## Phase 1: Setup (baselines and predictions, on main)

- [X] T001 Check main's CI at the branch's base (every job's conclusion). Run the full suite once on main's source and record the `Summary` line and the passing names (prefix-stripped) in `$M/baselines.md` and `$M/tests-base.txt`.
- [X] T002 [P] Add the second WAL tree to `$M/probe.sh`: `rpm-wal` gets a non-empty `-wal` file, and `rpm-wal-empty` keeps the empty one. Run `$M/probe.sh $B $M/trees $S/m1994/base` and keep the documents; confirm the rows equal `$M/specify-time.md` apart from the new tree.
- [X] T003 [P] Census of the committed documents under `waybill-cli/tests/**`, recorded in `$M/baselines.md`, per file:
  - a partly read hpack manifest beside a root `complete` claim;
  - C255 records;
  - brew, alpm, opkg, helm or rpm components;
  - `waybill:scan-ambiguity`.

  Run the same filter over the probe's documents as a positive control. Also list every test that runs `--tier=source-and-binary`, `--split`, or `--include-legacy-rpmdb`/its variable, and every test that writes or asserts the partial-loss warnings (search the log texts in research R1).
- [X] T004 [P] List the tests that pin the changed behaviour, from research R1–R6 (file:line), in `$M/baselines.md`.
- [X] T005 Write `$M/predictions.md` before any source change. Include every render fallback, since an absent `helm` is `render-failed` too: `helm_reader` m203 and the `last_four_readers/helm-chart-render` golden. Cover, per test, per committed golden, per corpus golden (predicted: none), per quality target and bench fixture (predicted: none, `research.md` R7), with the expected change in each format.

## Phase 2: Foundational

- [X] T006 Copy `$M/trees/*` into `waybill-cli/tests/fixtures/truthful_claims/`. Create `waybill-cli/tests/truthful_claims.rs` with helpers:
  - build the rpm trees from the fixtures cache (skip with a recorded message when the cache is absent, as the other fixture-cache tests do) and copy a system executable into `tier`;
  - scan `--offline` with a fresh `HOME` into all three formats;
  - return C104, C105, C255, the components and the compositions;
  - mask and compare two documents whole.

  Test code uses `#![allow(clippy::unwrap_used)]`.

**Checkpoint:** the helpers compile, and the controls (`hpack-plain`, `rpm-plain`, `opkg-rootfs`, `split-two`) pass on main.

## Phase 3: User Story 1 — a reader that lost part of its input says so (P1)

**Goal:** FR-001–FR-003; SC-001.

- [X] T007 [P] [US1] Integration tests in `waybill-cli/tests/truthful_claims.rs`:
  - each of `brew-bad`, `alpm-bad`, `helm-lock-bad`, `helm-subchart-bad` and `rpm-wal` (non-empty `-wal`) has exactly its C255 partial-loss record (cataloger, reason, file), C104 `partial` and C105 `cataloger-input-partial: <cataloger>`, and today's components;
  - `rpm-wal-empty` records nothing;
  - a failed `--helm-render` (a stub `helm` that exits 1, as `tests/helm_reader.rs` builds one) records `render-failed`.

  All three formats. They fail on main.
- [X] T008 [P] [US1] Unit tests in `waybill-cli/src/scan_fs/catalog/` (`PartialLoss` constants map to `Loss::Partial`; the dispatcher records them and keeps the output) and in `waybill-cli/src/generate/graph_completeness/` (`cataloger-input-partial` lowers `complete` to `partial`, not `unknown` to `partial`).
- [X] T009 [US1] In `waybill-cli/src/scan_fs/catalog/{mod.rs,dispatch.rs,failures.rs}`, per research R1:
  - add the four `Reason` variants with their wire strings and the `PartialLoss` newtype with its constants;
  - add `CatalogOutput::with_partial_loss` and the `partial_losses` field;
  - make the dispatcher record them as it records known gaps;
  - add `Loss::Partial`.
- [X] T010 [US1] In `waybill-cli/src/generate/graph_completeness/{mod.rs,reason_codes.rs}` and `waybill-cli/src/generate/cyclonedx/compositions.rs`: `ReasonCode::CatalogerInputPartial { catalogers, ecosystems }`, its string, `apply_cataloger_failures`'s arm, and the explicit arms in the inventory signal, `degraded_ecosystems` and `root_loss` (#892).
- [X] T011 [US1] Return the partial losses from each reader and record them in its cataloger's `finalize`, per research R1's table:
  - `rpm.rs` `iter_rpmdb`: budget, error, a non-empty WAL; make the budget a parameter of the inner function for its unit test;
  - `brew.rs`;
  - `alpm.rs`;
  - `helm.rs` (`HelmRead` gains the losses): `Chart.lock`, subcharts, a failed render.

  Unit tests for rpm's budget and error.
- [X] T012 [US1] Docs: `docs/reference/sbom-format-mapping.md` (C255's four reasons; C105's new code).
- [X] T013 [US1] Story run: the full suite, against T005. The rpm tree tests self-skip without the fixtures cache: confirm on CI, by their duration, that they ran.

## Phase 4: User Story 2 — a partly read manifest is not claimed complete (P1)

**Goal:** FR-004; SC-002.

- [X] T014 [P] [US2] Integration test: `hpack-defaults` has no `complete` claim naming its root, C105 holds `manifest-partial: 1 haskell`, and C104 is `partial`; `hpack-plain` is unchanged as a whole document. All three formats.
- [X] T015 [US2] In `waybill-cli/src/scan_fs/package_db/haskell.rs` (and `haskell/hpack.rs`): mark the project component of a partly read `package.yaml` `DependenciesUnread::Declarations`, and count `hpack_partial` beside `hpack_unread`.
- [X] T016 [US2] `ReasonCode::ManifestPartial { counts }` and its string. Feed it from the three emitters where `hpack_unread` is (`cyclonedx/builder.rs`, `spdx/document.rs`, `spdx/v3_document.rs`); `degraded_ecosystems` names it explicitly. Mapping-doc C105 entry.
- [X] T017 [US2] Story run: the full suite, against T005; regenerate only the goldens T005 predicted, and check each changed line against `contracts/wire.md`.

## Phase 5: User Story 3 — a flag does what it says (P2)

**Goal:** FR-005–FR-007, FR-010; SC-003.

- [X] T018 [P] [US3] Integration tests:
  - `tier --tier=source-and-binary` keeps the executable, its libraries and the pypi component;
  - `split-one` writes its document into `--output-dir` and nothing into its working directory (`current_dir` set to an empty temp dir);
  - `--include-legacy-rpmdb` exits non-zero naming the removal;
  - `WAYBILL_INCLUDE_LEGACY_RPMDB=1` alone warns and scans normally.
- [X] T019 [US3] `waybill-cli/src/cli/scan_cmd.rs`: `tier_matches` keeps `Analyzed`; the `TierMode` doc and `--tier` help; the pinned unit test (~10009); `tests/tier_filter_flag.rs:184` with a binary in its tree.
- [X] T020 [US3] `waybill-cli/src/cli/scan_cmd.rs`: when `--split` fell back, each format's target and the plan's collision check use `output_dir.join(default_filename)`. Update `tests/scan_split_basic.rs:669`, `tests/split_modes.rs:216` (`== 1`) and `tests/project_discovery_scope.rs:321`'s comment; delete the stale gitignored `waybill.cdx.json` at the repository root and in `waybill-cli/` (FR-010), and confirm after the story run that none reappears.
- [X] T021 [US3] `waybill-cli/src/main.rs` and `scan_cmd.rs`, per research R6:
  - the flag hidden and without `env`, an error before scanning;
  - the variable read directly, with one warning;
  - the exit status confirmed against spec 1698's measured statuses.

  Update `tests/last_four_readers.rs` 694-727 and the six docs.
- [X] T022 [US3] Story run: the full suite, against T005.

## Phase 6: User Story 4 — a documented annotation is written (P3)

**Goal:** FR-008; SC-004.

- [X] T023 [P] [US4] Integration test: `opkg-ambiguous` carries `waybill:scan-ambiguity` with the reason in all three formats; `opkg-rootfs` is unchanged as a whole document.
- [X] T024 [US4] `SCAN_AMBIGUITY_DOC` in `opkg.rs`, listed in `catalog/facts.rs`'s `DECLARED_DOCUMENT_FACTS` and inserted in `package_db/mod.rs` `read_all`, with emission in the three formats. Remove the unused `ScanDiagnostics::scan_ambiguities` copy. Add the C347 mapping row and its parity extractors (`parity/extractors/{cdx,spdx2,spdx3,mod}.rs`) and the key in `waybill-common`'s `annotation_keys.rs`; correct `docs/ecosystems.md:2884` if needed.
- [X] T025 [US4] Story run: the full suite, against T005.

## Phase 7: Polish and verification

- [X] T026 Run the probe on the head and diff it against T002's documents, whole and masked, in every format; record the result in `$M/after.md` (every change maps to `contracts/wire.md`; the controls are unchanged, SC-005).
- [X] T027 [P] Docs: `docs/ecosystems.md` (rpm, Homebrew, pacman, helm partial losses; opkg); `CHANGELOG.md`; `docs/development/spec-notes.md` (a 1994 note at the top of "Recent Changes").
- [X] T028 Run `scripts/corpus-diff-local.sh` and every quality-corpus target, base against head (`xtask quality --waybill-bin`), and the bench fixtures' documents. Record the results in `$M/corpus-local.md` and `$M/quality-bench.md`, against `$M/predictions.md`. Diff the `FAILED` sets of head.log against base.log.
- [X] T029 Draft any follow-up issues in `$S/m1994/followups.md` for the maintainer's approval.
- [X] T030 Run the gate once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest Summary regex from CLAUDE.md>' prepr -- ./scripts/pre-pr.sh`.
- [ ] T031 Commit with `Assisted-by: Claude:claude-opus-5-5` and push. Then:
  - dispatch `public-corpus.yml` `regen_goldens` with `-f branch=1994-truthful-claims` (predicted: no golden changes);
  - dispatch `quality-corpus.yml`, and `bench.yml` on the branch and on main as a control (#2152);
  - open the PR with "Closes #1339", "Closes #1864", "Closes #1978", "Closes #1982", "Closes #1876", "Closes #1863" and the footer.
- [ ] T032 With the maintainer's approval, run `swansong pr review <PR>` (the reviewer trial). Compare its findings with what a careful human review would raise, and report.
- [ ] T033 After the PR opens, mutate the decision points in `$M/mutations/` and revert each with `cp`. Run only the tests that cover each, and record `results.tsv`. The points:
  - each `PartialLoss` record and `Loss::Partial`'s effect on C104;
  - the WAL non-empty test;
  - the partial-manifest mark and `manifest-partial`;
  - the scan-ambiguity fact;
  - the tier predicate;
  - the fallback's output path;
  - the flag's error and the variable's warning.
- [ ] T034 Run the final read-only corpus run on the PR's head and record its result in the PR description. No commit follows it, so this task stays unticked in the repository.

## Dependencies

- **Setup:** T001–T005 before any source change.
- **T006** blocks every story's tests.
- **The stories:** US1 (T009, T010) adds the reason-code machinery that US2 reuses the pattern of, so US1 comes before US2. US3 and US4 are independent in code. All run in the order US1, US2, US3, US4, sequentially, for the per-story suite runs.
- **Phase 7** follows all stories: T030 before T031, then T032–T034.

## Parallel examples

- **US1:** T007 and T008 together; then T009 → T010 → T011 (the readers can be done one at a time behind the channel); T012 beside them.
- **US3:** T019, T020 and T021 touch different code paths (`scan_cmd.rs` sections, `main.rs`), but share `scan_cmd.rs`, so they run one after another.

## Implementation strategy

There is no partial delivery: the PR closes all six issues. The order runs from the widest change in what documents say (US1, a new outcome four readers use) to the narrowest (US4, one document fact).
