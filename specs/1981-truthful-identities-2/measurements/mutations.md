# Mutations (T032)

Run after the PR opened, on the decision points the plan lists. Each mutation is
one exact replacement (its text occurs once in the file), built and run against
the tests named, then reverted by copying the saved file back (`cp`, never
`git checkout`); the working tree's diff was identical before and after each
batch. A mutation is killed when the nextest summary names at least one failed
test; a build error is not a kill.

**A trap found here.** The first harness reverted with `shutil.copy2`, which
restores the file's old mtime. Each mutation's own write is newer than the
last build, so every result above is from a build of that mutation; but the
build left after a batch held its last mutation and looked fresh to cargo.
The next gate failed on exactly M22 and M29, the last mutation in each test
target. Touching the files rebuilt them, and the harness now reverts with
`shutil.copy`, which gives the file a new mtime, as `cp` does. Harness: `mutations/mutations.py` (the
table below) and `mutations/run.py OUT_DIR [ID …]`, run 2026-12-19.

M30 was added at close-out (T033), with the test T012(d) had promised and nobody wrote; it was run by hand and reverted with `cp`.

First run: 21 of 28 killed, 6 survived, 1 did not build (M08's first form). Each
survivor got a test, or is equivalent, and was run again:

- **M02** (no parent fallback for the self coordinate): no test had a module that inherits its group *and* takes a managed version through `${project.groupId}`/`${project.version}`. New fixture `maven-managed` and test `us1_an_inherited_group_resolves_a_managed_version` (main gives `pkg:maven/${project.groupId}/waybill-fixture-managed@unknown`).
- **M03** (the `${` guard): `resolve_maven_property` returns an unclosed `${` as resolved text, so the guard is not redundant; no fixture had one. `maven-unresolvable` gains `waybill-fixture-y-${unclosed`, and the test now also rejects an encoded `%24%7B` in any purl.
- **M08**: rewritten to a form that builds (the lock is read and discarded).
- **M13** (the recipe's scope on a locked package): only a `conanfile.py` `test_requires` distinguishes it, since a lock lists that among `requires`. Unit test `spec1981_a_locked_package_keeps_its_recipe_scope`.
- **M21** (pip's C341 reasons counted): unit test `spec1981_only_gradle_maven_and_conan_records_are_counted`.
- **M22** (compositions' graph arm): every fixture with unread declarations also had `transitive-edges-unresolvable` for the same ecosystem, which hid it. Unit test `spec1981_unread_declarations_degrade_their_ecosystems`.
- **M25** (the explicit check for a name direct in two resolves): **equivalent**. `pants_direct_requirements` never puts such a name in `direct`, so without the check the lookup misses and the requirement is left alone, as with it; only the log line differs. The decision is the construction, mutated as **M29**, which is killed.

| Id | Mutation | Result | Killed by |
|---|---|---|---|
| M01 | maven group not expanded (`maven.rs`) | KILLED | us1_an_inherited_project_group_expands_in_a_dependency; us1_an_unresolvable_group_is_recorded_not_emitted |
| M02 | maven no parent fallback for the self coordinate (`maven.rs`) | SURVIVED → KILLED | us1_an_inherited_group_resolves_a_managed_version |
| M03 | maven ${ guard dropped (`maven.rs`) | SURVIVED → KILLED | us1_an_unresolvable_group_is_recorded_not_emitted |
| M04 | request_key ${ guard dropped (`request_key.rs`) | KILLED | enrich::request_key::tests::spec1981_a_placeholder_name_or_namespace_yields_no_key |
| M05 | dedup key ignores namespace (`deduplicator.rs`) | KILLED | resolve::deduplicator::tests::spec1981_components_differing_only_in_namespace_never_merge |
| M06 | reconciler key ignores namespace (`reconciler.rs`) | KILLED | resolve::reconciler::tests::spec1981_reconcile_respects_namespace |
| M07 | vcpkg floor as version (`vcpkg.rs`) | KILLED | scan_fs::package_db::vcpkg::tests::detailed_dependency_with_version_ge_is_versionless_with_floor_range |
| M08 | conan lock ignored (`conan.rs`) | BUILD-ERROR → KILLED | us2_a_lock_alone_is_read; us2_the_lock_gives_versions_revisions_and_transitive_packages |
| M09 | conan rrev dropped (`conan.rs`) | KILLED | us2_the_lock_gives_versions_revisions_and_transitive_packages |
| M10 | conan range kept as version (`conan.rs`) | KILLED | us2_a_lock_in_another_format_is_counted_and_the_recipe_read_alone; us2_a_recipe_alone_is_design_tier_and_a_range_is_a_range |
| M11 | conan unpinned stays source tier (`conan.rs`) | KILLED | us2_a_recipe_alone_is_design_tier_and_a_range_is_a_range |
| M12 | conan any lock version read (`conan.rs`) | KILLED | us2_a_lock_in_another_format_is_counted_and_the_recipe_read_alone |
| M13 | conan recipe scope not carried to the lock entry (`conan.rs`) | SURVIVED → KILLED | scan_fs::package_db::conan::tests::spec1981_a_locked_package_keeps_its_recipe_scope |
| M14 | gradle map lookup fails (`variables.rs`) | KILLED | scan_fs::package_db::gradle::variables::tests::spec1981_a_nearer_map_entry_shadows_the_roots; scan_fs::package_db::gradle::variables::tests::spec1981_map_literals_define_entries |
| M15 | gradle map entry keyed without its map (`variables.rs`) | KILLED | scan_fs::package_db::gradle::variables::tests::spec1981_a_nearer_map_entry_shadows_the_roots; scan_fs::package_db::gradle::variables::tests::spec1981_map_literals_define_entries |
| M16 | gradle unread argument not recorded (`static_parser.rs`) | KILLED | us5_an_unreadable_notation_is_recorded_and_counted |
| M17 | gradle g:a dropped again (`static_parser.rs`) | KILLED | us5_an_unreadable_notation_is_recorded_and_counted |
| M18 | gradle project() counted as unread (`static_parser.rs`) | KILLED | us5_an_unreadable_notation_is_recorded_and_counted |
| M19 | gradle only the first argument read (`static_parser.rs`) | KILLED | us5_an_unreadable_notation_is_recorded_and_counted; us5_ext_map_entries_are_read |
| M20 | the unread count never reaches C105 (`mod.rs`) | KILLED | generate::graph_completeness::s1652_scope_drop_tests::spec1981_unread_declarations_lower_completeness |
| M21 | pip reasons counted as unread (`identity_records.rs`) | SURVIVED → KILLED | scan_fs::package_db::identity_records::tests::spec1981_only_gradle_maven_and_conan_records_are_counted |
| M22 | compositions ignore unread declarations (`compositions.rs`) | SURVIVED → KILLED | generate::cyclonedx::compositions::tests::spec1981_unread_declarations_degrade_their_ecosystems |
| M23 | pants lock git stays generic (`lockfile.rs`) | KILLED | non_pypi_entries_emit_pkg_generic_with_source_annotations; us4_a_pants_requirement_and_its_lock_entry_are_one_component |
| M24 | uv lock git stays generic (`uv_lock.rs`) | KILLED | multi_source_variants_emit_correctly; us4_a_uv_git_package_is_one_pypi_component |
| M25 | ambiguous names reconciled (equivalent: direct never holds them) (`reconciler.rs`) | SURVIVED | — |
| M26 | no pypi reconciliation through the resolve (`reconciler.rs`) | KILLED | us4_a_pants_requirement_and_its_lock_entry_are_one_component |
| M27 | the requirement's file not cited (`reconciler.rs`) | KILLED | us4_a_pants_requirement_and_its_lock_entry_are_one_component |
| M28 | pants anchor name keeps '@' (`lockfile.rs`) | KILLED | us4_a_pants_requirement_and_its_lock_entry_are_one_component |
| M29 | a name direct in two resolves taken as direct (`reconciler.rs`) | — → KILLED | us4_a_name_direct_in_two_resolves_is_not_reconciled |
| M30 | conan user and channel not qualifiers (`conan.rs`) | — → KILLED | scan_fs::package_db::conan::tests::spec1981_a_lock_reference_gives_its_qualifiers |
