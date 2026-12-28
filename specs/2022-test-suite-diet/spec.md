# Spec 2022: the integration-test diet, and the guards that keep it

**Feature branch**: `2022-test-suite-diet`
**Created**: 2026-12-28
**Status**: Draft
**Issue**: refs #2216

## The problem, measured

On main `640d2fe58`, an 18-core Mac:

- **The gate's nextest run takes 217 s.** 95% of its test time is the `it` integration binary: 4,593 tests, 3,685 s of test time, with a median of 0.44 s per test.
- **An audit read all 541 test files** (`measurements/audit.tsv.gz`, one row per file). It found 454 to keep, 78 to reduce, 2 to merge and 7 to delete, with a predicted saving of 1,208 s.
- **The waste is repeated work inside tests**, not tests that should not exist:
  - **Determinism loops.** 11 files scan the same input 10–20 times; together they take 881 s.
  - **Golden helpers that scan every tree 2–3 times** before comparing with a saved baseline, which already fails on varying output. About 20 files do this.
  - **The same expensive scan in several tests.** In `nixpkgs_declarations`, three tests each run a 30 s real-nix scan. `repo_report_ambiguity` scans the whole checkout (23.7 s). `holistic_parity` builds a 2,000-package image (26.8 s).
- **Some tests pass without checking anything.** These were checked in the code:
  - `scan_binary::rpm_components_carry_raw_version_property` reads a hard-coded path under the maintainer's home directory. Everywhere else, CI included, it skips silently.
  - About 10 tests return early unless an environment variable that nothing sets is present: `perf_walk_dispatch` ×7, `pnpm_multi_version_audit`, `global_timeout`, `go_build_inclusion`'s real-toolchain test, and `go_cargo_host_reads` ×2.
  - `compiler_pipeline_stdin.rs` has no live test.
  - The `transitive_parity_*` cross-tool checks only log a diff.
- **Nothing stops the next spec adding a 20× loop**, which is how these accumulated.

The audit's claims are predictions read from the code. Of 6 spot-checked, 5 held. The sixth, `scan_cmake_findpackage_negative`'s "duplicate", tests the same rule on a different fixture and package. So every cut is checked again when it is made.

## Clarifications

### Session 2026-12-27/28 (maintainer)

- **Q: Do we need all of them?** → A: Apply the audit as a spec:
  - first, the 25 rows that save the most;
  - then, the tests that check nothing;
  - nothing is deleted without the maintainer's OK on the list.
- **Q: How do we stop it recurring?** → A: "Put stuff in place to ensure that we don't add a million new duplicate tests."
- **Q: The verify order?** → A: Cheapest first: the static checks become step 0, and the mutations run before the gate.

- **Q: Which deletions and merges?** → A: All four groups were approved on 2026-12-28.
  - **Delete tests that assert nothing:**
    - `compiler_pipeline_stdin.rs`, which holds only a commented-out sketch;
    - `go_transitive_edges.rs`, one empty `#[ignore]` pointer;
    - `fingerprints_v2_schema.rs`, which tests a schema nothing in `src` has read since spec 1965.
  - **Delete exact duplicates:**
    - `design_tier_advisory::t004`, which repeats t001;
    - `waybill_version_override.rs`, whose reported version `version_development` already pins.
  - **Merge:**
    - `file_tier_orphan_emit.rs` into `file_tier_archive_catalogers.rs`, moving its default-mode assertion;
    - `no_binary_scan_us1_registration_skip.rs` into `no_binary_scan_us3_annotation.rs`, moving its PURL assertions.
  - **`#[ignore]`:** `global_timeout::timeout_fires_on_long_running_work_with_exit_code_124`, with its reason (D5), instead of deleting it.
  - **Kept:** `scan_cmake_findpackage_negative.rs`. Its "duplicate" tests the same rule on a different fixture and package.
  - **Not merged, found at implement time:** `file_tier_orphan_emit.rs`. `file_tier_archive_catalogers::the_modes_report_what_they_should` checks only file names. This file also checks the file-tier component's shape, the default mode, and that a bad `--file-inventory` value exits non-zero, so the merge would drop those checks.

