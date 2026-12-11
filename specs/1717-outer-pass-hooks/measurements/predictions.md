# Spec 1717 T005: predictions, written before any production change

Each is marked held or failed after its run (T011, T015 to T017, T020, T021).

## Documents (FR-008, contract C4)

| Tree | Prediction | Basis |
|---|---|---|
| Every committed baseline outside `tests/component_passes.rs`, the format goldens | byte-identical (the full suite passes unchanged) | the move preserves order (R7); T006 is a pure refactor |
| `pants_go.default` | byte-identical, 13 `waybill:pants-target` | the cataloger's list is `Present(9 files)` |
| `pants_go.deselected` | 13 annotations **removed** (0). C255 gains `{"cataloger":"pass:pants-go-enrich","input":"pants_go","reason":"input-deselected"}` after `pants_go`'s `deselected` entry. **No completeness reason code changes:** `input-deselected` is `Loss::InputChosen`, which `apply_cataloger_failures` does not read (R5). No other byte changes. | FR-006, R5 |
| `pants_go.no-package-db` | byte-identical. 0 annotations at the base too: nothing to annotate, since no Go component exists without the package readers | R5; baseline: 1 component |
| `pants_go.no-binary-scan-all` | byte-identical (13) | `pants_go` runs; the flag touches only binary catalogers |
| `no_build_files.default` | byte-identical | the base fallback found 0 files (T002) |
| `cmake.*`, `npm_workspace.*`, `cargo_workspace.*` (9 runs) | byte-identical | the move only |
| the lost case (unit test, T016) | no annotation; one entry `{"cataloger":"pass:pants-go-enrich","input":"pants_go","reason":"input-unavailable"}`. `apply_cataloger_failures` adds `cataloger-input-unavailable` naming the pass; the verdict is `unknown` already from `pants_go`'s failure | R5, R6 |
| corpus (84 goldens, T020) | 0 changes | no corpus target deselects a cataloger; FR-007's gate is clear (`fallback-walk.md`) |

## SC-004

- **Base:** the fallback ran on 14 of the 39 probe runs and found 0 files on each (`fallback-walk.md`).
- **After T014:** 0 fallback runs on the same set, because the call is gone; T013 asserts this.

## SC-006 timing (T021)

**Prediction:** wall and user time within noise of `waybill-base-1717`.
- **Measured cost of the removed walk:** 351 ms on the SDK (T002). That is inside the 59–65 s wall spread measured for spec 1716, so no visible gain is predicted.
- **Possible new cost:** building the pass state and running admission once per scan, a few microseconds, invisible.

## Swaps (T012), predicted before measuring

| Pair | Prediction | Why |
|---|---|---|
| 1–2 `go-cache-zip-filter` / `nix-flake-inputs` | no change on committed trees | the filter drops only cache-ZIP Go components, and no Nix tree has them |
| 2–3 `nix-flake-inputs` / `cmake-search-pair` | no change | they touch different components |
| 3–4 `cmake-search-pair` / `cmake-mark-vendored` | **changes** on the CMake-with-submodule trees (spec 1618) | vendored marking reads what pairing absorbed |
| 4–5 `cmake-mark-vendored` / `owner-edges` | **changes** on spec 1618's trees | owner edges read the vendored verdict |
| 5–6 `owner-edges` / `lifecycle-scope-edges` | **changes** | typing reads the edges and scopes `owner-edges` writes |
| 6–7 `lifecycle-scope-edges` / `deduplicate` | **changes** on trees with same-PURL duplicates of different scope | typing before or after the merge sees different scopes |
| 7–8 `deduplicate` / `design-source-reconcile` | **changes** | reconcile reads deduplicated components (milestone 191) |
| 8–9 `design-source-reconcile` / `pants-go-enrich` | **changes** on the pants trees if reconcile renames a Go PURL | uncertain; may be no change |
| 9–10 `pants-go-enrich` / `source-files-union` | no change | different fields |
| 10–11 `source-files-union` / `cpe-synthesis` | no change | CPEs do not read source files |
| 11–12 `cpe-synthesis` / `scan-target-coord` | no change | different fields |
| 12–13 `scan-target-coord` / `workspace-root-tag` | no change | the suppression reads PURLs, not tags |
| 13–14 `workspace-root-tag` / `root-anchors` | **changes** on workspace trees | root anchors read workspace-member tags (`workspace_root_anchors`) |

## Results: swaps (T012)

6 of 13 held. The 7 that predicted a document change all measured no change. Code reading:
- **Independent:** 3–4, 4–5, 8–9, 13–14.
- **Erased by the scan command's second edge typing:** 5–6, 6–7.
- **Real, with no committed tree exercising it:** 7–8, now pinned by a unit test with a control.

Details in `swaps.md`.

## Results: documents, US2, corpus (T011, T015–T017, T020)

| Prediction | Result |
|---|---|
| Every committed baseline outside `tests/component_passes.rs` byte-identical | **held** (full suite 11,059 passed after US2) |
| `pants_go.default` unchanged, 13 annotations | **held** |
| `pants_go.deselected`: 13 annotations removed, one C255 entry, no reason-code change | **held:** exactly those changes in all three formats; C105 still `…; cataloger-deselected: pants_go` |
| `pants_go.no-package-db` byte-identical | **documents held; warnings changed (not predicted).** One WARN is gone: `pants-go reader: target parse error` for `malformed_build_partial`. It came from the removed walk parsing BUILD files when no cataloger ran. `pants_go.deselected` lost the same WARN. |
| the other flag variants and `no_build_files` | **held** |
| the lost case | **held** (unit test, with the reason code and an unchanged verdict) |
| SC-004: 0 fallback walks, from 14 | **held** (`fallback-walk.md`) |
| corpus 0 changes | **held:** run 48707570326 scanned `9ada5baf`; 88 of 88 regenerated files identical |
