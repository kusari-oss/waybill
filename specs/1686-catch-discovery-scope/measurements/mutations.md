# Mutations (spec 1686, T013, SC-006)

**Date:** 2026-12-04.

**Method:**
- Each mutation was applied to the working tree, and the spec's tests were run (`cargo nextest run -p waybill -E 'test(s1686) | binary(catch_discovery_scope) | binary(catch_discovery_scope_unix)'`, plus `strength_order_and_c62_values` for M3).
- Each was confirmed applied with `cmp` against a saved copy, reverted with `cp`, checked with `cmp`, and the build redone.

| # | Mutation | Caught by |
|---|---|---|
| M1 | **The shape check removed.** `recognise()` returns the last path segment of any `TEST_EXECUTABLE` argument. | `s1686_recognise_rejects_every_deviation`, `s1686_recognise_rejects_upstream_catch2` (unit); `s1686_us2_deviations_stay_unresolved` |
| M2 | **The existence check removed.** A recognised include is declared without `shipped()`. | `s1686_us1_a_missing_executable_is_not_shipped`; `s1686_us2_symlink_executable_outside_the_root_is_not_shipped` (unix) |
| M3 | **`TestRule::CtestDiscoveryScript` placed before `CtestDeclaration`**, so it would outrank a direct `add_test`. | `strength_order_and_c62_values` (unit); `s1686_us1_an_add_test_keeps_precedence` |

**Controls in the tests themselves:**
- **No `include()`, nothing scoped.** `s1686_us1_control_without_the_include` scans the same tree without the `include()` line: it scopes nothing and counts no location.
- **The OS-owned case resolves.** `s1686_us1_an_os_owned_executable_is_not_scoped` asserts that the include resolved, so the file was declared and then refused, not merely missing.
- **The real path is followed.** In `s1686_us1_a_script_linked_inside_the_root_resolves_from_its_real_path`, the executable exists only beside the script's *real* directory's parent, so resolving the path textually would have counted it `not-shipped`.
