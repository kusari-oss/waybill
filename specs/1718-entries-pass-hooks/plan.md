# Implementation Plan: Cataloger pass hooks, part 2b: the outer function's entries stage

**Branch**: `1718-entries-pass-hooks` | **Date**: 2026-12-11 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1718-entries-pass-hooks/spec.md`

## Summary

Two changes, in this order.

1. **A cataloger an operator flag keeps out reads as "not produced"** (US1).
   - `FlagState` is built once, in `scan_cmd`, and carried by `ScanRequest` and `CatalogContext`, where it replaces `no_binary_scan`. The pilot's two `skip_*` booleans and `binary::read`'s unreachable `all` return give way to `kept_out_by`.
   - A new `CatalogerStatus::KeptOut` makes a consumer read `NotProduced` and record nothing.
   - Only the walked pilot was wrong (`go_binary`, the binary tier). The closure and file-tier catalogers run and return nothing when not asked for (research R3).
2. **The entries stage is 13 declared passes** (US2), in base order, at a new `Place::JoinedEntries` that holds `FixedPoint::BinaryJoin` (R1, R2).
   - Three passes declare a cataloger, each where its output joins: `binary-join` (`binary`), `installed-lib-resolve` (`installed-lib`) and `licence-attach` (`licence_files`) (R4).
   - The summaries (C228, the two coverage wire forms, `test_scope::Inputs`, `inventory_evidence`) are computed after the passes (R6).

**Documents:** byte-identical, except the predicted C255 entries (and C105 names) on the 14 scans of R7. One assertion test changes by prediction (R7).

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only. Spec 1704's `catalog/passes.rs`, spec 1717's `catalog/inputs.rs` (`input_state`, `CatalogerStatus`), spec 1703's `catalog/selection.rs` (`FlagState`), and the stage's existing helpers. **Zero new Cargo dependencies** (FR-013).
- **Storage:** none; in process per scan.
- **Testing:**
  - `cargo nextest` (the gate);
  - a new `tests/joined_entry_passes.rs`, with flag variants and baselines saved at the base;
  - `tests/cataloger_reachability.rs`, extended;
  - unit tests in `scan_fs/joined_entry_passes.rs`, `catalog/dispatch.rs` and `catalog/inputs.rs`;
  - the corpus through `public-corpus.yml`.
- **Target platform:** every host waybill builds on. The OS-claim inode field stays `#[cfg(unix)]`, as today.
- **Project type:** CLI (the waybill binary).
- **Performance goals:** SC-006, within noise on the ROCm SDK. Nothing is removed or added at run time, so no change is predicted.
- **Constraints:** byte-identical documents outside R7. `scan_cmd::execute` changes only by hoisting the `FlagState` construction and passing it on.
- **Scale:** 13 passes, 1 point, 1 new place and state, 18 new `Resource` variants, 1 new status, and 2 struct fields (`ScanRequest.flags`, `CatalogContext.flags`) across 3 and 19 construction sites.

## Constitution Check

| Principle | Status |
|---|---|
| III. Fail closed | Pass. A refused built-in list panics (unit-tested); a pass declaring an input its place does not carry is refused. A kept-out cataloger is not a failure, because the operator asked for it, and an absent output is never filled in. |
| IV. Type-driven correctness | Pass. `KeptOut` is an explicit variant, not an absent entry that would mean two things. `input_state` stays an exhaustive match, and the new resources are enum variants. |
| V. Specification compliance | Pass. No new row. C255 gains entries of existing reasons from `pass:` catalogers, which its mapping row already describes (spec 1717). |
| VIII. Completeness, IX. Accuracy | Pass. No component is lost or added: byte-identical outside C255 and C105 on R7's scans. |
| X. Transparency | Pass. A stage that ran without part of a cataloger's output says so once, where that output joins. A flag's exclusion is the operator's request, and C153 (`--no-binary-scan`) already states it. |
| Pre-PR verification | The full gate, default features, plus the corpus dispatch. |

**After design:** no violation; no complexity entry needed.

## Project Structure

### Documentation (this feature)

