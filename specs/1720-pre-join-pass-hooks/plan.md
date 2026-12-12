# Implementation Plan: Cataloger pass hooks, part 3b-1: the scan command's passes before the closure join

**Branch**: `1720-pre-join-pass-hooks` | **Date**: 2026-12-12 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1720-pre-join-pass-hooks/spec.md`

## Summary

Three changes, in this order.

1. **A fatal outcome that carries its cause** (clarification 3). `PassError` keeps the original error, and `into_anyhow` returns it unchanged, so a pass can end the scan with exactly today's output, `Caused by:` chain included (R5). Spec 1719's fatal errors render as before.
2. **Async passes** (clarification 1).
   - `Pass` gains defaulted `is_async` and `run_async`, and `PassState` gains `ASYNC`.
   - `admit` refuses an async pass in a state that is not async.
   - `run_passes_async` shares `run_passes`' bookkeeping.

   No existing pass, `Step`, list or place changes (R3).
3. **The group before the closure join becomes 24 declared passes** in `PreJoinState`, at `Place::Command`, in base order, ending at `Point(ClosureJoin)` (R1, R4).
   - **Four are async:** the deps.dev and ClearlyDefined enrichments.
   - **Five can end the scan:** alias map, source SBOM, user metadata, supplement, `--nix-eval-system`.
   - **Two write thread-local guards** into the state, and `execute` holds them to the end (R7).
   - **The closure join stays inline,** between this list and part 3a's (FR-002); spec 1721 moves it.

**Documents:** byte-identical everywhere. No C255 or C105 change, no log line moved, and the same stderr on all eight scan-ending sites (R9).

**Two spec facts were corrected here:**
- there are three thread-local installs, and the `--exclude-path` one stays in `execute` as configuration (R7);
- the binary cannot be pointed at a deps.dev or ClearlyDefined mock, so SC-004 is checked in process (R6).

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only.
  - spec 1704's `catalog/passes.rs`;
  - spec 1719's `cli/command_passes.rs` (`RootConfig`, `ClosureConfig`);
  - the moved helpers, unchanged where they live;
  - `tokio`, already the runtime: `JoinSet` inside the enrichments, `#[tokio::test]` for the unit tests;
  - `anyhow`, `thiserror`;
  - dev: `wiremock = "0.6"`, already a dev-dependency.

  **Zero new Cargo dependencies** (FR-013).
- **Storage:** none; in process per scan.
- **Testing:**
  - `cargo nextest` (the gate);
  - a new `tests/pre_join_passes.rs`, with baselines saved at `9620aa56` (R10);
  - `tests/cataloger_reachability.rs`, extended;
  - unit tests in `cli/pre_join_passes.rs` (including the mock-server network tests) and `catalog/passes.rs`;
  - the corpus through `public-corpus.yml`.
- **Target platform:** every host waybill builds on. The async variant adds no platform-specific code.
- **Project type:** CLI (the waybill binary).
- **Performance goals:** SC-007, within noise. The change adds moves of configuration values and 24 boxed futures per scan, and no per-component work (R11).
- **Constraints:**
  - byte-identical documents;
  - the same stub `nix` call log;
  - the same stderr, status and written files on the scan-ending sites;
  - the same requests from each network pass;
  - thread-local state installed and held on the emitting thread.
- **Scale:**
  - 24 passes and 1 point, in 1 new state;
  - 27 or 28 new `Resource` variants, 14 reused;
  - 2 trait methods, 1 const and 1 admission error;
  - 1 new run function; 2 `PassError` methods.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| X. Transparency (scan mode; III governs trace mode) | Pass. Every site that ends the scan today still ends it, before any document is written, at the same point and with the same error, cause chain included (R5). The built-in list is admitted with a panic on refusal, as part 3a's is. |
| IV. Type-driven correctness | Pass. Async-ness is a declared property that `admit` checks, not a convention. The original error is carried typed, not as a string. Resources are enum variants. |
| V. Specification compliance | Pass. No new row; no document change. |
| VII. Test isolation | Pass. The new tests need no privilege, and the deps.dev response handling the passes exercise is covered by unit tests against local mock servers (R6). |
| VIII. Completeness, IX. Accuracy | Pass. Byte-identical documents (SC-002). |
| X. Transparency, messages | Pass. Every operator-facing message, including each cause chain, is unchanged. |
| XI, XII. Enrichment | Pass. The sources, their switches and their offline behaviour are unchanged; each network pass declares its switches (FR-003a). |
| Pre-PR verification | The full gate with default features, plus the corpus dispatch. |

**After design:** no violation; no complexity entry needed.

## Project Structure

