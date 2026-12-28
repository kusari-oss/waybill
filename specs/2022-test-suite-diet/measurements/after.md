# Spec 2022: after

The `it` binary on an 18-core Mac: `cargo nextest run -p waybill --test it --no-fail-fast --color never`. Base: this branch's base code (`base-it.txt`, `base-test-times.tsv`). After: the head with T002–T008 (`after-test-times.tsv`; and at 9 threads, `after9-test-times.tsv`).

## SC-001: not met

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

## Not done, and why

- **`file_tier_orphan_emit` is not merged.** The target checks only file names; this file also checks the component's shape, the default mode, and that a bad flag value exits non-zero.
- **`sbom_edit_filter::i1454`** needs a merge into another file, which was not on the approved list.
- **`spdx3_conformance`:** the validator's multi-file mode was not established. Run by hand, it exits 1 with no output.
- **`propagation_seeds`** already keeps its repeat in one test (D1(a)).
- **`public_corpus::byte_identity_across_two_runs`** still passes silently in CI. The corpus workflow runs `--include-ignored`, so `#[ignore]` would not change it. It is on the allowlist (#2216).
- **Unread fixtures, not on the approved list:** `fixtures/fingerprints_v2/{archives,binaries,golden}` and `contracts/corpus-record-v2.schema.json`.

## US3: the guards

- **`scripts/check-test-hygiene.py`** runs in 0.42 s (SC-003). Its allowlist has 44 entries, each with a reason; 15 are the audit's remaining repeat rows (#2216). The 8 tests in `tests/test_hygiene.rs` are its positive controls: one per rule, the allowed forms, and a stale entry.
- **`scripts/verify/scan-budget.py`** passes the run it was seeded from (4,139 tests, 7,017 runs). The 6 tests in `tests/scan_budget.rs` are its controls, the hook's included.
