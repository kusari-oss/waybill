# Predictions (T005)

Written after the source changes but **before any run of the branch on a committed document, corpus or quality target**. Earlier specs wrote these before editing code. Here the code was written first, and only the synthetic probe trees had been scanned by the branch.

| Test or document | Predicted |
|---|---|
| `truthful_identities` (unnamed VCS lines) | fails where it asserts source tier for an unnamed VCS line at a ref; updated to design |
| pip unit tests asserting a source-tier unnamed VCS entry with C151 | the same |
| reconciler unit tests | unchanged: each sets a manifest |
| CMake suites that build a fetch and a **versioned** same-named `find_package` in code (candidates: `also_detected_via`, `cmake_build_tree`, `cmake_compile_edges`, `cmake_conditional_scope`, `cmake_find_package_dedup_integration`, `cmake_nested_fetches`, `cmake_project_components`, `declared_document_rows`, `git_submodule_reader`, `scan_cmake_findpackage_negative`, `scan_cmake_tree_finds`, `scan_cmake`) | each failure: the fetch gains `waybill:requirement-ranges` with the search's range, nothing else |
| every committed golden | unchanged (no versioned paired search; no editable line; no unnamed VCS C151) |
| every other test | unchanged |

**Corpus:** unchanged. **Quality:** 0 of 18 differ: no reconciler match, and pytorch's paired search has no version. **Bench:** unchanged (to confirm the bench fixtures hold no versioned paired search and no editable line, T015).
