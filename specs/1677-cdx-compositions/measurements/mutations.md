# Mutations (FR-011, T017)

Each mutation was applied as an exact string replacement, the tests named by the filter were run with `cargo nextest`, and the file was restored by copying its content back and setting its mtime to now, so the next build recompiles it (never `git checkout`). After the ten, the restored tree passed the same 46 tests.

Every mutated tree compiled (`built` below), so no mutation was killed by a build error.

| id | mutation | file | built | killed by |
|---|---|---|---|---|
| M1 | assemblies ignores inventory_degraded | `compositions.rs` | yes | `s1677_closure_read_gaps_withhold_every_ecosystem`<br>`s1677_design_declarations_under_a_main_module_are_unknown`<br>`s1677_resolved_plus_a_leftover_declaration_is_incomplete`<br>`s1677_unread_and_dropped_manifests_withhold_assemblies`<br>`s1677_a_pin_and_a_declaration_are_incomplete`<br>`s1677_closure_resolved_hackage_is_covered` |
| M2 | a main module counts as evidence again | `inventory_evidence.rs` | yes | `s1677_a_main_module_is_not_evidence` |
| M3 | coverage limited to the nine ecosystems | `compositions.rs` | yes | `s1677_closure_read_gaps_withhold_every_ecosystem`<br>`s1677_edges_only_codes_leave_assemblies_complete`<br>`s1677_every_ecosystem_is_covered`<br>`s1677_file_tier_is_its_own_unknown_group`<br>`s1677_refs_are_unique_in_component_order`<br>`s1677_unread_and_dropped_manifests_withhold_assemblies`<br>`s1677_closure_resolved_hackage_is_covered`<br>`s1677_hpack_dependencies_are_covered`<br>`s1677_split_documents_cover_their_own_components` |
| M4 | the TransitiveEdgesUnresolvable arm classified edges-only | `compositions.rs` | yes | `s1677_design_declarations_under_a_main_module_are_unknown`<br>`s1677_resolved_plus_a_leftover_declaration_is_incomplete`<br>`s1677_a_pin_and_a_declaration_are_incomplete` |
| M5 | ManifestUnread classified edges-only | `compositions.rs` | yes | `s1677_unread_and_dropped_manifests_withhold_assemblies` |
| M6 | the analyzed-tier cause counted as inventory-degrading | `mod.rs` | yes | `s1677_transitive_edges_unresolvable_inventory_is_the_design_cause` |
| M7 | SPDX E1 reads the evidence list instead of Coverage | `annotations.rs` | yes | `s1677_a_pin_and_a_declaration_are_incomplete`<br>`s1677_pyproject_without_dependencies_is_complete` |
| M8 | I15's component-in-no-composition check removed | `compositions_honesty.rs` | yes | `i15_a_component_in_no_composition_fails`<br>`i15_a_nested_component_is_checked` |
| M9 | closure read-gap codes classified edges-only for assemblies | `compositions.rs` | yes | `s1677_closure_read_gaps_withhold_every_ecosystem`<br>`s1677_closure_resolved_hackage_is_covered` |
| M10 | closure read-gap codes ignored by dependencies_complete | `compositions.rs` | yes | `s1677_closure_read_gaps_withhold_every_ecosystem` |

All ten are killed; none survives.

**M2** is killed by a unit test only. End to end, a main module counting as evidence is hidden whenever its ecosystem's declarations are unresolved, because `transitive-edges-unresolvable` then withholds `complete` anyway. The unit test pins the rule directly.

**M6** is killed by the classifier's unit test (`s1677_transitive_edges_unresolvable_inventory_is_the_design_cause`), which names the analyzed-only case. No end-to-end Go BuildInfo fixture was added: the unit test already fails the mutation.

**M9** is also killed by the closure fixture (`s1677_closure_resolved_hackage_is_covered`): the `closure_haskell_overlay` stub carries a closure read gap, so the end-to-end path is exercised.
