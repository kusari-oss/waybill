# Implementation Plan: the last of #2156's readers say what they skip (#2180, #2181)

**Branch**: `2009-last-reader-losses` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

Each site records beside its warning, with spec 2007's sink (`losses::unreadable`, `losses::unnamed`). Every one runs in its cataloger's `finalize`, where the pilot's sink is open. Scala needs two pieces of state it does not keep today: the lockfile of each lock entry, and the file of each declared dependency.

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only. **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/last_reader_losses.rs`, a module of `it`. **Constraints**: documents change only as predicted (`measurements/predictions.md`).

## Design

| Piece | Where | Rule |
|---|---|---|
| scala lock entries (D1) | `scala.rs` | `lock_data` holds `(lockfile, entry)`. `build_lockfile_component` returns `Option`; `None` is recorded with its lockfile and skipped |
| scala declarations (D3) | `scala.rs` | `DeclaredSbtDep::declared_in`, set after `parse_build_sbt` and `parse_dependencies_scala`; `build_design_tier_component` records with it |
| cmake (D2) | `cmake.rs` 376, `cmake/fetches.rs` 212 and 217 | `unreadable(CMAKE, file)` beside each C231 count and warning |
| opkg (D4) | `opkg.rs` `build_entry` | an absent `Package:` is read as empty, and an empty one is recorded |

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass, and one production `expect` removed (D1) |
| V. Specification compliance | Pass: no new key or reason |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees with `waybill-fixture-*` names, `--offline`, fresh `HOME` |
| VIII. Completeness | Pass, strengthened |
| IX. Accuracy | Pass, strengthened: a component in no input is no longer emitted (FR-003) |
| X. Transparency | Pass, strengthened |

## Phases

Research is the spec's table and `measurements/`. Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
