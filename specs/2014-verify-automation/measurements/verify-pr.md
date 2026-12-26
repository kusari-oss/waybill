# `make verify-pr PR=2198`, runs on this PR

1. **On `c9fd39d9f`:** the review step said `PASS` over `2 finding(s)`, and the corpus dispatch failed with no reason given. The cause was GitHub's per-user rate limit (HTTP 403), which the script had discarded. Both were fixed: a finding now stops the run, and the dispatch's own error is kept.
2. **On `22600f0f5`:** `review FAIL 3 finding(s)`, and the run stopped there, as D2 says. The three findings:
   - this tooling needed a spec (this directory);
   - the two dispatches used `--ref`, which `refreshing-corpus-goldens.md` rules out (D4).

   Both are answered in the next commit.
3. **On `b54b761ac`:** `review FAIL 1 finding(s)`. The near-tests step said `PASS` when its filter matched no test (`0 tests run`), an absence for a signal. It now requires the Summary to name a passed test, and a filter that matched none is `EMPTY`.
4. **On `43a4593f2`, started straight after the push:** `head FAIL`, because GitHub still reported the PR's previous head. The head check now waits up to two minutes for GitHub to report the pushed commit.
5. **On `d3a344215`:** every step passed (`verify-pr-final.txt`):
   - the review found 0 findings;
   - corpus regeneration run 51989581901: `corpus-regen-matches: OK`, with no golden changed;
   - quality run 51989585339: no violations, and its `scanned commit:` is the head;
   - the PR's checks: 30 passed, 2 skipped.

   The runs were dispatched with `-f branch=` only, and each was matched to the head by the commit it scanned (D4).
