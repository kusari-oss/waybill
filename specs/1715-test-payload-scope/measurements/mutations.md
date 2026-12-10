# Spec 1715 T026: mutations

`measurements/mutate.py` applies each mutation as one exact-string edit, runs this spec's tests (`test(/test_scope::|file_names::/) | binary(test_payload_scope)`, 62 tests), restores the file with a copy, and checks it byte for byte.

**First run:** the script reported 4 survivors, (e), (j), (m) and (o), each with "1 failed" in nextest's summary. Its FAIL-line pattern missed unit tests, which nextest prints as `waybill::bin/waybill <path>`, and it judged by that list. Fixed to read the test name as the FAIL line's last token, and to judge by the summary's failed count. All 15 were then rerun.

```text
(a) tokens accepted: killed; s1715_named_same_dir, s1715_us1_named_files_are_test_payload, scan_fs::binary::file_names::tests::a_token_inside_a_longer_string_names_nothing
(b) substring match: killed; s1715_named_same_dir, s1715_us1_named_files_are_test_payload, scan_fs::binary::file_names::tests::a_path_with_whitespace_names_nothing, scan_fs::binary::file_names::tests::a_paths_last_segment_names_a_file, scan_fs::binary::file_names::tests::a_substring_names_nothing, scan_fs::binary::file_names::tests::a_token_inside_a_longer_string_names_nothing, scan_fs::binary::file_names::tests::the_wire_form_is_an_object_of_strengths
(c) same-directory layout exclusion removed: killed; s1715_named_by_segment, s1715_us1_a_source_segment_reaches_and_layout_names_do_not, scan_fs::test_scope::naming::tests::the_same_directory_does_not_count_in_a_layout_directory
(d) segment layout exclusion removed: killed; s1715_named_by_segment, s1715_us1_a_source_segment_reaches_and_layout_names_do_not, scan_fs::test_scope::naming::tests::layout_and_build_tree_segments_never_qualify
(e) build-tree exclusion removed: killed; scan_fs::test_scope::naming::tests::layout_and_build_tree_segments_never_qualify
(f) runtime-namer hold removed: killed; s1715_helper_chain, s1715_runtime_holds, s1715_us1_helpers_pass_the_scope_on_and_runtime_cycles_stay, s1715_us1_runtime_evidence_holds_a_file, scan_fs::test_scope::naming::tests::a_cycle_with_a_runtime_member_stays_runtime, scan_fs::test_scope::naming::tests::a_held_candidate_is_evidence_against_the_rest, scan_fs::test_scope::naming::tests::a_runtime_name_holds_a_file
(g) runtime-dependent hold removed: killed; s1715_examples, s1715_runtime_holds, s1715_us1_runtime_evidence_holds_a_file, s1715_us3_samples_and_examples_are_development, scan_fs::test_scope::naming::tests::a_held_candidate_is_evidence_against_the_rest, scan_fs::test_scope::naming::tests::a_runtime_dependent_holds_a_file_and_a_dev_dependent_does_not, scan_fs::test_scope::tests::s1715_examples_are_development_unless_a_rule_or_evidence_says_otherwise
(h) one pass instead of a fixed point: killed; s1715_helper_chain, s1715_named_same_dir, s1715_us1_helpers_pass_the_scope_on_and_runtime_cycles_stay, s1715_us1_named_files_are_test_payload, scan_fs::test_scope::naming::tests::a_cycle_with_a_runtime_member_stays_runtime, scan_fs::test_scope::naming::tests::a_helper_chain_and_a_cycle_are_scoped
(i) any-path instead of all-paths: killed; s1715_copies, s1715_us1_a_merged_copy_with_an_unnamed_path_stays_runtime, scan_fs::test_scope::naming::tests::a_component_is_scoped_only_when_every_path_is_reached
(j) FR-006 applied to records: killed; scan_fs::test_scope::tests::s1715_examples_are_development_unless_a_rule_or_evidence_says_otherwise
(k) FR-006's installed-tree gate removed: killed; s1715_examples_unrecognised, s1715_us3_examples_outside_an_installed_tree_are_unchanged, scan_fs::test_scope::tests::s1715_examples_are_development_unless_a_rule_or_evidence_says_otherwise
(l) step 3 before step 2: killed; s1715_examples, s1715_us3_samples_and_examples_are_development, scan_fs::test_scope::tests::s1715_examples_are_development_unless_a_rule_or_evidence_says_otherwise
(m) the binary's own name kept: killed; scan_fs::binary::file_names::tests::the_binarys_own_name_is_dropped
(n) not-named and kept-runtime always emitted: killed; s1715_copies, s1715_examples, s1715_named_by_segment, s1715_no_input_keeps_its_c226, s1715_no_inputs, s1715_unlinked_neighbour, s1715_us1_a_merged_copy_with_an_unnamed_path_stays_runtime, s1715_us1_a_source_segment_reaches_and_layout_names_do_not, s1715_us2_an_unlinked_unnamed_neighbour_stays_runtime, s1715_us3_samples_and_examples_are_development, scan_fs::test_scope::tests::s1715_c226_is_unchanged_without_a_naming_rule, scan_fs::test_scope::tests::the_wire_record_and_its_absence
(o) the same-PURL rule removed: killed; scan_fs::test_scope::naming::tests::copies_sharing_a_purl_are_scoped_together_or_not_at_all
restored tree: compiled=True failed=[] Summary [   1.524s] 62 tests run: 62 passed, 10530 skipped
15 of 15 mutations killed
```
