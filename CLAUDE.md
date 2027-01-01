# waybill Development Guidelines

## Spec notes

Per-spec implementation notes, newest first, are in
[`docs/development/spec-notes.md`](docs/development/spec-notes.md): the
technologies each spec used and what each one changed, by file and function.
Search it (`grep -n '<spec number>' docs/development/spec-notes.md`) rather
than reading it whole. It was this file's "Active Technologies" and "Recent
Changes" sections, 374 KB of 388 KB, which every session loaded before
doing anything. Add a spec's note at the top of its "Recent Changes",
except in a stack of PRs (below). `make verify-local`'s doc-impact report
notes a branch that changes code without one, and lists the document lines
naming what the branch changes (`docs/development/verify.md`, step 0b).

In a stack of PRs (each branch merging the one below it, each landing by
squash), notes added next to each other conflict after every land, which puts
each later PR out of date and costs it a merge and a CI cycle (tested
2026-12-24: notes at the top made the second and third layers out of date).
So in a stack, each layer's note sits two of main's entries below the previous
layer's note, and one PR after the stack lands puts the notes back in order.
The rules a review is held to are main's, never the PR's own copy, so a change
to this rule lands before the stack it is for.

## Feature flags

- **`ebpf-tracing`** (off by default; milestone 020): gates the user-space
  eBPF integration that powers `waybill trace`. When off (the default
  everywhere — local dev, default CI lanes), aya/aya-log/libc are dropped
  from the dep graph and nightly + bpf-linker are not required. When on
  (Linux + `--features ebpf-tracing`), build the kernel-side artifact
  first via `cargo run -p xtask -- ebpf`, then test with
  `cargo test --workspace --no-fail-fast --features ebpf-tracing`. Local pre-PR
  opt-in: `WAYBILL_PREPR_EBPF=1 ./scripts/pre-pr.sh`. CI runs the
  feature-on path in the dedicated `lint-and-test-ebpf` job, which since
  2026-12-10 runs only when dispatched (`gh workflow run ci.yml --ref
  <branch>`): a known issue, #1322 (its container harness's #1185 control
  fails, and it filed 19 of 20 "main is red" issues in a month). See
  `specs/020-ebpf-feature-gate/contracts/feature-flag.md` for the full
  contract.

### Gradle transitive resolution (m235; Phase 3 US1 live on main)

The `--gradle-resolve` opt-in flag enables the m235 subprocess tier
of the Gradle resolution ladder — invokes `./gradlew :sub:dependencies
--no-daemon` per subproject × configuration and parses the ASCII-tree
output into transitive edges. Default configurations resolved:
`runtimeClasspath` + `testRuntimeClasspath` (per clarify Q1). Without
the flag, waybill falls back to m106 lockfile reading (byte-identical
pre-m235 behavior; FR-009).

Companion flags: `--gradle-daemon` (opts out of `--no-daemon` default),
`--gradle-resolve-buildscript` (also resolves plugin classpath),
`--gradle-timeout-secs <N>` (default 300), `--gradle-extra-configurations
<c>` (repeatable). All 4 require `--gradle-resolve`.

The US2 cache reader (`gradle/cache_reader.rs`) reads the host's Gradle
cache only with `--gradle-host-cache`, and then only adds to the static
tier's graph (spec 1987, #2120). Spec:
`specs/235-gradle-transitive-ladder/spec.md`.

### eBPF toolchain pin (m234)

The `bpf-linker` version consumed by every eBPF build site is pinned
in a single file — `.github/env/bpf-linker.env`. All CI install sites
route through `.github/actions/install-bpf-linker/` (composite action).
Un-pin by editing the env file; verify locally with
`scripts/verify-ebpf.sh`. A daily canary
(`.github/workflows/ebpf-canary.yml`) tests `latest` bpf-linker and
auto-opens a deduped GitHub issue on regression.

Since m896 it also builds the **pinned** version as a control whenever
the target build fails, and reports under one of two titles depending on
which the evidence supports: `[canary] bpf-linker eBPF build regression`
(control passed, target failed) or `[canary] the eBPF canary cannot run`
(both failed, or the run never reached the build). Attribution reads
build outcomes only — never step position or error text. A green run
additionally requires the artifact to exist, and only runs on the default
branch may write to issues. Full flow:
`docs/development/ebpf-toolchain.md`.

## Project Structure

```text
src/
tests/
```

## Commands

### Pre-PR verification (MANDATORY)

