# Implementation Plan: one subject across formats (#1634, #1507, #2059, #2060, #1804)

**Branch**: `2001-one-subject` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/2001-one-subject/spec.md`

## Summary

- **US1 (#1634, #1507):** SPDX describes the selector's placeholder (R1).
- **US2 (#2059, #2060):** the warning and the SPDX name follow the repository subject (R2, R3).
- **US3 (#1804):** an untagged image is named by its reference (R4).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; an integration module `waybill-cli/tests/one_subject.rs` (in `it`); unit tests in `spdx::document` and `scan_cmd`
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format
**Scale/Scope**: 3 source files; one integration suite

## Code confirmed at plan time (`ac836de`)

| Concern | Where |
|---|---|
| SPDX subjects | `generate/spdx/document.rs`, `v3_document.rs::pick_root_iri` |
| Warning | `cli/scan_cmd.rs`, `cli/pre_join_passes.rs`, `cli/command_passes.rs` |
| SPDX name | `generate/spdx/document_name.rs` |
| Image name | `cli/scan_cmd.rs` `--image` branch |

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
| VIII. Completeness | the SPDX name carries the commit read | Pass, strengthened |
| IX. Accuracy | one subject in three formats | Pass, strengthened |
| X. Transparency | a warning names the subject the document carries | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/2001-one-subject/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/  (probe.sh, specify-time.md, baselines.md, predictions.md, after.md, quality-bench.md, mutations/)
```

### Source Code (repository root)

```text
waybill-cli/src/generate/spdx/{document.rs,v3_document.rs,document_name.rs}
waybill-cli/src/cli/{scan_cmd.rs,pre_join_passes.rs,command_passes.rs}
waybill-cli/tests/one_subject.rs   # NEW, a module of it
```

**Structure Decision**: each change sits where its rule already lives.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R6.
- **Phase 1, design:** [data-model.md](data-model.md); [contracts/wire.md](contracts/wire.md); [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None.
