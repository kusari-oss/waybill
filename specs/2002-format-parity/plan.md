# Implementation Plan: format parity (#1653, #1854, #1984)

**Branch**: `2002-format-parity` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/2002-format-parity/spec.md`

## Summary

- **US1 (#1653, #1854):** SPDX 3 datasets in the parity readers (R1).
- **US2 (#1854):** an optional edge is B2 everywhere (R2).
- **US3 (#1984):** SPDX 3 keeps a supplement service's endpoints and description (R3).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; an integration module `waybill-cli/tests/format_parity.rs` (in `it`)
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format
**Scale/Scope**: 3 source files; one integration suite

## Code confirmed at plan time (`693a7ed`)

| Concern | Where |
|---|---|
| SPDX 3 walker | `parity/extractors/common.rs` |
| B1/B2 | `parity/extractors/{spdx2,spdx3}.rs` |
| Service annotations | `generate/spdx/v3_annotations.rs` |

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
| VIII. Completeness | a service's endpoints reach SPDX 3 | Pass, strengthened |
| IX. Accuracy | parity reports a gap only where formats differ | Pass, strengthened |
| X. Transparency | an optional edge is never called runtime | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/2002-format-parity/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/  (probe.sh, specify-time.md, baselines.md, predictions.md, after.md, quality-bench.md, mutations/)
```

### Source Code (repository root)

```text
waybill-cli/src/parity/extractors/{common.rs,spdx2.rs,spdx3.rs}
waybill-cli/src/generate/spdx/v3_annotations.rs
waybill-cli/tests/format_parity.rs   # NEW, a module of it
```

**Structure Decision**: each change sits where its rule already lives.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R6.
- **Phase 1, design:** [data-model.md](data-model.md); [contracts/wire.md](contracts/wire.md); [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None.
