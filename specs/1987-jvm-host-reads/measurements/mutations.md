# Mutations (T029), 2026-12-21

The runner is spec 1986's (`mutations/run.py`): it reverts with `cp`, never `git checkout`. It used plan.md's decision points (`mutations/mutations.py`), against this spec's suites and the baseline suites it regenerated.

- **Positive control:** the unmutated filter, 400 tests run, 400 passed.
- **Result:** 20 mutations. 19 were killed on the first run. **C02** ("C146 needs a tier or a fallback") survived: no test covered a Gradle project that no tier contributed to and no fallback fired for.
- **Survivor test:** `gradle_ladder.rs::c146_is_emitted_for_a_gradle_project_no_tier_contributed_to`, on `timeout_wrapper` and `mixed_tier/wrapper_project`, the census trees that showed the regression. Re-run, C02 is killed (401 tests, 1 failed: that test).

| ID | Verdict | Mutation | Failed |
|---|---|---|---|
| A01 | KILLED | a cached declaration gains no edges | 395 passed, 5 failed, 6170 skipped |
| A02 | KILLED | the project component is dropped under the cache tier | 399 passed, 1 failed, 6170 skipped |
| A03 | KILLED | a cached declaration is promoted to source tier | 398 passed, 2 failed, 6170 skipped |
| A04 | KILLED | the project depends on what the cache added | 399 passed, 1 failed, 6170 skipped |
| C01 | KILLED | no flag records the cache as a missing tool | 393 passed, 7 failed, 6170 skipped |
| C02 | KILLED | C146 needs a tier or a fallback | 400 passed, 1 failed, 6170 skipped |
| G01 | KILLED | the cache is read without the flag | 391 passed, 9 failed, 6170 skipped |
| G02 | KILLED | the test override opens the gate | 398 passed, 2 failed, 6170 skipped |
| L01 | KILLED | a list with a dropped target counts as read | 399 passed, 1 failed, 6170 skipped |
| L02 | KILLED | a declared dependency with no POM read counts as read | 398 passed, 2 failed, 6170 skipped |
| M01 | KILLED | a declared dependency takes edges only from an emitted coordinate | 399 passed, 1 failed, 6170 skipped |
| M02 | KILLED | a host coordinate is emitted in artifact scope | 398 passed, 2 failed, 6170 skipped |
| M03 | KILLED | a host coordinate is not emitted in manifest scope | 398 passed, 2 failed, 6170 skipped |
| M04 | KILLED | an emitted host coordinate carries no record | 398 passed, 2 failed, 6170 skipped |
| M05 | KILLED | a declarer's host list carries no record | 398 passed, 2 failed, 6170 skipped |
| M06 | KILLED | a host POM is indexed as the tree's | 397 passed, 3 failed, 6170 skipped |
| R01 | KILLED | the record's from is absolute | 398 passed, 2 failed, 6170 skipped |
| R02 | KILLED | a cache-added coordinate carries no record | 397 passed, 3 failed, 6170 skipped |
| R03 | KILLED | a cache-added coordinate is not transitive | 398 passed, 2 failed, 6170 skipped |
| R04 | KILLED | the C345 rank puts dependencies first | 399 passed, 1 failed, 6170 skipped |
