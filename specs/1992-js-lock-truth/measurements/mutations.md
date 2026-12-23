# T032: mutations of the decision points, after the PR opened

`mutations/run.py OUT [ID …]` applies each mutation in `mutations/mutations.py`, runs only its tests (`--bins --test js_lock_truth -E 'test(/s1992/)'`; R10 runs `--test project_discovery_haskell`), records the verdict, and reverts the file with a copy. Raw output: `mutations/results.tsv`.

**Round 1: 24 mutations, 22 killed, 2 survived.**

| Survivor | Why it lived | What changed |
|---|---|---|
| R3a: a member's index built from every entry | In the test the unrelated lockfile project was nested in the workspace and read after its root, and a member's resolved names are pinned to the root lock's version, so the index's version never reached an edge. | A new case in `s1992_us2_a_member_resolves_through_its_own_root`: a sibling that sorts first locks a name the member declares and its own root's lock lacks. It must stay unresolved. That case found a defect (next row). |
| R5a: the scan's accounted paths without the manifests | `ScanResult::accounted_paths` is used only for an opened archive's directory (`scan_member`), which no test scanned. | New test `s1992_us2_a_project_manifest_in_an_archive_is_not_a_file` (a `.tar.gz` holding a `package.json`). |

**Defect found by the R3a case (fixed, R3c):**
- A member's declaration that its root's lock does not hold was named in C115 as unresolved.
- It was also kept in the member's `depends`, from the manifest, and the resolver's scan-wide name fallback drew it to the other project's lock entry.
- The member's unresolved names now leave its `depends` (`npm/mod.rs`, the m163 accumulator), which is what milestone 163 meant.
- Effect: none on the quality targets or ogmios (whole-document diffs against the previous head: 0 lines, apart from pnpm-vue-core's `link:` change).

**Round 2: R3a, R3c (new) and R5a all killed.**

**Total: 25 mutations, 25 killed.**
