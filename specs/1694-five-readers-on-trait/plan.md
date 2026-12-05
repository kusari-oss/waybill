# Implementation Plan: yocto, pants_go, golang, rpm_file and ipk_file run through the interface

**Branch**: `1694-five-readers-on-trait` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1694-five-readers-on-trait/spec.md`

## Summary

The five readers implement `Cataloger` and are appended to the built-in list in the order `read_all` runs them today. Three things the interface did not need before:

1. **Walk-time entries.** rpm_file and ipk_file keep pushing entries during the walk. The dispatcher takes each cataloger's pushed entries from the walk's output and puts them at the front of that cataloger's output, so they are stamped, pinned and discarded with it like any other entry.
2. **Configuration.** The context gains the rpm reader's configuration, the Go reader's options, and the distribution version. The first two are read where the context is built (`catalog/context.rs`), with the spellings accepted today. The third is worked out by `read_all` as now, which then runs the catalogers with a copy of the context that holds it.
3. **Values for later steps.** golang's signals and the Pants Go BUILD paths are internal facts (spec 1693) that `read_all` takes at the place it reads them today.

yocto and golang keep their "an empty list means walk the tree yourself" behaviour unchanged.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `scan_fs/catalog` (specs 1689 to 1693), `scan_fs/walk_registry`, `tracing`. **Zero new Cargo dependencies** (FR-014).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `scan_fs/catalog`, `read_all_with` tests, integration tests on the binary), the format and corpus goldens, baselines saved at the base commit, mutation tests.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI (single workspace; change confined to `waybill-cli`).
**Performance Goals**: scan time on the largest Go corpus target within run-to-run variation of the base commit (SC-007).
**Constraints**: every document byte-identical, every warning's text unchanged (SC-001, SC-002); no flag or environment variable changes (FR-012).
**Scale/Scope**: 5 readers migrated (29 on the trait, 2 left by hand); 2 new internal facts; 3 new context fields; 1 new dispatcher input (the walk's per-reader output). `SharedPilotOutput` 10 → 3 fields (the catalog, maven's paths, go_binary's candidates).

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. No error path changes; a cataloger that fails loses its walk-time entries with the rest of its output, and is recorded (spec 1692). |
| IV. Type-driven correctness | Pass. Options are typed context fields; the facts are typed declarations. |
| V. Specification compliance | Pass. No document changes. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Fixtures are written by the tests with `waybill-fixture-*` names; `--offline`; the Go fixture needs no `go` on `PATH` (measured in phase 1; if a document depends on `go`, the baseline pins `PATH` as `cataloger_errors.rs` does). |
| VIII, IX. Completeness, accuracy | Pass. No component is added or removed. |
| X. Transparency | Pass. Internal facts cannot reach a document. Silent whole-reader drops found in these five are listed, not hidden (FR-013). |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check:** unchanged. One spec edit came out of the design and is recorded in the spec (R4): FR-009 names which environment variables move (the ones a flag or `scan_path` sets) and which stay (Go's own, and tuning knobs no flag sets).

## Project Structure

### Documentation (this feature)

```text
specs/1694-five-readers-on-trait/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/walk-entries.md
├── checklists/requirements.md
├── measurements/          # consumers.md, fallback-walk.md, environment.md, baseline.md, timing.md, mutations.md, mutate.py
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── catalog/
│   ├── mod.rs            # CatalogContext: + rpm, go, distro_version
│   ├── context.rs        # rpm_config_from_env(), go_options_from_env()
│   ├── dispatch.rs       # finalize_all takes the walk's per-reader output and prepends it
│   ├── facts.rs          # 2 ids in DECLARED_FACTS
│   └── builtin.rs        # + yocto, pants_go, golang, rpm_file, ipk_file (appended, in that order)
├── package_db/
│   ├── mod.rs            # read_all: context copy with distro_version; takes entries and facts at today's places;
│   │                     # 5 pinned ids; 7 fields removed from SharedPilotOutput; by-hand blocks removed
│   ├── yocto/mod.rs      # YoctoCataloger (calls recipe::read as read_all does)
│   ├── pants_go/mod.rs   # PantsGoCataloger; BUILD_FILES (internal)
│   ├── golang/legacy.rs  # GolangCataloger; SIGNALS (internal); read() takes GoOptions
│   ├── golang/graph_resolver.rs   # offline from the options, not the environment
│   ├── rpm_file.rs       # RpmFileCataloger (registration from the context)
│   └── ipk_file.rs       # IpkFileCataloger
├── mod.rs                # context construction: + rpm, go
waybill-cli/src/report/mod.rs   # context construction
waybill-cli/tests/
├── five_readers.rs              # NEW: baselines, controls, three-scan identity
├── cataloger_reachability.rs    # 29; pilot output 3 fields; golang names no flag-set variable
└── fixtures/five_readers/       # NEW: baselines saved at the base commit
docs/architecture/scanning.md, CHANGELOG.md, CLAUDE.md (one line, by hand)
```

**Structure Decision**: no new module. Each reader gains a cataloger in its own file; the dispatcher gains one input.

## Phases

1. **Measure** (FR-001 to FR-004, SC-000): consumers and positions; the fallback walk; the environment table; baselines and controls; the timing baseline for SC-007. Committed before any production change.
2. **Mechanism**: walk-time entries in the dispatcher (synthetic cataloger that pushes during the walk); the three context fields. No reader moves. Gate: every baseline byte-identical.
3. **Readers**, one commit each, baselines after each: yocto, pants_go, golang, then rpm_file and ipk_file together (they share the mechanism).
4. **Verify**: mutations, timing, the full gate, the corpus run on the branch.

## Risks

| Risk | Mitigation |
|---|---|
| golang runs earlier in the scan and something it reads is not ready | FR-001 lists what it takes; nothing found reading the code. The Go baselines and the corpus Go targets are the control. |
| Entry order within rpm_file or ipk_file changes | The dispatcher takes the same vector `walker.finish()` returns today; the reader appends nothing after it. |
| Entry order between readers changes | Each of the five is pinned; `read_all` takes its entries on the line it reads the field today. |
| The census (`repo report`) loses rpm and ipk counts | Entries are still pushed through the walk's sink, which is where the census counts them (R1). A test compares the census for the rpm/ipk tree. |
| A fatal cargo error now waits for golang | The five are appended after cargo, so a fatal error still returns before they run. |
| A cataloger's failure discards entries pushed during the walk | Intended (one rule for a cataloger's output) and unreachable today: none of the five returns an error. Tested with a synthetic cataloger. |
| Moving golang's environment reads changes an accepted spelling | `environment.md` records each spelling before code; each has a unit test in `context.rs`. |
| `scan_path` sets the rpm variables from its own arguments, then reads them back | Kept as is (FR-012). The context reads them once in `context.rs`; removing the round trip is noted for later. |

## Complexity Tracking

None.
