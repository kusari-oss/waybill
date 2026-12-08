# Tasks: CycloneDX 1.7 on request

**Input**: `specs/1708-cyclonedx-1-7/` (spec, plan, research, data-model, contracts/cli.md, quickstart)
**Base commit**: `56d7a784`. Tests are requested by the spec (FR-008, SC-001 to SC-005).

**Rules for every task:**
- **Synthetic fixtures only.** No third-party document is committed, except the vendored schemas.
- **Predictions first.** Every document change is predicted in `measurements/` before the run, then marked held or failed.
- **Python** as `python3 -I -B`. Never pipe a check through `head`. Mutations are restored with `cp` and checked with `cmp`.
- **Exhaustive matches** on `CycloneDxVersion` and `edit::Format` (Principle IV).
- **The gate** runs with no `+toolchain` (#1189), through `scripts/gate.sh` with both `--expect` patterns.

## Phase 1: Setup

- [x] T001 Vendor the CycloneDX 1.7 schemas from `https://raw.githubusercontent.com/CycloneDX/specification/1.7/schema/` into `waybill-cli/tests/fixtures/schemas/`:
  - `bom-1.7.schema.json` as `cyclonedx-1.7.json`;
  - `cryptography-defs.schema.json` as is.

  Check that `jsf-0.82.schema.json` there is byte-identical to the tag's copy. Record each file's sha256 and source URL in `specs/1708-cyclonedx-1-7/measurements/schemas.md`.

## Phase 2: Foundational (blocks every story)

- [x] T002 Add `CycloneDxVersion { V1_6, V1_7 }` (default `V1_6`) to `waybill-cli/src/generate/cyclonedx/mod.rs`, with:
  - `as_str()` → `"1.6"` / `"1.7"`;
  - `clap::ValueEnum`, with `#[value(name = "1.6")]` / `#[value(name = "1.7")]`;
  - unit tests for `as_str` and parsing, including that `1.5` is refused.
- [x] T003 Thread the version into the builder:
  - `CycloneDxConfig.version` (`waybill-cli/src/generate/cyclonedx/builder.rs`), default `V1_6`, written as `"specVersion": config.version.as_str()`;
  - `ScanArtifacts.cyclonedx_version` (`waybill-cli/src/generate/mod.rs`), passed by `generate/cyclonedx/mod.rs::serialize`;
  - every existing `CycloneDxConfig { … }` and `ScanArtifacts { … }` literal set to `V1_6`.

  The existing builder test asserting `"1.6"` stays. Build, and confirm `tests/cdx_regression.rs` and `tests/spdx_regression.rs` are unchanged.
- [x] T004 Add `cdx17_validator()` and `cdx17_validation_errors()` to `waybill-cli/tests/common/cdx_schema.rs`. They use the same retriever, extended to serve the vendored `cryptography-defs.schema.json`, and keep the SPDX stub and real JSF. Keep `cdx_validator()` (1.6) unchanged.

## Phase 3: User Story 1, produce a 1.7 document (P1)

**Goal:** `--cyclonedx-version 1.7` and `WAYBILL_CYCLONEDX_VERSION=1.7` give schema-valid 1.7 documents, equal to 1.6 apart from `specVersion` (FR-001, FR-002, FR-004).
**Independent test:** `tests/cyclonedx_1_7.rs`.

- [x] T005 [US1] In `waybill-cli/src/cli/scan_cmd.rs`, add `--cyclonedx-version` (`env = "WAYBILL_CYCLONEDX_VERSION"`, `value_enum`, default `1.6`) to `ScanArgs`, and set `ScanArtifacts.cyclonedx_version` from it. Each `--split` document inherits it through `ScanArtifacts::narrow` (research R2), so `generate/split.rs` needs no change. Verify that by test, not by reading.
- [x] T006 [US1] In `waybill-cli/src/cli/generate.rs`, add the same flag to `GenerateArgs`, and set `CycloneDxConfig.version` at `cli/generate.rs:178`.
- [x] T007 [US1] Write `waybill-cli/tests/cyclonedx_1_7.rs`:
  - **The 11 format trees** of `tests/cdx_regression.rs` (apk, bazel, cargo, cmake, deb, gem, golang, maven, npm, pip, rpm, using the same fixture paths and flags), each scanned at 1.6 and at 1.7. Assert three things: `specVersion` is `"1.7"`; the 1.7 document has no `cdx17_validation_errors`; and the two documents are equal once `specVersion` and `serialNumber` (random on every scan, measured) are set aside. `metadata.timestamp` is pinned by `WAYBILL_FIXED_TIMESTAMP` and must be equal, not set aside.
  - **The environment variable** gives the same document as the flag, and the flag wins when both are set.
  - **`--split`** at 1.7: every CycloneDX document it writes is 1.7.
  - **`sbom generate`** at 1.7 from the attestation fixture `tests/c130_reemit_from_attestation.rs` uses.
  - **`--cyclonedx-version 1.5`** exits non-zero before scanning, and its message names `1.6` and `1.7`.
  - **SPDX 2.3 and SPDX 3** written by the same 1.7 run are byte-identical to a 1.6 run's (FR-005).

## Phase 4: User Story 2, nothing changes for anyone who does not ask (P1)

**Goal:** byte-identity at 1.6 and with no setting (FR-003).
**Independent test:** every committed golden is unchanged.

- [x] T008 [US2] Prediction in `specs/1708-cyclonedx-1-7/measurements/after.md`, written before running: no committed file under `waybill-cli/tests/fixtures/` changes. Run the golden suites with no update switch set (`cdx_regression`, `spdx_regression`, `spdx3_regression` and the per-spec baseline tests), confirm `git status --short -- waybill-cli/tests/fixtures` lists only T001's schema files, and record the result.

## Phase 5: User Story 3, 1.7 is accepted as input (P2)

**Goal:** every reader accepts 1.7 (FR-006, FR-007).
**Independent test:** a 1.7 document goes through each reader.

- [x] T009 [P] [US3] In `waybill-cli/src/supplement/parser.rs`, accept `"1.7"`. The refusal message lists `1.4` / `1.5` / `1.6` / `1.7`. Extend `accepts_cdx_1_4_1_5_1_6` (rename it) and its refusal test.
- [x] T010 [P] [US3] In `waybill-cli/src/edit/mod.rs`:
  - add `Format::CycloneDx17` (label `cyclonedx-1.7`);
  - `detect` maps `"1.7"` to it, and the refusal message names 1.6 and 1.7;
  - add `Format::is_cyclonedx()` and use it at `waybill-cli/src/cli/edit.rs:333`, in place of `== Format::CycloneDx16`;
  - route `CycloneDx17` to the same `cdx::Cdx` editor.

  Keep every `match` on `Format` exhaustive. Add unit tests: `detect` of 1.7, and the label.
- [x] T011 [US3] Add to `waybill-cli/tests/cyclonedx_1_7.rs`:
  - a 1.7 scan document as `--supplement-cdx` is accepted, in a scan at the default 1.6, whose output stays `"1.6"` (spec Edge Cases, mixed inputs);
  - `sbom edit` of a 1.7 document succeeds, and the output's `specVersion` is still `"1.7"` with its derivation record's `format` `"cyclonedx-1.7"`. The output also validates against 1.7;
  - `sbom edit` of a 1.6 document is unchanged (an existing edit test, rerun);
  - a 1.7 document signed with `--sign-key` (the key fixture `tests/cisa_2026_signing.rs` uses) keeps `"1.7"` and validates against 1.7, signature included;
  - binding verification of 1.7 documents (the flow in `tests/binding_verify.rs`) and trace binding (the flow in `tests/binding_trace.rs`) behave as at 1.6.

## Phase 6: Polish and cross-cutting

- [ ] T012 **In a dedicated PR** (Governance, amendment procedure step 1), on its own branch off `main`, opened before the feature PR and landed first. Amend `.specify/memory/constitution.md`:
  - Principle V's CycloneDX line names "1.6 (the default) or 1.7, on request";
  - version 4.1.0 → 4.2.0, Last Amended 2026-12-08;
  - correct the same line's "via `cyclonedx-bom` or the `sbom-rs` ecosystem": waybill writes CycloneDX JSON itself (research R2);
  - a new Sync Impact Report at the top, in the file's existing shape: rationale, changes, templates affected.

  The feature PR names the amendment PR and does not modify the constitution itself.
- [ ] T013 [P] Documentation:
  - the flag and its variable where scan flags are documented (find with `grep -rn 'sbom-version' docs`);
  - `docs/cisa-2026-coverage.md`'s mentions of 1.6;
  - a note on #1903 that 1.7 is available (BSI accepts 1.6 or later; no document change is needed for BSI).
- [ ] T014 Mutations, each restored with `cp` and checked with `cmp`. Script in `specs/1708-cyclonedx-1-7/measurements/mutate.py`, results in `measurements/mutations.md`:
  - the builder ignores the version (always `"1.6"`);
  - the flag is not passed to `ScanArtifacts`;
  - `narrow` drops the version (a split document falls back to 1.6);
  - `sbom generate` ignores the flag;
  - the supplement parser refuses 1.7;
  - `edit::detect` refuses 1.7;
  - `CycloneDx17`'s label is `cyclonedx-1.6`;
  - the 1.7 validator loses its `cryptography-defs` resolution.

  A mutation that does not compile counts as caught, with a note. Every other mutation must make a test fail.
- [ ] T015 [P] CHANGELOG entry under `[Unreleased]` (Added), and the CLAUDE.md "Recent Changes" entry written by hand.
- [ ] T016 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [ ] T017 Open the PR. Cite the probe (245 of 245 valid as 1.7, with its controls), the 11 trees, the inputs, the constitution amendment and the mutation results.
- [ ] T018 Corpus run (`gh workflow run public-corpus.yml -f branch=1708-cyclonedx-1-7 -f regen_goldens=true`). Check the `scanned commit:` line, and that every golden is byte-identical (SC-002).

## Dependencies

- T001 → T004. T002 → T003 → (US1: T005, T006 → T007). T008 after T003.
- US3 (T009, T010) depends only on T002 and T004; T011 needs T005, because it scans at 1.7.
- T012 is a separate PR: it can be opened at any point and must land before T017's PR does. T013–T015 after the stories; T016 → T017 → T018.

## Parallel examples

- T009 (`supplement/parser.rs`) and T010 (`edit/`) together.
- T013 and T015 (documents) together, after T014.

## Implementation strategy

US1 and US2 together are the MVP: 1.7 on request, nothing changed otherwise. US3 follows in the same PR, because waybill's own 1.7 output must round-trip through `sbom edit`, which today refuses it.
