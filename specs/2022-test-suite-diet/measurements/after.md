# Spec 2022: after

The `it` binary on an 18-core Mac: `cargo nextest run -p waybill --test it --no-fail-fast --color never`. Base: this branch's base code (`base-it.txt`, `base-test-times.tsv.gz`). After: the head with T002–T008 (`after-test-times.tsv.gz`; and at 9 threads, `after9-test-times.tsv.gz`).

## SC-001: not met by the first phase (met after the second, below)

| | Tests | nextest wall | user CPU | sys CPU | CPU total |
|---|---|---|---|---|---|
| Base, 18 threads | 4,593 | 215.7 s | 1,226.8 s | 865.0 s | 2,091.8 s |
| After, 18 threads | 4,575 | 210.3 s | 1,019.7 s | 773.4 s | 1,793.1 s |
| After, 9 threads | 4,580 | 220.3 s | 904.0 s | 487.8 s | 1,391.8 s |

**The work fell; the wall time barely did.**
- The diet removed 299 CPU-seconds (−14%) at 18 threads.
- The wall time fell 2.5%. SC-001 asked for 25%.
- The audit's 1,000 s prediction, and the per-file savings below, were measured in subset runs with little contention, and they do not carry over to the full suite. The sum of per-test times in a saturated run tracks wall time × threads: 3,786 s before, 3,698 s after.

**What holds the wall time:**
- With 18 tests in flight, the freed CPU went into contention:
  - the 3–10 s tests went from 179 to 88 (981 → 422 s);
  - the 1–3 s tests went from 601 to 869, and the under-1 s tests took longer each.
- At 9 threads the suite takes 5% longer on half the cores, with a third less kernel time (488 against 773 s).
- So the suite saturates at about 9 tests in parallel. Above that, threads add mostly kernel contention.
- The serialising resource is not a file lock on the shared identity cache: the code takes none. What it is, is #2216 item C, and it now governs the gate's wall time.

## Per change, in subset runs (not additive to the suite)

| Change | Files | Before (s) | After (s) |
|---|---|---|---|
| D1 repeat loops | `scan_therock_last_orphans`, `cmake_conditional_scope`, `declared_url_credentials`, `requirements_owner`, `also_detected_via` | 721.4 | 227.5 |
| D2 golden helpers scan once | the nine T003 files | 310 | 161 |
| D3 one expensive scan | `nixpkgs_declarations` (144.4 → 19.0), `dependency_claims`, `test_payload_scope`, `framework_library_scope` | 223.3 | 57.7 |
| D4 smaller inputs | `repo_report_ambiguity` self-test (23.7 → 0.4), `holistic_parity` image (26.8 → 1.1) | about 50 | about 1.5 |
| Others | `cataloger_reachability` (23.4 → 8.2; one test 17 s → 0.24 s), `corpus_harness_self_tests` (54.6 → 19.1) | 78.0 | 27.3 |

## D4: the same failures caught

- **`repo_report_ambiguity`:** in `report/mod.rs`, `if own_filenames.iter().any(|f| significance::is_marker(f)) {` was mutated to `if !own_filenames.is_empty() {`. It fails both the old test (the whole checkout, 16.7 s) and the new one (a synthetic tree, 0.6 s). The synthetic tree gained an `it.rs` beside `fixtures/` to match the real directory: without that file, this mutation would have passed the new test.
- **`holistic_parity`:** 27 universal-parity rows have values with the benchmark image (500 deb + 1,500 npm packages), and the same 27 with the parity image (20 + 60). None appears in only one. This was checked with a probe test, run once and removed.

## FR-002: the D1 and D2 mutation

The first form of this mutation varied only the components' order. It failed just 6 tests, because the repeat checks compare masked documents, and an order-only change is not what they look for. The second form puts the clock's nanoseconds in the first component's name, so every scan's content differs.

