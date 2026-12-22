# Mutations (T027), 2026-12-21

The runner is spec 1987's (`mutations/run.py`), unchanged: it reverts with `cp`, never `git checkout`. The mutations are plan.md's decision points (`mutations/mutations.py`), run against `cargo_host_reads`, `cargo_source_identity`, `repository_document`, `holistic_parity` and the unit tests matching `s1988|host_cache|git_checkout|internal_filter`.

- **Positive control:** the unmutated filter, 60 tests run, 60 passed.
- **Result:** 12 mutations, 12 killed, none survived.

| ID | Verdict | Mutation | Failed tests | Summary |
|---|---|---|---|---|
| G01 | KILLED | the host cargo home is read without the flag | waybill::cargo_host_reads us1_default_cargo_scan_reads_no_host_cache | [  19.928s] 60 tests run: 59 passed, 1 failed, 6398 skipped |
| G02 | KILLED | an image scan reads the host cargo home under the flag | waybill::cargo_host_reads us3_an_image_never_reads_the_host_cargo_home | [  19.854s] 60 tests run: 59 passed, 1 failed, 6398 skipped |
| G03 | KILLED | the checkout read runs without the flag | waybill::cargo_host_reads us1_default_cargo_scan_reads_no_host_cache | [  19.791s] 60 tests run: 59 passed, 1 failed, 6398 skipped |
| H01 | KILLED | $CARGO_HOME is ignored | waybill::bin/waybill scan_fs::package_db::cargo::host_cache::tests::s1988_cargo_home_is_found_as_cargo_finds_it; waybill::cargo_host_reads us2_the_opt_in_records_authors_as_authors; waybill::repository_document us5_a_cached_checkout_at_the_pinned_commit_gives_the_licence; waybill::repository_documen | [  19.908s] 60 tests run: 56 passed, 4 failed, 6398 skipped |
| R01 | KILLED | authors become the supplier again | waybill::cargo_host_reads us2_the_opt_in_records_authors_as_authors; waybill::cargo_source_identity s1971_us1_registry_cache_authors_for_crates_io_only | [  19.616s] 60 tests run: 58 passed, 2 failed, 6398 skipped |
| R02 | KILLED | any registry's directory is read | waybill::bin/waybill scan_fs::package_db::cargo::host_cache::tests::s1988_only_crates_io_indexes_are_read; waybill::cargo_host_reads us2_the_opt_in_records_authors_as_authors | [  19.937s] 60 tests run: 58 passed, 2 failed, 6398 skipped |
| R03 | KILLED | a git crate takes a cached crate's authors | waybill::cargo_source_identity s1971_us1_registry_cache_authors_for_crates_io_only | [  20.046s] 60 tests run: 59 passed, 1 failed, 6398 skipped |
| C01 | KILLED | a registry crate carries no C340 | waybill::cargo_host_reads us2_the_opt_in_records_authors_as_authors | [  19.785s] 60 tests run: 59 passed, 1 failed, 6398 skipped |
| W01 | KILLED | CycloneDX authors[] dropped | waybill::cargo_host_reads us2_the_opt_in_records_authors_as_authors; waybill::cargo_source_identity s1971_us1_registry_cache_authors_for_crates_io_only | [  19.769s] 60 tests run: 58 passed, 2 failed, 6398 skipped |
| W02 | KILLED | SPDX 2.3 originator dropped | waybill::cargo_host_reads us2_the_opt_in_records_authors_as_authors | [  19.646s] 60 tests run: 59 passed, 1 failed, 6398 skipped |
| W03 | KILLED | SPDX 3 originatedBy dropped | waybill::cargo_host_reads us2_the_opt_in_records_authors_as_authors | [  19.917s] 60 tests run: 59 passed, 1 failed, 6398 skipped |
| W04 | KILLED | SPDX 2.3 originator drops the email | waybill::cargo_host_reads us2_the_opt_in_records_authors_as_authors | [  20.117s] 60 tests run: 59 passed, 1 failed, 6398 skipped |
