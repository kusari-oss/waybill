# Mutations (T027, SC-006)

`mutate.py` makes each mutation as an exact-string edit. Every anchor occurs exactly once. The mutation runs against the targeted subset:
- the binary's and the library's unit tests;
- the format goldens;
- every suite that names a moved fact's key, fixture or reader.

A mutation that survives the subset is run once more against the whole workspace before it is called a survivor. Files are restored by copy and checked byte for byte.

Three runs: `mutate-run1.txt`, `mutate-run2.txt`, `mutate-run3.txt`.

**Scope (amended 2026-12-13, the maintainer's decision).** Only what this spec changes is mutated:
- the archive rules, the rebase and the keyed selection;
- the pass writes and reads;
- the audits' inputs;
- the rows of the four facts no committed document pinned at the base: C246, C119, C112, C136 (`paths.md`).

Every other moved fact's rows were pinned by the format and corpus goldens before the move, and the full suite was byte-identical after each move. Run 1 was stopped once its row removals began. It had removed C22's rows in three formats and C123's in two; all five were killed (102, 100, 100, 6 and 5 failing tests). They are not counted below.

## Results

**37 mutations: 34 killed, 3 survivors**, each explained below. The count excludes run 1's five row removals, which fall outside the amended scope. `w-advisory` survived run 1, got a test, and was killed in run 3. Counts are of failing tests in the subset (7,587 tests; 7,588 once the advisory test was added).

### Archive rules

| Id | Mutation | Verdict | Killed by |
|---|---|---|---|
| a-c22 | the os-release fields' `Drop` made `ParentOnly` | killed (2) | `s1723_archive_members_combine_as_today`; spec 1722's `s1722_archive_members_combine_by_their_rules` |
| a-c136 | the toolchains' union made `ParentOnly` | killed (2) | the archive case; `s1723_a_members_toolchains_are_moved_and_unioned` |
| a-c231 | the fetch coverage's sum keeps the parent's | killed (1) | the archive case |
| a-c246 | the build-tree coverage's sum made `ParentOnly` | **survived** | (below) |
| a-c237 | the find coverage's sum made `Drop` | killed (1) | the archive case (`summaries_not_merged` 8 → 7) |
| a-c123, a-c110, a-c117, a-c118, a-c112, a-c195, a-coord | each `ParentOnly` made a union | killed (1 each; C123 2) | the archive case; for C123, also `last_four_readers::a_helm_chart_inside_an_archive_is_unchanged` |

### Rebase and keyed rows

| Id | Mutation | Verdict | Killed by |
|---|---|---|---|
| rb | the toolchains' rebase dropped | killed (2) | the toolchain unit test; the archive case |
| rk | C119's keyed call given C118's key (CycloneDX) | killed (4) | `cdx_regression_golang`, the go-signals case, `warm_go_cache::t030_us3_go_binary_absent_degrades`, `last_four_readers::an_unreadable_chart_withdraws_an_inferred_root` |

### Pass writes and reads

| Id | Mutation | Verdict | Killed by |
|---|---|---|---|
| w-gomodwhy | `pass:go-mod-why`'s insert dropped | killed (7) | the golang format goldens (three formats), the go-signals and archive cases, `go_build_inclusion`, `last_four_readers` |
| w-c246 | the owner-edge pass's C246 edit dropped | killed (7) | six `cmake_build_tree` tests; the cmake-coverages case |
| w-c237 | the pairing pass's find-coverage edit dropped | killed (10) | `cmake_project_components`, `scan_cmake_tree_finds` |
| w-coord-lost | the coordinate removed and never put back | killed (2, run 3) | the maven-coordinate case; the archive case |
| w-coord | the suppression never removes the coordinate | **survived** | (below) |
| w-advisory | the advisory log's read of the fallback count dropped | survived run 1; killed (1) in run 3 | `s1723_the_fallback_advisory_reads_the_count_from_the_set` |
| w-rootsel | CycloneDX's builder does not read the coordinate | **survived** | (below) |

### The audits' inputs

| Id | Mutation | Verdict | Killed by |
|---|---|---|---|
| k1 | a declared key with no catalog row (C22's fact) | killed (1) | `s1723_every_declared_document_key_has_a_document_catalog_row` |
| k2 | a fact left off the declared list (Helm) | killed (1) | `s1723_every_document_fact_is_listed` |
| s1 | C22's catalog scope changed to `component` | killed (2) | `s1723_the_catalog_scope_equals_the_extractors`; the key audit (SC-005's second case) |
| s2 | C110's registry scope changed to `component` | killed (2) | the scope-equality test; `s1723_each_property_extractor_reads_its_key_at_its_scope` |

### Rows only this spec's tests pinned (run 2)

| Fact | CycloneDX | SPDX 2.3 | SPDX 3 |
|---|---|---|---|
| C112 (workspace mode) | killed (5: two metadata unit tests, two `go_workspace_edges` tests, the go-signals case) | killed (1: go-signals) | killed (1: go-signals) |
| C136 (toolchains) | killed (3: go-signals, archive, `goroot_skip`) | killed (2: go-signals, archive) | killed (2) |
| C246 (build-tree coverage) | killed (15 or more `cmake_build_tree` tests) | killed (15 or more) | killed (15 or more) |
| C119 (cache warming failed) | killed (2: go-signals, `warm_go_cache`) | killed (1: go-signals) | killed (1: go-signals) |

C246 turned out to be pinned at the base after all, by `cmake_build_tree`'s assertions rather than by a committed document.

## Survivors

- **a-c246: unexercised.** A member's scan re-reads the operator's `--cmake-build-tree` (#1979), so the archive case deliberately holds no build tree. With one, the sum adds the same build tree twice, and a test would pin that defect.
- **w-coord: equivalent wherever it can be built.** Suppression drops the coordinate when a Maven main module has the same PURL. A suppressed coordinate therefore always sits beside a main module.
  - With one main module, `select_root` takes the main module without reading the coordinate, so the documents are the same either way.
  - With two or more main modules, the coordinate matters only when no tiebreaker picks one. Then it changes C69's heuristic name.
  - This behaviour is milestone 127's, unchanged here. The new plumbing (remove, then put back) is `w-coord-lost`.
- **w-rootsel: equivalent on every committed tree.**
  - CycloneDX's builder passes the coordinate to the shared document graph. That graph gives `MavenCoord` and the placeholder the same reference (`target_ref_for`), and records C69 only when there are losers.
  - So the read changes a document only when there are two or more main modules and no tiebreaker, the same narrow case as `w-coord`.
  - While measuring this, the formats were found to disagree about a coordinate-rooted subject, with CycloneDX's dependency reference dangling: filed as #1980.
- **w-advisory: gets a test.** `s1723_the_fallback_advisory_reads_the_count_from_the_set` scans the go-signals tree with cache warming left at its default and expects the advisory once. The go-signals case is its control: with `--warm-go-cache=per-workspace`, no advisory.

## Run 3

After the advisory test was added:

| Id | Verdict | Killed by |
|---|---|---|
| w-coord-lost | killed (2) | `s1723_a_scan_target_jar_is_the_document_root`, `s1723_archive_members_combine_as_today` |
| w-advisory | killed (1) | `s1723_the_fallback_advisory_reads_the_count_from_the_set` |

Runs 2 and 3 each ended with a pass on the restored tree: 7,588 of 7,588. Run 1, stopped, has no final pass. The one file it was mutating (`v3_annotations.rs`) was restored from the run's backup by copy and checked equal to `HEAD` with `git diff --quiet`. Run 2's subset then passed on it.
