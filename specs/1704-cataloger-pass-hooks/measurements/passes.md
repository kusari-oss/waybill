# The central reader function's passes (FR-003)

At `4223f04e`, `package_db/mod.rs`, in run order. The **reads** and **writes** are fields of what would become the pass state.

| # | Pass | Reads | Writes |
|---|---|---|---|
| 1 | G3 `apply_go_linked_filter`, plus the "no Go binary" hint (it reads G3's input) | entries; for the hint: `go_signals.main_modules`, the Go binary count, scan mode | entries |
| 2 | G4 `apply_go_production_set_filter` | entries, `go_signals` (production and test-only imports), `include_dev` | entries |
| 3 | G5 `apply_go_main_module_filter` | entries, `go_signals.main_modules`, `go_binary_main_modules` | entries |
| 4 | Part C `apply_go_mod_why_classification`, plus its summary INFO line | entries, the environment (`go` on `PATH`, `WAYBILL_NO_GO_MOD_WHY`) | entries, `diagnostics.go_mod_why`, **the classified set** (Part C's outcome) |
| 5 | Part B `apply_go_build_inclusion_unknown_markers` | entries, the classified set | entries |
| 6 | `dedup_installed_db_over_archive_file` | entries | entries |
| 7 | `cmake::fetches::merge_into_existing` | entries, `cmake_fetches`, root | entries, `cmake_fetches` |
| 8 | CMake search evidence | entries, `cmake_fetches.search_evidence` | entries, `cmake_fetches` (takes the evidence) |

The six CMake diagnostics copies after 8 read `cmake_fetches` and stay in place. **The classified set** is a value passed from Part C to Part B, so it becomes a resource of its own.

## Predictions (written before the swaps)

Each adjacent pair is swapped in a throwaway build, and the 8 baselines are compared (`tests/cataloger_pass_hooks.rs`). "Changes" means at least one baseline differs.

| Swap | Prediction | Why |
|---|---|---|
| G3 ↔ G4 | no change | they tag different properties of different entries |
| G4 ↔ G5 | no change | G5 removes the main module, which G4 never tags |
| G5 ↔ C | no change on these trees | C is skipped (no `go` on `PATH`). The code requires C after G3 to G5 (it queries surviving entries), which no hermetic tree can check |
| C ↔ B | no change on these trees | B reads C's classified set, which is empty when C is skipped. The code requires C before B |
| B ↔ dedup | no change | different ecosystems |
| dedup ↔ merge | no change | different ecosystems |
| merge ↔ evidence | **changes** | evidence adds `mid/leaf/CMakeLists.txt` to `rr-a`'s source files. The merge finds a guarded fetch's nearest enclosing supplier from declaration sites, so with evidence first `rr-a` may look like a supplier in `leaf`. The comment at the call says "after the merge above has read fetches' declaration sites" |

## Results

Each swap was a throwaway build of `package_db/mod.rs`, reverted with `cp`, with the reverted text checked equal to the original. Each ran the 8 baselines of `tests/cataloger_pass_hooks.rs`.

| Swap | Result | Held? |
|---|---|---|
| G3 ↔ G4 | 8/8 equal | held |
| G4 ↔ G5 | 8/8 equal | held |
| G5 ↔ C | 8/8 equal (C skipped) | held; the code's requirement is unchecked hermetically |
| C ↔ B | does not compile: B uses C's classified set | forced by the data flow |
| B ↔ dedup | 8/8 equal | held |
| dedup ↔ merge | 8/8 equal | held |
| merge ↔ evidence | **`cmake` differs** | held |

## Declarations

These follow from the results:
- Every pass reads and writes `Entries`, so a stable order keeps them in list order. No `after` is needed for the measured independence.
- **Part B reads `GoModWhyClassified`**, which only Part C writes. Listed after C, it is satisfied. Listed before C, admission must refuse it.
- **The search evidence reads `CmakeFetches` after the merge writes it.** Both write it, so the stable order keeps them as listed. A mutation that drops the merge's `writes: CmakeFetches` must still be caught, by the `cmake` baseline.
- **Part C's dependence on G3 to G5** is documented in its declaration as `after: [G3, G4, G5]`. It is the one ordering no hermetic tree can check.
