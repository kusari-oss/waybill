# Tasks: googletest's test scope in the ROCm SDK: the googletest libraries rdctst ships are test payload

**Input**: `specs/1716-googletest-test-scope/` (spec, plan, research R1–R8, data-model, contracts/, quickstart, measurements/).
**Base**: `main` at `299e6e5b`. Its production code is identical to `06f98b17`, so spec 1715's after-run binary (`target/release/waybill-after-1715`) and SDK documents are this spec's base. Tests are requested by the spec (FR-007, FR-009, SC-001 to SC-006).

**Rules for every task:**
- **Fixtures:** synthetic `waybill-fixture-*` trees only.
  - **Real ELF bytes**, built from `common::installed_lib` (`elf_with_dynamic`, `elf_shared_lib_with_dynsym`) and `tests/test_runner_evidence.rs`'s constants (`GTEST_RUNNER`, `GTEST_HELP`, `GTEST_MAIN`), copied into the new test file.
  - **Every target is a component.** Test this first: a scope test on a missing component must fail.
  - **Real controls** are built only by `measurements/build-controls.sh`, never committed.
- **SDK measurement:** on the local sha256-verified copy. Only counts, names and root-relative paths are committed.
- **Predictions first:** write every count down before its run, and mark it held or failed.
- **Never build while a suite runs.** Integration tests launch `target/debug/waybill`, so a rebuild mid-run mixes binaries and voids the run. Copy each release binary to a named file before using it.
- **Python:** run as `python3 -I -B`. Never pipe a check through `head`. Restore mutations with `cp`, and check with `cmp`.
- **Code:** an exhaustive match on `TestRule`. No new `unwrap` outside `#[cfg(test)]`. No new dependency.
- **Before each commit:** check that `git ls-files --others --ignored --exclude-standard waybill-cli/tests specs/1716-googletest-test-scope` lists nothing new.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run.

## Phase 1: Setup

- [ ] T001 Write `specs/1716-googletest-test-scope/measurements/base.md` from spec 1715's after-run documents. Confirm first that `git diff --stat 06f98b17 HEAD -- waybill-cli/src waybill-common` is empty. Record:
  - sizes per format;
  - C226;
  - googletest's nested copies (446), their containers by scope, and its SPDX 2.3 package count (1);
  - the pair's paths, parent, incoming edges and orphan reason (research R2).
- [ ] T002 Write `specs/1716-googletest-test-scope/measurements/controls.md`. Rebuild the controls with `sh measurements/build-controls.sh <scratch>` and scan each with `waybill-after-1715`. Record per control:
  - C226 `runner-evidence`;
  - for each runner-carrying library: its parent (owner) and whether a test-scoped component shares its directory.

  Expected: googletest's own install has 5 libraries, all owned and none beside a test; Fedora, Debian and Homebrew have none.
- [ ] T003 Create `waybill-cli/tests/framework_library_scope.rs`:
  - a three-format harness copied from `tests/test_payload_scope.rs`, with `common::parity::assert_parity` and `RUST_LOG=waybill::test_scope::framework_library=debug`;
  - baselines in `waybill-cli/tests/fixtures/framework_library_scope/`;
  - `WAYBILL_UPDATE_FRAMEWORK_LIBRARY_SCOPE` to regenerate.
