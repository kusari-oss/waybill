# Mutations (spec 1689, T038 and T039)

**Run:** 2026-12-04, `python3 -I -B specs/1689-cataloger-trait/measurements/mutate.py <out file>`. For each mutation the script copies the file aside, changes one place, runs the named tests with `cargo nextest`, records which failed, copies the file back and confirms with a byte comparison. All ten were caught, each by the test it was aimed at, and every file was restored.

| # | Mutation | File | Test that failed |
|---|---|---|---|
| M1 | Swap two catalogers in `BUILTIN_CATALOGERS` | `scan_fs/catalog/builtin.rs` | `catalog_tests::the_builtin_list_is_in_the_old_finalize_order` |
| M2 | A cataloger error stops the dispatcher | `scan_fs/catalog/dispatch.rs` | `dispatch::tests::a_failed_cataloger_has_no_output_and_the_next_one_is_intact`, `catalog_tests::a_failing_cataloger_changes_nothing_else` |
| M3 | A failed cataloger keeps an output | `scan_fs/catalog/dispatch.rs` | `dispatch::tests::a_failed_cataloger_has_no_output_and_the_next_one_is_intact` |
| M4 | The context's `include_dev` does not reach dart | `package_db/dart.rs` | `catalog_tests::include_dev_reaches_a_migrated_reader` |
| M5 | Unpinned entries are not appended | `package_db/mod.rs` | `catalog_tests::an_unpinned_cataloger_reaches_the_result_with_every_kind` |
| M6 | Cataloger claims are not merged | `package_db/mod.rs` | the same test (its claims assertion) |
| M7 | A built-in cataloger returns an error (FR-010c) | `package_db/erlang.rs` | `cataloger_reachability::no_reader_module_constructs_a_catalog_error` |
| M8 | Two pinned splices swapped (composer, dart) | `package_db/mod.rs` | `catalog_tests::pinned_readers_keep_their_output_order` |
| M9 | A direct call around the trait (T038): `erlang::finalize` made `pub(crate)` and called from `package_db/mod.rs` | `package_db/erlang.rs`, `package_db/mod.rs` | `cataloger_reachability::no_migrated_reader_is_called_outside_its_module` |
| M10 | A duplicate cataloger identifier is not rejected | `package_db/mod.rs` | `catalog_tests::the_production_registry_builds` |

**Found by a control, not a mutation.** The first version of `the_production_registry_builds` included a control: a second cataloger using a built-in's identifier must not build. It did build. A cataloger whose identifier is pinned is registered at its pinned place by a lookup that finds the first match, and skipped in the unpinned loop, so the registry builder never saw the duplicate, and both would have been finalized against one registration. `build_pilot_registry` now checks the list for duplicates first; M10 is the mutation of that check.

**Not covered by a mutation.** M3 gives a failed cataloger an empty output, which is what the dispatcher can do wrong; the synthetic cataloger returns nothing alongside its error, so "partial results kept" has no other form to test in this feature.
