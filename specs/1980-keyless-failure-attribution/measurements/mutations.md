# Mutations (T024)

After the PR opened (#2082), on `1980-keyless-failure-attribution`. One mutation at a time, applied by
`mutate.py` (scratch) and reverted by copying the original back, never `git checkout`. Each row runs the
named test file with `cargo nextest run -p waybill --no-fail-fast --color never --test <file>`.

"killed" means the named test failed. "SURVIVED" means every test passed with the mutation in place.

| Mutation | Expected to fail | Result | Failing tests | Summary |
|---|---|---|---|---|
| G1 could-not-run loses to a panic | `m1980_a_noted_could_not_run_survives_the_panic_that_follows` | killed | m1980_a_failed_trust_root_stage_records_could_not_run_and_never_verifies, m1980_a_noted_could_not_run_survives_the_panic_that_follows | `Summary [   0.879s] 23 tests run: 21 passed, 2 failed, 6 skipped` |
| G2 a panic records passed | `m1980_verdict_is_failed_on_a_panic` | killed | m1980_verdict_is_failed_on_a_panic | `Summary [   0.817s] 23 tests run: 22 passed, 1 failed, 6 skipped` |
| V1 a failed stage returns false instead of panicking | `m1980_a_failed_trust_root_stage_records_could_not_run_and_never_verifies` | killed | m1980_a_failed_trust_root_stage_records_could_not_run_and_never_verifies | `Summary [   0.826s] 23 tests run: 22 passed, 1 failed, 6 skipped` |
| V2 a failed stage is not noted | `m1980_a_failed_trust_root_stage_records_could_not_run_and_never_verifies` | killed | m1980_a_failed_trust_root_stage_records_could_not_run_and_never_verifies | `Summary [   0.921s] 23 tests run: 22 passed, 1 failed, 6 skipped` |
| V3 verify drops --offline | `m1980_verify_runs_offline_on_the_stages_own_cache` | killed | m1980_verify_runs_offline_on_the_stages_own_cache | `Summary [   0.817s] 23 tests run: 22 passed, 1 failed, 6 skipped` |
| V4 verify gets its own cache | `m1980_verify_runs_offline_on_the_stages_own_cache` | killed | m1980_verify_runs_offline_on_the_stages_own_cache | `Summary [   0.810s] 23 tests run: 22 passed, 1 failed, 6 skipped` |
| V5 every call shares one cache | `m1980_verify_runs_offline_on_the_stages_own_cache` | killed | m1980_verify_runs_offline_on_the_stages_own_cache | `Summary [   0.869s] 23 tests run: 22 passed, 1 failed, 6 skipped` |
| C1 rule 1 ignores setup | `rule1_a_failed_setup_is_could_not_run_at_setup` | killed | rule1_a_failed_setup_is_could_not_run_at_setup | `Summary [   0.143s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C2 rule 1 ignores build | `rule1_a_failed_build_is_could_not_run_at_build` | killed | rule1_a_failed_build_is_could_not_run_at_build | `Summary [   0.137s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C3 rule 2: any passing suite is green | `rule3_a_skipped_test_on_a_passing_suite_is_could_not_run_at_gate` | killed | rule3_a_missing_verdict_directory_is_no_record, rule3_a_passing_suite_with_no_records_is_could_not_run_at_suite, rule3_a_skipped_test_on_a_passing_suite_is_could_not_run_at_gate | `Summary [   0.150s] 26 tests run: 23 passed, 3 failed, 0 skipped` |
| C4 rule 3 never says gate | `rule3_a_skipped_test_on_a_passing_suite_is_could_not_run_at_gate` | killed | rule3_a_skipped_test_on_a_passing_suite_is_could_not_run_at_gate | `Summary [   0.155s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C5 rule 4 forgets cancelled | `rule4_a_cancelled_suite_is_could_not_run_even_with_a_started_record` | killed | rule4_a_cancelled_suite_is_could_not_run_even_with_a_started_record | `Summary [   0.138s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C6 rule 4 forgets no-record | `rule4_a_failed_suite_with_no_records_is_could_not_run_at_suite` | SURVIVED | - | `Summary [   0.106s] 26 tests run: 26 passed, 0 skipped` |
| C7 rule 5 removed | `rule5_a_failed_control_beats_a_failed_test` | killed | rule5_a_failed_control_beats_a_failed_test | `Summary [   0.157s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C8 rules 5 and 6 swapped | `rule5_a_failed_control_beats_a_failed_test` | killed | rule5_a_failed_control_beats_a_failed_test | `Summary [   0.138s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C9 rule 6 forgets started | `rule6_a_test_left_at_started_counts_as_failed` | killed | rule6_a_test_left_at_started_counts_as_failed | `Summary [   0.069s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C10 rule 6 forgets unknown verdicts | `rule6_an_unknown_verdict_counts_as_failed` | killed | rule6_an_unknown_verdict_counts_as_failed | `Summary [   0.139s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C11 rule 7 always says trust-root | `rule7_a_failed_suite_step_whose_tests_all_passed_is_could_not_run_at_suite` | killed | rule7_a_failed_suite_step_whose_tests_all_passed_is_could_not_run_at_suite | `Summary [   0.074s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C12 rules 2 and 3 swapped | `(equivalent: all passed implies none skipped)` | SURVIVED | - | `Summary [   0.069s] 26 tests run: 26 passed, 0 skipped` |
| W1 checkout keeps its credentials | `wiring_every_checkout_drops_its_credentials` | killed | wiring_every_checkout_drops_its_credentials | `Summary [   0.074s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| W2 control runs on every suite | `wiring_the_control_runs_only_after_a_failed_suite` | killed | wiring_the_control_runs_only_after_a_failed_suite | `Summary [   0.068s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| W3 green closes on job success alone | `wiring_issue_jobs_key_on_the_class_and_stay_on_the_default_branch` | killed | wiring_issue_jobs_key_on_the_class_and_stay_on_the_default_branch | `Summary [   0.060s] 26 tests run: 25 passed, 1 failed, 0 skipped` |
| C6 rule 4 forgets no-record | `rule4_no_records_is_the_suite_even_when_the_control_failed` | killed | rule4_no_records_is_the_suite_even_when_the_control_failed | `Summary [   0.080s] 27 tests run: 26 passed, 1 failed, 0 skipped` |

## Reading the table

- **First pass:** 21 mutations; 19 killed and 2 survived, the two predicted before the run.
  - **C12** (rules 2 and 3 swapped) is equivalent. "Every record passed" implies "no record skipped", so no input tells them apart, and none could.
  - **C6** (rule 4 forgets "no record") survived because a failed suite with no records fell through to the final `suite` branch, unless the control had also failed. That case, no keyless test started and a failed control, was untested. The mutant names the stage `control`, but nothing about the control explains a suite that never started a test.
- **Added:** `rule4_no_records_is_the_suite_even_when_the_control_failed`. C6 was rerun against it and is killed (the last row).
- **Final:** 20 of 20 non-equivalent mutations killed; 1 equivalent.
- **Not mutated:** the control's `jq` filter and the issue scripts' bodies have no offline test. The control's selected services are printed on every control run (`services:` in `dispatches.md`). The issue scripts were run against a mocked GitHub client before the PR (new issue, comment, retire, empty class, close all three); that check is scratch, not committed.
