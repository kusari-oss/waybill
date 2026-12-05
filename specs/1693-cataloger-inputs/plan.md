# Implementation Plan: A cataloger can read what an earlier cataloger produced, and git_submodule, cmake, pip and installed_lib run through the interface

**Branch**: `1693-cataloger-inputs` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1693-cataloger-inputs/spec.md`

## Summary

A cataloger declares its inputs as (producer cataloger, fact) pairs. Before the walk, a check rejects a cataloger whose producer is not listed or is listed at or after it; a rejected cataloger is not registered and is recorded as `registration-failed`. At finalize, the dispatcher gives each cataloger a context that holds exactly its declared inputs, each in one of three states: present, not produced, or unavailable (the producer was lost, or itself ran without an input). An unavailable input adds a C255 entry with reason `input-unavailable` and an `input` field, and a new graph-completeness reason code that makes the consumer's ecosystems `unknown`. Values travel on spec 1690's fact channel; a fact may now be declared internal (never serialised), which is what the submodule directories, the install records and cmake's fetch accounting are. The four readers implement `Cataloger`, are appended to the built-in list in the order they finalize today, and are pinned at the output positions they have today.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: specs 1689/1690/1692's `scan_fs/catalog`, `generate/graph_completeness`, `serde_json`, `tracing`. **Zero new Cargo dependencies** (FR-015).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `scan_fs/catalog`, `read_all_with` tests, integration tests on the binary), parity extractors, the format and corpus goldens, baselines saved at the base commit, mutation tests.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI (single workspace; change confined to `waybill-cli`).
**Performance Goals**: none new. An internal fact is never serialised, so the install records and fetch accounting cost what they cost today.
**Constraints**: every document and warning byte-identical (SC-001, SC-002); no flag, variable or existing log line changes (FR-014).
**Scale/Scope**: 4 readers migrated (24 on the trait, 7 left by hand); 5 new facts (3 internal); 1 new reason, 1 new reason code, 1 optional field on C255. `SharedPilotOutput` 18 → 10 fields.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. A cataloger that cannot get an input it declared is never silently run as if it had it. |
| IV. Type-driven correctness | Pass. An input is read through its typed declaration; the three input states are an enum the consumer must match; `Reason` and `ReasonCode` stay exhaustively matched. |
| V. Specification compliance | Pass. The completeness claim is carried by the native constructs spec 1677 already drives; the row carries only which cataloger and which input. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Fixtures are written by the tests with `waybill-fixture-*` names; no network. The submodule fixture is a local `git init`, as spec 1530's tests do. |
| VIII, IX. Completeness, accuracy | Pass. No component is added or removed. |
| X. Transparency | Pass. A consumer that ran without an input is recorded and its claim withdrawn. An internal fact holds absolute host paths and by construction cannot reach a document (R3). |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check:** unchanged. Two spec edits came out of the design and are recorded in the spec's Clarifications (R1, R5): a duplicate producer cannot be expressed, so its requirement is removed; and a consumer that ran without an input gets its own reason code rather than `cataloger-failed`, because it did not fail.

## Project Structure

### Documentation (this feature)

```text
specs/1693-cataloger-inputs/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/inputs.md
├── checklists/requirements.md
├── measurements/          # consumers.md, baseline.md, absent-input.md, mutations.md, mutate.py
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── catalog/
│   ├── mod.rs            # Cataloger::inputs(); CatalogContext.inputs; Reason::InputUnavailable
│   ├── inputs.rs         # NEW: InputDecl, Inputs, Input<T>, admit() (the pre-walk check)
│   ├── facts.rs          # FactDecl.to_json becomes Option (None = internal); 5 ids in DECLARED_FACTS
│   ├── dispatch.rs       # finalize_all builds each cataloger's Inputs, tracks degraded catalogers
│   ├── failures.rs       # CatalogFailure.input; wire and sort key; input_unavailable_of()
│   ├── builtin.rs        # + pip, git_submodule, installed_lib, cmake (appended, in that order)
│   └── testing.rs        # Synthetic::{producing, reading}
├── package_db/
│   ├── mod.rs            # admit() before build_pilot_registry; 4 pinned ids; 8 fields removed;
│   │                     # read_all takes entries and facts at the places it reads the fields today
│   ├── pip/mod.rs        # PipCataloger
│   ├── git_submodule/mod.rs   # GitSubmoduleCataloger; COVERAGE, DIRS (internal)
│   ├── installed_lib/mod.rs   # InstalledLibCataloger; RECORDS (internal)
│   ├── cmake.rs          # CmakeCataloger; inputs = [(GIT_SUBMODULE, DIRS)]; FETCHES (internal)
│   └── cmake_download.rs # DECLARED_DOWNLOADS
waybill-cli/src/generate/graph_completeness/
│   ├── reason_codes.rs   # ReasonCode::CatalogerInputUnavailable
│   └── mod.rs            # apply_cataloger_failures adds it
waybill-cli/src/generate/cyclonedx/compositions.rs   # the new code lowers ecosystems and root as CatalogerFailed does
waybill-cli/tests/
├── cataloger_inputs.rs          # NEW: baselines, three-scan identity
├── cataloger_reachability.rs    # 24; every built-in's inputs name an earlier built-in
└── fixtures/cataloger_inputs/   # NEW: baselines saved at the base commit
docs/reference/sbom-format-mapping.md   # C255 (`input`, `input-unavailable`), C105 (17 codes)
docs/architecture/scanning.md, CHANGELOG.md, CLAUDE.md (one line, by hand)
```

**Structure Decision**: the input mechanism is one new file in `scan_fs/catalog`; everything else is an edit to a file specs 1689–1692 already own.

## Phases

1. **Measure** (FR-001 to FR-003, SC-000): consumers with file:line; baselines at the base commit; behaviour with the input absent and with `git` failing. Committed before any production change.
2. **Mechanism**: `inputs.rs`, internal facts, the dispatcher, the record, the reason code, with synthetic catalogers only. No reader moves. Gate: every baseline byte-identical.
3. **Readers**, one commit each, in dependency order: pip, installed_lib, git_submodule, cmake. Gate after each: baselines byte-identical.
4. **Document surface**: C255/C105 docs, parity for the new field, the three-format tests for `input-unavailable`.
5. **Verify**: mutations, the full gate, the corpus run on the branch.

## Risks

| Risk | Mitigation |
|---|---|
| Finalize order changes the order of warnings | The four are appended to the built-in list in today's finalize order (R6); the baselines compare warnings. |
| `cmake::finalize` reads the directories by reference while the dispatcher owns the producer's output | Inputs borrow from the outputs already collected; the consumer's output is pushed after `finalize` returns (R2). |
| `read_all` takes a fact a later consumer still needs | Every `finalize` has returned before `read_all` takes anything (unchanged from spec 1690). |
| An internal fact reaches `DbScanResult.catalog_facts` | An untaken internal fact is dropped, and a test asserts the three are taken on every scan (R3). |
| The registry-build fallback (`SharedPilotOutput::default()`) loses the new facts silently | Unchanged behaviour: the same fallback loses the same values today; measured in phase 1 and noted, not changed. |
| `pip::collect_record_owners` is still called by `read_all` | It is a separate pass (spec 1536), not the reader's registration or finalize; FR-010 is about those (R7). |

## Complexity Tracking

None.
