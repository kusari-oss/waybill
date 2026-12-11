# Spec 1717 T019: mutations

**Script:** `measurements/mutate.py`. Each mutation is one or more exact-string edits (each anchor occurs once). The **whole workspace suite** runs, not a filtered subset, and the files are restored by copy and checked byte for byte. A mutation counts as killed when nextest reports a failed test.

**Result:** 9 of 10 killed; one equivalent mutation, explained below. The restored tree passed 11,059 of 11,059 after each run.

| ID | Mutation | Killed by |
|---|---|---|
| a | swap the dependent pair 7–8 (`deduplicate` / `design-source-reconcile`) | `s1717_deduplicate_runs_before_design_source_reconcile`, and the order-pinning test |
| b | `run_passes` records no input entries | `passes::s1717_a_missing_input_is_recorded_and_the_pass_still_runs`, `s1717_pants_go_enrich_reads_only_its_input`, `component_passes::s1717_pants_go_deselected` |
| c | `input_state` gives `Readable` for `Deselected` | the two T003 dispatcher tests (`s1717_a_deselected_producer_…`, `s1717_a_value_produced_without_a_deselected_input_…`), `s1717_the_input_rule_table` |
| d | `input-deselected` recorded as `input-unavailable` | `s1717_the_input_rule_table`, the pass tests, `component_passes::s1717_pants_go_deselected` |
| e | an entry recorded for a producer with no status (`--no-package-db`) | 11 tests, including every `--no-package-db` baseline of this spec and of specs 1699, 1700 and 1701 |
| f | `admit` accepts an input the place does not carry | `passes::s1717_a_pass_reading_output_its_place_does_not_carry_is_refused` |
| g | `enrich` walks the tree again when its input is not present | `cataloger_reachability::s1717_pants_go_does_not_walk_the_tree_for_build_files`, `component_passes::s1717_pants_go_deselected` and `…_no_package_db`, `s1717_pants_go_enrich_reads_only_its_input` |
| h | `source-files-union` removed from the list | only the order-pinning test. See below |
| i | `owner-edges` takes its snapshot after the declared edges | **survived: equivalent.** See below |
| i2 | `owner-edges` takes its snapshot after the link edges | `installed_record_scope::i10_link_half_still_applies_to_a_shipped_record` |

## (h): the pass's removal changes no document

`canonicalize_source_files_by_purl` (milestone 148) runs here and again in the scan command, after its own de-duplication (spec 1714). The second run produces the same unions, so on every committed tree the first is redundant at the document level.

This spec moves passes and changes none, so the pass stays. Whether to remove this run of it is left for a separate change; the order-pinning test is what notices its absence now.

## (i): equivalent, and (i2) shows the snapshot is guarded

The snapshot (`cmake_link_attach::depended_on`) is the set of components something already depends on before the CMake edges are added. `record_scopes` reads it to keep such a record out of the Optional scope a conditional search would give it.

(i) moves it after the **declared** edges only (`declared_attach`). Those come from requirements files and declared dependencies, so they target `pkg:pypi`, `pkg:npm` and other package PURLs. The records `record_scopes` decides are CMake records and in-tree projects (`pkg:generic`). A declared edge cannot target one, so the snapshot's contents cannot change: an equivalent mutation, not a missing test.

(i2) moves it after the **link** edges, which do target CMake records, and a test fails. So the snapshot's position is guarded wherever it can matter.
