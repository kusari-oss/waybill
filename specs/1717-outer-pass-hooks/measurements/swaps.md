# Spec 1717 T012: adjacent swaps of the components stage (FR-004, SC-005)

**Script:** `measurements/swaps.py` (raw results in `swaps.json`). For each of the 13 adjacent pairs in `COMPONENT_PASSES`:
- swap the two entries;
- run the whole workspace suite with `cargo nextest run --workspace`, about 3 minutes;
- restore by copy and check byte for byte.

The restored tree then passed 11,054 of 11,054.

**Positive control:** every swap failed `component_passes::tests::s1717_the_built_in_list_is_admitted_in_its_order`, the unit test that pins the list. So every swapped list was compiled into the binary the integration tests ran. A swap "passing" means no document test noticed, not that the swap did not happen.

## Results

**No swap failed any test other than the order-pinning one.** On the committed trees, no pair's order changes a document.

Seven pairs were predicted to change documents (`predictions.md`). The code decides each one:

| Pair | Predicted | Measured | Verdict from the code |
|---|---|---|---|
| 1–2 `go-cache-zip-filter` / `nix-flake-inputs` | no change | no change | **held** |
| 2–3 `nix-flake-inputs` / `cmake-search-pair` | no change | no change | **held** |
| 3–4 `cmake-search-pair` / `cmake-mark-vendored` | changes | no change | **failed: independent.** Marking judges each CMake project by its own CMakeLists paths. A project pairing absorbs passes on only its source mechanism and also-detected list (`also_detected::record`), never `waybill:vendored-signals`. |
| 4–5 `cmake-mark-vendored` / `owner-edges` | changes | no change | **failed: independent.** No owner-edge step reads `waybill:vendored-signals`; only the parity extractors and the CMake reader do. |
| 5–6 `owner-edges` / `lifecycle-scope-edges` | changes | no change | **failed at the document level.** The order changes which edges are typed here, but the scan command types every edge again after scope propagation (`scan_cmd.rs`, `apply_lifecycle_scope_to_edges`), so no document shows it. Spec 1537's mutation M10 found the same. |
| 6–7 `lifecycle-scope-edges` / `deduplicate` | changes | no change | **failed at the document level,** for the same reason. |
| 7–8 `deduplicate` / `design-source-reconcile` | changes | no change | **held in the code; no committed tree has the input.** The reconciler folds each design-tier copy into its source-tier match, and `finalize_accumulator` sorts the (manifest, range) pairs without de-duplicating them. Two copies of one design-tier dependency, reconciled before de-duplication, list its range twice. **Now pinned by `s1717_deduplicate_runs_before_design_source_reconcile`,** which runs the built-in order on that input and, as a control, the two passes reversed: `["^1.0.0"]` against `["^1.0.0", "^1.0.0"]`. |
| 8–9 `design-source-reconcile` / `pants-go-enrich` | changes (uncertain) | no change | **failed: independent.** Enrichment annotates every Go component whose import path matches, design and source tier alike, so the survivor of a merge carries the annotation either way. |
| 9–10 `pants-go-enrich` / `source-files-union` | no change | no change | **held** |
| 10–11 `source-files-union` / `cpe-synthesis` | no change | no change | **held** |
| 11–12 `cpe-synthesis` / `scan-target-coord` | no change | no change | **held** |
| 12–13 `scan-target-coord` / `workspace-root-tag` | no change | no change | **held** |
| 13–14 `workspace-root-tag` / `root-anchors` | changes | no change | **failed: independent.** `workspace_root_anchors` reads `waybill:component-role = workspace-root`, not the `waybill:is-workspace-root` tag the previous pass writes. |

## What this leaves

- **One order-dependent pair, 7–8, now has a test.** No anchor is added. Both passes read and write the components, so the list is the data flow and admission keeps the order. The test is what fails if the order changes.
- **For every other pair, no order dependency reaches a document.** FR-004 forbids anchoring a pair that changes nothing without a stated reason, so none is anchored. The order-pinning unit test still fails on any reordering, so a change is deliberate.
- **My predictions:** 6 of 13 held as measured. Of the 7 that predicted a change, the code shows only one real document-level dependency. Two others (5–6, 6–7) are real at the pass level but erased by the scan command's second typing.
