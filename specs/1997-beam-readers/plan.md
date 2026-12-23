# Implementation Plan: Erlang and Elixir readers (#1873, #1298, #1299)

**Branch**: `1997-beam-readers` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1997-beam-readers/spec.md`

## Summary

- **US1 (#1873):** `derive_workspace_root` names an OTP application's directory, not its `src/` (R1).
- **US2 (#1298):** `mix.lock` hex entries keep their dependency lists, which become edges and C115 names (R2).
- **US3 (#1299, reframed):** with a `rebar.lock`, profile dependencies the lock lacks are still emitted (R3).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; a new integration suite `waybill-cli/tests/beam_readers.rs` over the probe's trees (built in code); unit tests in `workspace_root.rs` and `elixir.rs`
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format
**Scale/Scope**: 3 source files; one integration suite

## Code confirmed at plan time (main `9eac1c5`)

| Concern | Where |
|---|---|
| Workspace directories | `scan_fs/workspace_root.rs` `derive_workspace_root`; `scan_fs/mod.rs` `tag_components_with_workspace_member` |
| mix lock | `scan_fs/package_db/elixir.rs` `parse_hex_entry`, the lock-entry construction |
| rebar design tier | `scan_fs/package_db/erlang.rs` Pass 3 (~603), `compute_main_module_depends` |

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | no new unwraps; paths are built by joining, not string-spliced | Pass |
| V. Specification compliance | no new `waybill:*` field or value; edges use the native relationships | Pass |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | the suite scans synthetic trees `--offline` with a fresh `HOME` | Pass |
| VIII. Completeness | mix edges and rebar profile dependencies are in the document | Pass, strengthened |
| IX. Accuracy | a project's directory is its own; no C115 for a legitimately absent optional dependency | Pass, strengthened |
| X. Transparency | a missing non-optional mix dependency is a C115 name | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1997-beam-readers/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/  (probe.sh, specify-time.md, baselines.md, predictions.md, after.md, quality-bench.md, mutations/)
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/workspace_root.rs        # OTP application directory (US1)
waybill-cli/src/scan_fs/package_db/elixir.rs     # mix lock dependency lists (US2)
waybill-cli/src/scan_fs/package_db/erlang.rs     # profile dependencies beside a lock (US3)
waybill-cli/tests/beam_readers.rs                # NEW
docs/ecosystems.md (Erlang, Elixir), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: each change sits where its rule already lives.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R6.
- **Phase 1, design:** [data-model.md](data-model.md); [contracts/wire.md](contracts/wire.md); [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None.
