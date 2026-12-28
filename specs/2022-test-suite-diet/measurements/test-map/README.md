# Which tests a change can affect: measured, then replayed

Spec 2022 asked whether a change could run only the integration tests it
can affect. This directory measures which functions each `it` test file
executes, then replays the last 40 merged PRs (#2145 to #2215) against that
map. Map measured at c47612772 on macOS (18 cores), 2026-12-28.

- `build.sh` builds the instrumented `it` binary and `waybill` into
  `target/cov` (cargo-llvm-cov, `llvm-tools-preview`).
- `run_all.sh` runs each of the 526 test modules under coverage, four at a
  time (445 s), and writes `out/<file>.tsv`: every function it executed,
  with its source span. `out/` is not committed (89 MB); re-run to regenerate.
- `replay.py <commit>` maps each PR's changed lines at its base to the
  enclosing function (`fnspans.py`) and selects the test files that ran it.
  Rules: a change to `tests/<file>.rs` or its fixtures selects that file; a
  `mod` line added to `it.rs` selects that file; a `tests/common/<helper>`
  change selects the files that use it; `tests/common/mod.rs`, Cargo files,
  build scripts and `.cargo/` select everything; a function no test executes,
  a comment, a `use` line or a `#[cfg(test)]` module selects nothing; any
  other line outside a function selects every test that ran that file.

## Result (`replay.out`)

| PRs | Share of the suite's test time a scoped run would have run |
|---|---|
| 14 that change no source or test (docs, scripts, workflows) | 0% |
| 26 spec PRs that change code | 97.5% to 99.1% (one, #2171, 77.8%) |
| 2 (`tests/common/mod.rs`, `Cargo.toml`) | 100% |

Median 98.0%. Every scan goes through every reader's entry point:
`helm.rs::read`, `npm/mod.rs::finalize` and `scan_cmd.rs::resolve_dispatch`
are each executed by over 400 of the 523 test files whether or not their
reader finds anything, and almost every spec changes one of those paths.
So change-scoped selection saves nothing for a code change, and spec 2022
does not build it (Mike's decision, 2026-12-28). A line-level map might
separate "the reader looked" from "the reader parsed"; that is untested.

One unexplained failure during the coverage run: `scan_determinism::d3`
failed to spawn `waybill` (ENOENT) with four test files running at once. It
passed 6 of 6 alone, in both builds; nothing rebuilt the binary. It failed
before any comparison, so it is not a determinism result.
