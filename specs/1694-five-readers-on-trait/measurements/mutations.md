# Mutations (SC-006)

Run with `python3 -I -B specs/1694-five-readers-on-trait/measurements/mutate.py <out>` on the branch at `eca7c929` plus the documentation edits. Each mutation changes one place, runs the named tests, and is reverted with `cp` and confirmed with `cmp`. A mutation that does not compile, or for which no test ran, stops the run.

**27 mutations: 21 caught, 6 survived.** Each survivor is accounted for below; none is a missing check on something this slice changed.

## Survivors

| Mutation | Why it survives | Kind |
|---|---|---|
| M7 graph completeness dropped; M8 its reasons dropped | `ScanDiagnostics.go_graph_completeness` and `go_graph_completeness_reason` are written by `read_all` and read by nothing: no emitter, no later pass (`grep -rn go_graph_completeness waybill-cli/src` finds only the two assignments, the two field declarations and comments). The Go-scoped row they fed was removed (C44); the document's completeness comes from the document-wide calculation. | A finding: two dead fields. Not removed here. |
| M14 production imports emptied | The set only matters through dependency edges between Go modules (`compute_go_test_only_closure`: it adds roots to a traversal over `depends`). An offline scan with no `go` has no such edges, so no scan-level test can show it, here or in `scan_go.rs` (which also ran and passed). The function's own unit tests cover its use of the set; the line that passes the set is the twin of M15's, which is caught. | A gap that predates this slice; needs a fixture with a module graph. |
| M17 the BUILD paths are not taken; M27 the cataloger returns none | `pants_go::enrich` walks the tree itself when it is given no list (`scan_fs/mod.rs:1734`). The collected paths save that walk and change no document. | Equivalent mutants. |
| M26 yocto is given an empty list instead of "none" | The reader's own walk finds nothing the shared walk did not (`fallback-walk.md`, #1857). | Equivalent mutant; it is the measurement in #1857 seen from the other side. |

M12 (workspace mode dropped) survived the first run because the test file named for it does not read row C112. Rerun against `go_workspace_edges`, which does, it is caught (below). The first run's entry was:

```text
== M12 signals: workspace mode dropped
   tests run=37; 10 tests run: 10 passed, 0 skipped | 23 tests run: 23 passed, 0 skipped | 4 tests run: 4 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
```

## Results

