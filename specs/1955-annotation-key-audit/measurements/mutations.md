# Mutations (T014, SC-005)

`mutate.py`, new logic only (memory: mutate only what changes). The sixty catalog rows are documentation, held by the list-against-catalog test, and are not mutated one by one. The subset is the unit tests (`kind(bin) | kind(lib)`) plus `mapping_doc_bidirectional` and the three format regression suites; a mutation that survives it would be run against the whole workspace.

**Run 2** (`mutate-run2.txt`) is the record: **19 of 19 killed**, each by the test written for it; the restored tree passes all 6,976 tests in the subset.

| Id | Mutation | Killed by |
|---|---|---|
| r1 | an unknown `waybill:` key is accepted | `s1955_an_unknown_waybill_key_is_refused` |
| r2 | an internal key is accepted | `s1955_an_internal_key_is_refused_as_internal` |
| r3 | an internal key is refused as unknown | the same (the message says which) |
| r4 | keys outside the namespace are checked too | `s1954_a_custom_annotation_key_is_kept`, `s1955_a_custom_key_passes_beside_waybill_keys` |
| l1 | a component key on the list alone | `s1955_the_component_keys_equal_the_catalog` |
| l2 | a component key in the catalog alone | the same, and the source scan |
| l3 | a row's scope changed alone (C263) | the same, spec 1723's scope test, and the document check |
| k1 | `catalog_keys` never reads a prefix | `s1955_catalog_keys_reads_labels`, both audits and their controls |
| f1 | an internal key listed as a component key | the filter test, the boundary test, the catalog test, the document control, and nine format regressions (the key is emitted) |
| s1 | an unlisted literal in production code | `s1955_every_waybill_literal_is_listed_or_catalogued` |
| s2 | the scan reads comments | the scan's control |
| s3 | the scan reads test modules | the scan and its control |
| o1 | an outside key nothing writes | `s1955_each_outside_key_is_written_and_documented` |
| d1 | scope is not compared | both document-check controls |
| d2 | an emitted internal key is not refused as internal | the CycloneDX control, which checks each refusal's reason |
| d3 | an outside key is accepted anywhere | the SPDX control |
| d4 | SPDX 3 annotations are all component-scope | the document check and the SPDX control |
| d5 | CycloneDX metadata properties are component-scope | the document check and the CycloneDX control |
| d6 | envelopes are not limited to `waybill:` | the document check (`compositions`, `evidence.*`) |

**Before the runs:** the CycloneDX control first checked only which keys were refused. d2 would then have survived, because an internal key nothing catalogues is also refused as "not catalogued". The control now checks each refusal's reason.

**Run 1** (`mutate-run1.txt`) is not evidence for s1 to d6. Under f1 the format regression tests failed and wrote their output beside the goldens as gitignored `*.actual.json` files. One of them carried the internal key, and the document check, which then read every JSON file on disk, failed on it in every later mutation and on the restored tree. The check now skips that suffix. Those files had also inflated the document count: the committed corpus is 1,131 SBOMs, not 1,165.
