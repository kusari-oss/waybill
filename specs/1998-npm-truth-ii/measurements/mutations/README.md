# Mutations (T018)

`python3 -I run.py OUT_DIR` on the PR head `1b57820`, macOS arm64, 2026-12-23. One mutation per decision point (`mutations.py`), each reverted by copying the saved file back; the tree was clean afterwards.

**10 of 10 killed** (`results.tsv`):

| Id | Decision | Killed by |
|---|---|---|
| K1 | `lockfile-not-read` is a known gap | `npm_truth_ii a_passed_over_lockfile_is_recorded` (C104 reason) |
| K2 | the wire string | the C255 doc gate, and two `npm_truth_ii` tests |
| F1 | each passed-over lockfile is recorded | two `npm_truth_ii` tests |
| P1 | the lockfile read is not recorded | 18 tests, `cataloger_errors` among them |
| P2 | a v1 lockfile is unsupported, not passed over | `npm_truth_ii each_lockfile_not_read_is_recorded_once`, two `post_move_reader_fixes` tests |
| P3 | nothing is recorded with no lockfile read | the three tests that caught this defect at implement time (`after.md`) |
| P4 | `package-lock.json` is marked read | two `npm_truth_ii` tests |
| R1 | the reason follows `ProjectRole` | `npm_truth_ii a_standalone_projects_reason_says_so`, the regenerated goldens |
| R2 | the reason follows `member` | the unit test `m236_…` and the same |
| V1 | an exact alias's version | the unit test `s1998_an_exact_alias_is_versioned`, `npm_truth_ii an_exact_alias_is_versioned` |
