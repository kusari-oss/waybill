# Implementation Plan: pip II (#2103, #2110, #1551)

**Branch**: `1999-pip-truth-ii` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1999-pip-truth-ii/spec.md`

## Summary

- **US1 (#2103):** an unnamed VCS requirement is design tier (R1).
- **US2 (#2110):** an editable local path is read as the path line (R2).
- **US3 (#1551):** the reconciler keeps a hit's ranges without a manifest (R3); a paired CMake search gives the fetch its range (R4).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; a new integration suite `waybill-cli/tests/pip_truth_ii.rs` over the probe's trees (built in code); a unit test in `resolve/reconciler.rs`
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format
**Scale/Scope**: 3 source files; one integration suite

## Code confirmed at plan time (main `a1e1f7d`)

| Concern | Where |
|---|---|
| Tier, C151 | `pip/requirements_txt.rs` `into_package_db_entry` |
| Editable lines | `pip/requirements_txt.rs` line loop |
| Reconciler | `resolve/reconciler.rs` `finalize_accumulator` |
| R7.1 pairing | `package_db/cmake.rs`, `cmake/fetches.rs`, `entry_passes.rs` `CmakeSearchEvidence` |

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | no new unwraps; paths are built by joining, not string-spliced | Pass |
| V. Specification compliance | no new `waybill:*` field or value | Pass |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | the suite scans synthetic trees `--offline` with a fresh `HOME` | Pass |
| VIII. Completeness | a declared range is kept on the component it describes | Pass, strengthened |
| IX. Accuracy | an unresolved identity is not called a source-tier one | Pass, strengthened |
| X. Transparency | an editable path not read is recorded | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1999-pip-truth-ii/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/  (probe.sh, specify-time.md, baselines.md, predictions.md, after.md, quality-bench.md, mutations/)
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/pip/requirements_txt.rs
waybill-cli/src/resolve/reconciler.rs
waybill-cli/src/scan_fs/package_db/{cmake.rs,cmake/fetches.rs,entry_passes.rs}
waybill-cli/tests/pip_truth_ii.rs   # NEW
CHANGELOG.md, docs/ecosystems.md, docs/development/spec-notes.md
```

**Structure Decision**: each change sits where its rule already lives.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R6.
- **Phase 1, design:** [data-model.md](data-model.md); [contracts/wire.md](contracts/wire.md); [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None.
