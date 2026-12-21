# Mutations (T030, 2026-12-21)

Spec 1983's runner (`mutations/run.py`), on the plan's decision points (`mutations/mutations.py`); raw results in `mutations/results.tsv`. Tests selected per tasks.md: `--bins` and the suites `maven_resolution_rules`, `maven_effective_pom`, `os_readers_on_trait`, `cataloger_selection`, `subject_and_reach`, `binary_tier_cataloger`, `cataloger_pass_hooks`, `cdx_regression`, filtered `test(/spec1985|catalog_tests|maven/)` plus those binaries.

- **Positive control:** the selection unmutated runs 385 tests, 385 passed, 29 of them spec 1985's own.
- **Result:** 23 mutations, 23 killed. Two survived the first run, and each now has a test that kills it:
  - **E02**, a Maven merge that keeps only the first pom's edges. `us2_a_merged_project_keeps_every_declarations_edge` merges a Gradle and a Maven project, which meet in the cross-reader merge, not in the Maven reader's own. `us2_two_poms_with_one_coordinate_keep_both_their_edges` (fixture `two-poms`) now kills it.
  - **H04**, C151 without the host's repository. No test scanned with the flag and a parent absent from both. `us3_with_the_flag_c151_names_the_hosts_repository_too` now kills it.

| Id | Mutation | Verdict | Killed by (first failing tests) |
|---|---|---|---|
| W01 | the walk follows a test dependency | KILLED | waybill::bin/waybill scan_fs::package_db::maven::tests::bfs_test_scope_filter_prunes_transitive_tree; waybill::maven_resolution_rules us1_a_dependencys_non_tran |
| W02 | the walk follows a provided dependency | KILLED | waybill::maven_resolution_rules us1_a_dependencys_non_transitive_scopes_are_not_followed |
| W03 | the walk follows an optional dependency | KILLED | waybill::maven_resolution_rules us1_a_dependencys_non_transitive_scopes_are_not_followed |
| W04 | the managed scope does not reach a transitive | KILLED | waybill::maven_resolution_rules us1_a_managed_scope_reaches_a_transitive_dependency |
| W05 | the managed version does not reach a transitive | KILLED | waybill::maven_resolution_rules us1_a_managed_version_reaches_a_transitive_dependency |
| E01 | a module's edges are names, not package URLs | KILLED | waybill::maven_resolution_rules us2_a_merged_project_keeps_every_declarations_edge; waybill::maven_resolution_rules us2_an_edge_reaches_a_reactor_module_only_at |
| E02 | a merged project keeps only the first declaration's edges | KILLED | waybill::maven_resolution_rules us2_two_poms_with_one_coordinate_keep_both_their_edges |
| E03 | an unemitted package URL is not turned back into a name | KILLED | waybill::bin/waybill scan_fs::package_db::maven::tests::spec1985_unemitted_package_urls_fall_back_to_names |
| E04 | every package URL is turned back into a name | KILLED | waybill::bin/waybill scan_fs::package_db::maven::tests::jar_scan_builds_edges_from_disk_observed_coord_index; waybill::bin/waybill scan_fs::package_db::maven::t |
| H01 | the host's repository is read without the flag | KILLED | waybill::maven_effective_pom us1_a_chain_that_leaves_the_tree_names_the_missing_parent; waybill::maven_resolution_rules us3_without_the_flag_the_hosts_repositor |
| H02 | a host POM's decision is labelled the tree's | KILLED | waybill::maven_resolution_rules us3_with_the_flag_a_host_parent_decides_and_is_recorded; waybill::maven_resolution_rules us4_a_parent_the_scan_has_is_not_asked |
| H03 | C345 omits the values it decided | KILLED | waybill::maven_resolution_rules us3_with_the_flag_a_host_parent_decides_and_is_recorded; waybill::maven_resolution_rules us4_online_an_absent_parent_gives_its_m |
| H04 | C151 never mentions the host's repository | KILLED | waybill::maven_resolution_rules us3_with_the_flag_c151_names_the_hosts_repository_too |
| D01 | an offline scan asks deps.dev | KILLED | waybill::maven_effective_pom us1_a_chain_that_leaves_the_tree_names_the_missing_parent; waybill::maven_resolution_rules us3_without_the_flag_the_hosts_repositor |
| D02 | a 404 is reported as a failure | KILLED | waybill::maven_resolution_rules us4_an_unknown_or_failed_parent_says_which |
| D03 | a failure does not stop further lookups | KILLED | waybill::bin/waybill scan_fs::package_db::maven_requirements::tests::spec1985_the_first_failure_trips_the_lookup; waybill::maven_resolution_rules us4_the_first_ |
| D04 | an import entry is a managed dependency | KILLED | waybill::bin/waybill scan_fs::package_db::maven_requirements::tests::spec1985_requirements_give_managed_versions_and_scopes |
| D05 | an absent BOM is not asked | KILLED | waybill::maven_resolution_rules us4_an_absent_imported_bom_is_resolved |
| D06 | an absent parent is not asked | KILLED | waybill::maven_resolution_rules us4_an_absent_imported_bom_is_resolved; waybill::maven_resolution_rules us4_an_unknown_or_failed_parent_says_which; waybill::mav |
| R01 | root-only drops a reactor's modules | KILLED | waybill::maven_resolution_rules us5_root_only_keeps_a_reactors_module; waybill::maven_resolution_rules us5_root_only_keeps_modules_of_modules_and_drops_the_unli |
| R02 | a module's own modules are not followed | KILLED | waybill::maven_resolution_rules us5_root_only_keeps_modules_of_modules_and_drops_the_unlisted |
| J01 | the Maven reader claims no JAR | KILLED | waybill::bin/waybill scan_fs::package_db::catalog_tests::a_claiming_cataloger_listed_after_the_claims_readers_rejects_them; waybill::bin/waybill scan_fs::packag |
| J02 | a repository component cites the scan root | KILLED | waybill::maven_resolution_rules us6_a_repository_jar_is_its_components |
