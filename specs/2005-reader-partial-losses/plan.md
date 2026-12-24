# Implementation Plan: a reader that skips part of an input says so (#2156)

**Branch**: `2005-reader-partial-losses` | **Date**: 2026-12-24 | **Spec**: [spec.md](spec.md)

## Summary

The readers record each loss where they skip it, through one sink. The scan attaches the records to each cataloger's results:
- **F, E:** C255 `unreadable-entry`, spec 1994's existing reason;
- **N:** a C341 item, under a new reason value `name-not-a-purl`.

Completeness already counts both, through `cataloger-input-partial` and `declarations-unread`.

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only. **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/reader_partial_losses.rs` (a module of `it`). **Constraints**: documents change only as predicted (`measurements/predictions.md`).

## Design

| Piece | Where | Rule |
|---|---|---|
| Sink | `scan_fs/catalog/losses.rs` | `unreadable(reader, file)`, `unnamed(reader, declaration, file)`, `during(f)`. A thread-local stack, popped by a guard even on a panic; a record with no sink open is dropped (D3) |
| Scope | `package_db/mod.rs` `run_shared_walker_pilot` | one sink around the walk and `finalize_all`, because readers parse in both |
| Attach | `catalog/dispatch.rs` `CatalogOutputs::attach` | F/E: a C255 `unreadable-entry` per (reader, file), de-duplicated, for a reader whose output was kept. N: appended to the reader's `UNNAMED_DECLARATIONS` fact (`CatalogOutput::append_unnamed`, which rebuilds the fact) |
| C341 reason | `package_db/identity_records.rs` `UnnamedReason::NameNotAPurl { reader }` | `name-not-a-purl`; `unread_reader` is the reader |
| Sites | the eight readers | one call beside each F, E and N `warn!` in the spec's table; yarn's workspaces pattern helper is given the `package.json` it came from |

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: no new key. C341 gains a `reason` value, `name-not-a-purl`, under C341's own audit (FR-005); C255's `unreadable-entry` is spec 1994's |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees with `waybill-fixture-*` names, `--offline`, fresh `HOME` |
| VIII. Completeness | Pass, strengthened: a document with a lost part is never `complete` |
| IX. Accuracy | Pass: no component is added or removed |
| X. Transparency | Pass, strengthened: the lost file is named |

## Phases

Research is the spec's tables and `measurements/`. Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
