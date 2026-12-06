# The two file-tier sites (FR-002)

The scan site (`scan_cmd.rs` 6018–6128) and the member site (the rescan closure, 4073–4115), diffed line by line at `890c212`. The "Under the one definition" column is filled at T028.

| # | Difference | A tree that shows it, or why none can | Under the one definition |
|---|---|---|---|
| D1 | Exclusion set: the scan's at the scan site, empty at the member site | None can change a document by carrying it. The member's scan already runs with an empty set (research R8 of spec 1683), and the member's file tier uses the same. The plan keeps the empty set for members (`ScanRequest::for_member`) | |
| D2 | Root-excluded check at the scan site only | None. The check is `!exclude_set.is_empty() && exclude_set.matches(root)`; with the member's empty set it is false. Baseline `root-excluded-orphan` pins the scan site (no file-tier component) | |
| D3 | `WalkerStats` kept at the scan site, discarded at the member site | **Measured**: a tree with `build/` at the top and a tar whose member also holds `build/`. Both directories are skipped (the member's `build/` script is not reported), and C168 reports `1`. The counters leave out every skip inside opened archives. Found, not changed (research R7) | |
| D4 | INFO "file-tier walker complete" at the scan site only | A log line, in no document | |
| D5 | An unknown mode or a stray restriction is an error at the scan site, and `None` at the member site | **Measured** with `--file-inventory orphan --file-inventory-source-shapes py`: the whole scan runs first (21 INFO lines: the shared walk, the binary tier and the archive member's rescan, twice each; deps.dev enrichment), then `Error: --file-inventory-source-shapes is only meaningful when --file-inventory=source-tree (got: --file-inventory="orphan"). …`, status 1, no document. The member site never sees an invalid mode with a document written. Baseline `invalid-flag-pair` | |
| D6 | The index is built from the post-pass components at the scan site, and from the member's raw `scan_path` result at the member site | **Holds, structurally**: see `resolved-sets.md` | |

No other difference was found. The size limit, globs, `skip_build_dirs` and the full-mode empty index are the same expressions at both sites. The restriction differs only in spelling: `restriction.as_ref()` is `args.file_inventory_source_shapes` after the `take()`.

**Stop conditions (T004)**: D6 holds. D1, D2 and D5 cannot change a document under the plan. **Not stopped.**
