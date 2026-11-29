# Tasks: Scope for GHC boot libraries in closure documents (spec 1671)

**Input**: plan.md, spec.md, research.md, data-model.md, contracts/c203-bootstrap-compiler.md
**Tests**: requested by the spec (positive control, negative controls, mutation test).

## Phase 1: Setup

- [X] T001 Verify research R1/R3 still hold on the branch base: re-run `measurements/boot-scope.jq` over the five `waybill-cli/tests/fixtures/public_corpus/nix-closure-*/cdx.json` and diff against `specs/1671-boot-library-scope-closure/measurements/boot-scope-2026-11-29.txt`

- [X] T001a Extend `specs/1671-boot-library-scope-closure/measurements/` with `boot-scope-spdx.jq`, reading emitted documents only: for each C218 component, the relationship types of its incoming SPDX 2.3 edges, the scope of its incoming SPDX 3 `LifecycleScopedRelationship` edges, and its runtime-closure membership as recorded in the document (spec 1423's marker). Run it over the five `nix-closure-*` goldens and over the stub-nix fixture output from T005's setup; commit the dated output and add it to `research.md` as R1b. Must finish before T005's assertions are written

## Phase 2: Foundational

- [X] T002 Add `ScopeEvidence::BootstrapCompiler` (wire value `bootstrap-compiler`) to the exhaustive `as_str` and any exhaustive match in `waybill-common/src/resolution.rs`; fix every non-exhaustive-match compile error the variant surfaces (`cargo build --workspace --all-targets`)
- [X] T003 Read the C203 emission path in the CycloneDX, SPDX 2.3 and SPDX 3 emitters (`waybill-cli/src/generate/`) and record whether C203 is emitted only for components with a C182 closure role; if so, widen the gate to `scope_evidence.is_some()` (plan step 3). Record the finding in `specs/1671-boot-library-scope-closure/research.md` as R6
- [X] T004 Confirm C203's parity extractors in `waybill-cli/src/parity/extractors/` read the value generically (no value allowlist); if they allowlist, add `bootstrap-compiler`

## Phase 3: User Story 1 — Bootstrap boot libraries are not read as runtime (P1) 🎯 MVP

**Independent test**: a stub-nix closure fixture with a project and a bootstrap GHC; every `ghc-binary-*` boot library is CycloneDX `excluded`, SPDX 2.3 `BUILD_TOOL_OF` to the root and incoming `BUILD_DEPENDENCY_OF`, SPDX 3 `usesTool` and incoming edges with `scope: build`, C203 `bootstrap-compiler`, and `assert_parity` passes.

- [X] T005 [US1] Write failing fixture test `waybill-cli/tests/bootstrap_boot_scope.rs`: stub-nix closure (reuse the existing stub-nix fixture helpers used by spec 1655/1670 tests) with compilers `ghc-9.10.3` and `ghc-binary-9.8.4`; assert the three-format carriers and C203 for bootstrap libraries, including one reached by a runtime component's edge (US1 scenario 2); fixture package names `waybill-fixture-*`
- [X] T006 [US1] Implement `waybill-cli/src/resolve/bootstrap_boot_scope.rs::apply(&mut [ResolvedComponent], Option<&ClosureCompilers>) -> usize`: for components whose C218 label equals a `GhcRelease.label` in `ClosureCompilers.seen` with `bootstrap == true` and `artifact_presence.is_none()`, set `NotInArtifact` and `scope_evidence = Some(BootstrapCompiler)`; unit tests for bootstrap / project / already-set / no-compilers cases (`#[cfg_attr(test, allow(clippy::unwrap_used))]`)
- [X] T007 [US1] Register the module in `waybill-cli/src/resolve/mod.rs`
- [X] T008 [US1] Call `bootstrap_boot_scope::apply` in `waybill-cli/src/cli/scan_cmd.rs` immediately after `boot_library_edges::apply`, under the same `nix_closure` `Some(Ok(_))` guard, with one INFO line giving the count
- [X] T009 [US1] Add the `bootstrap-compiler` value and its meaning to the C203 row in `docs/reference/sbom-format-mapping.md`
- [X] T010 [US1] Mutation test: make `apply` return early (copy the file aside first; revert with `copyfile` + `utime`, never `git checkout`), rebuild, confirm T005 and T006 tests fail, revert, rebuild, confirm green (SC-006)

## Phase 4: User Story 2 — Project boot libraries keep their exemption (P2)

**Independent test**: in the T005 fixture, every `ghc-9.10.3` boot library has no scope, no C203, and corpus invariant I9 passes.

- [X] T011 [US2] Extend `waybill-cli/tests/bootstrap_boot_scope.rs` to assert project-compiler boot libraries are unscoped with no C203 in all three formats (SC-002)
- [X] T012 [US2] Narrow I9 in `waybill-cli/tests/corpus_harness_195/invariants/checks/compiler_supplied_scope.rs` to C218 labels not starting `ghc-binary-` (research R5); update its doc comment with the reason
- [X] T013 [US2] Map `bootstrap-compiler` in I10's `decided()` (`waybill-cli/tests/corpus_harness_195/invariants/checks/closure_role_scope.rs`) to a decided-not-in-artifact state that must carry the mark
- [X] T014 [US2] Add invariant `waybill-cli/tests/corpus_harness_195/invariants/checks/bootstrap_boot_scope.rs`: every C218 `ghc-binary-*` component is non-runtime in each format; register it as I12 in the invariant registry with a catalog row in `docs/reference/sbom-invariants.md`. *Done: no `invariant-must-pass.toml` exists in this tree, so an undeclared failure is what gates it; the five closure cells are declared in `invariant-declarations.toml` (issue 1708) until T019 regenerates the goldens, and T019 deletes them. One kind, `bootstrap-boot-library-read-as-runtime`, because a cell carries one declaration with one pinned kind; the example names the failing formats. Self-tests in `corpus_harness_self_tests/invariants/checks/bootstrap_boot_scope/tests.rs`. On the current goldens it fails on 13/17/14/17/13 = 74 libraries, matching R1.*; unit-test it against a passing and a failing synthetic document

## Phase 5: User Story 3 — Nothing else moves (P1)

**Independent test**: negative controls byte-identical; no purl/version/C218/C219/edge changes.

- [X] T015 [P] [US3] Negative controls in `waybill-cli/tests/bootstrap_boot_scope.rs`: a non-closure Haskell scan and a closure with no GHC produce no C203 `bootstrap-compiler` and no `excluded` boot library; compare against the existing goldens those tests use where one exists (FR-010)
- [X] T016 [US3] Assert in the T005 test that the dependency edge set (types aside) is identical across the three formats and includes edges into bootstrap libraries (FR-009); boot library PURLs and versions stay pinned by `boot_library_edges.rs::added_purls_match_the_measurement` (SC-004). *A run with the pass disabled is not reachable from the CLI; T019's golden diff is the before/after check.*

## Phase 6: Polish

- [ ] T017 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`
- [ ] T018 Open the PR (Refs #1708, #1696, #1751), then regenerate goldens through the `public-corpus.yml` dispatch on the branch; exclude the #1738 element in `hpack-hs-temporal-sdk/spdx-3.json`
- [ ] T019 Delete the 5 I12 declarations from `invariant-declarations.toml`, then verify golden churn with a normalized, sorted diff: only the five `nix-closure-*` targets change, and every changed line is a bootstrap boot library's scope, SPDX edge typing or C203 (expect 74 components; SC-001, SC-005); re-run `boot-scope.jq` and confirm every `ghc-binary-*` row reads `excluded`, every project row `-`
- [ ] T020 Add the 1671 Recent Changes entry to `CLAUDE.md` by hand; tick every task only after verifying its claim

## Dependencies

- T002 blocks everything after it. T003/T004 block T005's assertions on C203.
- US1 (T005–T010) before US2's invariants (T012–T014), since I9 would fail without the narrowing only once goldens change; T011 can follow T006.
- US3 (T015, T016) after T008.
- Polish after all stories.

## Parallel opportunities

- T003 and T004 (different modules, read-mostly).
- T012, T013, T014 (separate invariant files).
- T015 alongside T011.

## Implementation strategy

MVP is US1 (T001–T010): the pass, its call site, and the fixture test. US2 and US3 are required before the PR because I9 would fail on the regenerated goldens without the narrowing.
