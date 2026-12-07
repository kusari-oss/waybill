# The split (FR-013, T007)

**The split is unchanged.** Part 1 is everything in `tasks.md`: tags, the listing, selection by identifier and by tag, the deselection records, the document record, and the contradiction checks. Part 2 is per-target defaults expressed as tags, and expressing `--no-binary-scan`'s `all` and `go` modes as a selection. Nothing measured makes part 1 larger than planned.

## What the measurement changes inside part 1

1. **`added` is empty in part 1** (`flags.md`). Every cataloger that no flag keeps out is already in the default set, and one a flag keeps out cannot be added (refused). So `added` is computed and emitted only when non-empty, never in this part. Clarification Q5's record shape holds; the key appears when part 2's defaults leave something out.
2. **Tags expand over the catalogers no flag keeps out; identifiers that a flag keeps out are refused** (`flags.md`, final R7 table). A tag is a filter, so it cannot contradict a flag.
3. **A deselection marks `incomplete` the ecosystems in the cataloger's ecosystem tags**, not `covers()` (`emissions.md`). `covers()` is unchanged, because existing failure entries' compositions read it.
4. **The tier vocabulary** is measured: `source`, `design`, `build`, `deployed`, `analyzed`, `image`, plus `file` for the file tier.
5. **A deselection changes the root by the existing rules** (`dependencies.md`, P5 and P7): the document is the one a tree without the deselected projects gives. T025 pins this.
6. **The file tier reports a deselected reader's manifests as `file` components** (P1). This is truthful, documented in the user guide, and not changed.

## Found, not changed

- `--no-package-db` produces a document claiming graph completeness `complete` with no package and no record of why. Found in spec 1699 and confirmed here; it is not a selection, and recording it is its own change.
