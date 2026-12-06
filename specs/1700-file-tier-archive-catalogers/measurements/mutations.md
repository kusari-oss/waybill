# Mutations (SC-007)

`mutate.py` applies each mutation to the source, runs the tests named for it, records which failed, restores the file with `cp` and confirms with `cmp`. A mutation that does not compile, or for which no test ran, stops the script.

## Result

All 23 are caught.

| # | Mutation | Caught by (tests failed) |
|---|---|---|
| M1 | the phase check is removed | 2: the two `s1700` wrong-phase tests |
| M2 | `run_resolved` returns nothing | 26: five `s1700` unit tests, 21 baselines |
| M3 | the resolved list is empty | 22 |
| M4 | the file tier is listed in the scan's tree list | 22 (it is rejected there and recorded in C255, which changes every baseline) |
| M5 | the file tier returns no components | 21 |
| M6 | the file tier returns no counters | 14 |
| M7 | the scan site does not take the counters | 14 |
| M8 | the scan site's resolved set is empty | 5 |
| M9 | a member's scan keeps the scan's exclusions | 1: `an_archive_members_scan_has_no_exclusions` (added after a first run, in which M9 survived) |
| M10 | the accounted paths are ignored | 1: `test-inputs-orphan` |
| M11 | full mode de-duplicates | 4 |
| M12 | the source-shape restriction is ignored | 2 |
| M13 | `skip_build_dirs` is inverted | 17 |
| M14 | the root-excluded check is removed | 1: `root-excluded-orphan` |
| M15 | a member's scan skips the resolved phase | 6 |
| M16 | a member's scan keeps the scan-target name | 1: `an_archive_members_scan_has_no_scan_target_name` (added after a first run, in which M16 survived) |
| M17 | the scan does not descend | 11 |
| M18 | the exit status is decided before the resolved phase | 1: the order test in `cataloger_reachability.rs` |
| M19 | the scan site drops the resolved phase's failures | 1: the same test (a check on the source, see below) |
| M20 | a member's scan drops the resolved phase's failures | 1: the same test (a check on the source) |
| M21 | `run_resolved` keeps a main module | 1: `s1700_a_main_module_loses_the_output` |
| M22 | `run_resolved` keeps package entries | 1: `s1700_package_entries_lose_the_output` |
| M23 | the scan command calls the walker directly again | 1: `the_file_tier_and_the_descent_are_not_called_around_the_interface` |

**M18 to M20 are checked on the source, not on behaviour.** No built-in resolved-phase cataloger can fail in a released binary, and the scan command cannot be given a synthetic one. So `the_resolved_phase_runs_after_the_marking_and_before_the_status` asserts the statement order in `scan_cmd.rs` and that both sites extend the failure list. The behaviour of a resolved-phase failure is covered by unit tests: the dispatcher records it (`s1700_a_resolved_phase_failure_is_recorded_and_loses_the_output`), and the root rule leaves the root (`s1700_a_resolved_phase_failure_does_not_withdraw_the_root`, with a control).

**First runs.**
- M5's and M23's first edits did not compile. M5 removed `collect()`'s only use, leaving it untyped; M23's `&unreachable!()` is `&!`. Both were rewritten and re-run.
- M9 and M16 survived the first run. Each gained a test that pins today's behaviour of an archive member's scan, with a control.

## Raw output

