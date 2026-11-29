# Tasks: GHC compiler identity reaches the compiler's advisories

**Input**: `/specs/1670-ghc-compiler-identity/` (plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md)

**Outcome fixed by research R3**: no consumable identity exists, so the work is FR-010's
fallback, C249 `waybill:compiler-advisory-identity` (contract in
`contracts/c249-compiler-advisory-identity.md`). User Story 1 is delivered as a recorded
"not met" with its measured reason, not as code.

**Tests**: requested by the spec (positive and negative controls, parity, mutation).

## Phase 1: Setup

- [X] T001 Re-run `specs/1670-ghc-compiler-identity/measurements/probe.sh` and confirm its output matches `measurements/probe-2026-11-28.txt` row for row (dates aside). Check that `control-base` reaches HSEC-2023-0007, so the harness is live. If any GHC row now returns advisories from a purl, CPE or property, stop: research R3's decision no longer holds and the spec must be revisited before T003

## Phase 2: Foundational

- [X] T002 Add catalog row C249 to `docs/reference/sbom-format-mapping.md` after C248, using the contract text from `contracts/c249-compiler-advisory-identity.md`: document-scope JSON object string with sorted keys, the fields `compilers`, `ecosystem`, `reason` (`no-purl-type`) and `schema` (1), its applicability rule (closure tier ran and `ClosureCompilers.seen` is non-empty), and `SymmetricEqual` parity
- [X] T003 In `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/closure_compilers.rs` add `pub(crate) const ANN_COMPILER_ADVISORY_IDENTITY: &str = "waybill:compiler-advisory-identity";`, a closed enum `AdvisoryIdentityReason { NoPurlType }` serialized as `no-purl-type`, and `ClosureCompilers::advisory_identity_value(&self) -> Option<serde_json::Value>`. It returns `None` when `seen` is empty, otherwise `{"compilers": sorted seen labels, "ecosystem": "GHC", "reason": "no-purl-type", "schema": 1}`. The doc comment cites research R3. The code holds no advisory IDs or ranges
- [X] T004 Unit tests in the same file's `#[cfg(test)]` module (with `#[cfg_attr(test, allow(clippy::unwrap_used))]`): empty `seen` → `None`; one `ghc-9.4.2` plus one `ghc-binary-9.2.4` → both labels, sorted, bootstrap included; and the `compilers` set equals the key set of `document_value` (C219) for the same `ClosureCompilers`

- [X] T004a Before T006, capture a baseline from main's emitter: run the 9.4.2 stub-nix fixture scan (T005's helper) and write `waybill-cli/tests/fixtures/compiler_advisory_identity/baseline-9.4.2.json`. It records, per format, the sorted component purls, the CPEs, and each component's sorted `waybill:*` property names and values, plus the sorted document-scope property names. Commit it in the same commit as T005

**Checkpoint**: the value exists and is unit-tested. Nothing is emitted yet. The baseline is recorded.

## Phase 3: User Story 3 - The document says the compiler's advisories are unreachable (Priority: P2, the delivered story)

**Goal**: every closure document that names a GHC states C249 in all three formats.

**Independent Test**: a stub-nix closure scan with GHC 9.4.2 and bootstrap `ghc-binary-9.2.4` carries an identical C249 in CDX, SPDX 2.3 and SPDX 3, and `assert_parity` passes.

### Tests for User Story 3

- [X] T005 [US3] Create `waybill-cli/tests/compiler_advisory_identity.rs` using `common::nix_stub::{NixStub, Scan}` and the fixture closures that `waybill-cli/tests/nix_closure_boot_versions.rs` uses (see its `closure_966()` and `scan_with`). Swap the compiler store paths by string replacement, as `absent_closure()` does, to build the 9.4.2, 9.12.1 and 9.6.6 variants. Fixture package names stay `waybill-fixture-*`. All four releases used here (9.2.4, 9.4.2, 9.6.6, 9.12.1) are rows of `ghc_boot_libraries.tsv` (36–46 libraries each, checked 2026-11-28), so the swap keeps C219 `in-table`. Assert only on C249 and C219, never on boot-library versions or edges, which the swap legitimately changes. Tests: (a) `c249_names_every_compiler_in_all_formats`: the 9.4.2 closure's C249 has `compilers == ["ghc-9.4.2","ghc-binary-9.2.4"]`, `ecosystem == "GHC"` and `reason == "no-purl-type"`, read from CDX `metadata.properties` and from the SPDX 2.3 and SPDX 3 document annotation envelopes (reuse the `doc_row`/`envelope` helper shape), equal across the formats, plus `assert_parity`; (b) `c249_compilers_match_c219`: C249 `compilers` equals C219's `compilers` keys; (c) `each_compiler_keeps_its_own_version`: the 9.12.1 and 9.6.6 variants name exactly their own labels. Write the tests first and confirm they fail

### Implementation for User Story 3

