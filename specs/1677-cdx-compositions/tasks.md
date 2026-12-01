# Tasks: CycloneDX compositions cover every ecosystem and agree with graph completeness

**Input**: `specs/1677-cdx-compositions/` (plan.md, spec.md, research.md R1–R7, data-model.md, contracts/wire.md, quickstart.md)

**Tests**: requested by the spec:
- R7's fixtures in three formats, with `assert_parity` and CycloneDX schema validation;
- byte-identical controls;
- corpus invariant I15;
- mutations (FR-011).

Every fixture uses synthetic `waybill-fixture-*` names. No fixture, record or golden carries anything from outside the public corpus.

## Phase 1: Setup

- [X] T001 Record in `specs/1677-cdx-compositions/measurements/inputs.md` the commit the measurements run against (main's `HEAD` at branch creation), and the list of committed corpus goldens under `waybill-cli/tests/fixtures/public_corpus/*/{cdx,spdx-2.3,spdx-3}.json`, each with its sha256. Generate the list with a glob and record its length; do not pipe it through `head`. Mark which goldens are filtered to `pkg:hackage/*` by `waybill-cli/tests/corpus_harness_195/js_filter.rs` (#1677).

## Phase 2: Foundational (measurement instruments)

- [X] T002 Write the code survey (research R1) in `specs/1677-cdx-compositions/measurements/survey.md`. Cite the file and line for each of:
  - where the covered list is built, and the per-ecosystem evidence rule (`waybill-cli/src/scan_fs/mod.rs`, the `saw_*_authoritative` block);
  - where each aggregate is set (`waybill-cli/src/generate/cyclonedx/compositions.rs`);
  - every reader of `complete_ecosystems`, found with `grep -rn complete_ecosystems waybill-cli/src` over the whole output: the CycloneDX builder, the SPDX 2.3 and SPDX 3 E1 annotations, SPDX 3 `dependency_claims`, the parity extractors;
  - every `ReasonCode` variant (`waybill-cli/src/generate/graph_completeness/reason_codes.rs`), classified as inventory-affecting or edges-only with a one-line reason each (research R3).

  Confirm or correct disagreement cases D1–D5 against the code, and add any case the code shows that R1 missed.
- [X] T003 Write `specs/1677-cdx-compositions/measurements/compositions.py` (research R6). Python 3 stdlib only, run as `python3 -I -B`, paths as arguments, no network. For each CycloneDX golden:
  - walk components **recursively** (CycloneDX nests);
  - group them by PURL type, with the file-tier group (`waybill:component-tier = file`) apart;
  - report, per group: the component count, each `compositions[]` record covering it (aggregate, `assemblies` count, `dependencies` count), and the members in no record;
  - parse `waybill:graph-completeness-reason` into codes and the ecosystems each names. For `transitive-edges-unresolvable`, record whether the naming is backed by a design-tier component with no same-package `source`/`deployed`/`build` counterpart (D1) or only by analyzed-tier ones (D5);
  - read the SPDX 2.3 and SPDX 3 E1 `compositions` annotation and its `complete_ecosystems`;
  - count components that are versionless (no version, or carrying `waybill:unresolved-reason`) but not design-tier, per ecosystem (spec FR-004's conditional case). If any exist, **stop and report** before T007, because R3 needs a decision for them;
  - compute research R3/R4's **predicted** composition records and E1 list from the document alone (tiers, roles, reason codes, the current covered list as evidence for the nine). Report predicted against emitted as the expected golden change.

  Print JSON with the run date, the probe's own sha256, and every input's sha256. Label everything read from a golden as `waybill-output`.
- [X] T004 Positive control for `specs/1677-cdx-compositions/measurements/compositions.py`. Build three synthetic trees with `waybill-fixture-*` names and scan each with the current binary, `--offline`:
  - #1766's pyproject;
  - #1765's hpack-only project;
  - a `Cargo.lock` project.

  Run the probe on the outputs and confirm it reports exactly this: D1 for pypi, hackage uncovered, and the cargo document clean with prediction equal to emission. If it doesn't, fix the probe before going further.

## Phase 3: User Story 1 — the disagreement is measured (P1)

**Independent test**: re-running quickstart.md's probe command over the T001 inputs reproduces `measurements/compositions.json`, apart from the run date.

- [X] T005 [US1] Run the probe over every golden from T001 and save `specs/1677-cdx-compositions/measurements/compositions.json`.
- [X] T006 [US1] Write `specs/1677-cdx-compositions/measurements/compositions.md`. It contains:
  - per golden: the uncovered groups and counts, D1, D2, D5, the E1 list, and the predicted change;
  - totals: documents with D1, D2 and D3, components in no composition, and the documents whose `complete` claims are withdrawn. The last is #871's known cost, stated rather than optimised;
  - the maven pom-only check: documents where excluding main modules removes maven's evidence (plan summary);
  - every number traced to `compositions.json`.

  **Stop and report to the user** if the predicted churn includes any change R3/R4 does not explain.

**Checkpoint**: the record predicts every golden change before any production code changes.

## Phase 4: Foundational for US2/US3 (shared decision)

- [X] T007 Give `ReasonCode::TransitiveEdgesUnresolvable` an `inventory: Vec<String>` field (`waybill-cli/src/generate/graph_completeness/reason_codes.rs`): the sorted, deduplicated ecosystems it names through a design-tier component. Set it in `classify_transitive_edges_unresolvable` (`waybill-cli/src/generate/graph_completeness/mod.rs`) from the same pass-2 loop, not a second computation. `to_reason_string` is unchanged; a unit test asserts the reason string is byte-identical for a design-only, an analyzed-only and a mixed input. Update every construction and pattern site the compiler names.
- [X] T008 In `waybill-cli/src/generate/cyclonedx/compositions.rs`, add `Aggregate { Complete, Incomplete, Unknown }`, `EcosystemCoverage`, `Coverage` and `ecosystem_coverage(...)` per data-model.md:
  - coverage from the components present, root excluded, file-tier as its own group (research R2);
  - `assemblies` per data-model.md's rule;
  - `dependencies_complete` per milestone 866's rule (reachable and not in `degraded_ecosystems`), and false in a document carrying a closure read-gap code (decided at T006). Read the codes from the `GraphCompletenessResult`; add a unit test that they fire exactly when `closure_read_partial()` (the root claim's input) is true, so the root claim and the per-ecosystem claims cannot disagree;
  - `root_complete` from the existing `root_claim_complete`.

  `Coverage` is computed per emitted document, from that document's components and reason codes, so each `--split` document gets its own (spec edge case).

  The reason-code classification for `inventory_degraded` is a `match` over every `ReasonCode` variant, with no `_` arm (#892). Add unit tests for each row of data-model.md's rule and for each `ReasonCode` variant's classification. Each closure read-gap variant gets a test that it makes every covered ecosystem not `complete`. Each edges-only variant (`GoTransitiveCoverageDegraded`, `BootLibraryEdgesIncomplete`, `EdgeResolutionDegraded`, the analyzed-tier cause) gets a test asserting that it withholds `dependencies` and leaves `assemblies` `complete` (spec edge case 3). T017 names these tests in its record.
- [X] T009 In `waybill-cli/src/generate/cyclonedx/compositions.rs`, re-express `dependency_claims` and `has_complete_record` as projections of `Coverage` (data-model.md "Derived views") and add `Coverage::complete_ecosystems()`. Keep the existing unit tests passing; the `s1654_has_complete_record_agrees_with_build_compositions` test must still compare against emitted records.

## Phase 5: User Story 2 — every ecosystem is covered (P1)

**Independent test**: the hpack-only and hpack-plus-closure fixtures have every non-root hackage component in a composition, in three formats with `assert_parity`, and the CycloneDX output passes schema validation.

- [X] T010 [P] [US2] Create `waybill-cli/tests/cdx_compositions.rs` with research R7's fixtures under `waybill-cli/tests/fixtures/cdx_compositions/`:
  - hpack-only;
  - hpack plus resolved closure, using `tests/common/nix_stub.rs` as the closure tests do;
  - pyproject with no lockfile;
  - pyproject with no dependencies;
  - a `Cargo.lock` control.

  Each scans `--offline` in all three formats, runs `common::parity::assert_parity`, and validates CycloneDX with `common::cdx_schema`. Assert on the coverage shape: every non-root component in exactly one `assemblies` list and exactly one `dependencies` list. Run on main first: the hackage and pypi assertions must fail, and the Cargo control must pass. *(Done as: the same three trees were scanned with `main`'s binary in T004, which showed pypi `complete` and hackage uncovered, the conditions these assertions reject, and the Cargo control identical. The test file itself was not run against `main`.)*
- [X] T011 [US2] Rewrite the per-ecosystem part of `build_compositions` (`waybill-cli/src/generate/cyclonedx/compositions.rs`) to emit from `Coverage` per data-model.md's record table: ecosystems in key order, then the shared `unknown` dependencies record, then the unchanged target and root records. `waybill-cli/src/generate/cyclonedx/builder.rs` passes the `GraphCompletenessResult` it already holds.
- [X] T012 [US2] Re-point SPDX 3 dependency-claims (`waybill-cli/src/generate/spdx/v3_document.rs`, the `m1069_claims` call) to `Coverage::dependency_claims()`, built from the same inputs CycloneDX uses (FR-010).

## Phase 6: User Story 3 — `assemblies` never claims more than the document knows (P1)

**Independent test**: the pyproject-without-lockfile fixture has pypi `assemblies: unknown` and no `complete` record over its design-tier components; I15 passes over every golden.

- [X] T013 [US3] In `waybill-cli/src/scan_fs/mod.rs`:
  - exclude entries carrying `waybill:component-role = main-module` from every `saw_*_authoritative` rule;
  - add the default evidence rule for ecosystems outside the nine: a non-main-module entry of tier `source`, `deployed` or `build` (research R3);
  - rename the result from `complete_ecosystems` to `inventory_evidence` at every site T002 listed, in `waybill-cli/src/generate/mod.rs`, `waybill-cli/src/cli/scan_cmd.rs` and the generators.

  The E1 wire key stays `complete_ecosystems`.
- [X] T014 [US3] Re-point the SPDX 2.3 and SPDX 3 E1 annotations (`waybill-cli/src/generate/spdx/annotations.rs`, `waybill-cli/src/generate/spdx/v3_annotations.rs`). Both read the condition from `Coverage::has_complete_record()` and the payload from `Coverage::complete_ecosystems()` (research R5). Update the E1 row in `docs/reference/sbom-format-mapping.md` to say that `complete_ecosystems` lists the ecosystems whose `assemblies` is `complete`.
- [X] T015 [US3] Add invariant I15 `compositions-honesty` in `waybill-cli/tests/corpus_harness_195/invariants/` (research R6):
  - the check in `waybill-cli/tests/corpus_harness_195/invariants/checks/compositions_honesty.rs`, with kinds `component-in-no-composition` and `assemblies-complete-over-unresolved`;
  - its line in `waybill-cli/tests/corpus_harness_195/invariants/mod.rs`;
  - its row in `docs/reference/sbom-invariants.md`.

  The check identifies everything from the document alone, as I14 does. Add unit tests that feed it a hand-built violating document and a passing one. I15 is expected to pass on every regenerated golden with **no** entry in `invariant-declarations.toml`; a failing cell in T019 stops that task and is reported, never declared away.
- [X] T016a [US3] In-repo test goldens (not in the original plan): the full suite showed 20 golden tests and 3 behaviour tests moved. The three tests pinned the old overclaim (`scan_npm`, `scan_python`) or lacked the SPDX 3 `NoAssertionElement` individual (`closure_runtime_scope`). 38 golden files were regenerated with their own update variables, each checked to differ only in compositions, E1, SPDX 3 `completeness` and `NoAssertionElement` leaves (`measurements/local-goldens.md`). I15 fails on today's committed corpus goldens, as predicted, until T019 installs regenerated ones; the matrix self-tests `golden_matrix_is_evaluable_and_gated` and `a_matrix_diff_shows_which_targets_a_change_reached` (now expecting I15 too) are verified after T019.
- [X] T016 [US3] Make T010's fixtures pass. Then add the remaining US3 assertions to `waybill-cli/tests/cdx_compositions.rs`:
  - pypi `unknown` (no lockfile) and `complete` (no dependencies);
  - a fixture with a lockfile plus one design-tier leftover is `incomplete` (spec edge case 2);
  - the E1 annotation lists exactly the `assemblies: complete` ecosystems in both SPDX formats;
  - the `transitive-edges-unresolvable` reason string is byte-identical to main's on every fixture;
  - with `--split`, every split document's compositions cover exactly that document's non-root components (spec edge case).

## Phase 7: Polish & proof

- [X] T017 Mutations (FR-011). Record each in `specs/1677-cdx-compositions/measurements/mutations.md` with the test that kills it. Revert with `cp` plus `touch -r`, never `git checkout`, and rebuild after each revert.
  - M1: `assemblies` ignores `inventory_degraded`.
  - M2: a main module counts as evidence again.
  - M3: coverage limited to the nine ecosystems.
  - M4: the `TransitiveEdgesUnresolvable` arm classified edges-only.
  - M5: `ManifestUnread` classified edges-only.
  - M6: the analyzed-tier cause counted as inventory-degrading (must break the golang BuildInfo control; add one to `cdx_compositions.rs` if no test does).
  - M7: SPDX E1 reads the evidence list instead of `Coverage`.
  - M8: I15's `component-in-no-composition` check removed (its unit test must fail).
  - M9: the closure read-gap codes classified edges-only for `assemblies` (decided at T006).
  - M10: the closure read-gap codes ignored by `dependencies_complete` (decided at T006).

  A surviving mutation is either killed with a new test or recorded with its reason.
- [X] T018 Run the gate exactly as `CLAUDE.md` gives it (`./scripts/gate.sh --expect ... prepr -- ./scripts/pre-pr.sh`), with no `+toolchain` and no pipe through `head`. Record the `Summary` line. *(Run after T019 installed the goldens, since I15 and the matrix self-tests read them: `9557 tests run: 9557 passed (4 slow), 56 skipped`; doctests ok; `GATE_RESULT=pass`.)*
- [X] T019 Commit, push, and dispatch `public-corpus.yml` to regenerate goldens. Download the artifact, enumerate every file it contains (not only the targets expected), and diff each against the committed golden with a normalised, sorted diff. Every changed line must be in `compositions`, the E1 annotation or SPDX 3 dependency-claims, on a document and ecosystem T006 predicted. Anything else stops the task and is reported. Install the goldens, and record the comparison in `measurements/compositions.md`.
- [X] T020 Close-out in `specs/1677-cdx-compositions/tasks.md` and `CLAUDE.md`:
  - tick each task only after checking that its claim holds in the code;
  - add the `Recent Changes` line for 1677 to `CLAUDE.md` by hand;
  - confirm FR-012: `git diff main -- '*Cargo.toml' Cargo.lock` is empty;
  - grep the diff and the PR body for any identifier from outside the public corpus before pushing;
  - open the PR with "Refs #1765, #1766, #871, #1339" and the AI-assistance footer.

## Dependencies & execution order

- T001 → T002, T003 → T004 → T005 → T006 (**checkpoint**: no production code before the record predicts the churn).
- T007 → T008 → T009 (shared decision) → US2 (T011, T012) and US3 (T013, T014).
- T010 can be written in parallel with T007–T009; it must fail on main first.
- T015 depends only on the record (T006) and can run beside T011–T014.
- T016 after T011–T015; T017 after T016; T018 → T019 → T020.

US2 and US3 share `Coverage` and the same file, so they are sequential in practice. Each is still checked by its own independent test.

## Parallel opportunities

- T002 and T003, which are different files.
- T010 (fixtures) beside T007–T009.
- T015 (invariant) beside T011–T014.

## Implementation strategy

There is no partial MVP. US2 without US3 would cover hackage with a rule that is still wrong for pypi, and US3 without US2 leaves #1765 open. One gate, one PR. US1's record is the gate for writing code: if it shows churn the rule doesn't explain, stop and re-plan before T007.