```text
== M1 yocto's entries are not taken
   tests run=10; 10 tests run: 9 passed, 1 failed, 0 skipped
   FAILED: waybill::five_readers a_yocto_layer_is_unchanged
   reverted (cp + cmp)
== M2 pants_go's entries are not taken
   tests run=10; 10 tests run: 9 passed, 1 failed, 0 skipped
   FAILED: waybill::five_readers a_pants_go_project_is_unchanged
   reverted (cp + cmp)
== M3 golang's entries are not taken
   tests run=10; 10 tests run: 8 passed, 2 failed, 0 skipped
   FAILED: waybill::five_readers a_go_tree_is_unchanged
   FAILED: waybill::five_readers a_pants_go_project_is_unchanged
   reverted (cp + cmp)
== M4 rpm_file's entries are not taken
   tests run=10; 10 tests run: 6 passed, 4 failed, 0 skipped
   FAILED: waybill::five_readers a_tree_of_package_files_is_unchanged
   FAILED: waybill::five_readers package_files_inside_an_archive_are_unchanged
   FAILED: waybill::five_readers the_census_counts_walk_time_entries
   FAILED: waybill::five_readers the_rpm_settings_are_unchanged
   reverted (cp + cmp)
== M5 ipk_file's entries are not taken
   tests run=10; 10 tests run: 6 passed, 4 failed, 0 skipped
   FAILED: waybill::five_readers a_tree_of_package_files_is_unchanged
   FAILED: waybill::five_readers package_files_inside_an_archive_are_unchanged
   FAILED: waybill::five_readers the_census_counts_walk_time_entries
   FAILED: waybill::five_readers the_rpm_settings_are_unchanged
   reverted (cp + cmp)
== M6 golang's signals are replaced by the default
   tests run=33; 10 tests run: 8 passed, 2 failed, 0 skipped | 23 tests run: 20 passed, 3 failed, 0 skipped
   FAILED: waybill::five_readers a_go_tree_is_unchanged
   FAILED: waybill::five_readers a_pants_go_project_is_unchanged
   FAILED: waybill::scan_go scan_go_main_module_from_gomod_is_suppressed
   FAILED: waybill::scan_go scan_go_source_only_emits_buildinfo_scope_hint
   FAILED: waybill::scan_go scan_go_source_test_only_import_is_tagged_and_droppable
   reverted (cp + cmp)
== M7 signals: graph completeness dropped
   tests run=33; 10 tests run: 10 passed, 0 skipped | 23 tests run: 23 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
== M8 signals: graph-completeness reasons dropped
   tests run=33; 10 tests run: 10 passed, 0 skipped | 23 tests run: 23 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
== M9 signals: transitive coverage dropped
   tests run=33; 10 tests run: 8 passed, 2 failed, 0 skipped | 23 tests run: 23 passed, 0 skipped
   FAILED: waybill::five_readers a_go_tree_is_unchanged
   FAILED: waybill::five_readers a_pants_go_project_is_unchanged
   reverted (cp + cmp)
== M10 signals: fallback count zeroed
   tests run=33; 10 tests run: 8 passed, 2 failed, 0 skipped | 23 tests run: 23 passed, 0 skipped
   FAILED: waybill::five_readers a_go_tree_is_unchanged
   FAILED: waybill::five_readers a_pants_go_project_is_unchanged
   reverted (cp + cmp)
== M11 signals: cache warming dropped
   tests run=43; 10 tests run: 8 passed, 2 failed, 0 skipped | 23 tests run: 23 passed, 0 skipped | 10 tests run: 5 passed, 5 failed, 2 skipped
   FAILED: waybill::five_readers a_go_tree_is_unchanged
   FAILED: waybill::five_readers a_pants_go_project_is_unchanged
   FAILED: waybill::warm_go_cache t021_us1_explicit_off_matches_default
   FAILED: waybill::warm_go_cache t021_us1_healthy_go_scan_default_mode_off
   FAILED: waybill::warm_go_cache t021_us1_offline_inhibited_mode
   FAILED: waybill::warm_go_cache t030_us3_c119_absent_on_healthy_scan
   FAILED: waybill::warm_go_cache t030_us3_go_binary_absent_degrades
   reverted (cp + cmp)
== M12 signals: workspace mode dropped
   tests run=36; 10 tests run: 10 passed, 0 skipped | 23 tests run: 23 passed, 0 skipped | 3 tests run: 1 passed, 2 failed, 0 skipped
   FAILED: waybill::go_workspace_edges t050_c112_present_iff_go_work_exists
   FAILED: waybill::go_workspace_edges t050_workspace_scan_emits_c112_annotation
   reverted (cp + cmp)
== M13 signals: toolchain roots dropped
   tests run=37; 10 tests run: 10 passed, 0 skipped | 23 tests run: 23 passed, 0 skipped | 4 tests run: 3 passed, 1 failed, 0 skipped
   FAILED: waybill::goroot_skip go_toolchain_detected_annotation_present
   reverted (cp + cmp)
== M14 signals: production imports emptied
   tests run=33; 10 tests run: 10 passed, 0 skipped | 23 tests run: 23 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
== M15 signals: test-only imports emptied
   tests run=33; 10 tests run: 9 passed, 1 failed, 0 skipped | 23 tests run: 22 passed, 1 failed, 0 skipped
   FAILED: waybill::five_readers a_go_tree_is_unchanged
   FAILED: waybill::scan_go scan_go_source_test_only_import_is_tagged_and_droppable
   reverted (cp + cmp)
== M16 signals: main modules not used by the filter
   tests run=33; 10 tests run: 10 passed, 0 skipped | 23 tests run: 22 passed, 1 failed, 0 skipped
   FAILED: waybill::scan_go scan_go_main_module_from_gomod_is_suppressed
   reverted (cp + cmp)
== M17 the Pants Go BUILD paths are not taken
   tests run=22; 10 tests run: 10 passed, 0 skipped | 12 tests run: 12 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
== M18 the rpm size cap does not reach the reader
   tests run=11; 1 test run: 0 passed, 1 failed, 5928 skipped | 10 tests run: 8 passed, 2 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::context::tests::the_rpm_configuration_keeps_its_spellings
   FAILED: waybill::five_readers package_files_inside_an_archive_are_unchanged
   FAILED: waybill::five_readers the_rpm_settings_are_unchanged
   reverted (cp + cmp)
== M19 the rpm distribution override does not reach the reader
   tests run=11; 1 test run: 0 passed, 1 failed, 5928 skipped | 10 tests run: 9 passed, 1 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::context::tests::the_rpm_configuration_keeps_its_spellings
   FAILED: waybill::five_readers the_rpm_settings_are_unchanged
   reverted (cp + cmp)
== M20 the distribution version does not reach the reader
   tests run=10; 10 tests run: 7 passed, 3 failed, 0 skipped
   FAILED: waybill::five_readers a_tree_of_package_files_is_unchanged
   FAILED: waybill::five_readers package_files_inside_an_archive_are_unchanged
   FAILED: waybill::five_readers the_rpm_settings_are_unchanged
   reverted (cp + cmp)
== M21 the rpm reader ignores the context's configuration
   tests run=10; 10 tests run: 8 passed, 2 failed, 0 skipped
   FAILED: waybill::five_readers package_files_inside_an_archive_are_unchanged
   FAILED: waybill::five_readers the_rpm_settings_are_unchanged
   reverted (cp + cmp)
== M22 the dispatcher does not prepend walked entries
   tests run=12; 1 test run: 0 passed, 1 failed, 5928 skipped | 1 test run: 0 passed, 1 failed, 5928 skipped | 10 tests run: 6 passed, 4 failed, 0 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::walk_entries::pushed_entries_lead_the_catalogers_output
   FAILED: waybill::bin/waybill scan_fs::package_db::catalog_tests::entries_pushed_during_the_walk_follow_their_cataloger
   FAILED: waybill::five_readers a_tree_of_package_files_is_unchanged
   FAILED: waybill::five_readers package_files_inside_an_archive_are_unchanged
   FAILED: waybill::five_readers the_census_counts_walk_time_entries
   FAILED: waybill::five_readers the_rpm_settings_are_unchanged
   reverted (cp + cmp)
== M23 a failed cataloger's walked entries stay in the map
   tests run=1; 1 test run: 0 passed, 1 failed, 5928 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::dispatch::tests::walk_entries::a_failed_cataloger_keeps_no_pushed_entry
   reverted (cp + cmp)
== M24 the Go reader ignores the context's options
   tests run=16; 10 tests run: 7 passed, 3 failed, 2 skipped | 6 tests run: 5 passed, 1 failed, 0 skipped
   FAILED: waybill::go_proxy_fetch_bounds t022_bounds_stay_out_of_disabled_fetching
   FAILED: waybill::warm_go_cache t021_us1_offline_inhibited_mode
   FAILED: waybill::warm_go_cache t030_us3_c119_absent_on_healthy_scan
   FAILED: waybill::warm_go_cache t030_us3_go_binary_absent_degrades
   reverted (cp + cmp)
== M25 the Go options read nothing from the environment
   tests run=1; 1 test run: 0 passed, 1 failed, 5928 skipped
   FAILED: waybill::bin/waybill scan_fs::catalog::context::tests::the_go_options_keep_their_spellings
   reverted (cp + cmp)
== M26 yocto is given an empty list instead of none
   tests run=13; 10 tests run: 10 passed, 0 skipped | 1 test run: 1 passed, 0 skipped | 2 tests run: 2 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
== M27 pants_go returns no BUILD paths
   tests run=22; 10 tests run: 10 passed, 0 skipped | 12 tests run: 12 passed, 0 skipped
   SURVIVED
   reverted (cp + cmp)
```

## Gate

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` on the branch with every change of this feature, default features:

```text
     Summary [ 147.020s] 9998 tests run: 9998 passed (1 slow), 56 skipped
>>> all pre-PR checks passed.
GATE_EXIT=0
GATE_RESULT=pass
```

`cargo clippy --workspace --all-targets`: no warning from this workspace. Doctest suites: every one `ok`, 0 failed. Walker audit: OK (12 entries).

## CI and corpus goldens (SC-002)

On `7fc4e9ca`: 24 checks passed, 2 skipped. The tar baseline, which holds the hash of an archive containing the fixture `.rpm`, passed on Linux, macOS and Windows runners, so the fixture is the same bytes on each.

`public-corpus.yml` run 47550808843, dispatched on the branch with golden regeneration. Its log states `scanned commit: 7fc4e9ca9678a524097bda21ebc52725ce19fac5`, the branch head at dispatch. All 87 regenerated documents compared with the committed ones by `cmp`: 87 identical, 0 differ, 0 missing.
