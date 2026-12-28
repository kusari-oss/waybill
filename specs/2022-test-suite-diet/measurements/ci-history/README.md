# Which tests have failed in CI

Every `ci.yml` run of kusari-oss/waybill from 2026-04-28 to 2026-12-28
(2,965 runs; 253 failed; 70 re-run), read from GitHub Actions on
2026-12-28. Logs older than 2026-09-29 have expired (HTTP 410), so test-level
attribution covers 165 failed attempts, about 90 days.

- `fetch.py` lists runs and attempts and downloads failed jobs' logs (not
  committed: 363 MB); `parse.py` extracts failing test ids from both output
  formats (libtest `test x ... FAILED` / `failures:` before spec 1658, nextest
  `FAIL [` lines after); `classify.py` sorts each failed attempt; `xcheck*.py`
  check the parse against each log's own counts.
- `test-failures.tsv`: per failing test id, runs failed, distinct SHAs and
  branches, main vs PR, first and last date. `runs.tsv.gz`: per failed attempt,
  its category and failing tests. `attempts.tsv`, `failed-jobs.tsv.gz`,
  `parsed.tsv`: the intermediate tables.

## Result

- 172 failed attempts with logs: 66 test failures (all attributed to test
  ids), 59 eBPF container harness (#1322), 19 runner setup, 9 clippy, 7 build,
  5 lint, 7 other.
- Parse checked by eye on 146344925202 (nextest, 9 failures) and 126831438778
  (cargo test, 7); every log's extracted count matches its own Summary or
  `test result` line.
- 88 distinct test ids failed: 21 of the 531 integration test files, plus 21
  unit-test modules; 13 of the 21 files failed in one run only.
- `scan_determinism` (added 2026-11-17): no failure in the 654 runs since,
  593 green and 61 failed with logs. Its d1 to d7 cases appear as passed in
  32 of those failed runs' logs (counted again, both test-id forms, before
  and after #2167), so they ran. #1600, the bug it guards, was found by a
  fixture scan, not by CI.
- What this cannot show: the local gate runs before a PR opens, and nothing
  recorded what it caught until spec 2022's ledger
  (`scripts/verify/record-failures.py`). "Never failed in CI" is not "never
  caught anything".
