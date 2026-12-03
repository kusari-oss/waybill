# Spec 1681: mutations

Each mutation was applied to a saved copy, run against `tests/binary_symlink_identity.rs`, and reverted with `cp`, then `touch` and `cmp`. While US2 was not yet built, its two tests failed in every run; the US1 column below is what each mutation adds.

## US1 (T013), `binary/discover.rs`

| ID | Mutation | Caught by |
|---|---|---|
| M1 | No folding: `in_root_link_target` never recognises a link | `us1_a_chain_is_one_component`, `us1_a_link_follows_its_target` |
| M2′ | A link whose target the walk did not return is returned as its own binary, as before 1681 | `us1_a_link_follows_its_target` |
| M3′ | Resolve one link level, not the whole chain | `us1_a_chain_is_one_component` |

**Equivalent mutants, recorded and not counted:**
- **M2 as planned** (keep aliases of an unreturned target) changes no document. Nothing reads an alias whose target has no component or collapse; the filter only keeps the `aliases_folded` count honest.
- **M3 as planned** (aliases in walk order rather than sorted) changes no document. `deduplicator::canonicalize_source_files_by_purl` (spec 148) sorts every component's paths through a `BTreeSet`.

**A broken probe, recorded:** the first M2′ did not compile (it pushed onto `out` while `returned` borrowed it), so the run printed no summary. It was rewritten to push after the loop and then ran.

## US2 (T021), `binary/linkage.rs` and `binary/mod.rs`

Baseline: 12 of 12 pass. That includes `us2_a_target_without_a_component_keeps_the_soname`, added for M7: a target discovered but dropped by `read` (below the 1 KiB floor).

| ID | Mutation | Caught by |
|---|---|---|
| M4 | No `RUNPATH`/`RPATH` route | `us2_a_resolved_soname_is_an_edge_in_every_format`, `us2_partial_resolution_keeps_the_soname_for_the_rest` |
| M5 | Resolve, but draw no edge | `us2_a_resolved_soname_is_an_edge_in_every_format` |
| M6 | Resolve a soname for every needing binary once any binary in the tree carries that file name | `us2_partial_resolution_keeps_the_soname_for_the_rest` |
| M7 | Drop the fallback for a target with no file component | `us2_a_target_without_a_component_keeps_the_soname` |
