# Mutations (T018, SC-006)

Each mutation was applied to the source, then the 1704 tests, the eight baselines and the CycloneDX goldens were run:

```
test(/passes::tests|entry_passes::tests|s1704/) | binary(cataloger_pass_hooks) | binary(cdx_regression)
```

The file was then restored with `cp` and checked equal to the original.

| Mutation | Result | Caught by |
|---|---|---|
| M1 the sort ignores reads | caught | `an_after_that_contradicts_the_data_flow_is_refused`, `a_pass_listed_across_its_fixed_point_moves_only_if_nothing_ties_it` |
| M2 the sort ignores `after` | caught | `a_cycle_is_refused_with_its_members` and three more |
| M3 ties broken in reverse | caught | `an_after_moves_a_pass_only_across_passes_it_shares_nothing_with`, and others |
| M4 a cycle is accepted | caught | `a_cycle_is_refused_with_its_members` and two more |
| M5 a foreign fixed point is accepted | caught | `a_fixed_point_of_another_place_is_refused` (after adding the case where the list holds the foreign point) |
| M6 a failure is not undone | caught | `a_failing_pass_is_undone_and_recorded`, `s1704_a_failing_pass_in_a_scan_is_undone_and_recorded` |
| M7 a failure is not recorded | caught | the same two |
| M8 `PassFailed` is a known gap | caught | `s1704_a_failing_pass_in_a_scan_is_undone_and_recorded` |
| M9 Part B does not read Part C's outcome | caught | `part_b_listed_before_part_c_is_refused` |
| M10 every pass is saved | caught | `only_a_pass_that_may_fail_is_saved` |
| M11 a pass id loses its `pass:` prefix | caught | `no_pass_id_is_a_cataloger_id` |
| M12 a pass is skipped (go-linked) | caught | the `go` baseline |
| M13 `read_all_with` runs no pass | caught | `cdx_regression_golang`, the baselines, the failure test |
| M14 Part C's `after` is dropped | caught | `part_c_is_declared_after_the_three_go_filters` |

**Three misses on the first runs, each fixed.**
- **M5:** the only test case was a fixed point the list doesn't hold, which fails on the missing point whatever the place check does. A case where the list holds the foreign point was added.
- **M9:** `part_b_listed_before_part_c_is_refused` passed for the wrong reason. Its list left out the three Go filters that Part C's `after` names, so admission refused it as an unknown pass. The test now lists them and asserts the exact refusal: `Unprovided`, Part B reading `GoModWhy`.
- **M7:** the mutation left an unbalanced brace, and the script reported a syntax error as "survived" with no test run. It was rewritten as valid code, and the script now treats any compile error as a failed mutation.

The M14 test was added before the first run, because Part C's ordering can't be observed without `go`.
