# Implementation Plan: The file tier and the archive descent run through the cataloger interface

**Branch**: `1700-file-tier-archive-catalogers` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)
**Input**: #1483 slice 3c-3. Base commit `890c212`.

## Summary

**The file tier** becomes one cataloger, `file_tier::FileTierCataloger`, in a new **resolved phase**. A resolved-phase cataloger is finalized after the components it depends on exist, with those components in `ctx.resolved`. `dispatch::run_resolved` runs the phase at the two points the file tier runs today: after the scan command's passes, and after each opened archive's scan. One definition replaces the two copies of the setup. Each difference between the copies is either a context value or the caller's choice to take or drop the counters.

**The archive descent** becomes part of one scan entry point, `scan_fs::scan(&ScanRequest)`. It runs the tree phase (`scan_path`) and then the descent; each member is scanned through the same tree phase and resolved phase. The scan command calls `scan_fs::scan` and `run_resolved` once each, and names neither `walk_file_tier` nor `archive::descend`.

Neither part's own logic changes: `walk_file_tier`, `descend`, `level` and `merge` are not edited.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only.
- Spec 1689's `scan_fs/catalog`.
- Spec 1693's `inputs::admit`.
- Spec 1699's `binary::ARCHIVES`.
- `scan_fs/file_tier`.
- `scan_fs/archive`.
- The `tar` crate (already a dependency) to build test tars.

**Zero new Cargo dependencies** (FR-018).
**Storage**: N/A. In process per scan; the descent's scratch directory is unchanged.
**Testing**: `cargo nextest` integration tests with baselines saved at the base commit; unit tests of the phase checks and the context; a mutation script; a timing script.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI.
**Performance Goals**: scan time within the base commit's run-to-run spread on two trees (FR-015).
**Constraints**:
- every document byte-identical;
- the file tier sees exactly the components it sees today at each site;
- no pass is moved.

**Scale/Scope**: about 9 source files and one new test file.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. A whole loss the measurement finds is recorded. A resolved-phase failure reaches C255 before anything reads the list. |
| IV. Type-driven correctness | Pass. The phase is declared and checked by `admit`. The member differences are one named method (`ScanRequest::for_member`). |
| V. Specification compliance | Pass. No new row. C93 to C97 and C168 are unchanged (D3 is found, not changed). |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Trees and tars are written by the tests, and runs use `--offline`. |
| VIII, IX. Completeness, accuracy | Pass. No component, file or archive is added or removed (FR-017). |
| X. Transparency | Unchanged. A predicted loss record is added only if the measurement finds a path; none was found by reading (research R6). |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check.** The design amends the spec in two places, and both edits are made:

- **FR-007 for the descent.** The descent is reached through the scan's entry point, which runs the interface. It is not a `Cataloger` itself (research R3 says why).
- **US3 scenario 1.** A missing scratch directory is already recorded in C252 as `unreadable` for every tar. The scenario becomes "unchanged, pinned by a test".

## Project Structure

### Documentation (this feature)

```text
specs/1700-file-tier-archive-catalogers/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/file-tier-and-descent.md
├── checklists/requirements.md
└── measurements/        # written during implementation
    ├── inputs-outputs.md     # FR-001
    ├── site-differences.md   # FR-002 (D1 to D6, each with a tree or the reason none can show it)
    ├── losses.md             # FR-003
    ├── resolved-sets.md      # FR-004 (what each site de-duplicates against)
    ├── timing.md, timing.sh  # FR-005, FR-015
    ├── baseline.md, predictions.md
    ├── execute-steps.md      # FR-016
    ├── mutations.md, mutate.py
    └── environment.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── catalog/mod.rs          # Phase, Cataloger::phase, CatalogContext.{resolved,file_tier}, ResolvedSet, for_resolved_phase
├── catalog/dispatch.rs     # run_resolved; contexts in tests
├── catalog/inputs.rs       # admit rejects a cataloger in the wrong phase's list
├── catalog/builtin.rs      # RESOLVED_CATALOGERS
├── catalog/facts.rs        # WALKER_STATS declared
├── file_tier/mod.rs        # FileTierCataloger, FileTierOptions, WALKER_STATS
├── walk_registry/mod.rs    # ReaderId::FILE_TIER
├── archive/mod.rs          # Rescan's doc comment only
└── mod.rs                  # ScanRequest, scan(), scan_member(); scan_path unchanged; tree-phase context gains the two fields
waybill-cli/src/cli/scan_cmd.rs  # FileTierOptions built and validated once; scan_fs::scan; run_resolved at the old point; lost_reader_status after it
waybill-cli/src/report/mod.rs    # context fields only
waybill-cli/tests/
├── file_tier_archive_catalogers.rs     # new: baselines, the phase checks, controls
├── fixtures/file_tier_archive_catalogers/
└── cataloger_reachability.rs           # no direct call to walk_file_tier or archive::descend from scan_cmd
docs/architecture/scanning.md, CHANGELOG.md, CLAUDE.md (one Recent Changes line, by hand)
```

