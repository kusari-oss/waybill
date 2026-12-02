# Mutation runs (T023, T038)

Each mutation is one exact-string replacement, applied to a `cp` backup and restored with plain `cp` plus `touch` (never `cp -p`, `touch -r` or `git checkout`). The binary is rebuilt afterwards. After every run, `cmp` confirmed the file was byte-identical to its backup. Each run ran every `s1678_*` test (24 at the time of the US2 runs): `cargo nextest run -p waybill --no-fail-fast -E 'test(/s1678_/)'`.

## User Story 2 (evaluation), 2026-12-01

| ID | Mutation | Failed (all others passed) |
|---|---|---|
| Ma | `enrich`: the evaluation's compiler is never used (`None => None`) | `s1678_eval_versions_boot_libraries`, `s1678_eval_drops_other_series_boot_names`, `s1678_eval_named_set_is_used`, `s1678_eval_win32_only_on_windows` |
| Mb | `PackageSetRef::query`: a named set is queried as `haskellPackages` | `s1678_eval_named_set_is_used` |
| Mc | `apply_compiler_version`: the off-closure `source` tier dropped | `s1678_off_closure_compiler_version_is_source`, `s1678_eval_versions_boot_libraries`, `s1678_eval_named_set_is_used`, `s1678_eval_win32_only_on_windows` |
| Md | Two edits: `enrich` reports an evaluation outcome under the closure, and `scan_cmd` renders C219 from it whenever one exists | `s1678_closure_wins_over_eval` |

The first form of Md (`Some(cc) if false`) did not compile (non-exhaustive match), so it tested nothing; it was replaced by the two-edit form above.
