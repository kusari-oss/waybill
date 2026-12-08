# Mutations (T023)

Script: `mutate.py` (one textual change each, built, then `binary(rocm_versions_graph) | test(s1705)` run; restored with `cp` and checked with `cmp`). A change that does not compile would count as a failed mutation; none failed to compile.

- M1 edge for files whose packages disagree: KILLED by s1705_exported_targets_tree, s1705_us3_a_linked_file_reaches_its_packages
- M2 the file->package edge omitted: KILLED by s1705_bundled_tree, s1705_exported_targets_tree, s1705_nested_tree, s1705_sysdeps_tree, s1705_therock_tree, s1705_us2_renamed_libraries_reach_their_records, s1705_us3_a_linked_file_reaches_its_packages
- M3 the binary->file edge removed: KILLED by s1705_exported_targets_tree, s1705_sysdeps_tree, s1705_us2_an_unreached_renamed_library_is_named_without_a_version, s1705_us2_renamed_libraries_reach_their_records, s1705_us3_a_linked_file_reaches_its_packages
- M4 the release used as TheRock's version: KILLED by s1705_therock_tree, s1705_us1_therock_submodules_have_pinned_identities
- M5 a monorepo merged into one of its records: KILLED by s1705_therock_tree, s1705_us1_therock_submodules_have_pinned_identities
- M6 two components for a merged project: KILLED by s1705_therock_tree, s1705_us1_therock_submodules_have_pinned_identities
- M7 attribution ignoring submodule paths: KILLED by s1705_therock_tree, s1705_us1_therock_submodules_have_pinned_identities
- M8 a bundled tree joined on its name: KILLED by s1705_bundled_tree, s1705_us4_a_bundled_tree_joins_only_on_evidence
- M9 inheritance by any copy, not every copy: KILLED by s1705_nested_tree, s1705_us5_a_tree_also_shipped_in_a_product_library_keeps_no_scope
- M10 the inherited pass before the test-scope pass: KILLED by s1705_us5_what_is_compiled_into_a_test_binary_is_test
- M11 an upstream name for a library a record lists: SURVIVED the first run (no tree had a TheRock manifest and a record-listed renamed library). Test `s1705_us2_a_listed_renamed_library_gets_no_second_name` added; re-run alone: KILLED by it.
- M12 the upstream name with a version: KILLED by s1705_us2_an_unreached_renamed_library_is_named_without_a_version
- M13 a lookalike path matching a submodule: KILLED by s1705_therock_tree, s1705_us1_therock_submodules_have_pinned_identities
- M14 the release as a version, in the submodule pin: KILLED by s1705_therock_tree, s1705_us1_therock_submodules_have_pinned_identities

**15 of 15 killed.** Not run: "inherited scope applied to a component scoped already" (tasks.md): no path produces a nested component with a scope of its own, so no test can tell the difference.

- M15 a renamed library given a versionless name although a record of its upstream name exists (found by the SDK after-run: `zlib.pc` beside `librocm_sysdeps_z`, two copies): KILLED by s1705_us2_a_renamed_library_reaches_its_record_by_upstream_name.
