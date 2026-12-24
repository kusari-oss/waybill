# Implementation Plan: root and subject (#2149, #1867, #1585)

**Branch**: `2000-root-and-subject` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/2000-root-and-subject/spec.md`

## Summary

- **US1 (#2149):** the completeness seed by package URL (R1).
- **US2 (#1867):** the LCP rule by each project's own directory (R2).
- **US3 (#1585):** a submodule project is never the subject (R3).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; an integration module `waybill-cli/tests/root_and_subject.rs` (in `it`); a unit test in `graph_completeness`
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format
**Scale/Scope**: 3 source files; one integration suite

## Code confirmed at plan time (`675047c`)

| Concern | Where |
|---|---|
| Completeness seed | `generate/graph_completeness/mod.rs` `compute_graph_completeness` |
| LCP | `generate/root_selector.rs` `pick_by_lcp` |
| Candidates | `generate/root_selector.rs` `root_candidates`; `scan_fs/component_passes.rs` |

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | no new unwraps; paths are built by joining, not string-spliced | Pass |
| V. Specification compliance | one new key, `waybill:root-in-submodule`, internal and withheld from every document; its audit is FR-005's. No emitted field or value is added | Pass |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | the suite scans synthetic trees `--offline` with a fresh `HOME` | Pass |
| VIII. Completeness | an orphan is counted as one | Pass, strengthened |
| IX. Accuracy | the subject is the project the tree is | Pass, strengthened |
| X. Transparency | C69 says which rule chose the subject | Pass |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/2000-root-and-subject/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/  (probe.sh, specify-time.md, baselines.md, predictions.md, after.md, quality-bench.md, mutations/)
```

### Source Code (repository root)

```text
waybill-cli/src/generate/{graph_completeness/mod.rs,root_selector.rs}
waybill-cli/src/scan_fs/component_passes.rs
waybill-common/src/types/annotation_keys.rs
waybill-cli/tests/root_and_subject.rs   # NEW, a module of it
```

**Structure Decision**: each change sits where its rule already lives.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R6.
- **Phase 1, design:** [data-model.md](data-model.md); [contracts/wire.md](contracts/wire.md); [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None.
