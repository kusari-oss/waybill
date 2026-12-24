# Mutations (T018)

`python3 -I run.py OUT_DIR` on `2e37cb1`, macOS arm64, 2026-12-24. One mutation per decision point, each reverted by copying the saved file back. **6 of 6 killed** (`results.tsv`; its last line is L2's rerun):

| Id | Decision | Killed by |
|---|---|---|
| G1 | the seed is re-found after the file-tier filter | `graph_completeness::s2000_…` |
| L1 | the LCP rule reads derived directories | `root_and_subject::the_prefix_rule_reads_a_pip_projects_own_directory` |
| L2 | only a candidate with exactly one directory uses it | **survived at first**: nothing held "exactly one". `root_selector::s2000_own_workspace_dir_needs_exactly_one` now does, and killed it |
| S1 | marked main modules are not candidates | `root_and_subject::a_submodules_project_is_never_the_subject` |
| S2 | only main modules are marked | the same |
| S3 | the pass runs | the pass registry test and the same |
