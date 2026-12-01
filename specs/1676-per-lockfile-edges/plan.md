# Implementation Plan: Dependency edges resolve within the declaring lockfile

**Branch**: `1676-per-lockfile-edges` | **Date**: 2026-12-01 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1676-per-lockfile-edges/spec.md`

## Summary

A bare dependency name in a lock entry is resolved against a scan-wide `(ecosystem, name)` index where the last entry inserted wins. With two lockfiles pinning a shared name differently, edges land on the wrong version (#1761). The fix adds a **lock scope**, `(ecosystem, lockfile)`, and an index keyed by it. That index is consulted after #910's resolve scope and before the flat index, using #910's mechanism, spec 1669's case rule and the existing fallback.

A main module maps to the single lockfile of its ecosystem in its directory. Merged components already gain both lockfiles' edges, because edges are emitted per entry before dedup. Their source-file union is a separate, reproduced cause, fixed where it is found (research R4).

US1 measures the extent first: a reader survey, and a probe over the public corpus that predicts every golden change.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only. The edge-emission loop and its indexes in `scan_fs/mod.rs`; `normalize_dep_name`, `folded_dep_name` and `dep_lookup_ecosystem`; `package_db::pants_resolve`. The probe is Python 3 stdlib, run with `-I -B`. **Zero new Cargo dependencies** (FR-010).
**Storage**: N/A. Two more in-process `HashMap`s per scan.
**Testing**: cargo-nextest; `--offline` integration fixtures in three formats with `common::parity::assert_parity`; mutation tests; corpus goldens through the `public-corpus.yml` dispatch.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: no measurable change. The indexes are the size of `db_entries`, as the flat one is.
**Constraints**: no PURL or version change (FR-005); #910 precedence (FR-006); byte-identical output for single-lockfile scans (SC-003).
**Scale/Scope**: every ecosystem whose lock readers emit bare dependency names. The US1 survey fixes the list.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-checked after Phase 1 design.*

| Principle | Verdict | Note |
|---|---|---|
| I. Pure Rust, statically linked | Pass | No dependency change. |
| IV. Type-driven correctness | Pass | The lock scope is `Option`, and a missing scope falls through to today's lookup. No `.unwrap()` in production. |
| V. Specification compliance | Pass | Edges only; all three formats unchanged in shape. |
| VII. Test isolation | Pass | `--offline` fixtures, no network. |
| VIII. Completeness | Pass | A version its own lockfile uses gains its incoming edge instead of being orphaned. |
| IX. Accuracy | Pass | This is the point: edges go to the version the dependent resolves. An ambiguous main-module mapping falls back rather than guessing. |
| X. Transparency | Pass | Orphan reasons stop asserting `dead-lockfile-entry` for an entry its lockfile uses. |
| Strict boundaries | Pass | Scan mode only. |

Post-design re-check: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1676-per-lockfile-edges/
├── spec.md
├── plan.md              # this file
├── research.md          # R1–R5
├── data-model.md        # LockScope, indexes, lookup order
├── quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
├── measurements/        # US1: survey, lock_scope.py, lock-scope.json, lock-scope.md
└── tasks.md             # /speckit.tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/mod.rs           # lock-scoped indexes (+ folded twin); lookup step 3; main-module lock scope
waybill-cli/src/scan_fs/package_db/...   # only where US1/R4 shows a reader's source_path or source-file union is the cause
waybill-cli/tests/lock_scoped_edges.rs   # NEW: #1761 cargo + npm shapes, fallback, single-lockfile and agreeing controls; assert_parity
waybill-cli/tests/fixtures/public_corpus/<targets US1 lists>/  # regenerated via dispatch only
```

**Structure Decision**: the change sits where #910's did, in the one edge-emission loop, so every reader benefits without per-reader edits. Reader code changes only where the survey shows a `source_path` that cannot serve as a lock scope.

## Phases

1. **Measure (US1).** Write the survey and the probe, and record the predicted golden churn.
2. **Reproduce.** Write #1761's two fixtures as failing tests. Find R4's source-file cause on the npm shape.
3. **Index and lookup (US2).** Add the lock-scoped indexes, lookup step 3, and the main-module mapping (R3).
4. **Merged components (US3).** Fix the source-file union at the cause found in phase 2.
5. **Prove.** Controls are byte-identical. Run the mutations (FR-009), the gate, and the corpus dispatch, with every changed golden line checked against the record.

## Complexity Tracking

No constitution violations to justify.