- [ ] T004 Add these trees to `waybill-cli/tests/framework_library_scope.rs`. Each is recognised as installed (a `.pc` file and its library), as in spec 1715's trees.
  - **`rdctst_shape`:**
    - `share/waybill-fixture-r/fixture_tests/` holds a test program (googletest's help string: `test-runner`).
    - Beside it, a library `libwaybill-fixture-gt.so.1.0` defines `GTEST_RUNNER`, with a link `libwaybill-fixture-gt.so`.
    - Beside it too, `libwaybill-fixture-gt_main.so.1.0` holds `GTEST_MAIN`.
    - Both libraries and a second test program at `bin/waybill-fixture-x-test` carry the compiled-source path `/b/waybill-fixture-proj/_deps/waybill-fixture-gtest-src/src/gtest-all.cc`, so each nests the bundled tree `waybill-fixture-gtest`.
  - **`runtime_link`:** as `rdctst_shape`, plus `bin/waybill-fixture-app`, a runtime program that links `libwaybill-fixture-gt.so.1.0` (`DT_NEEDED`, and a `RUNPATH` that resolves it).
  - **`runtime_name`:** as `rdctst_shape`, plus a runtime program in the same directory whose `.rodata` names `libwaybill-fixture-gt.so.1.0` as a whole string.
  - **`owned`:** as `rdctst_shape`, plus two `.pc` files, each with a `Version:`:
    - `lib/pkgconfig/waybill-fixture-gt.pc`: `Libs: -L${pcfiledir}/../../share/waybill-fixture-r/fixture_tests -lwaybill-fixture-gt`;
    - `lib/pkgconfig/waybill-fixture-gt_main.pc`: the same directory, `-lwaybill-fixture-gt_main`.

    One file per library, because spec 1714 attributes nothing when one `Libs:` line names two in-tree libraries. Spec 1714 then contains each library in its own record.
  - **`not_beside`:** spec 1706's products shape. The runner-carrying libraries are in `lib/`, and the test program in `bin/`.
  - **`copies`:** the same library bytes beside the test program and in `lib/`, one component with two paths. One path has no test neighbour.
  - **`no_inputs`:** a recognised tree with a test program and no runner-carrying library. Its C226 must stay byte-identical.
- [ ] T005 Save every tree's baselines **before any production change**, at the branch head (production equal to `299e6e5b`). Regenerate twice and confirm they are identical. Copy them outside the repository. Then check the positive control on the base baselines: every target library and bundled-tree copy is present as a component in each format.

## Phase 2: Foundational

- [ ] T006 Write `specs/1716-googletest-test-scope/measurements/predictions.md` before any rule exists:
  - **SC-001:** the pair, 2 components `test-framework-library`, with each signal's value.
  - **SC-002:** googletest, 446 copies `inherited`, 1 SPDX package; abseil-cpp, fmt and ptl unchanged.
  - **SC-003:** each control's decisions from T002: the 5 libraries `owned` (none `scoped`); the others none.
  - **Each T004 tree:**
    - `rdctst_shape`: 2 libraries scoped, 3 bundled copies inherited;
    - `runtime_link`: the runner library held by `waybill-fixture-app`, so the bundled tree stays unscoped. What happens to `gt_main` follows from the rule: still scoped, and the bundled tree stays unscoped because one container is runtime;
    - `runtime_name`: held by name;
    - `owned`: both libraries contained in their records, so neither is a candidate, and the bundled tree stays unscoped;
    - `not_beside`, `copies` and `no_inputs`: unchanged.
  - **SC-004:** committed baselines outside this spec, 0. Corpus 0.
  - **SC-006:** CycloneDX about +110 KB (+0.55%), SPDX 2.3 and SPDX 3 about +2 KB and +3 KB, time within noise (R8).

## Phase 3: User Story 1, a test framework's library shipped for its tests is test payload (P1) 🎯 MVP

**Goal**: SC-001 and SC-003: the pair is Test; every control scopes nothing.
**Independent test**: the `rdctst_shape`, `runtime_link`, `runtime_name`, `owned`, `not_beside`, `copies` and `no_inputs` trees, against `contracts/framework-library-rule.md`.

- [ ] T007 [US1] In `waybill-cli/src/scan_fs/test_scope.rs`:
  - add `TestRule::TestFrameworkLibrary` (`c62()` `test-framework-library`, `scope()` Test);
  - add it to `TestRule::NAMING`, so it is listed in C226 only when non-zero;
  - add it to `scoped_by_this_feature`.

  Unit test: a component scoped by it is `scoped_by_this_feature`.
- [ ] T008 [US1] In `waybill-cli/src/scan_fs/test_scope.rs`, add `framework_library_step(components, index, scoped, kept_runtime)`, called in `apply` after step 2 (`named-by-test`) and before step 3 (examples). It follows `contracts/framework-library-rule.md`:
  - **Candidates:** a binary file component carrying `binary::test_runner::EVIDENCE_KEY`, with `binary_role != Application`, no scope, `index.is_target`, `parent_purl` `None`, and a test-scoped program (`binary_role == Application`, scope Test) in every path's directory.
  - **Holds:** `index.hold_fixpoint`. Held candidates go to `kept_runtime`.
  - **Result:** the others get Test and C62 `test-framework-library`.
  - **Events:** one DEBUG event per unscoped library carrying runner evidence, under target `waybill::test_scope::framework_library`, with `{path, framework, beside_test, owner, held_by, decision}`.

  Unit tests:
  - a candidate is scoped;
  - a library with no test-scoped program beside it is not (`not-beside`), including one whose only Test-scoped neighbour is a data file or another library;
  - an owned library is not (`owned`);
  - an OS-owned one is not;
  - a program is never a candidate;
  - a library with no runner evidence is never one;
  - a runtime link holds it, and a runtime name holds it;
  - copies sharing a PURL go together;
  - an already-scoped library keeps its derivation;
  - output order is deterministic.
- [ ] T009 [US1] Assertions in `waybill-cli/tests/framework_library_scope.rs` for US1's scenarios 1–5:
  - **Positive control:** each target is a component first.
  - **CycloneDX:** `scope: excluded`, C62 `test-framework-library`.
  - **SPDX 2.3:** `TEST_DEPENDENCY_OF` to the root.
  - **SPDX 3:** a `LifecycleScopedRelationship` with `test`, and purpose `test` with `library` kept.
  - **C226:** `scoped.test-framework-library`, `kept-runtime` for the held trees, and `runner-evidence` unchanged.
  - **`no_inputs`:** byte-identical to its base baseline.
- [ ] T010 [US1] Copy spec 1715's `measurements/check_scope_diff.py` to `specs/1716-googletest-test-scope/measurements/check_scope_diff.py`. Make the new values `test-framework-library` and `inherited` (`inherited` counts only where it is new). Run the full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing building alongside it, and list every failing suite against T006. Regenerate only this spec's baselines, check them with the script, and include a positive control: a planted unrelated change must be caught.
- [ ] T011 [P] [US1] In `docs/reference/sbom-format-mapping.md`:
  - the C62 row gains `test-framework-library`;
  - the C226 row notes it in `scoped`;
  - A13 names it among the values with SPDX 3 purpose `test`.

## Phase 4: User Story 2, googletest's nested copies take test scope (P2)

**Goal**: SC-002: 446 googletest copies inherit Test on the SDK, with no change to spec 1705's rule.
**Independent test**: the bundled tree's copies in `rdctst_shape` (inherited) and `runtime_link` (unscoped).

- [ ] T012 [US2] Assertions in `waybill-cli/tests/framework_library_scope.rs`:
  - in `rdctst_shape`, every copy of `waybill-fixture-gtest` has scope Test and C62 `inherited` in all three formats (SPDX: one package);
  - in `runtime_link`, no copy changes.

  No production change is expected. If one is needed, stop and record why: the plan says spec 1705's rule is enough.

## Phase 5: Polish & cross-cutting

- [ ] T013 Corpus regeneration, early: push, then `gh workflow run public-corpus.yml -f branch=1716-googletest-test-scope -f regen_goldens=true`.
  - **Prediction:** 0.
  - **Check:** the log's `scanned commit:` is the branch head's production code, and every target regenerated.
  - **Record:** in the PR description, not a commit.
- [ ] T014 SDK after-run with the new binary copied to `target/release/waybill-after-1716`, with `NO_COLOR=1 RUST_LOG=info,waybill::test_scope::framework_library=debug`. Record in `measurements/sdk-after.md`:
  - the events' candidates and decisions;
  - SC-001 and SC-002, held or failed;
  - `check_scope_diff.py` against the base: every change is the pair or a googletest copy;
  - sizes.
- [ ] T015 Controls after-run: scan T002's four trees with `waybill-after-1716`.
  - **Expected:** each document identical to its base scan, masked (no rule applied). The events list googletest's own install's 5 libraries as `owned`.
  - **Record:** in `measurements/controls.md`.
- [ ] T016 Schema validation of T014's documents and this spec's baselines: CycloneDX 1.6 and 1.7, SPDX 2.3, `spdx3-validate` 0.0.5. One positive control each.
- [ ] T017 Timing: base and branch on the SDK, 3 alternating rounds. Record min, median and max of wall, user and sys in `sdk-after.md`.
- [ ] T018 Mutations in `measurements/mutate.py`, after spec 1715's script, which judges by nextest's failed count. Each must be killed by a named test:
  - (a) the beside check removed;
  - (b) the owner check removed;
  - (c) `is_target` removed;
  - (d) programs allowed;
  - (e) the runner-evidence check removed;
  - (f) `hold_fixpoint` skipped;
  - (g) Development instead of Test;
  - (h) the C226 key always emitted;
  - (i) the rule left out of `scoped_by_this_feature`.

  Results go in `measurements/mutations.md`.
- [ ] T019 Write the `CHANGELOG.md` `[Unreleased]` entry and the hand-written `CLAUDE.md` "Recent Changes" entry, with SDK figures. Do not run `update-agent-context.sh`. Re-read `spec.md` for statements the run made false, and amend each with a note.
- [ ] T020 Run the gate (`scripts/gate.sh` with both `--expect` patterns, as in CLAUDE.md). Show the `Summary` and doctest lines.
- [ ] T021 Open the PR (`Refs #1893`, `Refs #1896`) with predictions against results, the SC-003 amendment and the corpus result. It ends with the attribution line. After the user lands it: sync `main`, delete the branch, and comment on #1893 and #1896.

## Dependencies

- **Setup:** T001 and T002 are independent. T003 → T004 → T005; T005 must precede T007.
- **T006** needs T001, T002 and T005.
- **US1:** T007 → T008 → T009 → T010. T011 is parallel with T009.
- **US2:** T012 needs T008. It can be written beside T009, in the same file, one after the other.
- **Polish:** T013 after T010. T014–T018 after T012. Then T019 → T020 → T021.

## Parallel examples

- T001 and T002 (measurement documents).
- T011 (docs) beside T009 (assertions).

## Implementation strategy

- **MVP:** US1. It scopes the pair, and US2 follows from it with no code.
- **Hard stops:**
  - T005: a target is missing from the base baselines, which would make a fixture test nothing.
  - T012: googletest's copies do not inherit without a production change.
