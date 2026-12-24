# Mutations (T014)

`python3 -I run.py OUT_DIR`, macOS arm64, 2026-12-24. One mutation per decision point, each reverted by copying the saved file back. **18 of 18 killed** (`results.tsv`).

The first run, on `9ca4308`, killed 16. Two survived, and each got a test:
- **L2:** a skipped file withdraws the subject. No scan can reach it, because `pass:passed-over-inputs` adds its records after `pass:mark-uncontained` has read the failures. A unit test of `mark_uncontained` now holds it (`root_selector::…::s2004_a_skipped_file_marks_no_main_module`, killed on `9377a7d`).
- **I1:** an image scan collects too. Killed by the new `passed_over_inputs::an_image_scan_lists_neither_record`, on `51d4a94`.

| Id | Decision | Killed by |
|---|---|---|
| E1 | `-e` before a VCS line reads as the plain line (#2164) | `requirements_txt::…::s2004_an_editable_reference_reads_as_the_plain_line`, `pip_truth_ii::editable_lines_…` |
| L1 | a skipped file has its own loss class, not a known gap | `passed_over_inputs::a_project_under_a_skipped_directory_is_named`, `…beside_a_read_one_is_partial` |
| L2 | a skipped file withdraws no subject (D4) | `root_selector::…::s2004_a_skipped_file_marks_no_main_module` |
| L3 | a skipped file is not a lost reader (D4) | `passed_over_inputs::a_skipped_project_beside_a_read_one_is_partial` (`--fail-on-lost-reader`, exit 0) |
| L4 | a skipped file withdraws the root's own claim | the same |
| G1 | an empty document with a skipped file is `unknown` (D4) | `passed_over_inputs::a_project_under_a_skipped_directory_is_named` |
| G2 | C348 lowers completeness | `passed_over_inputs::inputs_without_reader_are_listed` |
| C1 | C348 withdraws the root's own claim | the same |
| K1 | only a packaging `setup.py` is `python-setuptools` | `passed_over::tests::s2004_the_kinds_…`, `passed_over_inputs::inputs_without_reader_are_listed` |
| K2 | a `Pipfile` beside its lock is not listed | the same two |
| K3 | Nix is not a kind | `passed_over::tests::s2004_the_kinds_…` |
| K4 | only a conda `environment.yml` is `python-conda` | the same |
| D7 | a build tree's marks keep it out | `passed_over::tests::s2004_skipped_files_…`, `passed_over_inputs::a_build_tree_is_not_looked_into` |
| W1 | the listed dot-directories are opened | `passed_over::tests::s2004_the_registration_collects_…`, `passed_over_inputs::the_walk_opens_only_what_it_should` |
| W2 | a reader that did not run passes over nothing | `passed_over::tests::s2004_skipped_files_…` |
| R1 | a file a component lists is not reported | `passed_over::tests::s2004_a_read_file_is_not_reported` |
| I1 | only a `--path` scan collects (D6) | `passed_over_inputs::an_image_scan_lists_neither_record` |
| P1 | `repo report` does not count the registration as a claim | `repo_report_census::a_reader_that_matched_…`, `repo_report_ecosystems::no_table_entry_…` |
