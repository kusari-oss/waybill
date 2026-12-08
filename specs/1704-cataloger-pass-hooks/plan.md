# Implementation Plan: Cross-reader passes as declared hooks (part 1: the central reader function)

**Branch**: `1704-cataloger-pass-hooks` | **Date**: 2026-12-07 | **Spec**: [spec.md](spec.md)
**Input**: #1483 item 5. Base commit `4223f04e`.

## Summary

**The interface:** a `Pass` trait beside `Cataloger`, with:
- an identifier, a place, the resources it reads and writes, and explicit `after` constraints;
- one fallible run function over that place's **pass state**.

**Order** is a stable topological sort of the declarations over today's list order. `passes::admit` refuses cycles, reads that only a later pass satisfies, and unknown ids. The scan's fixed points (`BinaryJoin`, `ClosureJoin`, `ResolvedPhase`) are named. A failed pass is rolled back and recorded in C255 as `pass-failed`.

**Part 1 moves every pass in the central reader function:**
- the five Go passes and their two logs;
- the installed-database de-duplication;
- the CMake merge with its search evidence and diagnostics.

Part 2 (the scan's outer function, `pants_go::enrich` first) and part 3 (the scan command) follow, in research R6.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: the catalog module (`inputs::admit` is the model for `passes::admit`), `failures` (C255), `tracing`. **Zero new Cargo dependencies** (FR-012).
**Storage**: N/A.
**Testing**:
- baselines at the base source on trees each pass affects;
- unit tests of the order and admission;
- a test that the built-in list sorts to itself;
- a synthetic failing pass;
- deselection comparisons;
- mutations.

**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI.
**Performance Goals**: no measurable change. Sorting 9 passes once per scan is negligible, and no built-in pass is snapshotted (none may fail).
**Constraints**: every document, warning set and exit status is byte-identical (FR-010).
**Scale/Scope**: one new module (`catalog/passes.rs`), the pass region of `package_db/mod.rs`, C255's reason list, docs.

## Constitution Check

| Principle | Status |
|---|---|
| III. Fail closed | Pass. An invalid declaration set is refused at registration; a built-in one fails a test. |
| IV. Type-driven correctness | Pass. `PassId`, `Resource`, `FixedPoint`, and the exhaustive `Reason`/`Loss` matches gain `PassFailed`. |
| V. Specification compliance | Pass. No new row. C255 gains one reason, documented in its mapping row. |
| IX. Accuracy, X. Transparency | Pass. A failing pass is recorded, never half-applied or skipped. |
| Pre-PR verification | The full gate, default features. |

## Project Structure

```text
specs/1704-cataloger-pass-hooks/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/pass.md
└── measurements/
    ├── steps.md           # FR-001, FR-002: the three lists at 4223f04e, each step classified
    ├── passes.md          # FR-003: reads, writes, predicted predecessors, checked by moving
    ├── missing-input.md   # FR-004: each pass with empty and deselected input, and its failure modes
    ├── split.md           # FR-011
    └── mutations.md
waybill-cli/src/scan_fs/catalog/passes.rs     # Pass, PassId, Resource, FixedPoint, admit, order, run_passes
waybill-cli/src/scan_fs/package_db/mod.rs     # EntryPassState; the 11 steps become 9 passes (logs folded in); read_all runs them
waybill-cli/src/scan_fs/package_db/entry_passes.rs  # the built-in entry passes (moved bodies call the existing functions)
waybill-cli/src/scan_fs/catalog/mod.rs        # Reason::PassFailed
waybill-cli/src/scan_fs/catalog/failures.rs   # Loss::of(PassFailed) = Failure
waybill-cli/tests/cataloger_pass_hooks.rs     # baselines, deselection, failure
docs/architecture/scanning.md, docs/reference/sbom-format-mapping.md (C255 reason), CHANGELOG.md, CLAUDE.md
```

## Phases

1. **Measure** (FR-001 to FR-004, FR-011): the steps, the passes' reads and writes, each predicted order checked by moving the pass in a throwaway build, and missing-input behaviour. Baselines. **Stop and report if the split changes.**
2. **Interface**: `passes.rs`, with unit tests for order, admission, fixed points and the failure record.
3. **Move the central reader function's passes**, one commit per group (Go, de-duplication, CMake). Baselines and goldens compared after each.
4. **Missing input and failure**: deselection comparisons, and the synthetic failing pass in all three formats.
5. **Mutations, docs, gate, PR, corpus.**

## Risks

- **The Go passes read diagnostics that copies set** (`go_signals` feeds five fields). The state holds the value, and the copies stay where they are.
- **Logs are part of the warning set.** The two Go logs are INFO, not WARN, but their order relative to other INFO lines may change. Tests compare WARN sets; any INFO the documents depend on is checked.
- **A pass whose declared reads are incomplete would still sort to today's order** and pass the self-sort test. The order check is only as good as the declarations, so phase 1's reorder experiments are what verify the declarations.

## Complexity Tracking

None.
