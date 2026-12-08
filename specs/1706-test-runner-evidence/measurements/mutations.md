# Mutations (T018)

Script: `mutate.py` (one textual change each, built, then `binary(test_runner_evidence) | test(s1706) | binary(installed_test_scope)` run; restored with `cp` and checked with `cmp`). None failed to compile.

- M1 the rule applied to a library: KILLED by s1706_products_tree, s1706_us2_products_are_not_scoped
- M2 a runner rule outranks a declaration: KILLED by s1706_a_declared_program_keeps_its_derivation
- M3 the benchmark derivation swapped with the test one: KILLED by s1706_frameworks_tree, s1706_us2_every_framework_programs_are_scoped
- M4 the Catch2 row removed: KILLED by s1706_frameworks_tree, s1706_us2_every_framework_programs_are_scoped
- M5 framework strings ignored: KILLED by s1706_frameworks_tree, s1706_us2_every_framework_programs_are_scoped, scan_fs::binary::test_runner::tests::s1706_evidence_from_imports_definitions_and_strings
- M6 an init function counted as a runner: KILLED by s1706_products_tree, s1706_us2_products_are_not_scoped, scan_fs::binary::test_runner::tests::s1706_evidence_from_imports_definitions_and_strings, scan_fs::binary::test_runner::tests::s1706_runner_symbols_match_exactly_or_by_mangled_prefix
- M7 gated on a recognised installed tree: KILLED by s1706_a_runner_only_in_the_symbol_table_is_evidence, s1706_frameworks_tree, s1706_known_gap_a_statically_linked_self_test_product_is_scoped, s1706_products_tree, s1706_selftest_tree, s1706_us2_every_framework_programs_are_scoped, s1706_us2_products_are_not_scoped
- M8 C226 scoped counts not incremented: KILLED by s1706_frameworks_tree, s1706_selftest_tree, s1706_us2_every_framework_programs_are_scoped
- M9 .symtab not walked: KILLED by s1706_a_runner_only_in_the_symbol_table_is_evidence
- M10 imported runners ignored: KILLED by s1706_frameworks_tree, s1706_us2_every_framework_programs_are_scoped
- M11 googletest's own-main string ignored: KILLED by s1706_frameworks_tree, s1706_us2_every_framework_programs_are_scoped, scan_fs::binary::test_runner::tests::s1706_evidence_from_imports_definitions_and_strings
- M12 C226 new keys listed without evidence: KILLED by us1_declared_test_payload_is_test_scoped

**12 of 12 killed.** M2 and M9 needed tests added for them (`s1706_a_declared_program_keeps_its_derivation`, `s1706_a_runner_only_in_the_symbol_table_is_evidence`): no tree had a declared program with runner evidence, or a runner only in `.symtab`.

Not run: "applied to an OS-owned file". The binary tier never reads a file an OS package owns, so the rule's own ownership check cannot be reached by any input; FR-014 holds without it (`s1706_an_os_owned_test_program_is_not_scoped`).
