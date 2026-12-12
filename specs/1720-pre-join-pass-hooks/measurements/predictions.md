# Predictions (T004), written before any production change

Each is marked **held** or **failed** when its run happens.

## Documents and output

| # | Prediction | Checked at | Result |
|---|---|---|---|
| P1 | No document changes: no committed baseline, format golden, corpus golden or `tests/pre_join_passes.rs` baseline | T006, T008, T012, T020 | |
| P2 | No C255 or C105 entry appears anywhere. No pass declares an input and none is `may_fail` | T012 | |
| P3 | Every `.log.txt` is unchanged; no log line moves relative to another (research R2) | T012 | |
| P4 | The eight sites' non-log stderr (cause chains included), status and files are unchanged | T012, T017 | |
| P5 | The stub `nix` call logs are unchanged: 0 calls for `closure-deselected`, 9 for `nix-eval` | T012 | |

## Test changes

| # | Prediction | Checked at | Result |
|---|---|---|---|
| T1 | `cataloger_reachability.rs::the_resolved_phase_runs_after_the_marking_and_before_the_status` fails: `root_selector::mark_uncontained(` leaves `scan_cmd.rs`, and `        failures: cataloger_failures,\n` may then appear twice (both states). It changes to follow the marking into `cli/pre_join_passes.rs` and to show that the pre-join list runs before part 3a's. | T012 | |
| T2 | `cataloger_reachability.rs::s1719_execute_calls_no_post_join_pass_by_name` fails: it expects `apply_tier_filter(` once in `execute`, the call this spec moves, and will expect 0 | T012 | |
| T3 | Compile-level changes only at the `PassError` sites in `passerror-sites.txt`; dropping `Clone` breaks nothing, because nothing clones one | T006 | **held**: no site needed a change; the gate passed with the derive dropped |
| T4 | No other test assertion changes | T012 | |
