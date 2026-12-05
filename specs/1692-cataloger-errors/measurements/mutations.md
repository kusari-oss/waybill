# Mutations (T030, SC-010)

Run 2026-12-05 with `mutate.py` (this directory) on commit `234fcbdb`, after the three-state change. Each mutation changes one place, runs the named tests, and is reverted with `cp` and confirmed with `cmp`. A mutation that does not compile, or for which no test ran, stops the run.

**20 of 20 caught.** The working tree was clean afterwards (`git status`). An earlier run of the first 15 on `34565610` also caught all 15.

SC-010's five: not recording the error (M1), not lowering the claim (M2, M3, M4, M12), continuing after a fatal error (M5), dropping cargo's divergence fact (M6), emitting the error's message (M7). M16 to M20 cover the split between a known gap and a failure.

```text
== M1 a recoverable error is not recorded
   tests run=12; Summary [   0.020s] 1 test run: 0 passed, 1 failed, 5898 skipped | Summary [   0.913s] 11 tests run: 5 passed, 6 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::a_recoverable_error_is_recorded_and_the_scan_continues
   FAILED: waybill::cataloger_errors a_failure_inside_an_archive_is_recorded_in_the_parent
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::cataloger_errors an_edited_document_keeps_the_record
   FAILED: waybill::cataloger_errors split_documents_carry_the_record
   FAILED: waybill::cataloger_errors the_record_holds_no_absolute_path
   FAILED: waybill::cataloger_errors three_scans_of_the_v1_tree_are_identical
   reverted (cp + cmp)
== M2 a lost cataloger does not lower the root
   tests run=14; Summary [   0.034s] 3 tests run: 1 passed, 2 failed, 5896 skipped | Summary [   1.037s] 11 tests run: 9 passed, 2 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::cyclonedx::compositions::tests::s1692_a_lowered_root_is_in_no_complete_record
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::cataloger_errors split_documents_carry_the_record
   reverted (cp + cmp)
== M3 the inventory signal ignores a known gap
   tests run=3; Summary [   0.035s] 3 tests run: 1 passed, 2 failed, 5896 skipped
   FAILED: waybill::bin/waybill generate::cyclonedx::compositions::tests::s1692_a_lost_cataloger_lowers_its_ecosystem_and_the_root
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   reverted (cp + cmp)
== M4 the degraded-ecosystem arm is gone
   tests run=3; Summary [   0.040s] 3 tests run: 2 passed, 1 failed, 5896 skipped
   FAILED: waybill::bin/waybill generate::cyclonedx::compositions::tests::s1692_a_lost_cataloger_lowers_its_ecosystem_and_the_root
   reverted (cp + cmp)
== M5 the dispatcher continues after a fatal error
   tests run=15; Summary [   0.083s] 4 tests run: 1 passed, 3 failed, 5895 skipped | Summary [   0.653s] 11 tests run: 9 passed, 2 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::a_fatal_error_decides_over_a_recoverable_one
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::a_fatal_error_stops_the_dispatch
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::a_fatal_cataloger_error_is_returned
   FAILED: waybill::cataloger_errors an_unsupported_cargo_lock_inside_an_archive_behaves_as_before
   FAILED: waybill::cataloger_errors an_unsupported_cargo_lock_stops_the_scan_as_before
   reverted (cp + cmp)
== M6 cargo drops its divergence fact
   tests run=13; Summary [   0.640s] 11 tests run: 10 passed, 1 failed, 0 skipped | Summary [   0.169s] 2 tests run: 1 passed, 1 failed, 0 skipped
   FAILED: waybill::cataloger_errors divergent_crates_give_the_collision_record_they_gave_before
   FAILED: waybill::divergent_purl_summary three_divergent_collisions_emit_sorted_summary
   reverted (cp + cmp)
== M7 the record carries the error's message
   tests run=11; Summary [   0.598s] 11 tests run: 6 passed, 5 failed, 0 skipped
   FAILED: waybill::cataloger_errors a_failure_inside_an_archive_is_recorded_in_the_parent
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::cataloger_errors an_edited_document_keeps_the_record
   FAILED: waybill::cataloger_errors split_documents_carry_the_record
   FAILED: waybill::cataloger_errors the_record_holds_no_absolute_path
   reverted (cp + cmp)
== M8 the record carries the absolute path
   tests run=12; Summary [   0.018s] 1 test run: 0 passed, 1 failed, 5898 skipped | Summary [   0.711s] 11 tests run: 7 passed, 4 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::a_recoverable_error_is_recorded_and_the_scan_continues
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::cataloger_errors an_edited_document_keeps_the_record
   FAILED: waybill::cataloger_errors split_documents_carry_the_record
   FAILED: waybill::cataloger_errors the_record_holds_no_absolute_path
   reverted (cp + cmp)
== M9 npm's v1-lockfile error is fatal
   tests run=12; Summary [   0.546s] 11 tests run: 5 passed, 6 failed, 0 skipped | Summary [   0.131s] 1 test run: 0 passed, 1 failed, 0 skipped
   FAILED: waybill::cataloger_errors a_failure_inside_an_archive_is_recorded_in_the_parent
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::cataloger_errors an_edited_document_keeps_the_record
   FAILED: waybill::cataloger_errors split_documents_carry_the_record
   FAILED: waybill::cataloger_errors the_record_holds_no_absolute_path
   FAILED: waybill::cataloger_errors three_scans_of_the_v1_tree_are_identical
   FAILED: waybill::polyglot_legacy_lockfile_robustness v1_lockfile_does_not_abort_scan_or_block_other_readers
   reverted (cp + cmp)
== M10 cargo's unsupported-lockfile error is recoverable
   tests run=11; Summary [   0.660s] 11 tests run: 9 passed, 2 failed, 0 skipped
   FAILED: waybill::cataloger_errors an_unsupported_cargo_lock_inside_an_archive_behaves_as_before
   FAILED: waybill::cataloger_errors an_unsupported_cargo_lock_stops_the_scan_as_before
   reverted (cp + cmp)
== M11 a failed registration is not recorded
   tests run=1; Summary [   0.138s] 1 test run: 0 passed, 1 failed, 5898 skipped
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::a_failed_registration_is_recorded
   reverted (cp + cmp)
== M12 graph completeness ignores a known gap
   tests run=14; Summary [   0.031s] 3 tests run: 2 passed, 1 failed, 5896 skipped | Summary [   0.771s] 11 tests run: 9 passed, 2 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::cataloger_errors split_documents_carry_the_record
   reverted (cp + cmp)
== M13 SPDX 3 does not emit the row
   tests run=11; Summary [   0.661s] 11 tests run: 7 passed, 4 failed, 0 skipped
   FAILED: waybill::cataloger_errors a_failure_inside_an_archive_is_recorded_in_the_parent
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::cataloger_errors split_documents_carry_the_record
   FAILED: waybill::cataloger_errors the_record_holds_no_absolute_path
   reverted (cp + cmp)
== M14 the archive merge keeps the sub-scan's path
   tests run=12; Summary [   0.021s] 1 test run: 0 passed, 1 failed, 5898 skipped | Summary [   0.795s] 11 tests run: 10 passed, 1 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::archive::merge::tests::merge_applies_each_rule
   FAILED: waybill::cataloger_errors a_failure_inside_an_archive_is_recorded_in_the_parent
   reverted (cp + cmp)
== M15 an undeclared fact is not recorded
   tests run=3; Summary [   0.094s] 3 tests run: 1 passed, 2 failed, 5896 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::an_undeclared_fact_is_recorded
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::an_undeclared_fact_is_a_recorded_failure
   reverted (cp + cmp)
== M16 every loss is treated as a known gap
   tests run=4; Summary [   0.032s] 3 tests run: 2 passed, 1 failed, 5896 skipped | Summary [   0.014s] 1 test run: 0 passed, 1 failed, 5898 skipped
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   FAILED: waybill::bin/waybill scan_fs::catalog::failures::tests::records_are_ordered_and_identical_ones_collapse
   reverted (cp + cmp)
== M17 the known gap is treated as a failure
   tests run=14; Summary [   0.031s] 3 tests run: 2 passed, 1 failed, 5896 skipped | Summary [   0.789s] 11 tests run: 9 passed, 2 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::cataloger_errors split_documents_carry_the_record
   reverted (cp + cmp)
== M18 a failure leaves graph completeness partial
   tests run=3; Summary [   0.037s] 3 tests run: 2 passed, 1 failed, 5896 skipped
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   reverted (cp + cmp)
== M19 a failed ecosystem is not made unknown
   tests run=3; Summary [   0.032s] 3 tests run: 1 passed, 2 failed, 5896 skipped
   FAILED: waybill::bin/waybill generate::cyclonedx::compositions::tests::s1692_a_lost_cataloger_lowers_its_ecosystem_and_the_root
   FAILED: waybill::bin/waybill generate::spdx::tests::s1692_a_lost_cataloger_is_recorded_in_every_format_and_lowers_the_claims
   reverted (cp + cmp)
== M20 SPDX 3 keeps a lowered root complete
   tests run=15; Summary [   0.020s] 1 test run: 0 passed, 1 failed, 5898 skipped | Summary [   0.031s] 3 tests run: 3 passed, 5896 skipped | Summary [   0.841s] 11 tests run: 10 passed, 1 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::spdx::v3_relationships::m1069_tests::the_root_follows_its_own_record_unless_it_is_in_an_ecosystem_set
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   reverted (cp + cmp)
done
```
