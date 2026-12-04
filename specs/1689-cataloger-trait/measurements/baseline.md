# Baseline and results (spec 1689, FR-002)

**Base commit:** `main` `5afd75d26661fc630a862bdfeb2ae3a1507901ee` (v0.20.0). **Date:** 2026-12-04. **Machine:** one macOS arm64 development machine, same session for before and after.

## `read_all` callers at the base commit

`grep -rn 'read_all(' waybill-cli/src waybill-cli/tests`: 2 production (`scan_fs/mod.rs`, `report/mod.rs`) and 4 test calls in `scan_fs/package_db/mod.rs`. All six now build a `CatalogContext`.

## Format goldens (SC-001)

- **After the migration:** `./scripts/regen-goldens.sh`, then `git status --short waybill-cli/tests/fixtures` listed only the new `cataloger_malformed/` directory. No golden changed.
- **In the gate:** the golden regression tests compare against the committed files and passed (below).

## Malformed manifests (US1 scenario 3)

`waybill-cli/tests/cataloger_byte_identity.rs` writes a tree of unreadable manifests for five slice readers (gem, composer, dart, nuget, elixir) and scans it. Its expected output, `waybill-cli/tests/fixtures/cataloger_malformed/{doc.cdx.json,warnings.txt}`, was written by that test **at the base commit, before any production change** (`WAYBILL_UPDATE_CATALOGER_BASELINE=1`): the masked CycloneDX document without `metadata.tools`, and the sorted `WARN` lines with the root path replaced. The saved warnings include the composer, dart and elixir readers' own. After the migration the test passes against those files unchanged.

The same file's `three_scans_of_one_tree_are_identical` (SC-007) has a control: the document must hold `pkg:gem`, `pkg:composer`, `pkg:pub`, `pkg:nuget` and `pkg:hex` components, so the five readers demonstrably ran.

## Gate

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`, default features: `GATE_RESULT=pass`, `Summary [ 153.756s] 9874 tests run: 9874 passed (1 slow), 56 skipped`. (v0.20.0's gate ran 9,850; this feature adds 24.)

The first gate run failed at clippy, before any test ran: a doc comment split by the new function, and a needless lifetime in a test helper. Both were fixed and the gate re-run from the start.

## Corpus goldens (SC-002)

`public-corpus.yml` run 47383064897, `regen_goldens=true`, on this branch: `scanned commit: 8fb3f41d0105f2bd8b723e6aa4749600ce0f5fc0` (the commit holding every code change of this feature), `test result: ok. 38 passed; 0 failed`. The 87 regenerated files were downloaded and compared with `cmp`: **files 87, differing 0, missing 0.**

The commit after it adds only this section, the bench files and task ticks under `specs/`.

## Bench (SC-008)

`cargo run -p xtask -- bench`, median of 5 per row, at the base commit (`bench-base.json`) and at `8fb3f41d` (`bench-head.json`), release builds, same machine and session. 57 rows each; 53 succeed in both and are compared. The other 4 are the harness's fingerprint-corpus mode, which fails at the base commit too for a reason unrelated to this feature (#1838).

- **Output:** component count and output bytes are equal in all 53 rows.
- **Time:** the median of the 53 head/base ratios is **0.991**. 51 rows are within the harness's 25% budget.
- **Two rows are outside it in that run:** `vcpkg-project-medium` in the two triple-format modes, 55 ms → 108 ms. One row moved as far the other way: `gem-bundler-small` triple-format, 107 ms → 55 ms.

**Those three are not an effect of the change.** Their samples are bimodal, at about 55 ms and about 105 ms, in both builds: the base run's gem samples were `[106, 107, 110, 103, 110]` and the head run's `[55, 52, 106, 55, 55]`. Repeating the two fixtures three times with the head build gave medians of 101, 55 and 55 ms for `vcpkg-project-medium` triple-format and 108, 107 and 107 ms for `gem-bundler-small` triple-format, with both values appearing inside single runs (for example `[55, 101, 105, 53, 107]`). A row's median lands on whichever mode three of five samples hit. So SC-008 as written ("each fixture within the budget") is not met by the single before/after pair, and the repeated runs show why that pair cannot decide it for these rows. The cause of the two modes was not investigated; they are about 50 ms apart at both commits.

A scan of these fixtures takes 50 to 110 ms in total, so one dynamic dispatch per cataloger per scan is far below what this harness can resolve.
