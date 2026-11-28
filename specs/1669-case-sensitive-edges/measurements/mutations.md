# Mutations (T012)

`python3 -I -B specs/1669-case-sensitive-edges/measurements/mutate.py` from the repo root. The test filter is
`binary(case_sensitive_edges) | test(spec1669)`, which selects 11 tests. Each mutation is reverted with
`copyfile` plus `utime`, and the revert is checked with `cmp`.

| mutation | exit | summary | killed by |
|---|---|---|---|
| control | 0 | 11 run: 11 passed | - |
| M1 hackage is Fold | 100 | 7 passed, 4 failed | cabal_case_pair_both_edges, hpack_case_pair_matches_cabal, spec1669_case_rule_per_ecosystem, spec1669_exact_keeps_case_fold_unchanged |
| M2 cargo (decided Fold) is Exact | 100 | 9 passed, 2 failed | spec1669_case_rule_per_ecosystem, spec1669_exact_keeps_case_fold_unchanged |
| M3 no folded fallback | 100 | 9 passed, 2 failed | fold_only_still_resolves, scoped_beats_flat_across_case |
| M4 flat exact before scoped folded | 100 | 10 passed, 1 failed | scoped_beats_flat_across_case |

M2 is killed only by the unit tests. `fold_ecosystem_still_matches_across_case` still passes under M2,
because the folded fallback resolves the cargo pair either way. That is FR-006 working as intended.
