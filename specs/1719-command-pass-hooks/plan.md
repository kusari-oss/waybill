# Implementation Plan: Cataloger pass hooks, part 3a: the scan command's passes after the closure join

**Branch**: `1719-command-pass-hooks` | **Date**: 2026-12-12 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1719-command-pass-hooks/spec.md`

## Summary

Two changes, in this order.

1. **A fatal pass outcome** (clarification 1).
   - `PassError` gains `PassErrorKind::{Recoverable, Fatal}`, as `CatalogError` has.
   - `run_passes` returns `Result<(), PassError>` and stops at a fatal error, recording nothing.
   - Its three existing callers propagate the error through their error types (research R3). No built-in pass at those places returns one, so no document changes.
2. **The scan command's group after the closure join becomes 24 declared passes** at `Place::Command`, in base order, in a new `CommandState` and list (`cli/command_passes.rs`). The list holds both fixed points: it starts with `ClosureJoin`, and `ResolvedPhase` stands before `resolved-phase` (R1, R2, R4).
   - Three passes may end the scan: `root-contents-verdict`, `root-cpes`, `resolved-phase`.
   - The operator filters are passes (clarification 2).
   - No pass declares a cataloger input (R5).
   - Summaries of the final state are computed after the list (R8).

**Documents:** byte-identical everywhere, with no C255 or C105 change predicted (R5). Three INFO lines are emitted later; text, payload and condition are unchanged (R8).

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only.
  - spec 1704's `catalog/passes.rs` (`Pass`, `admit`, `run_passes`, `Place::Command`, the points);
  - spec 1692's error-kind model;
  - the moved helpers, unchanged where they live;
  - `thiserror`, `anyhow`.

  **Zero new Cargo dependencies** (FR-014).
- **Storage:** none; in process per scan.
- **Testing:**
  - `cargo nextest` (the gate);
  - a new `tests/command_passes.rs`, with baselines saved at `d94b93ab` (R9);
  - `tests/cataloger_reachability.rs`, extended;
  - unit tests in `cli/command_passes.rs` and `catalog/passes.rs`;
  - the corpus through `public-corpus.yml`.
- **Target platform:** every host waybill builds on.
- **Project type:** CLI (the waybill binary).
- **Performance goals:** SC-006, within noise on the ROCm SDK and on one `--nix-closure` stub scan. The moves add a few owned copies of operator configuration and no work per component, so no change is predicted.
- **Constraints:** byte-identical documents; the same stub `nix` call log; the same messages and exit statuses on the scan-ending cases.
- **Scale:**
  - 24 passes and 2 points; 1 new place state;
  - 30 new `Resource` variants, 4 reused;
  - 1 new error kind; 1 new `PackageDbError` variant; 4 `run_passes` call sites.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| III. Fail closed | Pass. A fatal pass error ends the scan before any document is written; at every place it propagates rather than being dropped (R3). A refused built-in list panics. |
| IV. Type-driven correctness | Pass. The error kind is an enum, not a message convention, and the three callers match on a typed error. Resources are enum variants. |
| V. Specification compliance | Pass. No new row; no document changes. |
| VIII. Completeness, IX. Accuracy | Pass. No component, edge or annotation is added or lost: byte-identical (SC-002). |
| X. Transparency | Pass. The operator-facing messages are unchanged, and a fatal error still names its cause in one line. |
| Pre-PR verification | The full gate with default features, plus the corpus dispatch. |

**After design:** no violation; no complexity entry needed.

## Project Structure

### Documentation (this feature)

```text
specs/1719-command-pass-hooks/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/command-passes.md
├── checklists/requirements.md
└── measurements/
    ├── steps.md          # the group at the base: each step, lines, reads, writes, and the test that exercises it
    ├── predictions.md    # every expected change before the code changes (expected: none)
    ├── scan_ending.md    # SC-003: base against branch, message, status, files
    ├── mutate.py, mutations.md  # SC-005
    └── timing.sh, sdk-after.md  # SC-006
```

### Source code

```text
waybill-cli/src/
├── cli/
│   ├── scan_cmd.rs           # the group replaced by: fill CommandState, admit, run_passes?, take back, summaries
│   └── command_passes.rs     # new: CommandState, 24 passes (thin wrappers), COMMAND_PASSES, list(), unit tests
└── scan_fs/
    ├── catalog/passes.rs     # PassErrorKind; PassError constructors; run_passes -> Result; new Resource variants
    ├── package_db/mod.rs     # read_all_with propagates; PackageDbError::Pass
    └── mod.rs                # scan_path_with propagates (two calls)
waybill-cli/tests/
├── command_passes.rs         # new: scan-ending cases, --no-nixpkgs-security, filters with the file tier, base baselines
└── cataloger_reachability.rs # extended with the base commit's call lines as the control
```

**Structure decision:** thin wrappers in one new module, as `entry_passes.rs`, `component_passes.rs` and `joined_entry_passes.rs` did. It lives in `cli/` because its passes read operator configuration (R2). The helpers keep their logic where it is.

## Order of work

**Steps 1 to 3 are on the base commit's production code. None changes a document.**

1. **Inventory (FR-001).** Write `measurements/steps.md` from `d94b93ab`: each step with its lines, reads and writes, confirming R1's 24 passes and R8's summaries. For each pass, name the committed test that exercises it (R9). Confirm `orphan-reasons` adds no external reference (R8) and that the file tier cannot fail fatally (R4).
2. **Baselines.** Write `tests/command_passes.rs` and save its baselines at the base commit (R9's four cases, three formats each). Save stderr, exit status, the files written and, for closure scans, the stub `nix` call log.
3. **Predictions.** Write `measurements/predictions.md`: no document, no C255, no C105 change. The INFO lines that move are listed (R8). The test changes are listed too: compile-level changes to tests that build `PassError` directly, and none in assertions.
4. **The fatal outcome.** `PassErrorKind`, the constructors, and `run_passes -> Result`, with its three callers propagating it. Unit tests: a fatal error stops the list and records nothing, with a `may_fail` recoverable error as the control. **The full suite must be byte-identical.**
5. **The interface.** The new `Resource` variants.
6. **The move.** `CommandState`, the 24 wrappers, the list with its two points, and `execute` running it and computing the summaries after it. **The full suite must be byte-identical**, and the new suite must match its base baselines exactly, including stderr, status and the `nix` call log.
7. **Order (FR-010).** Check R7's table against the code. Each constraint must be expressed as data flow or an anchor with its reason in the pass's doc comment. No swap sweep.
8. **Reachability and mutations.** Extend the reachability test with its base control. Run `mutate.py`, making each of the 24 passes a no-op and mutating each anchor and fatal path, against R9's targeted suites only.
9. **Corpus, timing and the gate.** Dispatch the corpus. Time the SDK and a stub closure scan in alternating rounds, using a bash script that records each run's binary. Add the CHANGELOG entry and CLAUDE.md "Recent Changes" (hand-written). Run the gate, then open the PR.

## Complexity Tracking

None.
