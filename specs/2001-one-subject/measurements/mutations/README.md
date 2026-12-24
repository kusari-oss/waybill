# Mutations (T018)

`python3 -I run.py OUT_DIR` on `693a7ed`, macOS arm64, 2026-12-24. One mutation per decision point, each reverted by copying the saved file back. **7 of 7 killed** (`results.tsv`):

| Id | Decision | Killed by |
|---|---|---|
| P1 | SPDX 2.3 takes no target-named subject | `spdx::document::s2001_…`, `one_subject::a_component_named_after_the_target_is_not_the_subject` |
| P2 | SPDX 3 takes no target-named subject | `one_subject::a_component_named_after_the_target_is_not_the_subject` |
| W1 | the `--path` placeholder warning is deferred | `one_subject::a_clean_checkout_is_named_at_its_commit_without_warnings` |
| W2 | a repository subject logs no heuristic warning | the same |
| W3 | the deferred warning pass runs | the pass registry; `one_subject::a_placeholder_outside_a_checkout_still_warns` |
| N1 | the checkout's commit names the document | `one_subject::a_clean_checkout_…` |
| I1 | an untagged image's reference names it | `scan_cmd::s2001_an_untagged_image_is_named_by_its_reference` |