```
== M1 the phase check is removed
   tests run=37; Summary [   0.023s] 10 tests run: 8 passed, 2 failed, 5983 skipped | Summary [   2.564s] 27 tests run: 27 passed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_a_resolved_cataloger_in_a_tree_list_is_rejected
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_a_tree_cataloger_in_the_resolved_list_is_rejected
   reverted (cp + cmp)
== M2 run_resolved returns nothing
   tests run=37; Summary [   0.022s] 10 tests run: 5 passed, 5 failed, 5983 skipped | Summary [   2.411s] 27 tests run: 6 passed, 21 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_a_main_module_loses_the_output
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_a_resolved_phase_cataloger_sees_what_is_in_hand
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_a_resolved_phase_failure_is_recorded_and_loses_the_output
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_a_tree_cataloger_in_the_resolved_list_is_rejected
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_package_entries_lose_the_output
   FAILED: waybill::file_tier_archive_catalogers an_archive_members_file_tier_runs_against_the_members_own_components
   FAILED: waybill::file_tier_archive_catalogers the_modes_report_what_they_should
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_full
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar_top
   FAILED: waybill::file_tier_archive_catalogers tree_no_package_db_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_scratch
   FAILED: waybill::file_tier_archive_catalogers tree_rootfs_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_budget_zero
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_bytes
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_members
   FAILED: waybill::file_tier_archive_catalogers tree_tar_top_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_full
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_orphan
   reverted (cp + cmp)
== M3 the resolved list is empty
   tests run=37; Summary [   0.020s] 10 tests run: 9 passed, 1 failed, 5983 skipped | Summary [   2.467s] 27 tests run: 6 passed, 21 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_the_built_in_lists_hold_the_file_tier_in_its_phase
   FAILED: waybill::file_tier_archive_catalogers an_archive_members_file_tier_runs_against_the_members_own_components
   FAILED: waybill::file_tier_archive_catalogers the_modes_report_what_they_should
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_full
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar_top
   FAILED: waybill::file_tier_archive_catalogers tree_no_package_db_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_scratch
   FAILED: waybill::file_tier_archive_catalogers tree_rootfs_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_budget_zero
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_bytes
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_members
   FAILED: waybill::file_tier_archive_catalogers tree_tar_top_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_full
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_orphan
   reverted (cp + cmp)
== M4 the file tier is listed in the scan's tree list
   tests run=37; Summary [   0.021s] 10 tests run: 9 passed, 1 failed, 5983 skipped | Summary [   2.554s] 27 tests run: 6 passed, 21 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_the_built_in_lists_hold_the_file_tier_in_its_phase
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_full
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_off
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar_top
   FAILED: waybill::file_tier_archive_catalogers tree_no_scratch
   FAILED: waybill::file_tier_archive_catalogers tree_root_excluded_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_rootfs_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_budget_zero
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_bytes
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_members
   FAILED: waybill::file_tier_archive_catalogers tree_tar_top_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_full
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_orphan
   reverted (cp + cmp)
== M5 the file tier returns no components
   tests run=37; Summary [   0.021s] 10 tests run: 10 passed, 5983 skipped | Summary [   2.449s] 27 tests run: 6 passed, 21 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers an_archive_members_file_tier_runs_against_the_members_own_components
   FAILED: waybill::file_tier_archive_catalogers the_modes_report_what_they_should
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_full
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar_top
   FAILED: waybill::file_tier_archive_catalogers tree_no_package_db_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_scratch
   FAILED: waybill::file_tier_archive_catalogers tree_rootfs_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_budget_zero
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_bytes
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_members
   FAILED: waybill::file_tier_archive_catalogers tree_tar_top_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_full
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_orphan
   reverted (cp + cmp)
== M6 the file tier returns no counters
   tests run=37; Summary [   0.024s] 10 tests run: 10 passed, 5983 skipped | Summary [   2.850s] 27 tests run: 13 passed, 14 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_full
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_package_db_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_scratch
   FAILED: waybill::file_tier_archive_catalogers tree_tar_budget_zero
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_bytes
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_members
   reverted (cp + cmp)
== M7 the scan site does not take the counters
   tests run=27; Summary [   2.806s] 27 tests run: 13 passed, 14 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_full
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_package_db_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_scratch
   FAILED: waybill::file_tier_archive_catalogers tree_tar_budget_zero
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_bytes
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_members
   reverted (cp + cmp)
== M8 the scan site's resolved set is empty
   tests run=27; Summary [   2.933s] 27 tests run: 22 passed, 5 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers the_modes_report_what_they_should
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   FAILED: waybill::file_tier_archive_catalogers tree_tar_top_orphan
   reverted (cp + cmp)
== M9 a member's scan keeps the scan's exclusions
   tests run=37; Summary [   0.022s] 10 tests run: 10 passed, 5983 skipped | Summary [   2.858s] 27 tests run: 27 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
== M10 the accounted paths are ignored
   tests run=37; Summary [   0.023s] 10 tests run: 10 passed, 5983 skipped | Summary [   2.838s] 27 tests run: 26 passed, 1 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_orphan
   reverted (cp + cmp)
== M11 full mode de-duplicates
   tests run=37; Summary [   0.023s] 10 tests run: 10 passed, 5983 skipped | Summary [   2.782s] 27 tests run: 23 passed, 4 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers the_modes_report_what_they_should
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_test_inputs_full
   reverted (cp + cmp)
== M12 the source-shape restriction is ignored
   tests run=37; Summary [   0.022s] 10 tests run: 10 passed, 5983 skipped | Summary [   2.830s] 27 tests run: 25 passed, 2 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers the_modes_report_what_they_should
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   reverted (cp + cmp)
== M13 skip_build_dirs is inverted
   tests run=37; Summary [   0.023s] 10 tests run: 9 passed, 1 failed, 5983 skipped | Summary [   3.884s] 27 tests run: 11 passed, 16 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::file_tier::tests::s1700_the_options_keep_their_validation
   FAILED: waybill::file_tier_archive_catalogers the_modes_report_what_they_should
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_full
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree
   FAILED: waybill::file_tier_archive_catalogers tree_inventory_source_tree_restricted
   FAILED: waybill::file_tier_archive_catalogers tree_no_binary_scan_all_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_package_db_tar
   FAILED: waybill::file_tier_archive_catalogers tree_no_scratch
   FAILED: waybill::file_tier_archive_catalogers tree_rootfs_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_budget_zero
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_bytes
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_members
   reverted (cp + cmp)
== M14 the root-excluded check is removed
   tests run=37; Summary [   0.022s] 10 tests run: 10 passed, 5983 skipped | Summary [   5.213s] 27 tests run: 26 passed, 1 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers tree_root_excluded_orphan
   reverted (cp + cmp)
== M15 a member's scan skips the resolved phase
   tests run=37; Summary [   0.026s] 10 tests run: 10 passed, 5983 skipped | Summary [   5.000s] 27 tests run: 21 passed, 6 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers an_archive_members_file_tier_runs_against_the_members_own_components
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_top_orphan
   reverted (cp + cmp)
== M16 a member's scan keeps the scan-target name
   tests run=37; Summary [   0.022s] 10 tests run: 10 passed, 5983 skipped | Summary [   3.982s] 27 tests run: 27 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
== M17 the scan does not descend
   tests run=37; Summary [   0.026s] 10 tests run: 10 passed, 5983 skipped | Summary [   3.953s] 27 tests run: 16 passed, 11 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers an_archive_members_file_tier_runs_against_the_members_own_components
   FAILED: waybill::file_tier_archive_catalogers tree_no_scratch
   FAILED: waybill::file_tier_archive_catalogers tree_tar_budget_zero
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_full
   FAILED: waybill::file_tier_archive_catalogers tree_tar_members_orphan
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested
   FAILED: waybill::file_tier_archive_catalogers tree_tar_nested_too_deep
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_bytes
   FAILED: waybill::file_tier_archive_catalogers tree_tar_over_members
   FAILED: waybill::file_tier_archive_catalogers tree_tar_top_orphan
   reverted (cp + cmp)
== M18 the exit status is decided before the resolved phase
   tests run=50; Summary [  14.062s] 23 tests run: 22 passed, 1 failed, 0 skipped | Summary [   5.232s] 27 tests run: 27 passed, 0 skipped
   FAILED: waybill::cataloger_reachability the_resolved_phase_runs_after_the_marking_and_before_the_status
   reverted (cp + cmp)
== M19 the scan site drops the resolved phase's failures
   tests run=50; Summary [  13.620s] 23 tests run: 22 passed, 1 failed, 0 skipped | Summary [   3.321s] 27 tests run: 27 passed, 0 skipped
   FAILED: waybill::cataloger_reachability the_resolved_phase_runs_after_the_marking_and_before_the_status
   reverted (cp + cmp)
== M20 a member's scan drops the resolved phase's failures
   tests run=50; Summary [  11.247s] 23 tests run: 22 passed, 1 failed, 0 skipped | Summary [   4.015s] 27 tests run: 27 passed, 0 skipped
   FAILED: waybill::cataloger_reachability the_resolved_phase_runs_after_the_marking_and_before_the_status
   reverted (cp + cmp)
== M21 run_resolved keeps a main module
   tests run=10; Summary [   0.026s] 10 tests run: 9 passed, 1 failed, 5983 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_a_main_module_loses_the_output
   reverted (cp + cmp)
== M22 run_resolved keeps package entries
   tests run=10; Summary [   0.026s] 10 tests run: 9 passed, 1 failed, 5983 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1700::s1700_package_entries_lose_the_output
   reverted (cp + cmp)
== M9 a member's scan keeps the scan's exclusions
   tests run=39; Summary [   0.023s] 10 tests run: 10 passed, 5983 skipped | Summary [   5.775s] 29 tests run: 28 passed, 1 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers an_archive_members_scan_has_no_exclusions
   reverted (cp + cmp)
== M16 a member's scan keeps the scan-target name
   tests run=39; Summary [   0.027s] 10 tests run: 10 passed, 5983 skipped | Summary [   5.435s] 29 tests run: 28 passed, 1 failed, 0 skipped
   FAILED: waybill::file_tier_archive_catalogers an_archive_members_scan_has_no_scan_target_name
   reverted (cp + cmp)
== M23 the scan command calls the walker directly again
   tests run=23; Summary [  13.654s] 23 tests run: 22 passed, 1 failed, 0 skipped
   FAILED: waybill::cataloger_reachability the_file_tier_and_the_descent_are_not_called_around_the_interface
   reverted (cp + cmp)
done
```