### Session 2026-12-28, second phase (maintainer)

- **Q: Are there tests "for the sake of having a ton of tests"?** → A: Look at the tests themselves: ones that check little, duplicates, and ones that could be combined; "we can really go deep here", without removing valuable tests. Applied as FR-010.
- **Q: Was anything very useful removed?** → A: Make sure not; restore the gaps an independent review finds "that make sense" (FR-010).
- **Q: Where do the real-`nix` tests run?** → A: Nightly only (FR-011).
- **Q: Should tests run only when a change touches their code?** → A: Measure first. The measured map and a replay of 40 merged PRs showed a code change would still run 97.5 to 99.1% of the suite; → A: stop there (out of scope; `measurements/test-map/`).
- **Q: `scan_determinism`?** → A: "Without knowing whether or not we've ever even had this test fail it's really hard to know. We should be capturing data on this." CI history shows no failure in 654 runs (`measurements/ci-history/`); → A: nightly at 20 scans (FR-011), and record what the local gate catches (FR-012).

### Decided by default (agent), for review in the PR

- **D1, amended in the second phase.** Every per-feature repeat check runs 3 scans, and none keeps its old 10–20. The files are `scan_therock_last_orphans` (W-7, L-9), `propagation_seeds`, `cmake_project_components`, `installed_record_scope`, `scan_dot_directory_manifests`, `scan_nested_req_scope`, `cmake_build_tree`, `installed_lib_us1` and `git_submodule_reader`. The 20-scan suite is `scan_determinism.rs`, nightly (FR-011), which none of 654 CI runs saw fail. The cost per run is the arithmetic in (b) below.

- **D1, where determinism is checked.**
  - **(a)** Where tests each call a repeat check, one test per fixture family keeps it, on the family's richest tree. Every other test scans once. This applies to `scan_therock_last_orphans`, which keeps W-7 and L-9. That test scans 3 times, not its old 20 (amended in the second phase, below).
  - **(b)** Where the repeat sits inside a helper that every case calls, each case is scanned 3 times in all instead of 10. That applies to `cmake_conditional_scope`, `declared_url_credentials`, `requirements_owner` and `also_detected_via`. Every case keeps a determinism check, which a single combined tree would only give by rewriting each file.
  - **The cost of (a) and (b), worked out, not measured:** for a nondeterminism that shows in 1 of 3 scans, one run catches it about 67% of the time instead of about 98%. It still shows within a few CI runs, and `scan_determinism.rs` keeps its 20 scans, nightly (FR-011).
  - **`propagation_seeds`** already kept its repeat in one test (`p_rep_repeatable`). In the second phase that test went from 20 scans to 3.
- **D2, golden helpers scan once.**
  - A helper that compares every run with a saved baseline scans each tree once.
  - The baseline is the repeat check: a scan whose output varies fails against it on the run where it varies.
  - The helpers' extra 1–2 scans compared a run with itself, which adds nothing to that comparison.
- **D3, one expensive scan per test.** Tests that each rerun the same expensive scan become one test that runs it once and makes all their assertions. Each assertion's message names its property, so a failure still says what broke.
- **D4, a smaller input only where it reaches the same code.** A fixture is shrunk (`holistic_parity`'s image) or made synthetic (`repo_report_ambiguity`'s checkout) only if the same catalogue rows or assertions still fire. That is shown by the test failing under the same mutation before and after.
- **D5, an opt-in test is `#[ignore]`d, not silent.** A test that needs something no lane provides is marked `#[ignore]`, with the reason, so nextest reports it as skipped and it runs with `--run-ignored`. A test skipping because a tool is absent on one lane (Go, nix) is left alone: it runs where the tool is.
- **D6, no host paths.** A test reads only what it builds or what the fixtures directory holds. A path under one developer's home checks nothing on any other machine (US2). No constitution principle covers this; VII is about separating privileged eBPF tests from unit tests. `rpm_components_carry_raw_version_property` moves to the synthetic sqlite rpm database `os_readers_on_trait` already uses.

