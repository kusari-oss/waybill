# Tasks: A bootstrap GHC's boot libraries as build-only components

**Input**: `specs/1679-bootstrap-boot-set/` (spec.md, plan.md, research.md, data-model.md, contracts/, quickstart.md)
**Tests**: requested by the spec (synthetic fixtures, three formats, mutation tests, corpus predictions), so tests come before code in each story.

Standing rules for every task:
- Run the gate with `./scripts/gate.sh` and no `+toolchain`.
- Never pipe a check through `head`.
- Run Python as `python3 -I -B`.
- Revert a mutation with plain `cp` from a saved copy, then `touch`, then rebuild. Never `git checkout`.
- Fixtures use synthetic `waybill-fixture-*` names.
- Grep every public artifact for private identifiers before pushing. Never write that pattern list into the repository.

## Phase 1: Setup (predictions before code)

- [X] T001 Write `specs/1679-bootstrap-boot-set/measurements/predictions.md` from `measurements/boot-sets.txt`. For each of the five `nix-closure-*` goldens, list the purls that will be added: the absent libraries minus those whose purl a component already holds (research R1): moat 10, openai 13, shellcheck 13, slack-web 6, slacklinker 14. Each is predicted as:
  - C218 = that golden's bootstrap label (also for the 4 shared versions on shellcheck and slacklinker, R2);
  - `waybill:sbom-tier` `build`;
  - CycloneDX `scope: excluded`;
  - C203 `bootstrap-compiler`;
  - C247 present.

  Also predict the document-scope changes as exact values, computed by a committed script `specs/1679-bootstrap-boot-set/measurements/predict.py` (`python3 -I -B`, stdlib, reading the goldens and both TSV tables as files), never by hand:
  - **C247 per added library.** Take its dependencies from `ghc_boot_dependencies.tsv` at its release. A dependency resolves when a component carries the same C218 label and name, or else when any component holds `pkg:hackage/<dep>@<version its release ships>`, both evaluated over the golden's components plus all of that golden's added ones (spec 1653's `resolve_dependency`). A dependency that resolves nowhere goes in `absent`. The value is `{"source": …}` if none are absent, else `{"absent": [...], "source": …}`.
  - **C190.** The golden's current `boot-library-edges-incomplete` `incomplete`/`unknown` counts, plus the added libraries with a non-empty `absent` (or with no dependency row, which is `unknown`). Give the exact predicted reason string. If the golden has no such reason today and nothing added is incomplete, predict "unchanged".
  - **CycloneDX `compositions`.** The Hackage group's `assemblies` grows by exactly the added bom-refs, and its `aggregate` is unchanged.
  - **Edges.** The `dependsOn` lists the added components gain, from the C247 resolution above. No present component's `dependsOn` changes (FR-003, FR-004).
  - Every present component is byte-identical, and every non-closure golden is byte-identical.

  Commit `predict.py`, its output and `predictions.md` before any code change.
- [X] T002 [P] Record the pre-change state of the eight test files that scan a closure with a bootstrap GHC. In `specs/1679-bootstrap-boot-set/measurements/affected-tests.md`, record each test name and the assertion that pins an exact component set or count. The files:
  - `waybill-cli/tests/bootstrap_only_reach.rs`
  - `waybill-cli/tests/bootstrap_boot_scope.rs`
  - `waybill-cli/tests/boot_library_edges.rs`
  - `waybill-cli/tests/closure_resolved_tier.rs`
  - `waybill-cli/tests/compiler_advisory_identity.rs`
  - `waybill-cli/tests/ghc_boot_libraries_db.rs`
  - `waybill-cli/tests/nix_closure_boot_versions.rs`
  - `waybill-cli/tests/whole_boot_set.rs`

  Also record the unit tests in `waybill-cli/src/resolve/boot_library_edges.rs` whose `joined()` helper puts `ghc-binary-9.8.4` in `seen`.

## Phase 2: Foundational

- [X] T003 Add `bootstrap_set: usize` to `BootEdgeSummary` in `waybill-cli/src/resolve/boot_library_edges.rs`, with a doc comment ("Boot libraries added because a bootstrap compiler ships them (spec 1679)"). Add `bootstrap_set = boot_edges.bootstrap_set` to the INFO line in `waybill-cli/src/cli/scan_cmd.rs`, the `closure: GHC boot-library dependency edges drawn` call, and append `#1759` to its message. The build compiles with the count always 0.

**Checkpoint**: `cargo build -p waybill --all-targets` is clean.

## Phase 3: User Story 1, the bootstrap compiler's boot set is in the inventory, build-only (P1)

**Goal**: under `--nix-closure`, every library of each bootstrap compiler's release (table, closure system) whose purl no component holds becomes a component that is build-only in all three formats (FR-001, FR-002, FR-005).

**Independent test**: a synthetic closure with a project GHC and a bootstrap GHC gains exactly the missing libraries of the bootstrap release, each `excluded` / `BUILD_TOOL_OF` / `usesTool`, with C203 `bootstrap-compiler`.

### Tests for User Story 1 (write first; they must fail before T008)

- [X] T004 [US1] In the `#[cfg(test)]` module of `waybill-cli/src/resolve/boot_library_edges.rs`, add `s1679_a_bootstrap_compiler_brings_its_whole_set`. Use `compilers(Some("ghc-9.10.3"))` with `seen = {ghc-9.10.3, ghc-binary-9.8.4}`, empty `project_members` (so spec 1674's step adds nothing), and present components `boot(BASE_98, "ghc-binary-9.8.4")` and `boot(BASE_910, "ghc-9.10.3")`. Assert:
  - after `apply`, every purl of 9.8.4's set (built like `whole_set_910()`, for `"9.8.4"`) is a component;
  - `pkg:hackage/Cabal@3.10.3.0` exists once, with C218 `ghc-binary-9.8.4` and `sbom_tier` `build`;
  - `s.bootstrap_set` equals the number added;
  - `artifact_presence` is `None` (the scope comes from spec 1671's later pass, research R5).
- [X] T005 [US1] In the same module, add `s1679_a_held_purl_is_not_duplicated_or_changed`. Make a present `boot("pkg:hackage/mtl@2.3.1", "ghc-9.10.3")` with a sentinel annotation. After `apply`, there is exactly one `mtl@2.3.1`, its C218 is still `ghc-9.10.3`, and its annotations are unchanged except C247 (FR-003).
- [X] T006 [US1] In the same module, add two tests:
  - `s1679_a_release_absent_from_the_table_adds_nothing`: `seen` holds `ghc-binary-9.99.1`, and `bootstrap_set == 0` (FR-005).
  - `s1679_a_bootstrap_release_that_is_the_project_compiler_is_not_bootstrap`: `project` = `seen` = `ghc-binary-9.8.4` only, and nothing is added by this step (spec 1671's rule, data-model).
- [X] T007 [US1] Add an end-to-end test `s1679_the_bootstrap_set_is_build_only_in_all_formats` to `waybill-cli/tests/bootstrap_boot_scope.rs`, reusing that file's stub and its fixture `fixtures/nix_closure_boot_versions/`, whose closure holds both `ghc-9.10.3` and `ghc-binary-9.8.4` (checked at analysis). Scan with `--nix-closure`, then assert:
  - for a library of the bootstrap release that the fixture held no component for (`Cabal@3.10.3.0`), CycloneDX `scope: excluded` and C203 `bootstrap-compiler`;
  - in SPDX 2.3, a `BUILD_TOOL_OF` from it plus an incoming `BUILD_DEPENDENCY_OF`;
  - in SPDX 3, a `usesTool` relationship with `scope: build`;
  - `waybill sbom parity-check` passes;
  - FR-004: every CycloneDX `dependencies` entry whose `dependsOn` names an added component (a component with C218 `ghc-binary-9.8.4` that was absent before T008) belongs to a component that is itself `scope: excluded`. Collect the added set by diffing against the CONTROL run's component list;
  - CONTROL: run the test once before T008. It must fail on the missing `Cabal@3.10.3.0`. Record that failure in `measurements/affected-tests.md`.

### Implementation for User Story 1

- [X] T008 [US1] Implement `fn add_bootstrap_sets(table, versions, cc, components) -> usize` in `waybill-cli/src/resolve/boot_library_edges.rs` (contract `contracts/bootstrap-set.md`, research R5):
  1. Take each `r` in `cc.seen` with `r.bootstrap && Some(&r.label) != cc.project.as_ref().map(|p| &p.label)`.
  2. Take each `name` in `table.libraries(&r.version)`.
  3. Take `version = versions(&r.version, name)`, skipping on `None`.
  4. Build the component with `closure_identity::compiler_supplied_component(name, Some((r, &version)))`.
  5. Skip it if `held` already contains its purl; otherwise push it and count it.

  Set no `scope_evidence` and no `artifact_presence`. Call it in `apply_with` after `add_whole_set`, storing the result in `summary.bootstrap_set`. Update the module doc comment (`//!`) with a spec 1679 paragraph, and keep the existing "never synthesises" history accurate. Verify that T004–T007 now pass.
- [X] T009 [US1] Mutation tests (record each in `specs/1679-bootstrap-boot-set/measurements/mutations.md`, with the tests that fail). Before each mutation, save a copy of the file with `cp`. Afterwards restore it with `cp` and `touch`, then confirm it is byte-identical with `cmp`.
  - M1: the step adds nothing (`return 0` first). Expect T004 and T007 to fail.
  - M2: drop the `held` check. Expect T005 to fail.
  - M3: drop the bootstrap filter (all of `seen`). Expect `s1679_a_non_bootstrap_compiler_is_not_given_its_set` to fail (a non-bootstrap, non-project GHC in `seen`; added at T009, analysis U3).
  - M4: drop the `!= project` exclusion. Expect T006's second test to fail.

**Checkpoint**: US1 tests pass, and every mutation is caught.

## Phase 4: User Story 2, nothing else moves (P2)

**Goal**: only the added components and their predicted consequences change. Present components, non-closure documents and closures without a bootstrap compiler are unchanged (FR-003, FR-006, FR-007, FR-008, SC-003–SC-005).

**Independent test**: the full suite passes. Every exact-set assertion that changed is a predicted addition. The regenerated goldens match T001's predictions with 0 mismatches and 0 misses.

### Tests for User Story 2

- [X] T010 [US2] Run `cargo nextest run --workspace --no-fail-fast --color never` and list every failing test.
  - For each failure in the files recorded in T002, confirm the difference is only (a) added bootstrap-labelled components or (b) counts or C247 values that follow from them.
  - Then update that assertion to the new exact value. Never loosen it to `>=` or "contains".
  - Note each change and its explanation in `measurements/affected-tests.md`.
  - Any other difference is a defect: stop and fix it.
- [X] T011 [P] [US2] Add `s1679_without_a_bootstrap_compiler_nothing_is_added` to the unit tests in `waybill-cli/src/resolve/boot_library_edges.rs` (`seen` = project only, `bootstrap_set == 0`). Also confirm that an existing end-to-end test without `--nix-closure` on a Haskell fixture is unchanged; cite it by name in `measurements/affected-tests.md`, since this step is closure-only by its call site.
- [X] T012 [US2] Create invariant I16 in `waybill-cli/tests/corpus_harness_195/invariants/checks/bootstrap_boot_set.rs` (contract `contracts/invariant-i16.md`), modelled on `checks/whole_boot_set.rs`:
  - Kinds: `bootstrap-boot-set-incomplete` and `bootstrap-boot-set-runtime`.
  - Read the two TSV tables as files.
  - Find the bootstrap compilers from C219 `compilers` keys with the prefix `ghc-binary-`, excluding C219 `project`, on documents whose C219 has no `source`.
  - Use the existing `cdx_carries_non_runtime_marker` helper and the SPDX helpers.

  Register it in `checks/mod.rs` and in `REGISTRY` in `waybill-cli/tests/corpus_harness_195/invariants/mod.rs` as `I16`. Add unit tests in the checker file:
  - a document missing one library fires `incomplete`;
  - a bootstrap-labelled component without `excluded` fires `runtime`;
  - a complete, marked document passes.
- [X] T013 [P] [US2] Document I16 in `docs/reference/sbom-invariants.md` after I15. Use I14's sections ("Catches", "Identified", "Why it matters" citing research R1/R4, "Per format", "Boundary with I12 and I14", "When it fires" naming `add_bootstrap_sets` and `bootstrap_boot_scope::apply`). Update the catalog count or list if the file has one.

### Corpus for User Story 2

- [X] T014 [US2] Push the branch, then dispatch `gh workflow run public-corpus.yml -f branch=1679-bootstrap-boot-set -f regen_goldens=true`.
  - Confirm the log's `scanned commit:` equals the branch head (`github.sha` is main's on a dispatch).
  - Download `corpus-goldens-regen` into the scratchpad. Confirm its file set equals the repo's.
  - Copy all files in with plain `cp`.
  - Write `measurements/golden_diff.py` (`python3 -I -B`, stdlib). Use it to compare the regenerated against the committed goldens per component purl and per document property, against `predictions.md`. Save its output as `measurements/golden-diff.txt`.
  - Require: exactly the 15 closure files change; 0 mismatches; 0 misses; every non-closure golden is byte-identical.
  - Commit the goldens with the run ID in the message.
  - **Outcome:** the component-level predictions all held. The diff reported 6 mismatches and 1 miss, in two classes the predictor did not model: CPE coverage counting, and spec 1537's root fallback on shellcheck. Each is verified in `measurements/after.md`. SC-004's "0 mismatches" is therefore not met as written, and that is recorded there rather than hidden by editing the predictions.
- [X] T015 [US2] From the regenerated goldens, verify SC-002: a bootstrap `Cabal` component exists on all five closure goldens with `scope: excluded` in CycloneDX, and is build-marked in both SPDX files. Also verify SC-005: the I12, I13 and I16 cells pass in the corpus run's summary, and the count of orphans without a reason does not rise per golden versus main. Also verify FR-004 on all five goldens: every `dependencies` entry whose `dependsOn` names an added purl (from `predictions.md`) belongs to a component with `scope: excluded`, with 0 exceptions. Record all three in `measurements/after.md`.

**Checkpoint**: US2 complete. Goldens match the predictions, and every invariant passes.

## Phase 5: Polish & cross-cutting

- [X] T016 [P] Update `docs/reference/sbom-format-mapping.md`. In C203's row, the `bootstrap-compiler` value now covers the bootstrap compiler's whole boot set, not only present members (spec 1679). In C218's row, mention that boot libraries of a bootstrap compiler are added for its whole set under `--nix-closure`. No other row changes, and no new row is needed (plan, Principle V).
- [X] T017 [P] Add a `### Fixed` entry to `CHANGELOG.md` (#1759, spec 1679): the measured numbers (56 components; every bootstrap `Cabal`), the build-only marking, the shared-purl rule (53 left as runtime), the I16 invariant, and zero new dependencies. Add a `1679-bootstrap-boot-set:` entry at the top of `CLAUDE.md`'s Recent Changes, written by hand (the agent-context script truncates that section).
- [X] T018 Run the full gate:

  ```sh
  ./scripts/gate.sh \
    --expect '>>> all pre-PR checks passed\.' \
    --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
    prepr -- ./scripts/pre-pr.sh
  ```

  Read `GATE_EXIT`, the nextest Summary line and the doctest `test result:` lines from `target/gate/prepr.log`. Confirm every `s1679_*` test and the I16 unit tests ran, by name.
- [X] T019 Close-out. Re-read every task above and verify its claim against the repository: the file exists, the test runs and fails under its mutation, and the numbers match the measurement files. Mark tasks `[X]` only after that check. Run the private-identifier grep over the diff against main and over the PR body. Then open the PR with `Refs #1759`, the attribution line, no tool comparisons, no @-mentions, and an `Assisted-by: Claude:claude-opus-5-5` trailer on commits.

## Dependencies

- **T001 and T002** before any code.
- **T003** before T004–T008.
- **US1 tests T004–T007** are written and fail, then **T008**, then **T009**.
- **US2:**
  - T010 depends on T008.
  - T011 can run alongside T012/T013.
  - T012 before T014.
  - T014 depends on T010 and T012.
  - T015 after T014.
- **Polish:** T016 and T017 can run in parallel any time after T008. T018 after all code and docs. T019 last.

## Parallel opportunities

- T002 alongside T001, as separate files.
- T011 and T013 alongside T012, as separate files.
- T016 and T017 together.

## Implementation strategy

- **MVP**: US1 (T003–T009). A closure document carries the bootstrap compiler's whole set, build-only.
- **Then**: US2 makes the change provably contained (existing tests reconciled with explanations, I16, golden predictions), then the polish tasks.
- **One gate, one PR**: T018 and T019.
