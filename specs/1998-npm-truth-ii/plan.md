# Implementation Plan: npm II (#2151, #2147, #2031, #1323)

**Branch**: `1998-npm-truth-ii` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1998-npm-truth-ii/spec.md`

## Summary

- **US1 (#2031):** a passed-over lockfile is a C255 `lockfile-not-read` known gap (R1).
- **US2 (#2151):** the reason names the project's role (R2).
- **US3 (#2147):** an exact alias is versioned (R3).
- **US4 (#1323):** the npm readers lose `include_dev` (R4).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; a new integration suite `waybill-cli/tests/npm_truth_ii.rs` over the probe's trees (built in code); unit tests in `npm/walk.rs` and `catalog/`
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format
**Scale/Scope**: 3 source files; one integration suite

## Code confirmed at plan time (main `a1e1f7d`)

| Concern | Where |
|---|---|
| Lockfile chain | `npm/mod.rs` pass 1; `finalize` (known gaps) |
| Reasons, alias version | `npm/walk.rs` `parse_root_package_json` |
| `include_dev` | `npm/{mod,package_lock,pnpm_lock,bun_lock,yarn_lock,walk}.rs` |
| Known-gap reasons | `scan_fs/catalog/{mod,failures}.rs` |

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | no new unwraps; paths are built by joining, not string-spliced | Pass |
| V. Specification compliance | one new C255 value; the lowered claim uses the native `compositions` | Pass |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | the suite scans synthetic trees `--offline` with a fresh `HOME` | Pass |
| VIII. Completeness | an exact alias's version is kept | Pass, strengthened |
| IX. Accuracy | a standalone project is not called a workspace member | Pass, strengthened |
| X. Transparency | a lockfile passed over is recorded | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1998-npm-truth-ii/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/  (probe.sh, specify-time.md, baselines.md, predictions.md, after.md, quality-bench.md, mutations/)
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/npm/{mod,walk,package_lock,pnpm_lock,bun_lock,yarn_lock}.rs
waybill-cli/src/scan_fs/catalog/{mod,failures}.rs
waybill-cli/tests/npm_truth_ii.rs   # NEW
docs/reference/sbom-format-mapping.md (C255), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: each change sits where its rule already lives.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R6.
- **Phase 1, design:** [data-model.md](data-model.md); [contracts/wire.md](contracts/wire.md); [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None.
