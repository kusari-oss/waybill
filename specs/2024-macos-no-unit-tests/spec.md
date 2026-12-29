# Feature Specification: macOS CI parts skip the waybill binary's unit tests

**Feature Branch**: `macos-no-unit-tests`
**Created**: 2026-12-29
**Status**: Draft
**Input**: The maintainer (2026-12-29) chose this first among the levers on macOS compile time.

## The problem, measured

- On #2233, push to ready took 1,292 s. Its last check was macOS test part 1, which ran 986 s.
- A macOS part compiles only our three crates, since every dependency comes from main's cache, and that compile took 5.5 to 14 minutes. The same compile on 3 local cores took 59 s.
- **The runner swaps.** It has 3 CPUs and 7 GB of memory. The three large `rustc` processes peak at 5.75 GB (the binary's unit-test build), 3.72 GB (the binary) and 2.68 GB (`it`), and they build together. On CI, today's build used 696–752 MB of swap and took 717–759 s; without the unit-test build it used none and took 276–283 s (`measurements/results.md`).
- **The unit tests didn't catch macOS bugs.** In 200 failed CI runs over 5.5 months, every macOS-only unit-test failure was a timing test, and both real macOS-only catches came from integration tests.

## Clarifications

### Decided by the maintainer

- **D1** (2026-12-29): macOS parts stop building the binary's unit tests. A crate split comes next, as its own spec.

### Decided by default (agent), for review in the PR

- **D2, what macOS still runs:** the libraries' unit tests (`--lib`) and every integration test target (`--test '*'`), split three ways as before, and the doctests on part 1. macOS clippy still checks every target, unit tests included (`--all-targets`).
- **D3, the other lanes unchanged:** Linux's three parts run every test, the binary's 6,485 unit tests included, on every PR. Windows runs clippy over every target and `scan_windows_smoke`, as before.

## Requirements

- **FR-001**: ci.yml's macOS Tests step MUST run `cargo nextest run --workspace --lib --test '*'` with the same flags and partition as before.
- **FR-002**: No other lane's test command changes.

## Success criteria

- **SC-001**: `waybill-cli/tests/macos_lane.rs` checks FR-001 and FR-002, and each mutation in `measurements/mutations/mutations.py` fails it.
- **SC-002**: On this PR, each macOS part's compile is under 6 minutes, with every part passing.

## Out of scope

- Splitting `waybill-cli` into several crates.
- A larger macOS runner.
