# Implementation Plan: a reader that skips part of an input says so, for the source and lock readers (#2156)

**Branch**: `2007-source-reader-losses` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

Spec 2005's sink (`scan_fs/catalog/losses.rs`) gains the reason each record carries:
- **C255:** `unreadable-entry`, `limit-reached` (new), `lockfile-not-read` and `unsupported-lockfile-version`;
- **C341:** `name-not-a-purl` and `form-not-read` (new).

Each site in the spec's table records beside its `warn!`. `attach` turns the records into C255 entries and C341 items, as it does today. Completeness already counts all of them: `cataloger-input-partial` for a partial loss, the known-gap code for a known gap, and `declarations-unread` for C341.

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only (`zip` for the maven test inputs). **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/source_reader_losses.rs` (a module of `it`). **Constraints**: documents change only as predicted (`measurements/predictions.md`).

## Design

| Piece | Where | Rule |
|---|---|---|
| C255 reasons | `catalog/losses.rs` | `unreadable(reader, file)` as before; `limit(reader, file)`, `not_read(reader, file)` and `unsupported_version(reader, file)` record those reasons. `attach` de-duplicates by (reader, file, reason) |
| C341 reasons | `catalog/losses.rs`; `package_db/identity_records.rs` | `unnamed(reader, declaration, file)` as before; `form_not_read(reader, declaration, file)` → `UnnamedReason::FormNotRead { reader }`, wire `form-not-read` |
| `limit-reached` | `catalog/mod.rs` | `Reason::LimitReached`, a partial loss (`Loss::Partial`), with `PartialLoss::LIMIT_REACHED` |
| pants's fallback (D3) | `pants/mod.rs` | the uv fallback runs inside a nested `losses::during`, and its records are dropped; pants records the file itself when both parses fail |
| `pants.toml` (FR-006) | `pants/mod.rs`, `pants_jvm/mod.rs`, `pants_go/mod.rs`, `pants_shell/mod.rs` | a read or parse failure is held, and recorded at the end of the reader's run only if it found inputs of its own: pex and jvm, a lockfile candidate; go, a Go target or `go.mod`; shell, a shell target |
| helm (D7) | `helm.rs` | at the depth cap, a record only when the chart has a `charts/` directory with entries |
| Sites | the readers in the spec's table | one call beside each F, E, N, U, K, V and L `warn!` |

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: no new key. C255 gains `limit-reached`, and C341 gains `form-not-read`, each under its row's audit (FR-005) |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees with `waybill-fixture-*` names, `--offline`, fresh `HOME` |
| VIII. Completeness | Pass, strengthened: a document with a lost part is never `complete` |
| IX. Accuracy | Pass: no component is added or removed |
| X. Transparency | Pass, strengthened: the lost file, the declaration and the limit are named |

## Phases

Research is the spec's table and `measurements/` (`classify-*.md`). Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
