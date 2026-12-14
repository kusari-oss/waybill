# Mutations (T014, SC-004)

`mutate.py`, new logic only. It is the first runner to select its subset at build time (`--lib --bins --test …`): about 27 s per mutation, against about 55 s with spec 1955's run-time `-E` filter (the practice measured 2026-12-14). A mutation that survives the subset runs against the whole workspace.

**Run 1** (`mutate-run1.txt`): 9 of 10 killed, each by the test written for it. The restored tree passed all 7,145 tests in the subset.

| Id | Mutation | Killed by |
|---|---|---|
| m1 | `go` mode does not remove `go_binary` | the selection unit tests, the agreement test, the `go` baselines, `no_binary_scan_us1_registration_skip`, the OS-reader record list |
| m2 | removals not applied after `--catalogers` terms | `s1956_the_flag_removes_after_the_terms`, `s1956_a_selection_cannot_add_back_what_the_flag_removes` |
| m3 | a term adding a removed cataloger back is not refused | the refusal tests (unit and scan) |
| m4 | tag expansion skips only kept-out catalogers | **survived**, and equivalent (below) |
| m5 | the default selection keeps the removed catalogers | the selection tests and every flagged baseline |
| m6 | `go_binary` registered though deselected | the flagged baselines, the agreement test, the unit test of the lost claimer |
| m7 | the flag still keeps the binary tier out | `s1956_the_flag_removes_rather_than_keeps_out`, the dispatch control, the flagged baselines |
| m8 | the refusal names the wrong mode | the message tests |
| c1 | C153's row lists one value too few | `s1956_c153_values_equal_the_flag` |
| c2 | C153's row lists one value too many | the same |

**m4 is equivalent,** so the code it mutates was removed. The flag's removals are applied after the terms, so anything a tag adds is taken out again. Making tag expansion also skip removed catalogers (`withholds`) changed no outcome, and the whole workspace passed with the check gone (11,231 tests, the runner's escalation). Tag expansion is back to its pre-spec form (`kept_out_by`), with a comment saying why it needs nothing more, and m4 is gone from the runner. The behaviour stays pinned: `s1956_a_selection_cannot_add_back_what_the_flag_removes` asserts `+evidence:binary` under `all` runs neither binary cataloger.
