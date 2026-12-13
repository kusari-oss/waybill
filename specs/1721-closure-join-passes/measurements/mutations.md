# Mutations (T018, SC-005)

`mutate.py` is spec 1720's script, adapted. Each mutation is an exact-string edit and runs against the targeted subset: the binary's unit tests, the format goldens, and the suites `sites/pass-*.txt` lists (61 test binaries, 7,047 tests). The files are restored by copy and checked byte for byte. Output: `mutate-run1.txt`.

**21 of 21 killed.** The restored tree passes the subset (7,047 of 7,047).

| Id | Mutation | Killed by |
|---|---|---|
| d1 | the closure input not declared | `s1721_no_pass_may_fail_and_one_declares_the_closure`, the status test, the `closure-deselected` baseline |
| s1 | `execute` does not carry the status into the state | the `closure-deselected` baseline |
| s2 | the scan does not take the status from the scan-wide outputs | the `closure-deselected` baseline |
| s3 | `finalize_unwalked` does not set a deselected cataloger's status | the dispatcher test, the `closure-deselected` baseline |
| r1 | `closure-identity` reported async | `s1721_the_async_passes_are_the_six_that_await` |
| r2 | `closure-contents` reported not async | the same |
| o1 | `closure-twin-merge` listed before `closure-identity` | the order test, `the_nix_passes_and_joins_keep_their_order`, the Hackage baselines |
| o2 | `closure-merge` listed before `nixpkgs-haskell` | refused by `admit` (every scan panics: 695 failures), the order-table test |
| a1 | `closure-merge`'s anchor removed | `s1721_a_join_pass_listed_before_its_predecessor` only |
| c1 | `closure-ecosystem-identity` asks offline | `s1721_the_join_confirmation_passes_ask_only_when_enabled_and_online` only |
| c2 | `closure-contents` asks offline | the same |
| h1 | `--no-hackage-lookup` ignored | `closure_haskell_overlay::m1046_us2_the_opt_out_asks_nothing`, the opted-out Hackage baseline |
| t1 | `execute` does not take the scan-target kind back | 10 closure-subject tests (`closure_subject`, `closure_vex_subject`, …) |
| n-closure-merge | no-op | 271 tests |
| n-closure-identity | no-op | 48 |
| n-closure-twin-merge | no-op | 8 (`closure_haskell_overlay`, the Hackage baselines) |
| n-closure-ecosystem-identity | no-op | 16 |
| n-closure-contents | no-op | 30 |
| n-closure-backport-identities | no-op | 1 (`nix_closure_backport_vex::a_patched_member_merged_into_a_manifest_component_is_qualified`) |
| n-closure-graph-edges | no-op | 20 |
| n-closure-root-heuristic-warning | no-op | `s1721_the_deferred_root_warning_fires_once` only |

**Three kills come only from checks this spec added:**
- **The deferred warning's no-op** is killed only by the new binary-level case. Before it, no committed test exercised pass 32 where it fires (`steps.md`).
- **c1 and c2** are killed only by the `disabled` record check. Offline, the source would ask nothing anyway, so a request count alone cannot tell a source passed offline from no source.

**Mutations left out, because they cannot compile:** most take-backs (`closure_contents`, `closure_ecosystem_identity`, `closure_package_set_available` no longer exist in `execute` before the list). So do the runner swaps in the plan's form (a synchronous body in `Runner::Async`, or the reverse). r1 and r2 misreport `is_async` instead. The scan-target kind is the one take-back with an earlier binding to fall back on: t1.
