# Mutations (SC-007)

Run with `python3 -I -B specs/1693-cataloger-inputs/measurements/mutate.py <out>` on the branch at `026bdd13` plus the documentation edits. Each mutation changes one place, runs the named tests, and is reverted with `cp` and confirmed with `cmp`. A mutation that does not compile, or for which no test ran, stops the run.

**20 of 20 caught.**

```text
== M1 a cataloger listed before its producer is admitted
   tests run=4; 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::inputs::tests::a_chain_in_order_is_admitted_and_reversed_keeps_only_its_head
   FAILED: waybill::bin/waybill scan_fs::catalog::inputs::tests::a_consumer_listed_first_is_rejected_and_its_producer_runs
   FAILED: waybill::bin/waybill scan_fs::catalog::inputs::tests::a_mutual_pair_rejects_only_the_first
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::a_cataloger_listed_before_its_producer_is_recorded_and_not_run
   reverted (cp + cmp)
== M2 a cataloger whose producer is not listed is admitted
   tests run=1; 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::inputs::tests::a_producer_that_is_not_listed_rejects_its_consumer
   reverted (cp + cmp)
== M3 the value does not reach its consumer
   tests run=34; 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped | 31 tests run: 30 passed, 1 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_consumer_receives_its_producers_value
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_value_produced_without_an_input_marks_its_consumer
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::an_empty_value_is_present
   FAILED: waybill::cmake_build_tree an_include_inside_a_submodule_is_an_edge_to_it
   reverted (cp + cmp)
== M4 an unavailable input reads as not produced
   tests run=3; 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_consumer_that_also_fails_has_both_records
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_lost_producer_leaves_its_consumer_running_and_recorded
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_rejected_producer_is_unavailable_to_its_consumer
   reverted (cp + cmp)
== M5 a consumer that ran without an input is not recorded
   tests run=3; 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_lost_producer_leaves_its_consumer_running_and_recorded
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::a_consumer_of_a_failed_producer_keeps_its_entries_and_is_recorded
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::the_cmake_reader_runs_without_the_submodule_reader_and_is_recorded
   reverted (cp + cmp)
== M6 the record does not name the producer
   tests run=3; 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_lost_producer_leaves_its_consumer_running_and_recorded
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::a_consumer_of_a_failed_producer_keeps_its_entries_and_is_recorded
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::the_cmake_reader_runs_without_the_submodule_reader_and_is_recorded
   reverted (cp + cmp)
== M7 running without an input leaves graph completeness partial
   tests run=3; 3 tests run: 2 passed, 1 failed, 5919 skipped
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   reverted (cp + cmp)
== M8 a cataloger that ran without an input is listed as failed
   tests run=4; 3 tests run: 2 passed, 1 failed, 5919 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   FAILED: waybill::bin/waybill scan_fs::catalog::failures::tests::an_unavailable_input_names_its_producer_and_is_its_own_kind
   reverted (cp + cmp)
== M9 an untaken internal fact is listed
   tests run=2; 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::an_untaken_internal_fact_is_not_in_the_remainder
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::a_cataloger_listed_before_its_producer_is_recorded_and_not_run
   reverted (cp + cmp)
== M10 cmake ignores the submodule directories
   tests run=31; 31 tests run: 30 passed, 1 failed, 0 skipped
   FAILED: waybill::cmake_build_tree an_include_inside_a_submodule_is_an_edge_to_it
   reverted (cp + cmp)
== M11 a value produced without an input does not mark its consumer
   tests run=1; 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_value_produced_without_an_input_marks_its_consumer
   reverted (cp + cmp)
== M12 a consumer that failed is not lost to its own consumers
   tests run=2; 1 test run: 0 passed, 1 failed, 5921 skipped | 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_consumer_that_also_fails_has_both_records
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::inputs::a_lost_producer_leaves_its_consumer_running_and_recorded
   reverted (cp + cmp)
== M13 running without an input does not lower the ecosystem
   tests run=36; 3 tests run: 1 passed, 2 failed, 5919 skipped | 33 tests run: 32 passed, 1 failed, 5889 skipped
   FAILED: waybill::bin/waybill generate::cyclonedx::compositions::tests::s1692_a_lost_cataloger_lowers_its_ecosystem_and_the_root
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   reverted (cp + cmp)
== M14 a rejected cataloger is not recorded
   tests run=1; 1 test run: 0 passed, 1 failed, 5921 skipped
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::a_cataloger_listed_before_its_producer_is_recorded_and_not_run
   reverted (cp + cmp)
== M15 read_all does not take cmake's fetch accounting
   tests run=6; 1 test run: 0 passed, 1 failed, 5921 skipped | 5 tests run: 1 passed, 4 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::the_cmake_reader_runs_without_the_submodule_reader_and_is_recorded
   FAILED: waybill::cataloger_inputs a_scan_with_a_failing_git_is_unchanged
   FAILED: waybill::cataloger_inputs a_scan_without_git_is_unchanged
   FAILED: waybill::cataloger_inputs the_tree_with_a_submodule_is_unchanged_and_exercises_all_four_readers
   FAILED: waybill::cataloger_inputs the_tree_without_a_submodule_is_unchanged
   reverted (cp + cmp)
== M16 read_all does not take the install records
   tests run=5; 5 tests run: 1 passed, 4 failed, 0 skipped
   FAILED: waybill::cataloger_inputs a_scan_with_a_failing_git_is_unchanged
   FAILED: waybill::cataloger_inputs a_scan_without_git_is_unchanged
   FAILED: waybill::cataloger_inputs the_tree_with_a_submodule_is_unchanged_and_exercises_all_four_readers
   FAILED: waybill::cataloger_inputs the_tree_without_a_submodule_is_unchanged
   reverted (cp + cmp)
== M17 read_all does not take the submodule directories
   tests run=96; 5 tests run: 5 passed, 0 skipped | 20 tests run: 19 passed, 1 failed, 0 skipped | 18 tests run: 18 passed, 0 skipped | 28 tests run: 25 passed, 3 failed, 0 skipped | 25 tests run: 22 passed, 3 failed, 0 skipped
   FAILED: waybill::cmake_project_components p09_a_vendored_project_carries_its_signals
   FAILED: waybill::cmake_project_components p09_single_signals_are_recorded_without_a_verdict
   FAILED: waybill::cmake_project_components p16c_a_submodule_claims_its_own_name
   FAILED: waybill::requirements_owner a4_a_submodule_anchor_protects_its_dependency
   FAILED: waybill::scan_cmake_tree_finds w14c_search_paired_with_a_submodule_and_c57_widened
   FAILED: waybill::scan_cmake_tree_finds w15_a_submodule_that_is_a_project_pairs_rather_than_counting_in_tree
   FAILED: waybill::scan_cmake_tree_finds w16_a_search_in_a_submodule_attaches_to_the_submodule
   reverted (cp + cmp)
== M18 read_all does not take the submodule coverage
   tests run=5; 5 tests run: 1 passed, 4 failed, 0 skipped
   FAILED: waybill::cataloger_inputs a_scan_with_a_failing_git_is_unchanged
   FAILED: waybill::cataloger_inputs a_scan_without_git_is_unchanged
   FAILED: waybill::cataloger_inputs the_tree_with_a_submodule_is_unchanged_and_exercises_all_four_readers
   FAILED: waybill::cataloger_inputs three_scans_of_one_tree_are_identical
   reverted (cp + cmp)
== M19 cmake returns no declared-download fact
   tests run=5; 5 tests run: 1 passed, 4 failed, 0 skipped
   FAILED: waybill::cataloger_inputs a_scan_with_a_failing_git_is_unchanged
   FAILED: waybill::cataloger_inputs a_scan_without_git_is_unchanged
   FAILED: waybill::cataloger_inputs the_tree_with_a_submodule_is_unchanged_and_exercises_all_four_readers
   FAILED: waybill::cataloger_inputs the_tree_without_a_submodule_is_unchanged
   reverted (cp + cmp)
== M20 the row does not carry the input field
   tests run=4; 1 test run: 0 passed, 1 failed, 5921 skipped | 3 tests run: 2 passed, 1 failed, 5919 skipped
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   FAILED: waybill::bin/waybill scan_fs::catalog::failures::tests::an_unavailable_input_names_its_producer_and_is_its_own_kind
   reverted (cp + cmp)
done
```

## Gate

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` on the branch with every change of this feature, default features:

```text
     Summary [ 211.581s] 9978 tests run: 9978 passed (1 slow), 56 skipped
>>> all pre-PR checks passed.
GATE_EXIT=0
GATE_RESULT=pass
```

`cargo clippy --workspace --all-targets`: no warning from this workspace. Doctest suites: every one `ok`, 0 failed.

## Corpus goldens (SC-002)

`public-corpus.yml` run 47540853536, dispatched on the branch with golden regeneration. Its log states `scanned commit: c8b58ef5d3d016535efecadfe826097fdc7cb682`, the branch head at dispatch. All 87 regenerated documents compared with the committed ones by `cmp`: 87 identical, 0 differ, 0 missing.
