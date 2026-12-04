# Mutations (spec 1688, T013, SC-006)

**Date:** 2026-12-04.

**Method:**
- Each mutation was applied to `waybill-cli/src/scan_fs/binary/scan.rs` and confirmed applied with `cmp` against a saved copy.
- The tests were then run: `cargo nextest run -p waybill -E 'binary(defined_symbol_fingerprints) | binary(bundled_fingerprints)'`, 22 tests.
- Each mutation was reverted with `cp`, checked with `cmp`, and the build redone.

| # | Mutation | Caught by |
|---|---|---|
| M1 | **ELF:** the `!is_undefined()` filter removed from `symbol_names`, restoring the any-symbol rule. `defined_symbols` is its ELF copy, so spec 1685's table loses its rule too. | 9 tests. Spec 1688: ELF imports only, linkage edges, mixed 8/7, corroboration, corpus v1, corpus also-matched, corpus v2. Spec 1685: `a_program_importing_the_api_is_not_identified` and `the_existing_seven_count_defined_symbols_since_spec_1688`. |
| M2 | **Mach-O:** `&& !is_undefined()` removed, keeping imports. | `s1688_us1_macho_imports_only_are_not_identified` |
| M3 | **`defined_symbols` built for Mach-O too**, extending spec 1685's 15 beyond ELF (FR-007). | `s1685_us3_a_macho_dylib_is_not_matched` |

**SC-006 is met.** Restoring the any-symbol rule fails tests for both formats whose rule changed. For ELF, that includes the built-in path and the corpus's v1 and v2 paths.