## User scenarios

### US1: The same assertions, a fraction of the time (P1)

A developer runs the gate. Every assertion that ran before still runs. The repeated scans the audit found do not.

**Acceptance:**
1. For each of the 25 rows below, the file's tests pass. A mutation of the behaviour the file pins still fails at least one of them.
2. The `it` binary's total test time on the same machine falls by at least 800 s. The audit predicts about 1,000 s for these rows.

| # | File | Test time (s) | Predicted saving (s) |
|---|---|---|---|
| 1 | `scan_therock_last_orphans.rs` | 204.8 | 175 |
| 2 | `cmake_conditional_scope.rs` | 176.8 | 150 |
| 3 | `declared_url_credentials.rs` | 176.8 | 130 |
| 4 | `requirements_owner.rs` | 104.7 | 85 |
| 5 | `nixpkgs_declarations.rs` | 145.7 | 85 |
| 6 | `also_detected_via.rs` | 58.3 | 45 |
| 7 | `corpus_harness_self_tests.rs` | 56.0 | 28 |
| 8 | `file_tier_archive_catalogers.rs` | 49.7 | 26 |
| 9 | `repo_report_ambiguity.rs` | 25.2 | 23 |
| 10 | `holistic_parity.rs` | 28.8 | 22 |
| 11 | `cataloger_reachability.rs` | 25.0 | 20 |
| 12 | `os_readers_on_trait.rs` | 33.4 | 18 |
| 13 | `binary_tier_cataloger.rs` | 31.7 | 18 |
| 14 | `test_payload_scope.rs` | 22.3 | 16 |
| 15 | `propagation_seeds.rs` | 21.6 | 0 (D1(a): already one repeat test; its 20 scans became 3 in the second phase) |
| 16 | `joined_entry_passes.rs` | 25.1 | 16 |
| 17 | `dependency_claims.rs` | 36.2 | 15.5 |
| 18 | `sbom_edit_filter.rs` | 22.5 | 15 |
| 19 | `post_move_reader_fixes.rs` | 45.3 | 15 |
| 20 | `nix_closure_cataloger.rs` | 30.1 | 15 |
| 21 | `last_four_readers.rs` | 26.3 | 15 |
| 22 | `spdx3_conformance.rs` | 33.5 | 14 |
| 23 | `framework_library_scope.rs` | 19.1 | 14 |
| 24 | `installed_tree_licences.rs` | 32.8 | 12 |
| 25 | `llvm_runtime_ownership.rs` | 22.1 | 10 |

### US2: No test passes without checking (P1)

1. No test reads a path outside its own tree and the fixtures directory.
2. Every test that needs an opt-in environment variable is `#[ignore]`d with its reason, and is reported as skipped.
3. The deletions and merges the maintainer approves are made. Each one names the test that keeps its assertion.

### US3: The waste cannot come back (P1)

A developer adds a test that scans one input 10 times, reads a host path, or skips silently on an unset variable. `make verify-local` fails at step 0, in seconds, and names the test. So does `pre-pr.sh`, and so CI does too. A test over its scan budget fails after the gate, naming the test and its count.

1. A new `for _ in` repeat loop, or a `SCANS`/`REPEATS` constant, in a test file not on the allowlist fails step 0.
2. A new absolute host path in a test fails step 0.
3. A new `#[test]` that returns early on an unset environment variable and is not `#[ignore]`d fails step 0.
4. An `it` test that runs waybill more than 6 times fails, unless the scan-budget file allows it, with a reason.
5. The project's rules for writing tests, which the dry-run review reads, say the following:
   - a new test states what it checks that no existing test does;
   - a golden helper scans once;
   - determinism is checked once per file.

### US4: Cheapest first (P2)

`make verify-local` runs:
- the static checks first, as step 0: the homoglyph check, the walker audit, held temp paths, and US3's checks;
- then the build and the near tests;
- then the mutations, then the gate, then the corpus diff, fixtures and quality diff.

