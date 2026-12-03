# Mutations (spec 1685, T017, SC-007)

**Date:** 2026-12-03.

**Method:**
- Each mutation was applied to the working tree and run with `cargo nextest run -p waybill -E 'binary(bundled_fingerprints) | test(s1685)'` (29 tests).
- It was then reverted with `cp` from a saved copy, checked with `cmp`, and the build was redone.
- A mutation counts as applied only when `cmp` showed the file changed. M5's first attempt, a `sed` pattern, did not apply, and was redone with an exact-string replacement.

| # | Mutation | Caught by |
|---|---|---|
| M1 | `match_defined`: `matched.len() >= fp.required` → `>` | `s1685_match_at_required_count` (unit). The integration tests use full or required − 1 symbol sets, which this mutation does not change. |
| M2 | `binary/mod.rs`: match the table on `scan.symbol_names` (imports included) instead of `scan.defined_symbols` | `s1685_us3_a_program_importing_the_api_is_not_identified`, `s1685_us3_a_macho_dylib_is_not_matched` |
| M3 | `reconcile_fingerprints`: the `merge` branch skips instead of taking the record's identity | `s1685_reconcile_merge_takes_the_records_identity` (unit), `s1685_us2_a_record_naming_the_library_absorbs_the_fingerprint` |
| M4 | `binary/mod.rs`: in-file corroboration skipped for the new table | `s1685_us1_curated_version_absorbs_the_fingerprint` |
| M5 | `reconcile_fingerprints`: the `renamed` guard (one record, whose matched library files are this file alone) replaced by "any first record" | `s1685_reconcile_record_of_several_files_is_not_renamed`, `s1685_reconcile_two_unrelated_records_are_name_unrelated` (unit) |

**The Mach-O test's control.** Its first version passed vacuously: it added Mach-O's leading `_` that the helper also adds, so the names could never match. It now also defines zlib's 10 fingerprint symbols, which the existing fingerprint path reads from Mach-O. `pkg:generic/zlib` being emitted shows the file's symbols were read, so libcap's absence is meaningful.
