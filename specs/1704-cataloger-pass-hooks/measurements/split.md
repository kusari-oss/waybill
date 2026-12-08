# The split (FR-011, T006)

**Unchanged.** Part 1 is the interface and every pass in the central reader function: 8 passes, once the two Go logs fold into G3 and Part C (`steps.md`). The measurement adds nothing to part 1 and moves nothing out of it.

## What changed inside part 1

- **8 passes, not 9.** Research R5a counted the search-evidence join and the merge as one step; they are two passes (`steps.md`). The logs fold into G3 and Part C, so 11 steps become 8 passes.
- **The classified set is a resource** (`GoModWhyClassified`): Part C writes it and Part B reads it (`passes.md`).
- **No pass can fail** (`missing-input.md`). Every built-in declares `may_fail: false`, and `run_passes` snapshots nothing in a real scan.
- **Part C's dependence on G3 to G5** is declared with `after`, because no hermetic tree can check it.

## Part 2 gains

#1889: `pants_go::enrich` re-walks the tree when `pants_go` is deselected.