### Documentation (this feature)

```text
specs/1720-pre-join-pass-hooks/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/pre-join-passes.md
├── checklists/requirements.md
└── measurements/
    ├── steps.md          # the group at the base: each step, lines, reads, writes, the suites that pin it
    ├── awaits.md         # FR-003: what each network step awaits (R3's reading, with line references)
    ├── predictions.md    # every expected change before the code changes (expected: none)
    ├── moves.md          # R6: each network pass's body against its base lines
    ├── scan_ending.sh/.md  # SC-003: base against branch, the eight sites and their control
    ├── mutate.py, mutations.md  # SC-006
    └── timing.sh, sdk-after.md  # SC-007
```

### Source code

```text
waybill-cli/src/
├── cli/
│   ├── scan_cmd.rs           # the group replaced by: fill PreJoinState, admit, run_passes_async, take back
│   ├── pre_join_passes.rs    # new: PreJoinState, 24 passes, PRE_JOIN_PASSES, list(), unit and mock tests
│   └── mod.rs                # declares the module
└── scan_fs/catalog/passes.rs # ASYNC, is_async, run_async, PassFuture, run_passes_async, AsyncPassAtSyncPlace,
                              # PassError::{fatal_from, into_anyhow}, new Resource variants
waybill-cli/tests/
├── pre_join_passes.rs        # new: the eight sites, the control, two stub-nix closure cases; base baselines
└── cataloger_reachability.rs # extended with the base commit's call lines as the control
```

**Structure decision:**
- **A module of its own.** The passes go in a new module beside `command_passes.rs` rather than inside it. The two states differ, and spec 1721 decides how they meet.
- **Helpers stay put.** Each helper keeps its logic where it is. Two signatures change from `&ScanArgs` to the config they read: `warn_if_root_heuristic_outranked` takes `&RootConfig`, and `build_pkg_alias_map` takes the flag values. Both are mechanical.

## Order of work

**Steps 1 to 3 are on the base commit's production code. None changes a document.**

1. **Inventory (FR-001).** Write `measurements/steps.md` from `9620aa56`: each step with its lines, reads and writes, confirming R1's 24 passes and R2's list of what stays. Name the committed suites that pin each pass. Write `measurements/awaits.md` (FR-003). Confirm three things:
   - no pass in the group can fail and continue (FR-010);
   - `ExtractedImage` is read after the list only by being held;
   - pass 16 needs only the layer map.
2. **Baselines.** Write `tests/pre_join_passes.rs` and save its baselines at the base commit (R10). Save non-log stderr, status and files for the eight sites; three formats and sorted INFO and WARN lines for the control; and the stub `nix` call logs for the two closure cases.
3. **Predictions.** Write `measurements/predictions.md`: no document, C255, C105 or log-line change, and the test changes R9 lists.
4. **The fatal outcome with a cause.** Add `fatal_from` and `into_anyhow`, and change the derives. Unit tests: the original chain is returned unchanged, and a message-only error renders as before. **The full suite must be byte-identical.**
5. **Async passes.** Add `ASYNC`, `is_async`, `run_async`, `PassFuture`, the admission check and `run_passes_async`, with `run_passes` moved onto the shared helpers. Unit tests:
   - refusal in a sync state;
   - `run` unreachable;
   - fatal and recoverable handling in `run_passes_async`, with `run_passes` as the control.

   **The full suite must be byte-identical.**
6. **The interface.** The new `Resource` variants, and the two helper signatures.
7. **The move.** `PreJoinState`, the 24 passes, the list, and `execute` running it, taking values back and holding the guards. **The full suite must be byte-identical,** and the new suite must match its base baselines exactly: stderr, status, files, formats, log lines and `nix` call logs.
8. **The network tests (SC-004).** Mock-server unit tests for the four network passes, and `measurements/moves.md`.
9. **Order (FR-009).** Check R8's table against the code. Each constraint is data flow, or an anchor with its reason in the pass's doc comment. No swap sweep.
10. **Reachability and mutations.** Extend the reachability test with its base control. Run `mutate.py` against R10's targeted suites only. Each of the 24 passes is made a no-op, each anchor removed, and each fatal path made non-fatal.
11. **Scan-ending, corpus, timing and the gate.**
    - `scan_ending.sh` against both release binaries.
    - Dispatch the corpus.
    - Time the SDK and a stub closure scan in alternating rounds, using a bash script that records each run's binary.
    - Add the CHANGELOG entry and the CLAUDE.md "Recent Changes" entry, by hand; `update-agent-context.sh` is not run.
    - Run the gate, then open the PR.

## Complexity Tracking

None.
