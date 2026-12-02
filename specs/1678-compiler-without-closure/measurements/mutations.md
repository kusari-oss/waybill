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

## User Story 3 (Stack), 2026-12-01

Same discipline as above. 43 `s1678_*` tests per run.

| ID | Mutation | Failed (all others passed) |
|---|---|---|
| S1 | `resolve`: the `compiler:` key ignored | `s1678_stack_compiler_key_wins`, `s1678_stack_order`, `s1678_two_locks_two_compilers` |
| S2 | `resolve`: a compiler-only snapshot ignored | `s1678_stack_compiler_only_resolver`, `s1678_stack_order` |
| S3 | `resolve`: a custom snapshot file's `compiler:` ignored | `s1678_stack_order` |
| S4 | `resolve`: the locked remote snapshot ignored | `s1678_stack_snapshot_versions_boot_libraries`, `s1678_stack_offline_empty_cache_gives_reason`, `s1678_stack_mismatched_cache_entry_is_not_trusted`, `s1678_stack_and_eval_disagree`, `s1678_stack_order` |
| S5 | `matches`: the sha256 comparison always true | `s1678_snapshot_wrong_digest_or_length_is_refused_and_not_cached` |
| S6 | `read_capped`: the cap never enforced | `s1678_snapshot_body_over_the_cap_is_aborted`, `s1678_snapshot_wrong_digest_or_length_is_refused_and_not_cached` |
| S7 | reader: the lock-governed C151 branch never taken | `s1678_reason_lock_governed_says_snapshot`, `s1678_stack_snapshot_versions_boot_libraries`, `s1678_stack_offline_empty_cache_gives_reason` |
| S8 | `scan_cmd`: the Stack pass runs under the closure | `s1678_closure_wins_over_stack` |

S5 is caught only by the unit test. In the integration test, the tampered cache entry differs in length from the locked body, so the size check (still intact under S5) rejects it. That is a real second defence, not a gap in the test.

## Invariant I9 (found by the first corpus dispatch, run 46786384112)

The first regeneration failed I9 (`compiler-supplied-non-runtime`) on all four Stack-locked goldens:
- `hpack-lootbox`: `exceptions@0.10.4`;
- `hpack-hs-opentelemetry`: `deepseq@1.5.0.0` and one other;
- and the two `-no-generated-cabal` variants of each.

A boot library the Stack pass versioned (C218) still carried the reader's test-suite scope. On the Nix path, `enrich` hands its boot set to milestone 1276's exemption; the Stack pass handed nothing. Fixed by `StackApplied::boot_names`, which joins the exemption set in `scan_cmd`.

| ID | Mutation | Failed |
|---|---|---|
| S9 | `scan_cmd`: the Stack pass's boot names do not join the exemption set | `s1678_stack_boot_library_keeps_runtime_scope` |
