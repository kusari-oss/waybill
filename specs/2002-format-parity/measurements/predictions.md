# Predictions (T005), written before the suite ran on the branch

| Fix | What it touches | Predicted |
|---|---|---|
| #1653, #1854 (datasets): `walk_spdx3_packages` and the SPDX 3 edge maps include `dataset_DatasetPackage` | parity verdicts only; no document | the probe's `cmake-data` A1, A2, A6 pass. Among the 58 test files that assert parity, none fails. Inference: a test on a tree with a dataset already excludes `data` components, or skips parity (`cataloger_inputs.rs`) |
| #1854 (optional edge): SPDX 2.3 B2 adds `OPTIONAL_DEPENDENCY_OF`; SPDX 3 moves an edge to an optional-annotated package from B1 to B2 | parity verdicts only | `cmake-data` B1 and B2 pass; no test fails (same inference) |
| #1984: SPDX 3 writes `waybill:service-endpoints` and `waybill:description` on a supplement service's package | documents with a supplement service: **1 committed**, `pre_join_passes/operator-inputs-valid.spdx3.json`, whose service has one endpoint and no description | that baseline gains one `waybill:service-endpoints` annotation (and its IRI); `pre_join_passes` fails until it is regenerated; no other document changes |

Corpus and quality: no target declares a supplement, and the parity extractors don't write goldens, so unchanged. **Exception, to check:** if the corpus harness's invariants read the parity extractors, a verdict could move on a target with datasets or optional fetches (the CMake targets).
