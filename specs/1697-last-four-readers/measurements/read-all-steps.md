# What the central function still does (FR-005)

Written from `waybill-cli/src/scan_fs/package_db/mod.rs::read_all_with` as it stands on this branch after the stub was deleted, in order. This is the starting point for #1484.

## Direct reader calls

| | Base (`18f4e022`) | Branch |
|---|---|---|
| Readers called by name | 4 (`yocto::manifest::read`, `pants::read_with_summary`, `helm::read`, `rpmdb_bdb::read`) | 0 |

Counted with the search in `tests/cataloger_reachability.rs` (`none_of_the_last_four_is_called_around_the_interface`), whose control finds each of the four base-commit lines; together with the searches added by specs 1689, 1694 and 1696 it covers every reader that ever had a direct call. 40 catalogers are listed.

## The steps that remain

| # | Step | Class |
|---|---|---|
| 1 | Read `os-release` once: the identifier and the version; record which were missing | scan-wide input (feeds the context) |
| 2 | Run the dispatcher (`run_shared_walker_pilot`): register every cataloger, walk the tree once, finalize in list order | the dispatcher |
| 3 | 35 takes of entries by cataloger identifier, each at the place that reader's entries always joined the list (one of them a loop over the five OS-package readers) | entry order |
| 4 | `catalog.finish()`: the entries of any cataloger not taken by name are appended | entry order |
| 5 | 13 facts resolved and 1 fact taken from every producer, each copied into a named field of the diagnostics or of the result: the opkg ambiguity, the pants resolve summary (merged), the pants-go BUILD files, pip's record owners, the Go signals (five diagnostics fields are set from it), go_binary's main modules, Helm's extraction mode, maven's scan-target coordinate, CMake's declared downloads and fetches, the submodule coverage and directories, the installed-library records | fact to field |
| 6 | Take the claims and assign the two unions to the four claim-set fields | fact to field |
| 7 | Take the cataloger failures | fact to field |
| 8 | Go passes over the whole entry list: `apply_go_linked_filter`, `apply_go_production_set_filter`, `apply_go_main_module_filter`, `apply_go_mod_why_classification` (which sets three more diagnostics fields), and a log line when there is a Go module and no Go binary | cross-reader pass |
| 9 | `dedup_installed_db_over_archive_file`: an installed-database package wins over the same package read from an archive file | cross-reader pass |
| 10 | `cmake::fetches::merge_into_existing` and the CMake search evidence: fetch declarations merged into entries other readers produced; then six CMake diagnostics fields set from the merged value | cross-reader pass, then fact to field |
| 11 | Build the result (`DbScanResult`) | result |

Outside `read_all`, `scan_fs::scan_path` runs further passes on its result (for example `pants_go::enrich`); they were not listed here.

## What this says for #1484

- Steps 3 and 4 exist only to keep the order entries had when readers were called one by one. Documents sort components, and spec 1696 measured that reversing five readers' entries changes no document (`specs/1696-os-readers-claimed-paths/measurements/order.md`). Whether the whole list could be `finish()` alone was not measured: the cross-reader passes of steps 8 to 10 and the scan-level de-duplication read the list in order, and "first wins" there may depend on it.
- Steps 5 to 7 are one fact, one field, 16 times. They are the "named fields" spec 1690 kept on purpose.
- Steps 8 to 10 are the logic that is not a reader and not a copy: three groups of passes that need several readers' output at once.
