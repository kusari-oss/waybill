# Suites that read C283 from CycloneDX (T012)

`grep -rln 'fingerprint-symbols-matched' waybill-cli/tests` gave 5 files: this spec's own suite and 4 that read C283 as a CycloneDX property. Each of the 4 reads it now through `common::installed_lib::symbols_matched`, which returns `M/T` from the purl identity entry's `binary-analysis` method value: the value C283 had. Every assertion keeps its expectation.

| Suite | Call sites | Change |
|---|---|---|
| `fingerprint_symbol_sets.rs` | 5 | `prop(c, C283)` → `symbols_matched(c)`; same `10/10`, same `is_some`/`is_none` |
| `bundled_fingerprints.rs` | 4 | same; `{n}/{n}` |
| `defined_symbol_fingerprints.rs` | 2 | same; its `prop` import no longer used |
| `merged_binary_evidence.rs` | 1 | same |

Two assertions changed value, the predicted wire change (FR-002: symbol evidence alone at 0.8):
- `fingerprint_symbol_sets::s1965_us2_output_unchanged`: the identity entry's confidence and SPDX 2.3's D1, 0.85 → 0.8;
- `merged_binary_evidence::assert_binary_only` takes the expected confidence: the expat banner keeps 0.85, the zlib fingerprint (F-1) is 0.8.

`root_selector::tests::s1955_the_internal_filter_reads_the_list` pins the internal keys added since spec 1955; it now lists `waybill:symbol-evidence`.

FR-015's guard stays in `fingerprint_symbol_sets.rs` (`s1965_census_records_under_installed_names_join`) and in `library_identity::tests::s1965_a_shared_name_joins_neither`.

**T010 deviation:** `metadata.rs` is unchanged. The root component carries evidence only when it has occurrences (a main module); a symbol identification is never a main module.
