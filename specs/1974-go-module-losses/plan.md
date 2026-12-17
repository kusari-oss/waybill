# Implementation Plan: Go modules the reader loses (#2030, #2032, #2033, #2034)

**Branch**: `1974-go-module-losses` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1974-go-module-losses/spec.md`

## Summary

Four Go reader changes:
- **US1 (#2030, #2034):** the Go reader reads modules under `.` and `_` directories, except VCS metadata, tool homes, caches and `testdata/`. What only they contribute becomes `Development`, with C62 `hidden-directory`.
- **US2 (#2032):** a module with a `go.mod` and no `go.sum` emits its requirements at tier `design`.
- **US3 (#2033):** the `+incompatible` residue filter keeps every version `go.mod` requires.

Research: [research.md](research.md).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `globset` (the walker's descend rules), `serde_json`, `tracing`. **Zero new Cargo dependencies.**
**Storage**: N/A. All state in process per scan.
**Testing**: cargo-nextest (the gate), integration suites under `waybill-cli/tests`, the corpus through `public-corpus.yml`.
**Target Platform**: Linux, macOS, Windows (the gate's three lanes).
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: the Go reader's descent into dot-directories adds no walk of the excluded tool homes. Research R2 measured 2.5–3.5 s per 50,000 visible files (debug build). Measure a scan of a tree with `.venv/` and `.git/` before and after.
**Constraints**: documents change only as predicted (FR-008); corpus goldens only through `regen_goldens`.
**Scale/Scope**:
- committed documents: the `mod_why_scaling` fixture's (research R4); no committed tree has a hidden module or an `+incompatible` pair (R5, R6);
- outside them, four public repositories.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No dependency. |
| III. Fail Closed | Pass. Nothing new can fail; a malformed `go.mod` is handled as today. |
| IV. Type-Driven Correctness | Pass. The walker's descend rule becomes a type (included and excluded name sets) rather than a bare glob set. |
| V. Specification Compliance | Pass. No new key. C62 gains a documented value in its open enumeration. `design`-tier components carry no hash, so nothing claims a checksum `go.sum` did not give. |
| VII. Test Isolation | Pass. Synthetic `example.com/waybill-fixture-*` modules. |
| VIII. Completeness | Pass, improved. Tool modules, mocks and `go.sum`-less requirements appear. |
| IX. Accuracy | Pass, improved. Tool modules are non-runtime, and a required `+incompatible` version is no longer dropped. |
| X. Transparency | Pass. C62 says why a tool module's components are non-runtime; tier `design` says a version is declared, not verified. |

Re-checked after Phase 1: no change.

## Design

### Walker: a descend rule with exclusions (`scan_fs/walk_registry/`)

- `ReaderRegistration.descend_into: Option<DescendRule>`, where `DescendRule { include: GlobSet, exclude: Option<GlobSet> }` with `From<GlobSet>` (no exclusion).
- `compute_descend_into_scope` matches `include` and not `exclude`.
- The ~10 registrations that set one wrap their glob set (`.into()`); the `None` literals are unchanged.

### US1: the Go reader enters hidden directories (`golang/legacy.rs`)

- `registration()`: `descend_into = Some(DescendRule { include: ".*", exclude: <R2's list> })`, matched case-insensitively.
- `go_mod_ancestor_filter`: it keeps `testdata` and the `go/pkg/mod` window, and gains an ancestor named `<path>@<version>` (a module cache anywhere) and R2's excluded names. It no longer rejects `_`-prefixed ancestors.
- `should_skip_descent` (the fallback walk, used when the shared walk lists nothing): `.` and `_` no longer skip, except R2's excluded names; `testdata`, `vendor` and the rest stay.
- Update the test `walker_skips_underscore_prefixed_subtree` to the new rule. Add tests for the excluded names and a `<path>@<version>` cache directory.

### US1: scope (`scan_fs/ci_scope.rs`)

- A new class, `HiddenGo`. A runtime `pkg:golang` component whose every source file lies under a `.`- or `_`-prefixed directory below the scan root (and under no listed directory, whose class wins) becomes `Development`, with C62 `hidden-directory`.
- `CiScopeSummary` gains `hidden_go`, logged with the pass's INFO line.

### US2: no `go.sum` (`golang/legacy.rs`)

- Where a project's `go.sum` is read: when the file does not exist, build entries from `doc.requires` instead (new `build_entries_from_requires`).
  - **Which:** each requirement after `apply_replace_and_exclude`.
  - **What each entry is:** tier `Design`, no hashes, `source_path` = the `go.mod`, `depends` from the same lookup.
  - **Skipped:** a requirement whose path is a module the enclosing `go.work` uses, or whose replacement is a local path.
- The main module's `depends` are unchanged; its requirements now resolve.

### US3: the residue filter (`golang/legacy.rs` ~2074–2146)

- Keep an entry when `doc.requires` names its path and version after `replace`. Drop only an `+incompatible` entry no requirement names, beside a `/vN` sibling.
- Comments: "Issue #255" → "Issue #256".

### Documentation

- **`docs/reference/sbom-format-mapping.md`:** C62's `hidden-directory`.
- **`docs/ecosystems.md`, Go section:**
  - hidden module directories;
  - `go.mod` with no `go.sum`;
  - `+incompatible`.
- **CHANGELOG, and CLAUDE.md "Recent Changes".**

## Project Structure

### Documentation (this feature)

```text
specs/1974-go-module-losses/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── go-modules.md
├── measurements/
│   ├── predict.py          (T002)
│   ├── check.py            (T002, spec 1973's)
│   ├── public_repos.md     (T0xx: the four repositories)
│   └── walk_cost.md        (T0xx)
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/
├── scan_fs/walk_registry/{mod,walker}.rs       DescendRule
├── scan_fs/package_db/golang/legacy.rs          skip rules, no-go.sum entries, residue filter
├── scan_fs/ci_scope.rs                          hidden-directory scope
├── scan_fs/package_db/*.rs                      the ~10 descend_into sites (.into())
waybill-cli/tests/go_module_losses.rs           new suite (all stories)
```

**Structure Decision**: existing modules only. One new integration suite, `go_module_losses.rs`, with baselines saved at the base commit under `tests/fixtures/go_module_losses/` (`WAYBILL_UPDATE_GO_MODULE_LOSSES`).

## Complexity Tracking

None.
