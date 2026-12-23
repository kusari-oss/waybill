# Implementation Plan: Helm subcharts (#2154, #1870, #1869, #1871, #2156)

**Branch**: `1996-helm-subcharts` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1996-helm-subcharts/spec.md`

## Summary

- **US1 (#2154, #1870):** the artifact walk skips a Helm subchart archive, as the binary walker does (R1).
- **US2 (#1869):** `read_chart_at` names every file from the chart's place in the scan root, `charts/<file>.tgz!/<dir>/…` inside a packaged subchart (R2).
- **US3 (#1871, D4):** directory subcharts are read, and every subchart's template images are read in the unrendered mode (R3, R4).
- **US4 (#2156):** an unreadable template is a C255 partial loss (R5).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; a new integration suite `waybill-cli/tests/helm_subcharts.rs` over the probe's trees (the packaged subchart built at test time); unit tests in `helm.rs`
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format
**Scale/Scope**: 2 source files (`helm.rs`, `scan_fs/mod.rs`); one integration suite

## Code confirmed at plan time (main `90c29ff`)

| Concern | Where |
|---|---|
| Artifact walk | `scan_fs/mod.rs` `scan_path_with` (~473) |
| Subchart predicate | `helm.rs` `is_subchart_archive` (913); `binary/discover.rs` 193 |
| Chart read and recursion | `helm.rs` `read`, `read_chart_at`, `process_subchart_tgz` |
| Unrendered images | `helm.rs` `extract_image_refs_unrendered`, `collect_image_refs_recursive` |

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | no new unwraps; paths are built by joining, not string-spliced | Pass |
| V. Specification compliance | no new `waybill:*` field or value; a false `pkg:npm` identity goes | Pass, strengthened |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | the suite scans synthetic trees `--offline` with a fresh `HOME` | Pass |
| VIII. Completeness | directory subcharts and subchart images are read | Pass, strengthened |
| IX. Accuracy | no npm identity for a Helm chart; no host path; one document per tree | Pass, strengthened |
| X. Transparency | an unreadable template is recorded | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1996-helm-subcharts/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/  (probe.sh, specify-time.md, baselines.md, predictions.md, after.md, quality-bench.md, mutations/)
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/mod.rs                 # the artifact walk skips a subchart archive (US1)
waybill-cli/src/scan_fs/package_db/helm.rs     # named paths, directory subcharts, subchart images, template losses (US2–US4)
waybill-cli/tests/helm_subcharts.rs            # NEW
docs/ecosystems.md (Helm), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: the Helm reader owns subcharts end to end; the walk only learns to leave them alone.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R6.
- **Phase 1, design:** [data-model.md](data-model.md); [contracts/wire.md](contracts/wire.md); [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None.
