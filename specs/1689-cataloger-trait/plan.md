# Implementation Plan: One interface for readers, and the first readers moved onto it

**Branch**: `1689-cataloger-trait` | **Date**: 2026-12-04 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1689-cataloger-trait/spec.md`

## Summary

Define a `Cataloger` trait, a `CatalogContext` and a `CatalogOutput` in a new `scan_fs/catalog` module, and move the 15 shared-walker readers that return only entries onto them. `read_all` takes the context as its one parameter. The dispatcher runs the catalogers from one list, stamps each output with its cataloger, and applies one error policy (warn, discard, continue). Entries reach `read_all`'s output at exactly the positions they have today, through pinned positions that disappear as later slices migrate the neighbouring readers. Emitted documents are byte-identical.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `walk_registry` (`ReaderId`, `ReaderRegistration`, `ReaderRegistryBuilder`, `SharedWalker`), `thiserror`, `anyhow`, `tracing`. **Zero new Cargo dependencies** (FR-020).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `scan_fs/catalog`, one integration test for reachability), the format and corpus goldens, `xtask bench`, mutation tests.
**Target Platform**: Linux, macOS, Windows (the unix-only inode set is `#[cfg(unix)]`, as today).
**Project Type**: CLI (single workspace; change confined to `waybill-cli`).
**Performance Goals**: scan time within the bench harness's noise budget of the base commit (FR-021). One dynamic dispatch per cataloger per scan; nothing per file.
**Constraints**: byte-identical documents (FR-016); no operator-visible change (FR-017); entry order unchanged (FR-013).
**Scale/Scope**: 15 readers migrated; about 15 files touched plus `package_db/mod.rs` and one new module; `SharedPilotOutput` 38 → 23 fields.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency; trait objects only. |
| III. Fail closed | N/A. Applies to trace mode; scan mode is governed by Principle X. |
| X. Transparency | Pass, by FR-010c. The error policy (warn, discard, continue) leaves only a log line, which X would not accept for a real reader: an incomplete document must say so. No built-in cataloger can return an error in this feature, and a check fails if a reader module constructs the error type. Recording a cataloger error in the document is slice 2's precondition for the first fallible cataloger. |
| IV. Type-driven correctness | Pass. `CatalogError` is a `thiserror` type; `CatalogOutput`'s fields are private; no `unwrap` outside `#[cfg(test)]`. |
| V. Specification compliance | Pass. No emitted field changes. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`; `waybill-common` is unchanged. |
| VII. Test isolation | Pass. Tests use temp directories; no environment mutation. |
| VIII, IX. Completeness, accuracy | Pass. Output is byte-identical. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check:** unchanged. The one design point with a constitutional edge is `scan_path` not yet consuming `catalog_components` (research R5): it is guarded by a debug assertion and no built-in produces them, so nothing found is dropped (Principle VIII).

## Project Structure

### Documentation (this feature)

```text
specs/1689-cataloger-trait/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/cataloger.md
├── checklists/requirements.md
├── measurements/          # slice.md, baseline.md, mutations.md (written during implementation)
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── catalog/                       # NEW
│   ├── mod.rs                     # Cataloger, CatalogContext, CatalogOutput, PathClaims, CatalogError
│   ├── dispatch.rs                # CatalogOutputs; register + finalize + stamp + error policy
│   └── builtin.rs                 # BUILTIN_CATALOGERS (the 15, in pilot finalize order)
├── package_db/
│   ├── mod.rs                     # read_all(ctx); pilot uses the dispatcher; SharedPilotOutput −15 fields;
│   │                              # DbScanResult + catalog_components / catalog_relationships
│   ├── erlang.rs scala.rs gem.rs cocoapods.rs composer.rs dart.rs elixir.rs
│   │   vcpkg.rs conan.rs bazel.rs # impl Cataloger; finalize/registration/extract_* become private
│   └── kotlin_dsl/ nuget/ pants_shell/ nix/ swift/   # same
├── mod.rs                         # scan_path builds the context; debug-asserts catalog_components empty
└── walk_registry/                 # unchanged
waybill-cli/src/report/mod.rs      # its read_all call builds a context
waybill-cli/tests/cataloger_reachability.rs   # NEW (FR-014)
```

**Structure Decision**: one new module beside `package_db` and `walk_registry`, not inside `package_db`: slice 3 brings in producers that are not package readers (binary tier, file tier, archives).

## Phases

**Phase A, measure (no code).** FR-001 slice record; FR-002 baseline; whether registration order is observable (research R3).

**Phase B, types.** `catalog/mod.rs` and `dispatch.rs` with unit tests against the synthetic cataloger: entries, components, claims, error, stamping, duplicate identifier, the `#[cfg(test)]` extra kind.

**Phase C, context.** `read_all(ctx)`; its callers build the context; every reader outside the slice is called as today with values read from `ctx`. Goldens must be unchanged at this point with no reader migrated.

**Finalize order.** Migrated readers finalize together in the dispatcher, in their existing relative order; unmigrated readers finalize where they do today. Entry order is kept by the pinned splices; log-line order between readers may change (spec Edge Cases).

**Phase D, migrate.** One reader at a time, in pilot order: implement the trait, add to `BUILTIN_CATALOGERS`, replace its three pilot call sites with the dispatcher, replace its splice with `take(id)`, remove its `SharedPilotOutput` field, drop its functions' `pub(crate)`. Format goldens after each.

**Phase E, unpinned catalogers.** The one new splice place (`drain_unpinned`), claims merged at the existing merge point, components and relationships onto `DbScanResult`, the `scan_path` assertion.

**Phase F, verify.** Reachability test, mutations, gate, corpus dispatch, bench; record follow-ups on their issues (SC-010); docs and CHANGELOG (an internal change: one line under `### Changed`, saying no document changes).

## Risks

| Risk | Mitigation |
|---|---|
| Entry order moves, changing a dedup winner | Pinned positions (R3); format goldens after every reader; corpus goldens before the PR |
| A slice reader turns out to have a hidden input | FR-001 before code; such a reader leaves the slice (spec A1) |
| The context refactor alone changes behaviour | Phase C is verified on its own before any migration |
| Carried kinds rot before slice 2 | FR-008b: the synthetic cataloger exercises them; the debug assertion in `scan_path` |
| Trait shape wrong for slice 3 (OS readers need config) | `registration` already takes the context (R4) |

## Complexity Tracking

None.
