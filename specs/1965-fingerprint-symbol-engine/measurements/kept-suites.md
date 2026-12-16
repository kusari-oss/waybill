# The kept fingerprint suites (T021)

`tests/bundled_fingerprints.rs` (spec 1685) and `tests/defined_symbol_fingerprints.rs` (spec 1688) now read the identity corpus's symbol sets through the binary tier. Of their 22 tests, 8 failed after the matcher moved to data (T015–T017). Each failure was one of the changes research predicted, and each was changed as below. None was weakened to make it pass.

| Test (before) | Failure | Predicted by | Change |
|---|---|---|---|
| `s1685_us1_every_selected_library_is_identified` | its log line is now `binary tier symbol sets (spec 1965)` | the INFO line renamed (T015): it counts every set, not only the bundled table | reads the new message; still `matched=15`, `corroborated=0` |
| `s1685_us1_curated_version_absorbs_the_fingerprint` | same | same | reads the new message; still `corroborated=1` |
| `s1685_us1_applies_with_the_external_corpus_opted_in` | (passed) | Decision 2: the external corpus is retired, `--fingerprints-corpus` becomes a no-op (US4) | removed; the deprecation suite covers the flag (T028) |
| `s1685_us3_a_macho_dylib_is_not_matched` | libcap is now identified on the dylib | research R4: the bundled sets are data and match every format | renamed `s1965_a_macho_dylib_is_matched`; asserts `pkg:generic/libcap` |
| `s1688_us1_macho_imports_only_are_not_identified` | the library is `curl`, not `libcurl` | Decision 4 | asserts slug `curl` |
| `s1688_us2_defined_copies_are_identified_in_every_format` | a dylib defining the retired `openssl` record's 10 symbols is not identified | User Story 1: those 10 are not OpenSSL's own set (every fork defines 7) | the Mach-O case uses sqlite's set |
| `s1688_us2_corpus_v1_records_count_defined_symbols` | the version-1 external corpus is not read | Decision 2 | removed with its helpers |
| `s1688_us2_corpus_also_matched_counts_defined_symbols` | same; C242 is no longer written | Decision 2, research R10 | removed |
| `s1688_us2_corpus_v2_records_count_defined_symbols` | the version-2 corpus is not read | Decision 2 | removed |

After the change: `cargo nextest run -p waybill --test bundled_fingerprints --test defined_symbol_fingerprints --test fingerprint_symbol_sets` gives 28 passed (with the 10 new tests).

The defined-symbols rule (spec 1688), the importing-program and below-threshold negatives, and record reconciliation (spec 1685, names now from the corpus) all pass unchanged.