```text
specs/1718-entries-pass-hooks/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/joined-entry-passes.md
├── checklists/requirements.md
└── measurements/
    ├── steps.md          # the stage at the base: each step, lines, reads, writes
    ├── predictions.md    # every document and assertion change, before the run
    ├── swaps.py/.json/.md       # FR-009: 12 adjacent swaps
    ├── order_deps.py/.md        # FR-008: splice → append; archives earlier
    ├── mutate.py, mutations.md  # SC-005
    └── timing.sh, sdk-after.md  # SC-006
```

### Source code

```text
waybill-cli/src/
├── cli/scan_cmd.rs              # FlagState hoisted, passed in ScanRequest
├── report/mod.rs                # CatalogContext.flags = FlagState::DEFAULT
└── scan_fs/
    ├── mod.rs                   # ScanRequest.flags; scan_path_with builds the
    │                            # state, runs the list, computes the summaries
    ├── joined_entry_passes.rs   # new: JoinedEntryState, 13 passes (thin wrappers), list
    ├── binary/mod.rs            # read() loses its mode parameter and `all` return
    ├── catalog/
    │   ├── mod.rs               # CatalogContext.flags replaces no_binary_scan
    │   ├── inputs.rs            # CatalogerStatus::KeptOut
    │   ├── dispatch.rs          # finalize_all: Deselected → KeptOut → Lost
    │   └── passes.rs            # Place::JoinedEntries; BinaryJoin's place; resources
    └── package_db/mod.rs        # build_pilot_registry uses kept_out_by; skip_* removed
waybill-cli/tests/
├── joined_entry_passes.rs       # flag variants, base baselines
├── cataloger_reachability.rs    # extended
└── cataloger_selection.rs       # s1703 expectations updated by prediction (R7)
```

**Structure decision:** thin wrappers in one new module, as `entry_passes.rs` (spec 1704) and `component_passes.rs` (spec 1717) did. The helpers keep their logic where it lives.

## Order of work

**Steps 1 to 3 are on the base commit's production code. None changes a document.**

1. **Inventory (FR-002).** Write `measurements/steps.md` from `5d6bb9b0`: each step with its lines, reads and writes, confirming R1's 13 passes and 5 summaries. Then check R6's evidence for each summary that moves.
2. **Baselines.** Write `tests/joined_entry_passes.rs` and save its baselines at the base commit:
   - two trees (installed libraries with binaries, from `tests/common/installed_lib.rs`; an archive, from `tests/common/archives.rs`);
   - six variants: default, `--no-binary-scan=all`, `--no-binary-scan=go`, `--no-package-db`, `--catalogers=-binary`, `--catalogers=-licence_files`;
   - plus `--catalogers=-installed-lib` on the first tree.
3. **Predictions.** Write `measurements/predictions.md` from R7. List every baseline and assertion expected to change, with the exact entries, before any code changes.
4. **US1.** `FlagState` carried; `KeptOut`; `finalize_all`'s precedence; `build_pilot_registry` on `kept_out_by`. Unit tests: a kept-out producer read as `NotProduced` and recording nothing, for `go` and `all`, with a deselected producer as the control. **The full suite must stay byte-identical.**
5. **The interface.** `Place::JoinedEntries`, `BinaryJoin`'s place, and the new resources. Update the part 1 tests that name `BinaryJoin`'s place.
6. **The move (US2).** `JoinedEntryState`, the 13 wrappers, the list with the point, and `scan_path_with` running it and computing the summaries. **The full suite must be byte-identical except R7's predicted changes**, which are then regenerated and diffed against the predictions.
7. **Order (FR-008, FR-009).** `swaps.py` (12 pairs) and `order_deps.py` (two dependencies), one suite each. Pin each real dependency with a test that has a reversed control. If the archive-order dependency shows in no committed tree, build the tree R8 describes.
8. **Reachability, mutations and docs.** The reachability test with its base control; `mutate.py` (kept-out status, each declaration, the point anchor, the summaries' positions, the two order dependencies, and each of the 13 passes removed from the list); and a sentence in the C255 mapping row naming the three declaring passes.
9. **Corpus, timing and the gate.** Dispatch the corpus; SDK timing in alternating rounds, run by a bash script that records each run's binary; the CHANGELOG entry and CLAUDE.md "Recent Changes" (hand-written); the gate. Then the PR.

## Complexity Tracking

None.
