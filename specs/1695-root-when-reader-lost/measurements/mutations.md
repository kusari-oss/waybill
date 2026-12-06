# Mutations

23 mutations (`mutate.py`), each run against the tests it names; each reverted with `cp` and confirmed with `cmp`.

**22 caught, 1 survivor.**

- **M5 (a known gap with no file is located at the scan root): equivalent.** "Anywhere" and "at the scan root" give the same answer for every project: a project at the scan root contains both, a project elsewhere contains neither, and a project with no derivable directory contains nothing either way.
- **M10 survived the first run** and is caught since: the archive test had only projects outside the archive, for which the archive's directory and a path inside it give the same answer. A project inside the same archive was added to the test (it does not contain the loss), and M10 was rerun on its own; its block below is from that rerun.

## Output

```text
== M1 every project contains every loss
   tests run=42; Summary [   0.024s] 14 tests run: 8 passed, 6 failed, 5929 skipped | Summary [   0.790s] 17 tests run: 13 passed, 4 failed, 0 skipped | Summary [   0.678s] 11 tests run: 10 passed, 1 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_known_gap_marks_the_projects_that_do_not_contain_it
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_loss_inside_an_archive_is_at_the_archives_directory
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_pick_of_the_prefix_rule_is_withdrawn
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_sole_project_is_not_inferred_as_the_root
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_mark_names_each_cataloger_once_and_is_recomputed
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_maven_coordinate_fallback_names_the_lost_catalogers
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost b_single_project_with_a_loss_beside_it
   FAILED: waybill::root_when_reader_lost g_longest_common_prefix_with_a_loss_outside_the_pick
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M2 no project contains any loss
   tests run=31; Summary [   0.023s] 14 tests run: 10 passed, 4 failed, 5929 skipped | Summary [   0.821s] 17 tests run: 10 passed, 7 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_known_gap_marks_the_projects_that_do_not_contain_it
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_loss_inside_an_archive_is_at_the_archives_directory
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_pick_of_the_prefix_rule_is_withdrawn
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_sole_project_is_not_inferred_as_the_root
   FAILED: waybill::root_when_reader_lost c_project_at_the_root_with_a_stray_lockfile_beneath
   FAILED: waybill::root_when_reader_lost d_project_one_down_with_a_stray_lockfile_beneath
   FAILED: waybill::root_when_reader_lost e_stray_lockfile_in_the_projects_own_directory
   FAILED: waybill::root_when_reader_lost f_cargo_crate_at_the_root_with_a_stray_lockfile_beneath
   FAILED: waybill::root_when_reader_lost g_ecosystem_priority_with_a_loss_elsewhere
   FAILED: waybill::root_when_reader_lost g_repo_root_with_a_loss_elsewhere
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M3 a directory contains any path it is a text prefix of
   tests run=14; Summary [   0.021s] 14 tests run: 13 passed, 1 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_known_gap_marks_the_projects_that_do_not_contain_it
   reverted (cp + cmp)
== M4 a failure is located at the file it names
   tests run=14; Summary [   0.024s] 14 tests run: 13 passed, 1 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_failure_is_anywhere_and_an_unavailable_input_is_no_loss
   reverted (cp + cmp)
== M5 a known gap with no file is located at the scan root
   tests run=14; Summary [   0.023s] 14 tests run: 14 passed, 5929 skipped
   SURVIVED
   reverted (cp + cmp)
== M6 a cataloger that ran without an input counts as a loss
   tests run=14; Summary [   0.021s] 14 tests run: 13 passed, 1 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_failure_is_anywhere_and_an_unavailable_input_is_no_loss
   reverted (cp + cmp)
== M7 a project with no derivable directory contains everything
   tests run=14; Summary [   0.021s] 14 tests run: 13 passed, 1 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_project_with_no_derivable_directory_contains_nothing
   reverted (cp + cmp)
== M8 the cargo hint is ignored
   tests run=31; Summary [   0.021s] 14 tests run: 13 passed, 1 failed, 5929 skipped | Summary [   0.744s] 17 tests run: 16 passed, 1 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_cargo_hint_locates_a_crate_except_inside_an_archive
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M9 the cargo hint is used for a crate inside an archive
   tests run=14; Summary [   0.035s] 14 tests run: 13 passed, 1 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_cargo_hint_locates_a_crate_except_inside_an_archive
   reverted (cp + cmp)
== M10 a loss inside an archive is located inside the archive
   tests run=14; Summary [   0.078s] 14 tests run: 13 passed, 1 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_loss_inside_an_archive_is_at_the_archives_directory
   reverted (cp + cmp)
done
== M11 a marked choice is not withdrawn
   tests run=42; Summary [   0.022s] 14 tests run: 11 passed, 3 failed, 5929 skipped | Summary [   0.827s] 17 tests run: 13 passed, 4 failed, 0 skipped | Summary [   0.634s] 11 tests run: 10 passed, 1 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_pick_of_the_prefix_rule_is_withdrawn
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_sole_project_is_not_inferred_as_the_root
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_maven_coordinate_fallback_names_the_lost_catalogers
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost b_single_project_with_a_loss_beside_it
   FAILED: waybill::root_when_reader_lost g_longest_common_prefix_with_a_loss_outside_the_pick
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M12 the withdrawal does not name the lost catalogers
   tests run=31; Summary [   0.025s] 14 tests run: 11 passed, 3 failed, 5929 skipped | Summary [   0.808s] 17 tests run: 13 passed, 4 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_pick_of_the_prefix_rule_is_withdrawn
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_sole_project_is_not_inferred_as_the_root
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_maven_coordinate_fallback_names_the_lost_catalogers
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost b_single_project_with_a_loss_beside_it
   FAILED: waybill::root_when_reader_lost g_longest_common_prefix_with_a_loss_outside_the_pick
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M13 the record does not carry the field
   tests run=31; Summary [   0.022s] 14 tests run: 13 passed, 1 failed, 5929 skipped | Summary [   0.820s] 17 tests run: 13 passed, 4 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_sole_project_is_not_inferred_as_the_root
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost b_single_project_with_a_loss_beside_it
   FAILED: waybill::root_when_reader_lost g_longest_common_prefix_with_a_loss_outside_the_pick
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M14 the withdrawal lists no project as not chosen
   tests run=31; Summary [   0.022s] 14 tests run: 12 passed, 2 failed, 5929 skipped | Summary [   0.813s] 17 tests run: 13 passed, 4 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_pick_of_the_prefix_rule_is_withdrawn
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_marked_sole_project_is_not_inferred_as_the_root
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost b_single_project_with_a_loss_beside_it
   FAILED: waybill::root_when_reader_lost g_longest_common_prefix_with_a_loss_outside_the_pick
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M15 the scan command does not run the pass
   tests run=28; Summary [   0.822s] 17 tests run: 13 passed, 4 failed, 0 skipped | Summary [   0.617s] 11 tests run: 10 passed, 1 failed, 0 skipped
   FAILED: waybill::cataloger_errors a_v1_package_lock_is_recorded_and_lowers_the_claims
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost b_single_project_with_a_loss_beside_it
   FAILED: waybill::root_when_reader_lost g_longest_common_prefix_with_a_loss_outside_the_pick
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M16 the CycloneDX builder drops a lone project that was refused
   tests run=17; Summary [   0.830s] 17 tests run: 14 passed, 3 failed, 0 skipped
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost b_single_project_with_a_loss_beside_it
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
== M17 a split document's subproject keeps the mark
   tests run=28; Summary [   0.826s] 17 tests run: 16 passed, 1 failed, 0 skipped | Summary [   0.631s] 11 tests run: 11 passed, 0 skipped
   FAILED: waybill::root_when_reader_lost h_split_documents_keep_their_subproject_as_root
   reverted (cp + cmp)
== M18 the mark is emitted
   tests run=31; Summary [   0.022s] 14 tests run: 13 passed, 1 failed, 5929 skipped | Summary [   0.814s] 17 tests run: 13 passed, 4 failed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_two_keys_are_never_emitted
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost b_single_project_with_a_loss_beside_it
   FAILED: waybill::root_when_reader_lost g_longest_common_prefix_with_a_loss_outside_the_pick
   FAILED: waybill::root_when_reader_lost g_repo_root_with_a_loss_elsewhere
   reverted (cp + cmp)
== M19 the cargo hint is emitted
   tests run=41; Summary [   0.023s] 14 tests run: 13 passed, 1 failed, 5929 skipped | Summary [   0.823s] 17 tests run: 14 passed, 3 failed, 0 skipped | Summary [   1.329s] 10 tests run: 10 passed, 0 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_two_keys_are_never_emitted
   FAILED: waybill::root_when_reader_lost a_reproduction_control_with_every_lockfile_readable
   FAILED: waybill::root_when_reader_lost a_reproduction_with_a_lost_sibling
   FAILED: waybill::root_when_reader_lost f_cargo_crate_at_the_root_with_a_stray_lockfile_beneath
   reverted (cp + cmp)
== M20 every component is marked, not only main modules
   tests run=14; Summary [   0.022s] 14 tests run: 13 passed, 1 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_mark_names_each_cataloger_once_and_is_recomputed
   reverted (cp + cmp)
== M21 a mark from an earlier run is kept
   tests run=14; Summary [   0.025s] 14 tests run: 13 passed, 1 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::the_mark_names_each_cataloger_once_and_is_recomputed
   reverted (cp + cmp)
== M22 a failure refuses a project at the scan root too
   tests run=14; Summary [   0.023s] 14 tests run: 12 passed, 2 failed, 5929 skipped
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_failure_is_anywhere_and_an_unavailable_input_is_no_loss
   FAILED: waybill::bin/waybill generate::root_selector::tests::s1695::a_pick_at_the_scan_root_is_never_withdrawn
   reverted (cp + cmp)
== M23 the cargo reader records no directory
   tests run=31; Summary [   0.023s] 14 tests run: 13 passed, 1 failed, 5929 skipped | Summary [   0.927s] 17 tests run: 15 passed, 2 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::package_db::cargo::tests::s1695_a_crate_records_its_manifest_directory
   FAILED: waybill::root_when_reader_lost f_cargo_crate_at_the_root_with_a_stray_lockfile_beneath
   FAILED: waybill::root_when_reader_lost i_cargo_workspace_member_with_a_loss_beside_it
   reverted (cp + cmp)
done
```
