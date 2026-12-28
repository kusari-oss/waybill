# Plan: spec 2022

## Base

- **T001** runs the `it` binary on main's code: `measurements/base-test-times.tsv.gz` and `base-it.txt`, with wall, user and sys times.
- The audit's per-file times (`audit.tsv.gz`) came from the gate on `640d2fe58`. The base is re-measured on this branch's own base, so SC-001's comparison uses one machine and one tree.

## US1: the 25 files (D1–D4)

Each file is read again and changed by the pattern the audit names. The audit row is a prediction; the change keeps every assertion.

| Pattern | Files | Change |
|---|---|---|
| D1 repeat loops | `scan_therock_last_orphans`, `cmake_conditional_scope`, `declared_url_credentials`, `requirements_owner`, `also_detected_via` | D1(a): the per-test repeat call stays in one test per fixture family. D1(b): a helper's `REPEATS` goes from 10 to 3. `propagation_seeds` already had one repeat test. In the second phase every one of these repeat checks runs 3 scans (spec D1, amended). |
| D2 golden helpers | `file_tier_archive_catalogers`, `os_readers_on_trait`, `binary_tier_cataloger`, `joined_entry_passes`, `post_move_reader_fixes`, `nix_closure_cataloger`, `last_four_readers`, `installed_tree_licences`, `llvm_runtime_ownership` | `compare()` / `case()` scans once. Where its repeat was the file's only determinism check, one named test keeps a 3-scan comparison. |
| D3 one expensive scan | `nixpkgs_declarations` (three real-nix CDX tests), `test_payload_scope` and `framework_library_scope` (baseline tests that duplicate story tests), `dependency_claims::every_tree_scans` (limited to the two trees no other test scans), `sbom_edit_filter::i1454` (its OpenVEX check moves to the 40 KB closure scan, where `closure_runtime_scope` already checks it; it keeps its annotation-only case) | Merged into one test per expensive scan, with named assertion messages. |
| D4 smaller input | `repo_report_ambiguity` (whole checkout → a synthetic multi-ecosystem tree), `holistic_parity` (2,000-package image → the smallest that hits the same catalogue rows) | The test fails under the same mutation before and after. |
| Other | `corpus_harness_self_tests` (`first_passing()` loads goldens one at a time and stops at the first pass); `cataloger_reachability` (one pass over the source lines instead of modules × functions × lines); `spdx3_conformance` (one validator process for all goldens, if `spdx3-validate` accepts several files: measured first, else unchanged) | Same assertions. |

## US2: tests that check nothing (D5, D6, the approved list)

- **`scan_binary::rpm_components_carry_raw_version_property`:** the synthetic sqlite rpm database from `os_readers_on_trait`.
- **`#[ignore = "<reason>"]`** on the opt-in tests:
  - `perf_walk_dispatch` ×7;
  - `pnpm_multi_version_audit`;
  - `global_timeout::timeout_fires_on_long_running_work_with_exit_code_124`;
  - `go_build_inclusion::real_go_toolchain_yields_not_needed_verdict`;
  - `go_cargo_host_reads` ×2.

  Each keeps its environment check, so `--run-ignored` without the variable still says why.
- **Deleted:**
  - `compiler_pipeline_stdin.rs`, `go_transitive_edges.rs`, `fingerprints_v2_schema.rs` (and its fixture, if nothing else reads it), `waybill_version_override.rs`;
  - `design_tier_advisory::t004`.

  Their `mod` lines go from `it.rs`.
- **Merged:**
  - `file_tier_orphan_emit` into `file_tier_archive_catalogers`;
  - `no_binary_scan_us1_registration_skip` into `no_binary_scan_us3_annotation`.

## US3: the guards

- **`scripts/check-test-hygiene.py`**, run at verify-local step 0 and in `pre-pr.sh` after the walker audit. It reads `waybill-cli/tests/**/*.rs`:
  - **Repeat loops:** `for _ in <a>..<b>` and `const (SCANS|REPEATS|RUNS): usize = N`. Each must be on `waybill-cli/tests/repeat-scans.allowlist` (`file<TAB>max<TAB>reason`), one entry per file. The audit's kept determinism tests and `scan_determinism.rs` seed it.
  - **Host paths:** a string literal starting `/Users/<name>/` or `/home/<name>/` that is not a synthetic placeholder (`waybill-fixture`, `user`, `runner`, `x`). Exceptions go on the allowlist with their reason.
  - **Silent skips:** a `#[test]` without `#[ignore]` whose body reads `env::var`/`var_os` and `return`s within the same `if`/`let … else` block.
  - **Positive controls:** `waybill-cli/tests/test_hygiene.rs` runs the script on planted trees, one per rule, and on a clean tree.
- **`scripts/verify/scan-budget.py`** (FR-006 as amended), run by verify-local after the gate:
  - `record_invocation` in `waybill-cli/src/main.rs`: a debug waybill whose environment has `WAYBILL_INVOCATION_COUNT_DIR` (set in `.cargo/config.toml` to `target/invocation-count`) and nextest's `NEXTEST_ATTEMPT_ID` appends the test's name to `<dir>/<run>.log`;
  - verify-local clears the directory before the gate;
  - the script reads the newest log and fails an `it` test over 6 runs unless `waybill-cli/tests/scan-budget.tsv` (`<file>::<test>`, max, reason) allows it;
  - it also fails an allowance that is no longer needed.
- **Controls:** `waybill-cli/tests/scan_budget.rs`, for the script and the hook.
- **CLAUDE.md**, under "Commands": a "Writing integration tests" subsection with the three rules and a pointer to the checks.

## US4: verify-local's order

`scripts/verify-local.sh`:
- step 0 runs the static checks: homoglyphs, walker audit, held temp paths and test hygiene;
- the mutations move before the gate;
- `note` takes a fourth field, the step's duration in seconds. `verify-pr.sh` reads fields 1–3, so it is unchanged.
- `docs/development/verify.md` is updated, and spec 2014 amended.

## Mutations (FR-002)

- **D1, determinism:** the scan's emitted component order is seeded from the clock, once in the CycloneDX builder. Every kept repeat test must fail, by name.
- **D3:** one mutation per merged expensive scan, of the assertion it pins (for example, the nixpkgs VEX grading).
- **D4:** the same mutation before and after the input shrink. Before is the base's result, recorded in `after.md`.
- **US3:** each guard's allowlist lookup is disabled.

## Constitution

- **VII (test isolation):** no eBPF or privilege-gated test changes. The privilege gating VII asks for is unchanged. The host-path rule is FR-003's, not VII's.
- **IX (accuracy) and V (specification compliance):** waybill's output is unchanged (FR-009). The corpus diff, fixture diff and quality diff show no change, so what an SBOM lists and how it conforms are as before. Tests are dropped only when another test or golden catches the same regression (FR-010).
- **4.1.0 (the gate):** its three commands are unchanged; one check is added to `pre-pr.sh`.