Under it, 118 of the 134 tests in its filter fail:
- W-7 and L-9;
- every 3-scan case in the D1(b) files;
- all of `scan_determinism`;
- `os_readers_on_trait`'s golden comparisons, which scan once under D2: the saved baseline catches varying output.

The 16 that pass have no repeat check and no golden comparison: census and recorded-gap tests, and `declared_url_credentials`' G-cases.

## FR-006: a scan budget, not a time budget

A per-test wall-time budget was built first.
- **First form:** its ceilings came from the `it` binary alone. The gate runs the whole workspace at once, and in the first `verify-local` 2 tests and 6 files went over.
- **Second form:** re-seeded at 1.5 × the largest of three runs, the gate's included. It failed 13 tests in the next gate.

Between two identical gate runs, one test's time varied by:
- median 1.00×;
- 90th percentile 1.42×;
- maximum 4.4× (`closure_role_scope::m1277_spdx3_validate_accepts_the_tool_relationships`, 2.4 → 10.5 s);

over the 1,020 tests of 1 s or more. On this contention-bound suite, a time ceiling either flakes or is too loose to catch anything.

The maintainer chose to count runs instead. A debug waybill run under nextest records the test that ran it.
- **One full `it` run:** 4,139 tests ran waybill 7,017 times: median 1, 90th percentile 3, 99th percentile 11, maximum 60 (`propagation_seeds::p_rep_repeatable`).
- **The cap:** the default is 6. `scan-budget.tsv` allows the 81 tests over it, each with a reason. The count is the same on every run.

## US2: tests that checked nothing

- **The host-path test:** `scan_binary::rpm_components_carry_raw_version_property` now reads the fixtures repository's Rocky rpm database. It runs everywhere, in 0.4 s; before, it skipped on every machine but one.
- **`#[ignore]` with its reason, 15 tests**, so nextest reports them as skipped (31 skipped after, against 18 before):
  - the 12 planned: `perf_walk_dispatch` ×7, `pnpm_multi_version_audit`, `global_timeout`'s exit-124 test, `go_build_inclusion`'s real-toolchain test, `go_cargo_host_reads` ×2;
  - 3 that the hygiene check found, whose variables nothing sets: `npm_pnpm_v9_dep_graph`'s snapshot test, `oci_registry_smoke`'s private-image test, and `scan_image_podman_source`'s rootful test.
- **Deleted or merged (approved):**
  - deleted `compiler_pipeline_stdin.rs`, `go_transitive_edges.rs`, `fingerprints_v2_schema.rs` (with `fixtures/fingerprints_v2/corpora`), `waybill_version_override.rs`, and `design_tier_advisory::t004`;
  - merged `no_binary_scan_us1_registration_skip` into `no_binary_scan_us3_annotation`.
- **The `transitive_parity_*` harness, 20 tests**, are listed with what each asserted and what still fails in its place in `value-review/first-phase-harness.tsv`:
  - `cross_tool_parity_check` ×7 printed a diff against external tools and asserted nothing, so CI no longer installs those tools;
  - `fixture_present` ×7 is covered by each file's `transitive_edges_match_baseline`, which scans the same fixture;
  - 6 tests were of helpers removed along with the tool runners.

## Not done, and why

