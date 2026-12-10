# Mutations (T028)

`mutate.py` applies each mutation alone, runs the named test with `cargo nextest run -p waybill -E 'test(/<name>/)'`, and restores the file from a copy (never git), compared byte for byte.

- **Controls:** `mutate.py --controls` runs every filter unmutated first. Each ran exactly one test, which passed.
- **What counts as a kill:** a nonzero exit with at least one test run. Every kill below shows `1 test run: 0 passed, 1 failed`, so the mutant compiled and its test failed; none is a compile error read as a kill.
- **Result:** 25 of 25 killed. (a)–(w) are T028's list ((o) is not applicable: FR-012 was measured unnecessary at T003). (x)–(z) cover the three fixes T025 found.
- **A driver error on the first run:** anchor (g) occurred twice in `resolve.rs`. The driver stopped inside its `try`, and `finally` restored the file; it was compared with its backup (identical) before the backup was removed. (g) was re-anchored and (g)–(w) rerun.

| | Mutation | Killed by | Result |
|---|---|---|---|
| (a) | containment skips submodule listers | `s1714_us1_a_submodule_contains_its_binary` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (b) | a second lister gets no copy | `s1714_us1_two_listers_one_copy_each` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (c) | the already-contained check removed | `an_already_contained_binary_is_left_and_a_bundled_item_contains` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (d) | contained-in-orphan decided after the binary-derived fallback | `s1714_a_component_in_an_orphan_container_is_contained_in_orphan` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (e) | pcfiledir left undefined | `s1714_us2_link_names_attribute_their_files` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (f) | Libs.private read | `s1714_libs_private_is_not_read` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (g) | the -l match restricted to shared libraries | `s1714_l_names_a_file_whatever_its_role` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (h) | -L outside the root accepted | `s1714_a_directory_outside_the_root_attributes_nothing` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (i) | sole_tree accepts a path outside the tree | `s1714_no_sole_tree` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (j) | header paths count toward sole_tree | `s1714_headers_and_toolchain_paths_are_ignored` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (k) | the project match skipped (any record) | `no_record_marks_the_build` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (l) | the vendoring project matched by substring | `a_record_named_by_a_substring_does_not_match` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (m) | sysdeps_dir accepts two directories | `s1714_sysdeps_dir` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (n) | sysdeps_dir consulted before the table | `s1714_sysdeps_names_table_first_then_build_directory` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (p) | a listed or attributed binary given its project as a further owner | `an_owned_build_is_left` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (q) | unrecorded-vendoring-project given to a build that has a container | `s1714_an_uncontained_vendored_tree_build_is_unrecorded_vendoring_project` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (r) | a record-attributed file keeps spec 1705's dependsOn edge | `s1714_us1_owners_contain_their_binaries` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (s) | shipped_packages ignores containment | `s1713_a_package_with_a_shipped_file_is_not_development` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (t) | records disagreeing on version contain the file anyway | `s1714_us1_owners_contain_their_binaries` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (u) | .C not a compiled suffix | `s1714_cxx_suffixes_are_compiled` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (v) | a Libs: line naming two in-tree libraries attributes both | `s1714_a_line_naming_two_libraries_attributes_nothing` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (w) | -l overrides an attribution by record name | `s1714_l_never_overrides_a_record_name` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (x) | programs qualify as vendored-tree builds | `only_libraries_qualify` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (y) | a bundled C227 item skipped again | `an_already_contained_binary_is_left_and_a_bundled_item_contains` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
| (z) | the occurrence union applied to every PURL | `s1714_occurrences_are_unioned_across_same_purl_entries` | KILLED: 1 test run: 0 passed, 1 failed, 10535 skipped |
