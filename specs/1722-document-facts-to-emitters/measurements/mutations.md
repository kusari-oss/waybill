# Mutations (T019, SC-006)

`mutate.py` is spec 1721's script, adapted. Each mutation is an exact-string edit and runs against the targeted subset: the binary's unit tests, the format goldens, `archives`, `supplement_cdx_integration`, and every suite whose source names a moved fact's row key, fixture directory or name (32 test binaries, 6,646 tests). The files are restored by copy and checked byte for byte. Output: `mutate-run1.txt`.

**29 of 29 killed.** The restored tree passes the subset (6,646 of 6,646).

| Id | Mutation | Killed by |
|---|---|---|
| r-*-cdx, r-*-spdx23, r-*-spdx3 (15) | each row fact's rows not written, one format at a time: C229, C222, Gradle, Pants, Haskell | the committed baselines that pin each row (3 to 54 tests each) |
| a-c222, a-c229 | each sum made to keep the parent's value | `document_facts::s1722_archive_members_combine_by_their_rules` only |
| a-gradle, a-haskell, a-pants, a-divergences | each parent-only rule made a union, so the member's value is taken | the same, only |
| m1 | the merge's count not added to `summaries_not_merged` | the same (its INFO line), only |
| p1 | an empty divergence list inserted when cargo returned none | 69 tests: every scan then states a collision summary |
| e1 | `pass:project-discovery`'s C200 edit dropped | `catalog_facts_byte_identity`, `project_discovery_haskell` (2) |
| e2 | CycloneDX's `hpack_unread` read dropped | 4 tests |
| e3 | the collision check's read of the divergences dropped | `cataloger_errors`' `divergent`, `divergent_purl_summary` |
| n1 | the anchors dropped in CycloneDX | `cataloger_inputs`, `git_submodule_reader`, `supplement_cdx_integration` |
| n2 | the anchors dropped for the orphan classifier | `cataloger_inputs::the_tree_with_a_submodule_is_unchanged_and_exercises_all_four_readers` |
| n3 | the reader's anchors not written into the set | spec 1720's guard test, `cataloger_inputs`, `git_submodule_reader` |

**Seven mutations are killed only by a case this spec added:** every archive rule (a-*) and the merge's count (m1) are killed only by `archive-members`. Before it, no test ran an archive whose member produced any of these facts (research R10). It holds the archive rules to the merge's behaviour at the base.

**Not mutated:**
- **The row text itself** (a row's key or value): every row's text is pinned in single scans by 1 to 38 committed documents each (research R10), and the r-* mutations show each rows call is exercised in every format.
- **The `Union` rule on the anchors:** they never cross the archive merge (the pass runs after it), so a swap is unobservable, as research R9 notes.
