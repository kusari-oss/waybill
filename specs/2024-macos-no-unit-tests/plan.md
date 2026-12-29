# Implementation Plan: macOS CI parts skip the waybill binary's unit tests

**Branch**: `macos-no-unit-tests` | **Spec**: `spec.md`

## Technical context

`cargo nextest run` takes cargo's target selection. `--lib --test '*'` builds each library's unit tests and every integration test target. The `waybill` binary is still built normally, because the integration tests run it (`CARGO_BIN_EXE_waybill`). The binary's own test harness, its 6,485 unit tests, is not built.

## Constitution check (4.2.0)

- **Pre-PR Verification:** the three commands and their passing conditions are unchanged, and the author still runs them locally. The section said CI executes exactly these commands, but CI's Linux lane is the only one that does: Windows runs clippy and `scan_windows_smoke`, and macOS now runs a subset. The constitution is amended to 4.3.0 (MINOR: the section's guidance is expanded with what each lane runs) to say so.
- **VII. Test Isolation:** unchanged.

## Design

- One line in ci.yml's macOS Tests step, with a comment that gives the measurement.
- The job's `#1952` comment no longer calls the run CPU-bound.
