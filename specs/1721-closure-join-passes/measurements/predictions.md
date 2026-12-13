# Predictions (T004), written before any production change

Each prediction is marked **held** or **failed** at its run.

## Documents and output

| # | Prediction | Checked at | Result |
|---|---|---|---|
| P1 | After T006 (the status carried), no document, log line or call log changes anywhere | T006 | **held**: the gate passed, 11,137 tests, with no baseline changed. *Found while doing it:* the archive merge must drop a member's status rather than pass it to `parent_only`, because a member's status is always `Ran`, and counting it would have raised `summaries_not_merged`, which reaches the output |
| P2 | After T010 (the move), no document, log line or call log changes anywhere, `closure-deselected` included: nothing declares the input yet | T010 | **held**: the full suite (11,138 tests) failed only T1 and T2; every baseline identical, `closure-deselected` included |
| P3 | After T015 (the declaration), only `closure-deselected`'s three documents change. Their C255 value goes from `[{"cataloger":"nix_closure","reason":"deselected"}]` to the same plus `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}` (in C255's order), with no C105 change. Its log, stderr, files, status and call log are unchanged | T015 | **held**: one line per format changed, the C255 value, with the entry after the cataloger's own; nothing else in the three documents, and the log, stderr, files, status and call log unchanged. The full gate passed (11,141 tests), so every other baseline is identical |
| P4 | The Hackage baselines' requests are unchanged: 3 asked, 0 opted out | T010, T015 | **held at T010**; **held at T015** |
| P5 | The corpus goldens, the five nix-closure targets included, are unchanged | T020 | |

## Test changes

| # | Prediction | Checked at | Result |
|---|---|---|---|
| T1 | `cataloger_reachability.rs::the_nix_passes_and_joins_keep_their_order` fails: it searches `scan_cmd.rs` for `closure::emit::components(` and the join calls after it. It changes to find them in `pre_join_passes.rs`, after the Haskell pass and before the point | T010 | **held** |
| T2 | `cataloger_reachability.rs::s1720_execute_calls_no_pre_join_pass_by_name` fails: it expects the join's `apply_renames(` and the second `warn_if_root_heuristic_outranked(` in `execute`. It changes to expect none | T010 | **held** |
| T3 | `cli/pre_join_passes.rs` unit tests change: the admitted order (32 passes plus the point); the async set (4 to 6); `s1720_the_last_haskell_pass_precedes_the_join` (replaced, its `before` anchors removed); the switch test (per-pass effects table, T017) | T010, T017 | **held at T010** for the order, async set and anchor tests ; the switch test became table-driven at T017 as predicted |
| T4 | `s1720_no_pass_may_fail_or_declares_an_input` changes at T015: one pass declares an input, and `INPUTS` is `[nix_closure]` | T015 | **held** (renamed `s1721_no_pass_may_fail_and_one_declares_the_closure`) |
| T5 | `dispatch.rs::s1721_a_deselected_unwalked_cataloger_has_a_status`, the T001 probe, is inverted at T005 | T005 | **held** |
| T6 | `cataloger_selection.rs::s1703_removing_a_flag_enabled_cataloger_is_a_deselection` asserts with `contains` and passes unchanged at T015 | T015 | **held** |
| T7 | No other test changes | T010, T015 | **held at T010**: no other test changed. *Not predicted:* the order test's rows (`order.md`) and one new anchor; **held at T015** |
