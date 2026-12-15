# Spec 1960 T017: mutations of the new logic (SC-005)

Runner: `mutate.py`, spec 1959's runner with this spec's subset, selected at build time:

```
--lib --bins --test imported_graph --test plugin_runs --test imported_documents --test example_plugin
--test plugin_docs_warning --test cataloger_documents --test cdx_regression --test spdx_regression
--test spdx3_regression --test mapping_doc_bidirectional --test sbom_format_mapping_coverage
```

A mutation the subset does not kill is re-run against the whole workspace. Each file is restored by copy and checked with `filecmp`; the restored tree passed after every run.

**Result: 50 of 50 killed.**

| Run | Mutations | Killed | Notes |
|---|---|---|---|
| 1 (`mutate-run1.txt`) | 50 | 45 | Five survived the whole workspace; j9 "killed" only because it did not compile. |
| 2 (`mutate-run2.txt`) | the six | 5 | Tests added for v10, v11, o1, o2 and c4; j9 still did not compile. |
| 3 (`mutate-run3.txt`) | j9 | 1 | Rewritten so it compiles; 12 tests fail. |

## The survivors of run 1, and why they survived

| Id | Mutation | Why no test saw it | Now killed by |
|---|---|---|---|
| o1 | imports listed after the built-ins | `inputs::admit` then refuses every reader of claims, which hides the claimed files just as a working claim would | the claims tests also assert no `waybill:cataloger-failures` (every reader ran) |
| o2 | imported entries not last | every built-in cataloger but TheRock is a pinned reader whose entries are spliced in before the unpinned remainder, so only a tie against TheRock (or a future unpinned cataloger) can show it; the tie test's cargo crate wins either way | `dispatch::tests::s1960_entries_last_runs_first_but_lands_last` |
| v10 | shipped-file seeds follow `provides` | no tree has a runtime file component that provides a package | `scope_propagation::tests::s1960_shipped_files_do_not_follow_provides` |
| v11 | test-scope naming holds through `provides` | no tree has an imported runtime provider of a test payload | `naming::tests::s1960_provides_is_not_a_runtime_dependency` |
| c4 | a claim without its canonical form | on Unix the claim's inode matches the same file, so the canonical path is a second layer | a claim through a symlinked directory, unit test |

## Killed in run 1, by group

- **The import checks:** k1–k9 (`claims.os`, claim paths, fact keys (`waybill:`, another prefix, repeated, empty), relationship ends and type, the `provides` mapping).
- **Joining:** j1–j8 (the end check, C328, C327, duplicates, which catalogers are recorded, joining at all, inserting the record, provenance) and e1–e3 (C327/C328 in each format).
- **`provides`:** v1–v9 (each format's form and comment, graph completeness, scope propagation, `--split`, `is_dependency`).
- **Claims:** c1–c3 and c5–c10 (the kind, the imported set, inodes, each reader's skip, the WARN, the cataloger's claims).
- **Facts:** f1–f6 (prefixing, each format, the dump, the order).