Every step's duration goes in `summary.txt`.

## Requirements

- **FR-001** (US1, D1–D4): The 25 files above keep every assertion they make today, and drop the repeated work the audit names for each.
- **FR-002** (US1): The mutations in `measurements/mutations/` show that the reduced tests still fail when they should:
  - **Determinism.** One mutation makes a scan's output content vary from run to run. Every repeat check this spec keeps must fail under it, and so must a golden helper that now scans once (D2). Tests with neither may pass.
  - **One per D2–D4 reduction.** Each kind of reduction has a mutation of the behaviour its files pin, which a reduced test kills.
- **FR-003** (US2, D5, D6): No test reads a host path. Every opt-in test is `#[ignore]`d with its reason.
- **FR-004** (US2): A deletion or merge is made only with the maintainer's OK, and names the test that keeps the assertion.
- **FR-005** (US3): The step-0 checks cover:
  - repeat loops, against an allowlist with one entry per file and its count;
  - host paths;
  - silent environment skips.

  They run in `make verify-local` step 0 and in `pre-pr.sh`, each in under 15 s.
- **FR-006** (US3; amended 2026-12-28 by the maintainer's choice, "count scans per test"): An `it` test runs waybill at most 6 times in the gate, unless a ratchet file allows more with a reason. The count is recorded by a debug waybill run under nextest. An allowance the run no longer needs fails the check, so the list only shrinks.
  - A wall-time budget was built first and dropped: a test's time varies up to 4.4× between identical gate runs, so any ceiling either flakes or is too loose to catch anything (`after.md`).
- **FR-007** (US3): The test-writing rules go in the project's instructions, where the dry-run review reads them.
- **FR-008** (US4): The order is step 0 → build → near tests → mutations → gate → corpus, fixtures and quality → bands. Each step's duration is in `summary.txt`.
- **FR-009**: No change to waybill's behaviour or output. This spec changes tests and verification only. Every committed golden is unchanged.

- **FR-010** (second phase): Every test the value review drops names the test or golden that fails on the same regression on the same tree (`measurements/value-review/`). Tests that ran one identical scan are combined into one test whose named checks all run (`common::checks::run`). An independent review of every removal, given the diff and not the verdicts, finds no lost check that the maintainer would keep; the gaps it finds are restored or recorded as not restored, with the reason.
- **FR-011** (second phase): A test that needs a real tool no per-change lane has (`nix`), or that never failed in CI's record (`scan_determinism`'s seven cases), is `#[ignore]`d with its reason and runs in `public-corpus.yml`'s scheduled job. Each step requires its exact pass count, and a real-`nix` test asked to run fails without `nix` rather than skipping.
- **FR-012** (second phase): `make verify-local` records each test failure its near tests and gate see, and each run's counts, outside `target/` (`scripts/verify/record-failures.py`). Mutation runs are not recorded.

## Success criteria

- **SC-001**: On the same machine, the `it` binary's total test time falls by at least 800 s from its base, measured on main before the change. The gate's nextest wall time falls by at least 25%. Both are reported in `after.md`.
- **SC-002**: No test reports a pass without having run its assertion. The count of opt-in tests reported as skipped equals the number marked.
- **SC-003**: Each step-0 check has a positive control, a planted violation it fails on, and runs in under 15 s.
- **SC-004**: Every mutation in `measurements/mutations/` is killed.
- **SC-005**: No committed golden or fixture output changes.

## Out of scope

- **Running only the tests a change affects.** Measured and not built: every scan runs every reader's entry point, so a spec PR that changes code would run 97.5 to 99.1% of the suite (`measurements/test-map/`).

- **The other 53 reduce rows** (about 210 s predicted). They follow once this spec's guards are in.
- **What serialises the test suite under load** (#2216 item C), and **one rebuild per mutation** (#2216 item B).
- **Caching the corpus's nixpkgs fetches** (#2216 item D).
- **Per-step time budgets that fail the run** (#2216 item E). This spec records the durations they will be set from.
