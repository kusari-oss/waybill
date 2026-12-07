# Mutations (SC-005)

`mutate.py` (spec 1701's runner): each mutation is applied, the named tests run, and the file is restored with `cp` and checked with `cmp`.

**All 7 are caught, and all compile.**

| # | Mutation | Tests failed |
|---|---|---|
| M1 | the check always passes | 8 |
| M2 | the first entry is not examined (mode 444 passes) | 2 |
| M3 | an empty directory is refused | 4 |
| M4 | `sbom scan --path` does not call it | 3 |
| M5 | `repo report` does not call it | 1 |
| M6 | `--helm-chart` is not checked | 1 |
| M7 | `--cmake-build-tree` is not checked | 1 |

## Raw output

```
== M1 the check always passes
   tests run=11; Summary [   0.013s] 3 tests run: 1 passed, 2 failed, 5995 skipped | Summary [   0.499s] 8 tests run: 2 passed, 6 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::root_access::tests::s1702_a_missing_directory_cannot_be_listed
   FAILED: waybill::bin/waybill scan_fs::root_access::tests::s1702_modes
   FAILED: waybill::unreadable_scan_root a_link_to_an_unreadable_directory_is_refused
   FAILED: waybill::unreadable_scan_root a_root_that_cannot_be_listed_is_refused
   FAILED: waybill::unreadable_scan_root a_root_whose_entries_cannot_be_examined_is_refused
   FAILED: waybill::unreadable_scan_root an_unreadable_cmake_build_tree_is_refused
   FAILED: waybill::unreadable_scan_root an_unreadable_helm_chart_directory_is_refused
   FAILED: waybill::unreadable_scan_root repo_report_refuses_an_unreadable_root
   reverted (cp + cmp)
== M2 the entry is not examined
   tests run=11; Summary [   0.014s] 3 tests run: 2 passed, 1 failed, 5995 skipped | Summary [   0.395s] 8 tests run: 7 passed, 1 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::root_access::tests::s1702_modes
   FAILED: waybill::unreadable_scan_root a_root_whose_entries_cannot_be_examined_is_refused
   reverted (cp + cmp)
== M3 an empty directory is refused
   tests run=11; Summary [   0.013s] 3 tests run: 1 passed, 2 failed, 5995 skipped | Summary [   0.299s] 8 tests run: 6 passed, 2 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::root_access::tests::s1702_modes
   FAILED: waybill::bin/waybill scan_fs::root_access::tests::s1702_readable_and_empty_directories_pass
   FAILED: waybill::unreadable_scan_root an_unreadable_cmake_build_tree_is_refused
   FAILED: waybill::unreadable_scan_root readable_roots_are_scanned
   reverted (cp + cmp)
== M4 the scan command does not call it
   tests run=8; Summary [   0.451s] 8 tests run: 5 passed, 3 failed, 0 skipped
   FAILED: waybill::unreadable_scan_root a_link_to_an_unreadable_directory_is_refused
   FAILED: waybill::unreadable_scan_root a_root_that_cannot_be_listed_is_refused
   FAILED: waybill::unreadable_scan_root a_root_whose_entries_cannot_be_examined_is_refused
   reverted (cp + cmp)
== M5 repo report does not call it
   tests run=8; Summary [   0.392s] 8 tests run: 7 passed, 1 failed, 0 skipped
   FAILED: waybill::unreadable_scan_root repo_report_refuses_an_unreadable_root
   reverted (cp + cmp)
== M6 the helm chart is not checked
   tests run=8; Summary [   0.381s] 8 tests run: 7 passed, 1 failed, 0 skipped
   FAILED: waybill::unreadable_scan_root an_unreadable_helm_chart_directory_is_refused
   reverted (cp + cmp)
== M7 the build tree is not checked
   tests run=8; Summary [   0.395s] 8 tests run: 7 passed, 1 failed, 0 skipped
   FAILED: waybill::unreadable_scan_root an_unreadable_cmake_build_tree_is_refused
   reverted (cp + cmp)
```
