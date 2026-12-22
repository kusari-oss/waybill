# T029: mutations

`mutations/run.py OUT [ID …]` applies each mutation in `mutations/mutations.py` (plan.md's decision points), runs `go_cargo_host_reads`, `read_only_scan`, `go_build_inclusion` and the `s1990`, `cargo_scope::`, `verdict_`, `each_no_evidence` and `golang::scratch` unit tests, and reverts by copying the saved file back. It was run with `WAYBILL_TEST_CARGO_HOME=$HOME/.cargo`, so the local-only cargo tests ran. Positive control first: the filter alone on the unmutated tree passes 76 tests, including all of `go_cargo_host_reads` and 9 `s1990` unit tests. All 23 anchors are unique. Results: `mutations/results.tsv`.

**First run: 19 of 23 killed.** The 4 survivors:

| ID | Mutation | Outcome |
|---|---|---|
| G03 | the cataloger drops its own scan-mode check | **Equivalent.** `scan_cmd` writes `WAYBILL_GO_HOST_CACHE` on every scan, `1` only for the flag on a directory scan (G02, killed by `s1990_the_go_host_cache_decision` and the image test), so the cataloger never sees the gate on an image scan. The check is a second layer of defence, kept as plan.md's structure decision says. |
| K02 | C199 says `absent-offline` on an online skip | Killed after adding `us3_an_online_skip_is_not_called_offline` (a one-member workspace, so the manifest closure does not decide activation). |
| R03 | a module cache inside the scanned root recorded as the host's | Killed after adding `us4_an_in_root_cache_is_not_recorded_as_the_hosts`. |
| N01 | the Go warning printed with the flag | Killed after the US4 test asserted no warning with the flag; the warning constant now matches the warning's own text, not any mention of the flag. |

**After the new tests: 22 of 23 killed;** G03 is the equivalent mutant.

The killers, by decision point:
- **The gate:** G01 and G02, by the unit tests and the US1 and US2 suites.
- **The walk:** W01 by `s1990_discover_reads_the_host_only_when_asked` and US1. W02 (`$GOPATH`) by `s1990_the_host_cache_from_the_environment` and US1.
- **The children:** C01–C04 by `s1990_a_go_childs_environment_follows_the_gate`, and C01 by US1 too. With `GOMODCACHE` set, `GOPATH`, `GOENV` and `-modcacherw` change no document in these fixtures, so their unit test is what holds them.
- **cargo:** K01 by US3; K02 by its new test.
- **The record:** R01–R09 by US4, `read_only_scan`'s baselines (R01, R02), `go_build_inclusion`'s byte-identity test (R05) and the unit tests.
- **The warning:** N02 and N03 by US1 and US3.
