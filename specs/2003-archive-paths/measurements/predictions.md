# Predictions (T005), written before the full suite ran on the branch

(The `declared_document_rows` module was run once while writing its new test, which showed the `archive-members` baseline moving; that is the C237 row below.)

| Fix | Census | Predicted |
|---|---|---|
| #1856: `waybill:bbappend-applied` scan-root-relative | 3 committed documents: `five_readers/yocto.{cdx,spdx,spdx3}.json`, value `["<root>/meta-waybill-fixture/…bbappend"]` (root masked) | each loses the `<root>/` prefix; regenerated with the five-readers variable |
| #1977: the workspace member under a linked root | tests that canonicalize their root before scanning hide it (`declared_document_rows` says so); on macOS a temp root is a link | no committed document changes. Where a baseline was saved from a canonical root, it is unchanged |
| #1881: patterns reach members | no committed scan passes `--exclude-path` with an archive member (by `git grep`) | no change |
| #1880: members' file-tier skips counted | 31 committed documents hold archive members (`!/`) | the file-inventory rows (C93–C95, C168) move only where a member's walk skipped something; possible in `file_tier_archive_catalogers`, `five_readers`, `bsi_sha512_deployable_hash` |
| #1979: C237 sums; a member reads no build tree | `declared_document_rows/archive-members` (parent and member each read a search) | its C237 counts add (`read`, `components`) and `summaries_not_merged` goes 8 → 7. `MEMBER_PARENT_ONLY` set to 7 in the same change |

Corpus: no golden holds an archive member (`!/`), no corpus target is Yocto, and every target scans from the harness's canonical cache. Predicted unchanged. Quality: the targets have no Yocto layer, and archives only inside `node_modules`/packages, if any; predicted unchanged.

## Outcome (full suite, T008)

The first full run had 4 failures, each a test that pinned the old behaviour:
- `declared_document_rows::s1723_archive_members_combine_as_today`: its baselines, predicted. C237 `read` and `components` 1 → 2; `summaries_not_merged` 8 → 7.
- `file_tier_archive_catalogers::an_archive_members_scan_has_no_exclusions`: pinned #1881. It's inverted as `an_archive_members_scan_applies_exclusion_patterns`, with a literal control.
- `five_readers::a_yocto_layer_is_unchanged`: its three baselines lose `<root>/`, predicted.
- `searches::s1723_the_find_coverage_sum_matches_sum_counts_over_the_wire`: pinned the no-op sum. It's replaced by `s2003_the_find_coverage_sum_adds`.

Not predicted by name: the `archive-members` baselines also gain C168 `file-inventory-skipped-build-dirs: 1`. The member holds the scan-target JAR under `target/`, which its walk skips. I predicted that #1880 could move C168 in documents with archive members, but named other modules, not this one.

Second run, after the regenerated baselines: `11671 tests run: 11671 passed (1 slow), 63 skipped`.
