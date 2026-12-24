# Mutations (T018)

`python3 -I run.py OUT_DIR` on the PR head `4dbe311`, macOS arm64, 2026-12-23. One mutation per decision point (`mutations.py`), each reverted by copying the saved file back.

**9 of 9 killed** (`results.tsv`, whose last line is R3's rerun):

| Id | Decision | Killed by |
|---|---|---|
| T1 | an unresolved identity is design tier | `pip_truth_ii an_unnamed_vcs_requirement_is_design_tier`, `truthful_identities us1` |
| E1 | editable lines are read | two `pip_truth_ii` tests |
| E2 | only a local path target is read | `pip_truth_ii editable_lines_inside_the_root_read_as_paths` |
| E3 | `--editable=` is recognised | the same |
| R1 | the reconciler emits ranges | two reconciler unit tests and `pip_truth_ii` |
| R2 | a hit without a manifest keeps its ranges | `reconciler::s1999_…`, `pip_truth_ii a_reconciled_range_is_kept` |
| R3 | hits are sorted (milestone 199 FR-003) | **survived at first**: no test fed hits out of order, so the sort was unpinned before this spec too. `reconciler::s1999_…` now asserts it, and the rerun killed R3 |
| C1 | the paired search's range is added | `pip_truth_ii a_paired_search_gives_the_fetch_its_range` |
| C2 | the paired search's range is carried | the same |
