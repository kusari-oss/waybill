# Mutations (T030, SC-007)

Each mutation was applied to the source, the 1703 tests run (`-E 'test(/s1703|selection::tests|tag_consistency/)'`), and the file restored with `cp` and checked equal to the original. A mutation that compiles and leaves every test passing has *survived*.

| Mutation | First run | After the fix | Caught by |
|---|---|---|---|
| M1 a '-' term adds | CAUGHT | — | `s1703_a_deselected_ecosystem_is_incomplete_never_unknown`, `s1703_a_selected_scan_records_what_ran_in_all_three_formats`, `s1703_a_selection_equal_to_the_default_set_changes_nothing` |
| M2 removals apply before additions | CAUGHT | — | `prefixed_terms_edit_the_default_set_in_order` |
| M3 unknown terms accepted | CAUGHT | — | `s1703_a_refused_selection_runs_nothing`, `unknown_terms_are_all_named` |
| M4 mixed values accepted | CAUGHT | — | `s1703_a_refused_selection_runs_nothing`, `malformed_values_are_refused` |
| M5 a tag expands to one cataloger | CAUGHT | — | `s1703_a_selected_scan_records_what_ran_in_all_three_formats`, `s1703_a_tag_keeps_exactly_its_ecosystem`, `s1703_the_reason_names_only_what_would_have_run` |
| M6 an archive member drops the selection | CAUGHT | — | `s1703_an_archive_members_scan_uses_the_selection` |
| M7 a deselected producer is lost | CAUGHT | — | `s1703_a_deselected_ecosystem_is_incomplete_never_unknown`, `s1703_deselecting_a_producer_records_its_consumers_without_alarm`, `s1703_the_reason_names_only_what_would_have_run` |
| M8 Chosen is a known gap | CAUGHT | — | `s1703_a_deselection_is_not_a_lost_reader`, `s1703_deselecting_a_producer_records_its_consumers_without_alarm`, `s1703_the_reason_names_only_what_would_have_run` |
| M9 a deselection is unknown | SURVIVED | CAUGHT | `s1703_a_deselection_lowers_complete_to_partial_and_the_root_to_incomplete` |
| M10 root containment counts a choice | CAUGHT | — | `s1703_the_root_is_the_one_a_tree_without_the_deselected_projects_gives` |
| M11 the record without a selection | CAUGHT | — | `s1703_a_selection_equal_to_the_default_set_changes_nothing`, `s1703_baseline_no_binary_scan_all`, `s1703_baseline_no_binary_scan_go` |
| M12 no contradiction check | CAUGHT | — | `s1703_a_refused_selection_runs_nothing`, `an_identifier_a_flag_keeps_out_contradicts_it` |
| M13 the root's claim is unknown | SURVIVED | CAUGHT | `s1703_a_deselection_lowers_complete_to_partial_and_the_root_to_incomplete` |
| M14 the file tier ignores the selection | CAUGHT | — | `s1703_a_tag_keeps_exactly_its_ecosystem`, `s1703_the_reason_names_only_what_would_have_run` |
| M15 a deselected unpinned reader registers | CAUGHT | — | `s1703_a_deselected_ecosystem_is_incomplete_never_unknown`, `s1703_a_tag_keeps_exactly_its_ecosystem`, `s1703_deselecting_a_producer_records_its_consumers_without_alarm` |
| M16 a deselected pinned reader registers | CAUGHT | — | `s1703_a_deselected_ecosystem_is_incomplete_never_unknown`, `s1703_a_tag_keeps_exactly_its_ecosystem`, `s1703_an_archive_members_scan_uses_the_selection` |
| M17 --no-package-db keeps nothing out | CAUGHT | — | `s1703_a_refused_selection_runs_nothing`, `an_identifier_a_flag_keeps_out_contradicts_it`, `flags_keep_catalogers_out_of_the_default_set` |
| M18 input-deselected for a lost consumer path | CAUGHT | — | `s1703_deselecting_a_producer_records_its_consumers_without_alarm` |

**Two survived the first run.** M9 (a deselection makes the scan `unknown`) and M13 (it makes the root's own claim `unknown`) both passed every test, because the multi-ecosystem tree is already `partial` before any deselection (the ELF library's edges are unresolvable), so the `complete` → `partial` branch never ran and no test read the root's claim. `s1703_a_deselection_lowers_complete_to_partial_and_the_root_to_incomplete` scans a tree that is `complete` by default and checks both; it catches both.

All 18 are caught.
