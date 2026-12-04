# Mutations (spec 1687, T012, SC-005)

**Date:** 2026-12-04.

**Method:**
- Each mutation was applied to `binary/embedded_paths.rs`, confirmed applied with `cmp` against a saved copy, and the spec's tests were run (`cargo nextest run -p waybill -E 'test(s1687) | binary(nested_vendored_trees) | binary(installed_lib_embedded_paths)'`, 21 tests).
- Each was then reverted with `cp`, checked with `cmp`, and the build redone.

| # | Mutation | Caught by |
|---|---|---|
| M1 | **The first-marker-only behaviour restored:** `break` after the first tree instead of `continue`. | 13 tests: every `s1687_extract_*` nesting test, and 7 integration tests (two and three levels, the alias, excluded under kept, kept under excluded, header-only, one component per binary and tree) |
| M2 | **An empty `BUNDLED_ALIASES`.** | `s1687_alias_lookup` (unit); `s1687_us1_the_alias_names_boringssl_and_keeps_the_directory` |
| M3 | **`BUNDLED_EXCLUSIONS` applied only to the first tree in a path.** | `s1687_extract_exclusions_at_every_position` (unit); `s1687_us2_excluded_under_kept` |

**The spec 1534 tests pass under every mutation and on the change itself** (`installed_lib_embedded_paths`, and the unit tests in `embedded_paths.rs`). Single-level behaviour is unchanged.
