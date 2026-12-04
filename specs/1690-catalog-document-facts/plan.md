# Implementation Plan: Document-scope facts in the cataloger output, and three more readers on the interface

**Branch**: `1690-catalog-document-facts` | **Date**: 2026-12-04 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1690-catalog-document-facts/spec.md`

## Summary

`CatalogOutput` gains a facts kind: typed values keyed by a declared identifier, each with a combining rule and a serialised form. haskell, pants_jvm and gradle move onto the `Cataloger` trait and return their summaries as facts; `read_all` takes each fact and puts it in the named field that carries it today, so everything from the readers' result to the emitters is unchanged. gradle's options become context fields, filled from the environment where the context is built. git_submodule stays out: its directories are an input to cmake (slice 2c). Emitted documents are byte-identical.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: spec 1689's `scan_fs/catalog` (`Cataloger`, `CatalogOutput`, `dispatch`), `serde_json` (the facts' serialised form), `tracing`. **Zero new Cargo dependencies** (FR-019).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `scan_fs/catalog`, `read_all`-level tests, two integration test files), the format and corpus goldens, saved base-commit documents per reader, mutation tests.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI (single workspace; change confined to `waybill-cli`).
**Performance Goals**: none new. One boxed value per fact per scan.
**Constraints**: byte-identical documents (FR-016); no operator-visible change (FR-017); the path from the readers' result to the emitters is not edited (FR-009).
**Scale/Scope**: 3 readers migrated (18 on the trait); one new file (`catalog/facts.rs`); about 10 files touched. `SharedPilotOutput` 24 → 20 fields.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| IV. Type-driven correctness | Pass. A fact is read through its typed declaration; no `unwrap` outside tests. The one downcast is inside the channel, keyed by a declaration whose type parameter fixes the stored type. |
| V. Specification compliance | Pass. No emitted field changes. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass, with care: the gradle option tests set environment variables on a child process, never on the test process. |
| VIII, IX. Completeness, accuracy | Pass. Output is byte-identical. |
| X. Transparency | Pass. Unchanged from spec 1689: no built-in cataloger returns an error (its FR-010c), and an output with an undeclared fact is reachable only from test catalogers. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check:** unchanged. Two carried-but-unused pieces are covered by tests so they cannot rot: `to_json` (called for every declaration in a test) and `DbScanResult.catalog_facts` (read by the synthetic-cataloger test).

## Project Structure

### Documentation (this feature)

```text
specs/1690-catalog-document-facts/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/facts.md
├── checklists/requirements.md
├── measurements/          # side-outputs.md, gradle-options.md, baseline.md, mutations.md, mutate.py
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── catalog/
│   ├── facts.rs                   # NEW: FactDecl, Rule, DECLARED_FACTS
│   ├── mod.rs                     # CatalogOutput::with_fact; CatalogContext + gradle, offline
│   ├── context.rs                 # NEW: gradle_options_from_env, offline_from_env (the one place these variables are read)
│   ├── dispatch.rs                # take_fact, resolve, undeclared-fact rejection, Remainder.facts
│   ├── builtin.rs                 # + haskell, gradle, pants_jvm
│   └── testing.rs                 # synthetic cataloger returns a fact
├── package_db/
│   ├── mod.rs                     # pilot + read_all: three readers through the dispatcher; facts → diagnostics
│   ├── haskell.rs                 # impl Cataloger; PARSE_SUMMARY
│   ├── pants/mod.rs               # RESOLVE_PART (the part's type lives here)
│   ├── pants_jvm/mod.rs           # impl Cataloger
│   └── gradle/mod.rs              # impl Cataloger; SCAN_SUMMARY; GradleOptions; finalize without &mut diagnostics
├── mod.rs                         # scan_path builds the context with catalog::context::gradle_options_from_env()
waybill-cli/src/report/mod.rs      # same
waybill-cli/tests/catalog_facts_byte_identity.rs   # NEW: per-reader fixtures, merged archives, malformed inputs
waybill-cli/tests/gradle_options_context.rs        # NEW: options by flag and by hand-set variable
waybill-cli/tests/cataloger_reachability.rs        # 18 readers; gradle reads no flag-set variable
waybill-cli/tests/fixtures/catalog_facts/          # NEW: documents saved at the base commit
```

**Structure Decision**: facts get their own file in `catalog/`; each declaration lives with the type it carries.

## Phases

**Phase A, measure (no code).** FR-001 side-output record (including git_submodule's, to record why it is out); FR-002 gradle options; FR-003 baseline. The two new integration test files are written first and run at the base commit with an update variable to save their expected documents, as spec 1689 did.

**Phase B, the channel.** `facts.rs`, `with_fact`, `take_fact`/`resolve`, undeclared-fact rejection, `Remainder.facts`, `DbScanResult.catalog_facts`; unit tests with the synthetic cataloger. No reader moves; goldens unchanged.

**Phase C, gradle's options.** `GradleOptions`, the two context fields, `catalog::context::gradle_options_from_env` at the two places a context is built; `gradle::finalize` takes its configuration as an argument. Still called by name. Verify the saved gradle documents before any migration.

**Phase D, migrate.** haskell, then pants_jvm, then gradle, each by spec 1689's recipe plus: return the summary with `with_fact`, and replace the place `read_all` or the pilot sets the diagnostics field with a read from the channel. The per-reader documents after each.

**Phase E, verify.** Reachability test (18 readers, gradle's variables), mutations, gate, corpus dispatch, follow-ups on their issues, docs and CHANGELOG (`### Changed`, internal).

## Risks

| Risk | Mitigation |
|---|---|
| gradle's summary is written on some paths only, and the fact changes when the field is `Some` | FR-001 records every write; the saved documents cover with and without `--gradle-resolve` |
| Option parsing moved to `from_env` differs subtly (defaults, trimming) | The code is moved, not rewritten; the options test compares against base-commit documents by flag and by variable |
| pants parts merged in a different order | `merge` sorts and dedups (to confirm, R4); the Pants fixture has both a Python and a JVM lockfile |
| No committed golden carries a reader's row | Synthetic trees scanned at the base commit (R8) |
| `CatalogContext` stops being `Copy` | It borrows `GradleOptions` (data-model.md) |

## Complexity Tracking

None.