- **`file_tier_orphan_emit` is not merged.** The target checks only file names; this file also checks the component's shape, the default mode, and that a bad flag value exits non-zero.
- **`sbom_edit_filter::i1454`** needs a merge into another file, which was not on the approved list.
- **`spdx3_conformance`:** the validator's multi-file mode works (11 goldens in one call exit 0; one malformed document among three makes it exit 1, naming the file), but it is no faster: 8 s for the 11 in one call against 9 s one by one. So the test was left as it is.
- **`propagation_seeds`** already kept its repeat in one test (D1(a)); in the second phase it scans 3 times, not 20.
- **`public_corpus::byte_identity_across_two_runs`** still passes silently in CI. The corpus workflow runs `--include-ignored`, so `#[ignore]` would not change it. It is on the allowlist (#2216).
- **Unread fixtures, not on the approved list:** `fixtures/fingerprints_v2/{archives,binaries,golden}` and `contracts/corpus-record-v2.schema.json`.

## US3: the guards

- **`scripts/check-test-hygiene.py`** runs in 0.42 s (SC-003). Its allowlist has 44 entries, each with a reason; 15 are the audit's remaining repeat rows (#2216). The 8 tests in `tests/test_hygiene.rs` are its positive controls: one per rule, the allowed forms, and a stale entry.
- **`scripts/verify/scan-budget.py`** passes the run it was seeded from (4,139 tests, 7,017 runs). The 6 tests in `tests/scan_budget.rs` are its controls, the hook's included.

## Second phase: is each test worth having, and where should it run

The maintainer asked, file by file, whether the tests were worth having at all
(2026-12-28). What followed, in order:

**A value review of 591 tests** (`value-review/verdicts.tsv.gz`). Each verdict had
to name the test or golden that already fails on the same regression on the
same tree. 157 DROP, 99 FOLD, 335 KEEP. Applied: the high and medium DROPs (115,
and 8 files left empty), except the SPDX 2.3 and SPDX 3 schema tests, which
nothing else replaces. Then 255 tests that each ran one scan were combined into
about 50, with `common::checks::run` naming every check that fails, and 21 more
golden helpers scan once.

**An independent coverage-loss review** of every removal (four reviewers, each
given the diff and not the verdicts; about 470 changes). It found nothing of
high value lost and eight small gaps; six are restored
(`closure_subject`'s override-root control, the CycloneDX licence order across
runs, the pcre2 record, the symbol-only evidence kind and retired keys, the pin
readers' agreement, the BSI profile's SPDX 2.3 relation from the saved
baselines), plus a default-discovery control on the nested Maven reactor in
place of a tree that was only scanned with flags.

**A nightly tier.** Tests that need a real tool, or that never failed, run in
the scheduled `public-corpus.yml` job instead of every gate, each step
requiring an exact pass count so a rename cannot pass by matching nothing:
- the four real-`nix` tests (`nixpkgs_declarations`, `nix_config_closure` ×3),
  which also fail rather than skip when nix is missing;
- `scan_determinism`'s seven 20-scan cases, which passed every one of 654 CI
  runs (`ci-history/`); its control stays in the gate.

**Running only the tests a change affects: measured, and not built**
(`test-map/`). Every scan runs every reader's entry point, so a spec PR that
changes code would have run 97.5 to 99.1% of the suite.

**A local failure ledger.** CI shows only what got past the local gate.
`verify-local` now records each failing test of its near tests and gate
(`scripts/verify/record-failures.py`) and each run's counts, outside `target/`,
so the next decision about a test can rest on what it caught.

### SC-001: met

The `it` binary on the same 18-core Mac, `cargo nextest run -p waybill --test
it --no-fail-fast --color never`. Head a6c67410d, three runs (min / median /
max); the base is the single run above.

| | Tests | nextest wall | user CPU | sys CPU | Sum of test times | waybill runs |
|---|---|---|---|---|---|---|
| Base (caf1cd6fc) | 4,593 | 215.7 s | 1,226.8 s | 865.0 s | 3,786 s | not counted |
| End of phase 1 (680c279fb) | 4,139 ran waybill | | | | | 7,017 |
| Head, 3 runs | 4,189 | 134.4 / 134.8 / 135.9 s | 743.7 / 746.5 / 749.0 s | 526.7 / 527.8 / 533.6 s | 2,325 / 2,331 / 2,351 s | 5,968 |

- Wall time −37.5% (SC-001 asks 25%); summed test time −1,455 s (it asks 800 s).
- 42 skipped: the opt-in tests, the four real-`nix` tests and the seven
  determinism cases, all `#[ignore]`d with their reason.
- Per-test times of run 2: `final-test-times.tsv.gz`.
