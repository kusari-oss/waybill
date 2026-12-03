# Mutations (SC-006)

**Date:** 2026-12-03.

**Method:** each mutation was applied to the working file. The named test(s) were run with `cargo nextest run -p waybill --test archives`, which rebuilds the binary the test runs. The file was then restored from a copy with `cp` and checked with `cmp`.

| ID | Mutation | File | Test(s) that failed | Line |
|---|---|---|---|---|
| M1 | Budget check removed: no member is refused for bytes or count (`if false`, an unbounded copy, saturating accounting so the mutant does not panic) | `src/scan_fs/archive/extract.rs` | `budget_is_scan_wide` | `panicked at waybill-cli/tests/archives.rs:349:5` (C252 lacked the second archive's `over-budget`) |
| M2 | Depth limit off by one (`depth > max_depth + 1`) | `src/scan_fs/archive/mod.rs` | `nesting_beyond_limit_is_reported` | `1 test run: 0 passed, 1 failed` |
| M3 | C252 never emitted (`not_opened_wire` always `None`) | `src/scan_fs/archive/mod.rs` | `unsupported_compression_is_reported`, `zip_is_not_supported_format` | `2 tests run: 0 passed, 2 failed` |
| M4 | Occurrence path loses `!` (`<archive>/<member>`) | `src/scan_fs/archive/merge.rs` | `members_carry_occurrence_paths` | `1 test run: 0 passed, 1 failed` |
| M5 | No file tier in archive sub-scans (`file_tier_mode` forced to `None`) | `src/cli/scan_cmd.rs` | `file_tier_sees_members` | `1 test run: 0 passed, 1 failed` |
| M6 | Archive components back among the binary entries (`out.push`) | `src/scan_fs/binary/mod.rs` | `archives_do_not_move_other_coverage` | `1 test run: 0 passed, 1 failed`; before its fixture gained a binary with embedded source paths, this test passed under the mutation too, so it is checked against M6 |

Each file was restored with `cp` and checked with `cmp` (`restored` printed for all six). The gate (T036) rebuilt from the restored sources.