**Structure Decision**: the cataloger lives in `file_tier/mod.rs`, and the entry point in `scan_fs/mod.rs`. No new module.

## Phases

1. **Measure and save baselines** at the base commit (FR-001 to FR-006):
   - inputs and outputs;
   - D1 to D6, each with a tree or a reason no tree can show it;
   - loss paths, predicted first;
   - the resolved sets at each site;
   - timing;
   - baselines and predictions.
   
   Re-check research R2's and R3's premises from the measurement. **Stop and report if D6 does not hold, or if any difference changes a document under the one definition.** Commit.
2. **Interface**: `Phase`, `ResolvedSet`, `FileTierOptions`, the two context fields, `run_resolved`, and the phase check in `admit`. Decide whether an entries-carrying resolved-phase output is `undeclared-fact` or needs a new reason (contract), before writing it.
3. **The cataloger**: `FileTierCataloger` and `WALKER_STATS`.
4. **The entry point and the callers**: `ScanRequest`, `scan`, `scan_member`, the scan command's two calls, `lost_reader_status` after the resolved phase, and `FileTierOptions` validated once (R7's predicted change to an invalid flag pair).
5. **Tests, mutations and timing on the branch**; the FR-016 list; docs, CHANGELOG and the CLAUDE.md line (by hand; `update-agent-context.sh` is not run, as in specs 1692 to 1699).
6. **Gate, PR, corpus regeneration and comparison.** File the two found-not-changed issues (research R7) after the measurement confirms them.

## Risks

- **The member's file tier sees a different set.** The member's run reads the member result straight from `scan_path`, as the closure did. A unit test runs a tar whose member has a file a reader claims and checks that it is not reported (the ROCm-wheel case from spec 1683, in miniature).
- **The scan's run reads a different set.** The run stays at the same statement, after propagation and before the CI- and test-scope passes. FR-014's search and the baselines guard it.
- **The exit status computed before a failure is appended.** `lost_reader_status` moves after the resolved phase. A mutation that moves it back is caught only if some test makes the resolved phase fail, so a synthetic resolved-phase cataloger that fails is part of the unit tests.
- **Root containment.** `mark_uncontained` (spec 1695) runs before the scan-site resolved phase, and `select_root` already seeds propagation at ~5632, so neither moves. A scan-site resolved-phase failure is kept out of root containment by rule: the phase produces no main module, and `run_resolved` enforces that (research R5). Tested in T017 with a synthetic failing cataloger beside an inferred root, which stays.
- **The archive budget is shared across levels.** `descend` keeps its `State`; `scan_member` does not descend itself (the recursion stays in `level`), so the budget is still counted once per scan.
- **Logs.** There is one more INFO line per opened archive (D4). The warning baselines capture WARN and above, so they are unchanged.
- **The walker audit.** `walk_file_tier` keeps its name and file, so the allowlist is unchanged, and `scripts/check-walker-audit.sh` runs in the gate.
- **Other callers.** `repo report` uses `read_all` and runs neither part. `merge.rs`'s test and `scan_fs` unit tests call `scan_path`, which keeps its signature.

## Complexity Tracking

None.
