# Mutations (spec 1690, T028)

**Run:** 2026-12-04, `python3 -I -B specs/1690-catalog-document-facts/measurements/mutate.py <out file> [M4 M5 …]`. For each mutation the script copies the file aside, changes one place, runs the named tests, records which failed, copies the file back and confirms with a byte comparison. **All 13 were caught**, and every file was restored.

| # | Mutation | Tests that failed |
|---|---|---|
| M1 | `Combine` returns its first argument | `dispatch::two_producers_combine_by_the_declared_rule_in_dispatch_order` |
| M2 | `KeepFirst` returns the last value | the same test |
| M3 | An output with an undeclared fact is kept | `dispatch::an_output_with_an_undeclared_fact_is_discarded_whole`, `catalog_tests::an_undeclared_fact_discards_only_its_cataloger` |
| M4 | The haskell cataloger does not return its fact | `catalog_tests::migrated_facts_reach_the_diagnostics_fields` and one more; 5 cases of `catalog_facts_byte_identity` (all three haskell cases, merged archive, malformed) |
| M5 | `read_all` does not read gradle's fact into `diagnostics` | 4 `catalog_tests` (the fact is left over, so the "nothing left over" checks fail too); `gradle_documents_are_unchanged`, merged archive, malformed |
| M6 | The pants merge ignores the channel's parts | `migrated_facts_reach_the_diagnostics_fields`; `pants_documents_are_unchanged`, merged archive, malformed |
| M7 | The gradle cataloger ignores the context's options | 5 of 6 `gradle_options_context` cases |
| M8 | `gradle_options_from_env` ignores the resolve variable | the same 5 |
| M9 | gradle and gem swapped in `BUILTIN_CATALOGERS` | `catalog_tests::the_builtin_list_is_in_the_old_finalize_order` |
| M10 | A declaration removed from `DECLARED_FACTS` | `facts::every_builtin_declaration_is_listed_and_serialises`, 2 `catalog_tests`; `pants_documents_are_unchanged`, merged archive, malformed |
| M11 | The gradle reader reads a flag-set variable | `cataloger_reachability::the_gradle_reader_names_no_flag_set_variable` |
| M12 | The gradle and pants_jvm splices swapped | `catalog_tests::pinned_readers_keep_their_output_order` |
| M13 | The context's `offline` is not passed to gradle | 5 of 6 `gradle_options_context` cases |

## The first run tested four of these with no tests at all

In the first run M4, M5, M6 and M10 each reported `0 tests run … 7 skipped` and were recorded with no failure. The script had passed a test-name filter and a `--test` file selector in one `nextest` command; the two are combined, and together they matched nothing. A mutation that "survives" because nothing ran looks the same as one the tests cannot see.

The script now runs each selector as its own command and stops if a mutation ran no test. The four were re-run and each was caught (table above).