Before opening any PR, ALL FOUR of these MUST pass locally — not one,
not a subset, ALL FOUR (constitution 5.1.0, spec 1658, #2265):

1. `cargo clippy --workspace --all-targets` — zero errors
2. `cargo clippy -p waybill --no-default-features -- -D warnings` — the
   build without default features (no registry pull) compiles, zero warnings
3. `cargo nextest run --workspace --no-fail-fast --color never` — the
   `Summary [ … ] N tests run: N passed[ (S slow)][, K skipped]` line, naming no failure
4. `cargo test --workspace --doc` — every doctest suite `ok. N passed; 0 failed`

Nextest runs test binaries in parallel; `cargo test` ran them one at a
time (measured 124 s against 352 s, median of 3, same machine). Nextest
does not run doctests, hence step 4. `--color never` is load-bearing: CI
sets `CARGO_TERM_COLOR=always`, which would put escape codes inside the
summary line the gate matches. Install with `brew install cargo-nextest`
or `cargo install cargo-nextest --locked`; `pre-pr.sh` refuses to run
without it rather than falling back to `cargo test`.

`./scripts/pre-pr.sh` runs them in order and exits non-zero on the
first failure — preferred over invoking them by hand so the flag
set stays aligned with CI.

These are the exact commands CI runs (`.github/workflows/ci.yml`) on Linux, on the
exact compiler. macOS's test parts run `--lib --test '*'`, all but the
binary's unit tests, whose build made the 7 GB runner swap (spec 2024), and
the Windows lane runs clippy and `scan_windows_smoke`. No invocation names a
toolchain, so all resolve through `rust-toolchain.toml`. They carried `+stable` until #1189, which
overrode the pin and silently ran the gate on whatever the stable channel
was that day — 1.99.0 locally and in CI while the pin said 1.98.1. Do not
reintroduce a `+toolchain` argument here; it is the one thing that can make
this sentence false again.

The compiler is pinned in `rust-toolchain.toml` (workspace root) so that
"exact" is true of the toolchain as well as the flags. Without it, CI
resolved `stable` on the day of the run while a developer resolved whatever
their last `rustup update` fetched. When stable moved 1.97.0 → 1.98.1, the
local `target/` ended up holding artifacts from both compilers and three
doctest targets failed with `error[E0514]: found crate ... compiled by an
incompatible version of rustc`; the tree had to be cleaned and rebuilt.
Bumping the pin is a deliberate edit, and costs a full rebuild by design.
`waybill-ebpf` keeps its own dated nightly pin in `waybill-ebpf/rust-toolchain.toml`,
read by every eBPF build site — see #904, #1089.
`cargo test -p waybill` alone is insufficient: it does not run clippy,
and clippy's `--all-targets` enforces `clippy::unwrap_used` inside
`#[cfg(test)]` modules too (the `waybill-cli` crate root deny'ies it
per Constitution Principle IV). Test code that uses `.unwrap()` must
be guarded with:

```rust
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
```

matching the existing convention throughout `waybill-cli/src/trace/`.

If you open a PR without running these two commands clean, CI will
reject it. Do not cite a passing per-crate `cargo test` as evidence
of CI-readiness — they are not equivalent.

**Check the gate's own exit status, not a pipeline's.** A shell
pipeline reports the status of its *last* command, so
`./scripts/pre-pr.sh | grep ... | awk ...` reports awk's — a
successful filter over the output of a script that died at clippy.
Both halves of the fix are one command, because the four-step version of
it kept losing to the one-step broken form:

```sh
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

`scripts/gate.sh` runs the command to a log, exits with the command's own
status, and appends `GATE_EXIT=` / `GATE_RESULT=` as the log's last lines —
so a caller who pipes it and loses `$?` can still recover the verdict from
the log. `--expect` is the positive signal, and is repeatable: a gate that
exits 0 without printing it **fails**. Mutation tests for both behaviours
are in `waybill-cli/tests/release_gates.rs`.

Assert on a **positive** signal, never on absence: the
`>>> all pre-PR checks passed.` line, nextest's `Summary` line (which the
second `--expect` requires to name at least one passed test and no
failure), and the doctest `test result: ok. N passed; 0 failed` lines. The absence of the word
FAILED is not evidence — a build that never compiled also contains no
failures, and its summary (`targets= passed= failed=`) reads like a
formatting quirk rather than the alarm it is.

**And never pipe a check through `head`.** It truncates the evidence the
conclusion rests on, and it can wedge the producer. Both happened in one
session: `grep -rn <symbol> | head` showed only test-module hits and became
the claim "this function has no production caller" — the caller sorted
eleventh — and `cargo test --workspace | grep ... | head -30` closed the pipe
mid-run, stalling cargo at exactly 30 results in a way that reads as a hung
suite. A conclusion of the form "X does not exist" or "N of these" is a
statement about the *whole* output; `head` makes the output a sample. Pipe to
`wc -l`, `sort -u`, or a file and read the count.

The general form: **a check that did not run looks identical to a
check that passed.** Verify what is claimed, not a proxy for it —
counts and content, not exit codes and "it compiled". Checking the
status of a script that compares content is exactly right; that is
what a gate is. Checking a status when nothing compared content is
not a check at all.

### Integration tests are one binary (#1714)

`waybill-cli/tests/it.rs` compiles every `tests/*.rs` file as a module of one
test binary, `it`. Built as 523 binaries, each test shard linked waybill 523
times; one binary built in 66–68 s against 116–117 s on the same machine. A
new test file needs a `mod <file>;` line in `it.rs`:
`it::every_test_file_is_compiled` fails until it has one. Shared helpers are
declared once there, so a file writes `use crate::common;`, not `mod common;`.
The binaries CI runs by name (`public_corpus`, `ghc_boot_libraries_db`,
`scan_windows_smoke`, `cisa_2026_signing`, `triple_format_perf`,
`dual_format_perf`) are separate `[[test]]` targets in `waybill-cli/Cargo.toml`.

One file's tests: `cargo nextest run -p waybill --test it -E 'test(/^npm_truth_ii::/)'`.
A test's ID is `waybill::it <file>::<test>`. Run the suite with nextest, which
gives each test its own process; `cargo test` would run all of them as threads
of one process.

### Writing integration tests (spec 2022)

An audit of all 541 test files found that the waste was repeated work, not
tests that should not exist. Three rules keep it out:

- **A new test says what it checks that no existing test does.** Before
  adding one, find the test that already scans this input or asserts this
  property. Add its assertion there rather than scanning again.
- **A golden helper scans once.** The saved baseline is the repeat check: a
  scan whose output varies fails against it on the run where it varies.
- **Determinism is checked once per fixture family**, in one test, or in
  `scan_determinism.rs`. Never in a loop every case runs.
- **One scan per input, checked by every case.** Tests that need the same
  scan (same tree, arguments and environment) are one test that scans
  once and runs each case as a named check (`common::checks::run`); a
  determinism check is one 3-scan test per file, not a repeat in every case.
- **No `waybill` run for what the library computes.** The parity report is
  `common::parity::report_json`, in-process.
- **A test's output goes in a `tempfile::tempdir()`**, never a name under
  `std::env::temp_dir()`, which is never removed.
- **A test that needs a real tool no per-change lane has** (`nix`) is
  `#[ignore = "<reason>"]`d, fails rather than skips when the tool is
  missing, and is added by exact name to `public-corpus.yml`'s scheduled
  step with its pass count. That step and "Determinism suite" are where
  `scan_determinism`'s seven 20-scan cases run too.

`scripts/check-test-hygiene.py`, in `pre-pr.sh` and CI, fails on a repeat
loop or `SCANS`/`REPEATS` constant, a path under a real home directory, or a
`#[test]` that returns early on an unset environment variable without
`#[ignore = "<reason>"]`, unless `waybill-cli/tests/test-hygiene.allowlist`
lists it with a reason. `make verify-local` also fails an integration test
that runs waybill more than 6 times, unless `waybill-cli/tests/scan-budget.tsv`
allows it with a reason: a debug waybill run by a nextest test records the test
(`record_invocation`, `target/invocation-count/`). The count is exact; a test's
time is not, varying up to 4.4x between identical runs.

### `.cargo/config.toml`: macOS debug-info packing (spec 1661)

On macOS, cargo's default `split-debuginfo = "unpacked"` left about 31,100 new
`*.rcgu.o` files in `target/debug/deps` on every rebuild (65,923 → 97,032 → 128,141
entries), and rebuilds slowed 29 → 33 → 42 s until `cargo clean`. That directory
size is also what made `pre-pr.sh` slow (see the memory note on slow `pre-pr.sh`).
`.cargo/config.toml` now passes `-C split-debuginfo=packed` for macOS targets only.
`deps/` holds steady across rebuilds and full debug info is kept. It's set as
rustflags because cargo silently ignores `profile.*` under a `[target.…]` table,
and a plain profile setting would change Linux and Windows. A `RUSTFLAGS`
environment variable overrides it. A `target/` that grew before this change needs
one `cargo clean`. Version bumps still leave stale binary generations, so check
`ls target/debug/deps | wc -l` when a gate is slow.

`waybill-cli/tests/backtrace_resolves_source.rs` fails if a test build loses
file:line in backtraces. CI's debug info was measured and left unchanged:
runner-to-runner noise (38–51% for one setting) exceeded any setting's effect
(`specs/1661-test-debuginfo/measurements/ci.md`).

### Before opening a PR: what the branch changes in the corpus

`scripts/corpus-diff-local.sh [BASE_REF]` runs the public corpus in
regeneration mode at HEAD and at the merge base, on this machine, and lists the
golden files whose content differs between the two runs. It takes 3 to 4
minutes here (measured on macOS with warm corpus caches); a CI corpus cycle
takes about 23, and finding drift only there cost spec 1978 two extra cycles.

It compares the two runs, not the committed goldens. Run on macOS, or with a
warm `~/.cargo` or Go module cache, the corpus does not match the Linux CI
goldens, on main too. Both runs share the host, so those effects cancel. Targets
it could not scan are listed as NOT COVERED; only CI checks them. It does not
replace the CI corpus run, and nothing it writes is committed: goldens are
regenerated only by `public-corpus.yml`'s `regen_goldens`.

A dispatched CI corpus run skips the three Haskell nix-closure targets,
13 of its 18 minutes; the nightly run always has them, and a branch that
changes Nix or Haskell reader code or the corpus harness dispatches with
`-f nix_closures=always` (`WAYBILL_NIX_CLOSURES=always make verify-pr`). One regeneration run is a change's corpus evidence
when `scripts/corpus-regen-matches.sh <run-id>` passes on the head (see
`docs/development/refreshing-corpus-goldens.md`, "A change's own goldens,
in one run").

### Run the gate in the configuration that can fail

`--features ebpf-tracing` passing is not evidence about the default
build, and the reverse is equally untrue. Feature-gated code has two
builds and a misplaced `#[cfg]` breaks exactly the one that was not
tested.

This has bitten in both directions. `feedback_ebpf_container_test_gap`
records the first: macOS `cargo check` is blind to
`#[cfg(all(target_os = "linux", feature = "ebpf-tracing"))]` code, so
trace changes must be built via `Dockerfile.ebpf-test`. The inverse
cost PR #1321 several commits of a fully red CI: inserting a function
above `wait_for_traced_root` in `waybill-cli/src/trace/counters.rs`
displaced that function's `#[cfg]` attribute, leaving two definitions
of it and an unlinked `aya` reference in the default build. Clippy
failed on linux, macOS *and* Windows, while clippy had been verified
green in-container with the feature **on** — the one configuration in
which that defect cannot appear.

So: after editing anything adjacent to a `#[cfg]`, diff the attribute
against `main` for the functions around the insertion point, and run
`./scripts/pre-pr.sh` — default features, no `+toolchain` — on your own
branch before calling it ready. A per-feature check is an addition to
the mandatory gate, never a substitute for it.

And when CI reports a failure, enumerate **every** job's conclusion.
Reading one summary field is how a four-lane compile break hid behind
the single lane that was expected to be red.

## Measure external behaviour before designing around it

When a design depends on how an external service actually behaves —
page sizes, rate limits, latency, concurrency scaling, response shapes,
cache semantics — **probe it before committing the number to a spec,
plan or implementation.** Guessing an initial value while thinking is
fine and often necessary. Shipping that guess into a requirement, or
building on it, is not.

A throwaway script against the live API costs minutes. Discovering the
assumption was wrong after implementation costs the implementation, and
worse, the wrong number usually still passes every test written around
it — because the tests were written from the same assumption.

**The rule**: any number in a spec, plan, contract or success criterion
that describes external behaviour must be traceable to an observation,
and the artifact must say which. If it cannot be measured yet, express
it as a ratio against a baseline a task will establish, not as an
absolute quoted from an unverified source.

**Never present derived arithmetic as measurement.** Extrapolating one
measured figure through unmeasured assumptions produces a guess, however
many digits it has. Label predictions as predictions and keep them out
of tables headed as data.

**Worked example — milestone 839 (#766).** The deps.dev batch endpoint
accepts up to 5000 entries per request, so the spec chose a batch size
by reasoning about progress granularity and blast radius. Measurement
found the endpoint **pages at 100**, undocumented, and that pages are
serial because each needs the previous page's token. Batches of 500 and
5000 are therefore 5 and 50 sequential round-trips, measuring ~3× and
~4× slower than batches of 100 for identical coverage. Two success
criteria were also an order of magnitude too loose, and the baseline
they were quoted against could not be reproduced. None of this was
knowable by reading the API docs; all of it took one afternoon of
probing. See `specs/839-batch-enrichment/measurements/` for the harness
and the standard of evidence expected.

Keep the probe. Commit it next to the spec so the finding is
reproducible and so the next person can re-run it when the service
changes — an undocumented limit is one that can move without notice.

## Code Style

Rust stable (user-space) + nightly (eBPF target via `aya-ebpf`): Follow standard conventions

