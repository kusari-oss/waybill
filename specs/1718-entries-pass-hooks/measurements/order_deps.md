# Spec 1718 T016: the two entry-order dependencies (FR-008)

**Run by:** `measurements/mutate.py o1 o2a o2b`, against the targeted subset (`SUBSET`, 29.5 s per run against about 190 s for the whole workspace, measured). A mutation surviving the subset would have been rerun on the whole workspace; none did. (The task named `order_deps.py`; the three cases live in `mutate.py` because `python3 -I` cannot import one script from another.)

| ID | Change | Result | Caught by |
|---|---|---|---|
| o1 | the installed-library records **appended** after the binary entries, not spliced ahead | **a dependency** | `merged_binary_evidence` b1, b2, c1, f2 (spec 1646): an identical embedded-version match no longer merges into the record and keeps its tier |
| o2a | the archives' own entries joined right after `binary-join`, with the binary entries | **a dependency** | `joined_entry_passes::s1718_archive_tree_variants`. Reproduced once and diffed: resolution's binary slice then holds the archive's file component, so C225's `embedded-paths.read` counts it (5 against 4), in 9 of the archive tree's files |
| o2b | the archives' own entries joined just before `contain-listed` | **no document change** | only the order-pinning unit test |

**Predictions:**
- o1, a dependency: **held**, though caught by spec 1646's tests, not spec 1531's.
- o2a and o2b, no committed tree shows either: **failed for o2a.** This spec's archive tree shows it, so R8's extra tree was not needed. Held for o2b.

**So "archives last" is pinned by a document test at the position that matters:** before resolution, where the binary entries are read. Between resolution and the end it changes no committed document, and the order test keeps it last.