- [X] T006 [US3] In `waybill-cli/src/cli/scan_cmd.rs`, next to `ghc_boot_libraries_json` (C219, about line 6175), build `compiler_advisory_identity_json: Option<String>` from `closure_compilers.as_ref().and_then(|cc| cc.advisory_identity_value()).map(|v| v.to_string())`, under the same applicability filter as C219. Thread it through every place C219's value is threaded to the three emitters
- [X] T007 [P] [US3] Emit C249 as a `metadata.properties` entry in `waybill-cli/src/generate/cyclonedx/metadata.rs`, next to the C219 entry (about line 507)
- [X] T008 [P] [US3] Emit C249 as a document-level annotation in `waybill-cli/src/generate/spdx/annotations.rs`, next to C219 (about line 657)
- [X] T009 [P] [US3] Emit C249 as an SpdxDocument annotation in `waybill-cli/src/generate/spdx/v3_annotations.rs`, next to C219 (about line 669)
- [X] T010 [US3] Add `c249_cdx`, `c249_spdx23` and `c249_spdx3` extractors in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3}.rs`, modelled on C219's, and register `ParityExtractor { row_id: "C249", label: "waybill:compiler-advisory-identity", …, directional: Directionality::SymmetricEqual, order_sensitive: false }` in `waybill-cli/src/parity/extractors/mod.rs`. Extend the milestone-966 extractor unit test near line 1006 to cover C249 in all three shapes
- [X] T011 [US3] Run `cargo nextest run -p waybill --test compiler_advisory_identity` and the parity catalog tests. T005's tests now pass

**Checkpoint**: US3 is complete and independently testable.

## Phase 4: User Story 2 - Existing Hackage matching is unchanged (Priority: P1)

**Goal**: no purl, CPE or component annotation moves. Non-closure documents and closure documents without a GHC are byte-identical.

**Independent Test**: negative controls in the same test file.

- [X] T012 [US2] Add to `waybill-cli/tests/compiler_advisory_identity.rs`: (a) `no_ghc_no_c249`, a stub-nix closure with no GHC store path carries no C249 in any format; (b) `component_identities_unchanged`, for the 9.4.2 closure, the per-component purls, CPEs and `waybill:*` properties equal T004a's `baseline-9.4.2.json` exactly, and the document-scope property names equal the baseline's plus exactly one, `waybill:compiler-advisory-identity`. Mutation check: deliberately add a CPE to the compiler derivation component, confirm this test fails, then revert with `copyfile` plus `utime`; (c) `non_closure_scan_has_no_c249`, a plain cabal-project scan (no `--nix-closure`) has no C249
- [X] T013 [US2] Re-run the probe's two Hackage controls (T001 output, rows `pkg:hackage/base@4.17.0.0` and `pkg:hackage/process@1.6.17.0`) and record them unchanged in `specs/1670-ghc-compiler-identity/measurements/probe-2026-11-28.txt` (append a dated "after implementation" block)

## Phase 5: User Story 1 - A scanner reaches the compiler's advisories (Priority: P1, recorded as not met)

**Goal**: the spec records, with evidence, why no identity is emitted.

- [X] T014 [US1] In `specs/1670-ghc-compiler-identity/spec.md`, add a "Status of User Story 1" note under User Story 1: not met, citing research R2 and R3 and the probe file, and naming the upstream fix (a purl type for OSV's `GHC` ecosystem) as the change that would reopen it. Mark SC-001 "not met (research R3)"

## Phase 6: Polish & Cross-Cutting

- [X] T015 Mutation test: in `closure_compilers.rs` make `advisory_identity_value` drop bootstrap labels, rebuild, and confirm `c249_names_every_compiler_in_all_formats` fails. Then make it return `None`, and confirm the T005 tests fail. Revert with `copyfile` plus `utime` (`python3 -I -B`), not `git checkout`, rebuild, and confirm green. Record both runs in `specs/1670-ghc-compiler-identity/measurements/mutation.md`
- [X] T016 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read `GATE_RESULT=pass` and the Summary line from the log. Never pipe it through `head`
- [ ] T017 After the PR is open, dispatch `public-corpus.yml` at the branch head and check the run scanned that SHA. Expected: exactly the 5 `nix-closure-*` targets × 3 formats change, each by one C249 entry. moat, shellcheck, slack-web and slacklinker list `["ghc-9.10.3","ghc-binary-9.8.4"]`; openai lists `["ghc-9.6.6","ghc-binary-9.2.4"]`. Diff with masked IDs and `LC_ALL=C sort`. SC-003: for each of the 5 targets × 3 formats, extract every component purl from main's golden and from the regenerated one, `LC_ALL=C sort -u` each, and `diff`. All 15 diffs must be empty, and the per-file `pkg:hackage/` counts must be equal (record both counts in `measurements/corpus-diff.md`). Commit only those files, excluding the #1738 `Organization "Microsoft"` element in `hpack-hs-temporal-sdk/spdx-3.json`. Any other change must be explained before commit
- [X] T018 Add a "Recent Changes" entry for 1670 to `CLAUDE.md` by hand (do not run the context script, which truncates the list). Keep the existing entries
- [ ] T019 Close-out: verify each task's claim against the tree (not only its checkbox), then write the PR body with `Refs #1707, #1696` and the attribution line

## Dependencies & Execution Order

- T001 → T003 (the decision rests on the probe)
- T002, T003 → T004 → T004a → T005 → T006 → T007/T008/T009 (parallel) → T010 → T011
- US2 (T012–T013) needs T006–T009
- US1 (T014) needs only T001
- T015–T019 last, in order

## Parallel Example: User Story 3

```text
T007 cyclonedx/metadata.rs   T008 spdx/annotations.rs   T009 spdx/v3_annotations.rs
```

## Implementation Strategy

MVP is Phases 1–3 (C249 emitted and in parity in all formats). Phase 4 proves
nothing else moved. Phase 5 documents the unmet story. One gate, one PR.
