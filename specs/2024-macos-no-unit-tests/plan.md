# Implementation Plan: macOS CI parts skip the waybill binary's unit tests

**Branch**: `macos-no-unit-tests` | **Spec**: `spec.md`

## Technical context

`cargo nextest run` takes cargo's target selection. `--lib --test '*'` builds each library's unit tests and every integration test target. The `waybill` binary is still built normally, because the integration tests run it (`CARGO_BIN_EXE_waybill`). The binary's own test harness, its 6,485 unit tests, is not built.

## Constitution check (4.2.0)

- **Pre-PR Verification:** unchanged. The three commands are what the author runs locally, and CI still runs them exactly on Linux. macOS has always added its own lane; it now runs a subset of the tests.
- **VII. Test Isolation:** unchanged.

## Design

- One line in ci.yml's macOS Tests step, with a comment that gives the measurement.
- The job's `#1952` comment no longer calls the run CPU-bound.
