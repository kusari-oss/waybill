# Mutations (SC-006)

`python3 -I -B specs/1697-last-four-readers/measurements/mutate.py <out>`: each mutation is one edit, the named tests are run, and the file is restored with `cp` and checked with `cmp`. A mutation that does not compile, or for which no test ran, is an error in the script. Run on the branch at `14134740` plus the entry-order test and the test added below.

21 mutations: 21 caught, 0 not.

| # | Mutation | Result | One test that failed |
|---|---|---|---|
| M1 | the Yocto manifest cataloger returns no entries | caught by 2 of 110 tests run | `the_last_readers_entries_keep_their_places` |
| M2 | the pants cataloger returns no entries | caught by 2 of 110 tests run | `the_last_readers_entries_keep_their_places` |
| M3 | the pants cataloger returns no summary part | caught by 1 of 110 tests run | `a_pants_repository_is_unchanged` |
| M4 | the pants cataloger is listed after the other producer of the summary | caught by 1 of 110 tests run | `the_builtin_list_is_in_the_old_finalize_order` |
| M5 | the Helm cataloger returns no entries | caught by 6 of 110 tests run | `the_last_readers_entries_keep_their_places` |
| M6 | the Helm cataloger returns no extraction mode | caught by 4 of 110 tests run | `the_last_readers_entries_keep_their_places` |
| M7 | read_all does not copy the extraction mode | caught by 4 of 110 tests run | `the_last_readers_entries_keep_their_places` |
| M8 | rendering is never on | caught by 6 of 126 tests run | `the_helm_options_keep_their_spellings` |
| M9 | rendering is always on | caught by 7 of 126 tests run | `the_helm_options_keep_their_spellings` |
| M10 | the timeout variable is not read | caught by 3 of 112 tests run | `the_helm_options_keep_their_spellings` |
| M11 | the timeout is not clamped | caught by 1 of 96 tests run | `the_helm_options_keep_their_spellings` |
| M12 | the reader ignores the timeout it is given | caught by 2 of 112 tests run | `m203_us2_3_timeout_falls_back_to_unrendered` |
| M13 | the reader ignores the render setting it is given | caught by 5 of 126 tests run | `m203_us2_1_missing_helm_binary_falls_back_to_unrendered` |
| M14 | a chart that cannot be read is swallowed | caught by 3 of 110 tests run | `a_chart_that_cannot_be_read_inside_an_archive_is_recorded` |
| M15 | the record names no file | caught by 3 of 110 tests run | `a_chart_that_cannot_be_read_inside_an_archive_is_recorded` |
| M16 | a failed render is returned as an error | caught by 5 of 126 tests run | `m203_us2_1_missing_helm_binary_falls_back_to_unrendered` |
| M17 | the flag does not warn | caught by 1 of 14 tests run | `the_legacy_rpmdb_flag_warns_and_changes_nothing` |
| M18 | the Yocto manifest entries are not taken at their place | caught by 1 of 110 tests run | `the_last_readers_entries_keep_their_places` |
| M19 | the pants entries are not taken at their place | caught by 1 of 110 tests run | `the_last_readers_entries_keep_their_places` |
| M20 | the Helm entries are not taken at their place | caught by 1 of 110 tests run | `the_last_readers_entries_keep_their_places` |
| M21 | the Helm cataloger covers charts only | survived the first run (110 tests); caught after a test was added | `the_helm_cataloger_covers_charts_and_both_image_types` |

## The first run's survivor

**M21** (the Helm cataloger covers charts only, not the two image types). `covers()` decides which ecosystems lose their completeness claim when the reader fails. When Helm fails it emitted nothing, and no other reader emits `docker` or `oci` components, so no document has such a component to withhold a claim for: the mutation changes nothing a scan can show today. It is not equivalent in principle (a second producer of image components would make it visible), so the declaration is pinned by `the_helm_cataloger_covers_charts_and_both_image_types`, which catches it.

## Notes

- **M4** (the pants cataloger listed after the other producer of the summary) is caught by the test that pins the list's order, not by a document: the merged summary does not depend on part order (`pants-merge.md`).
- **M18 to M20** (a moved reader's entries not taken at their place) are caught by `the_last_readers_entries_keep_their_places`, which reads the entry list; documents sort components and would not show it.
