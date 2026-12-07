# Mutations (SC-007)

`mutate.py` applies each mutation, runs the tests named for it, records which failed, restores the file with `cp` and confirms with `cmp`. The run reported a mutation that does not compile, and stopped if no test ran.

## Result

**All 17 are caught on the first run, and all 17 compile.**

| # | Mutation | Caught by |
|---|---|---|
| M1 | the cataloger returns no fact | 14: every closure baseline, the scan-wide unit test |
| M2 | it reads the closure when not requested | 7: `no-flags`, `eval-only`, `eval-no-nix` and others (their `nix` call logs) |
| M3 | an archive member's scan keeps the closure options | 1: the `flake-in-tar` call log. A leaked read re-reads the scan root's flake (`ClosureOptions::project` is the scan's root), so it shows as duplicate calls, not as a call naming the archive. |
| M4 | the scan-wide list is empty | 15 |
| M5 | the read is also in the scan's tree list | 1: `s1701_the_closure_read_is_scan_wide_only` |
| M6 | `scan_path` does not take the fact | 14 |
| M7 | the scan command passes options that are not requested | 14 |
| M8 | `--offline` is ignored | 2: `offline-closure`, `a_degraded_closure_is_recorded_once` |
| M9 | the IFD policy is inverted for the closure | 24 (this spec's baselines and `nix_allow_ifd`) |
| M10 | the attribute is ignored | 1: `closure_subject::a_nixos_configurations_subject_is_its_toplevel` (this spec's trees use the default attribute) |
| M11 | the licences step is skipped | 21 (`closure_licenses`; this spec's stub never answers the licence evaluation) |
| M12 | the policy (C217) is not returned | 7 |
| M13 | the closure is handed the canonical root | 9 (the call logs: `<root-real>` instead of `<root>`) |
| M14 | the scan-wide run happens only when the package readers run | 1: `no-package-db-closure` |
| M15 | the IFD verdict is not returned | 6 |
| M16 | the host system is not returned | 4 |
| M17 | the scan command calls `closure::resolve` directly again | 1: `the_closure_read_is_not_called_around_the_interface` |

**Not mutated, with the reason:** the archive merge's `parent_only` rule for `nix_closure`. A member's scan never has a closure (M3 guards that), so a merge that kept one has nothing to keep.

## Raw output

```
== M1 the cataloger returns no fact
   tests run=21; Summary [   0.014s] 2 tests run: 2 passed, 5993 skipped | Summary [   4.763s] 19 tests run: 5 passed, 14 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger a_degraded_closure_is_recorded_once
   FAILED: waybill::nix_closure_cataloger require_root_contents_missing_is_an_error
   FAILED: waybill::nix_closure_cataloger the_closure_trees_show_what_they_should
   FAILED: waybill::nix_closure_cataloger tree_closure_eval_error
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_refused
   FAILED: waybill::nix_closure_cataloger tree_closure_no_nix
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_closure_timeout
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   FAILED: waybill::nix_closure_cataloger tree_offline_closure
   reverted (cp + cmp)
== M2 the cataloger reads the closure when it was not requested
   tests run=21; Summary [   0.770s] 2 tests run: 1 passed, 1 failed, 5993 skipped | Summary [   4.906s] 19 tests run: 13 passed, 6 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1701::s1701_run_unwalked_runs_tree_catalogers_only
   FAILED: waybill::nix_closure_cataloger an_archive_members_scan_runs_no_closure
   FAILED: waybill::nix_closure_cataloger the_closure_trees_show_what_they_should
   FAILED: waybill::nix_closure_cataloger tree_eval_no_nix
   FAILED: waybill::nix_closure_cataloger tree_eval_only
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flags
   reverted (cp + cmp)
== M3 an archive member's scan keeps the closure options
   tests run=21; Summary [   0.014s] 2 tests run: 2 passed, 5993 skipped | Summary [   4.799s] 19 tests run: 18 passed, 1 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   reverted (cp + cmp)
== M4 the scan-wide list is empty
   tests run=21; Summary [   0.013s] 2 tests run: 1 passed, 1 failed, 5993 skipped | Summary [   1.744s] 19 tests run: 5 passed, 14 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1701::s1701_the_closure_read_is_scan_wide_only
   FAILED: waybill::nix_closure_cataloger a_degraded_closure_is_recorded_once
   FAILED: waybill::nix_closure_cataloger require_root_contents_missing_is_an_error
   FAILED: waybill::nix_closure_cataloger the_closure_trees_show_what_they_should
   FAILED: waybill::nix_closure_cataloger tree_closure_eval_error
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_refused
   FAILED: waybill::nix_closure_cataloger tree_closure_no_nix
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_closure_timeout
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   FAILED: waybill::nix_closure_cataloger tree_offline_closure
   reverted (cp + cmp)
== M5 the closure read is also in the scan's tree list
   tests run=21; Summary [   0.014s] 2 tests run: 1 passed, 1 failed, 5993 skipped | Summary [   4.858s] 19 tests run: 19 passed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::s1701::s1701_the_closure_read_is_scan_wide_only
   reverted (cp + cmp)
== M6 scan_path does not take the fact
   tests run=21; Summary [   0.013s] 2 tests run: 2 passed, 5993 skipped | Summary [   4.808s] 19 tests run: 5 passed, 14 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger a_degraded_closure_is_recorded_once
   FAILED: waybill::nix_closure_cataloger require_root_contents_missing_is_an_error
   FAILED: waybill::nix_closure_cataloger the_closure_trees_show_what_they_should
   FAILED: waybill::nix_closure_cataloger tree_closure_eval_error
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_refused
   FAILED: waybill::nix_closure_cataloger tree_closure_no_nix
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_closure_timeout
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   FAILED: waybill::nix_closure_cataloger tree_offline_closure
   reverted (cp + cmp)
== M7 the scan command passes options that are not requested
   tests run=19; Summary [   1.912s] 19 tests run: 5 passed, 14 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger a_degraded_closure_is_recorded_once
   FAILED: waybill::nix_closure_cataloger require_root_contents_missing_is_an_error
   FAILED: waybill::nix_closure_cataloger the_closure_trees_show_what_they_should
   FAILED: waybill::nix_closure_cataloger tree_closure_eval_error
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_refused
   FAILED: waybill::nix_closure_cataloger tree_closure_no_nix
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_closure_timeout
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   FAILED: waybill::nix_closure_cataloger tree_offline_closure
   reverted (cp + cmp)
== M8 offline is ignored
   tests run=19; Summary [   4.760s] 19 tests run: 17 passed, 2 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger a_degraded_closure_is_recorded_once
   FAILED: waybill::nix_closure_cataloger tree_offline_closure
   reverted (cp + cmp)
== M9 the IFD policy is inverted for the closure
   tests run=38; Summary [   2.898s] 19 tests run: 7 passed, 12 failed, 0 skipped | Summary [   1.383s] 19 tests run: 7 passed, 12 failed, 0 skipped
   FAILED: waybill::nix_allow_ifd t012a_the_opt_in_reads_an_ifd_flakes_closure
   FAILED: waybill::nix_allow_ifd t012b_without_the_flag_every_call_refuses
   FAILED: waybill::nix_allow_ifd t012c_an_unverified_allowance_degrades_before_anything_is_evaluated
   FAILED: waybill::nix_allow_ifd t012d_a_failed_ifd_build_is_distinct_from_the_refusal
   FAILED: waybill::nix_allow_ifd t012f_prime_the_output_selection_allows_ifd_under_the_opt_in
   FAILED: waybill::nix_allow_ifd t012f_the_opt_in_never_accepts_flake_config_or_goes_impure
   FAILED: waybill::nix_allow_ifd t021h_the_ifd_degradation_warn_names_the_flag
   FAILED: waybill::nix_allow_ifd t021i_sandbox_off_under_the_opt_in_warns_once_and_proceeds
   FAILED: waybill::nix_allow_ifd t021j_no_sandbox_warn_when_the_sandbox_is_on_or_ifd_refused
   FAILED: waybill::nix_allow_ifd t026k_the_opt_in_verified_with_the_sandbox_off_is_recorded_exactly
   FAILED: waybill::nix_allow_ifd t026l_the_default_records_a_verified_refusal
   FAILED: waybill::nix_allow_ifd t026m_an_unverified_allowance_is_recorded_as_such_beside_c190
   FAILED: waybill::nix_closure_cataloger a_degraded_closure_is_recorded_once
   FAILED: waybill::nix_closure_cataloger require_root_contents_missing_is_an_error
   FAILED: waybill::nix_closure_cataloger the_closure_trees_show_what_they_should
   FAILED: waybill::nix_closure_cataloger tree_closure_eval_error
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_refused
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_closure_timeout
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   reverted (cp + cmp)
== M10 the attribute is ignored
   tests run=31; Summary [   4.883s] 19 tests run: 19 passed, 0 skipped | Summary [   1.491s] 12 tests run: 11 passed, 1 failed, 0 skipped
   FAILED: waybill::closure_subject a_nixos_configurations_subject_is_its_toplevel
   reverted (cp + cmp)
== M11 the licences step is skipped
   tests run=38; Summary [   4.851s] 19 tests run: 13 passed, 6 failed, 0 skipped | Summary [   1.596s] 19 tests run: 4 passed, 15 failed, 0 skipped
   FAILED: waybill::closure_licenses a_compound_license_reaches_every_format_as_one_expression
   FAILED: waybill::closure_licenses a_compound_member_without_an_spdx_id_is_preserved_not_faked
   FAILED: waybill::closure_licenses a_declaration_without_an_spdx_id_is_preserved_not_faked
   FAILED: waybill::closure_licenses a_disjunction_keeps_its_operator_in_every_format
   FAILED: waybill::closure_licenses a_failing_evaluation_still_emits_the_document_and_records_why
   FAILED: waybill::closure_licenses a_mappable_declaration_still_reaches_the_id_slot
   FAILED: waybill::closure_licenses a_member_declared_mit_carries_the_spdx_identifier
   FAILED: waybill::closure_licenses a_member_nixpkgs_does_not_describe_is_unlicensed_but_accounted_for
   FAILED: waybill::closure_licenses a_plus_license_is_emitted_as_the_or_later_form
   FAILED: waybill::closure_licenses a_successful_lookup_reports_what_it_licensed
   FAILED: waybill::closure_licenses an_empty_result_reports_zero_coverage_explicitly_rather_than_silence
   FAILED: waybill::closure_licenses compound_licensed_members_count_as_received
   FAILED: waybill::closure_licenses licenses_land_in_each_formats_native_construct
   FAILED: waybill::closure_licenses several_declared_licenses_are_all_carried
   FAILED: waybill::closure_licenses the_join_is_the_store_path_and_not_the_name
   FAILED: waybill::nix_closure_cataloger require_root_contents_missing_is_an_error
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   reverted (cp + cmp)
== M12 the policy is not returned
   tests run=19; Summary [   4.897s] 19 tests run: 12 passed, 7 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger tree_closure_eval_error
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_closure_timeout
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   reverted (cp + cmp)
== M13 the closure is handed the canonical root
   tests run=19; Summary [   4.843s] 19 tests run: 10 passed, 9 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger require_root_contents_missing_is_an_error
   FAILED: waybill::nix_closure_cataloger tree_closure_eval_error
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_closure_timeout
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   reverted (cp + cmp)
== M14 the scan-wide run happens only when the package readers run
   tests run=19; Summary [   4.884s] 19 tests run: 18 passed, 1 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   reverted (cp + cmp)
== M15 the IFD verdict is not returned
   tests run=38; Summary [   4.916s] 19 tests run: 13 passed, 6 failed, 0 skipped | Summary [   1.134s] 19 tests run: 19 passed, 0 skipped
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_flake_in_tar
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   FAILED: waybill::nix_closure_cataloger tree_no_package_db_closure
   reverted (cp + cmp)
== M16 the host system is not returned
   tests run=19; Summary [   4.818s] 19 tests run: 15 passed, 4 failed, 0 skipped
   FAILED: waybill::nix_closure_cataloger tree_closure_ifd_allowed
   FAILED: waybill::nix_closure_cataloger tree_closure_only
   FAILED: waybill::nix_closure_cataloger tree_eval_and_closure
   FAILED: waybill::nix_closure_cataloger tree_no_flake
   reverted (cp + cmp)
== M17 the scan command calls closure::resolve directly again
   tests run=26; Summary [  11.006s] 26 tests run: 25 passed, 1 failed, 0 skipped
   FAILED: waybill::cataloger_reachability the_closure_read_is_not_called_around_the_interface
   reverted (cp + cmp)
```
