# Contract: the closure join as passes

Internal interface; no operator surface changes.

## The list (`cli::pre_join_passes::PRE_JOIN_PASSES`)

Spec 1720's 24 passes, then:

| Pass | Runs | Network | Switches (all stop requests; none skips the pass) |
|---|---|---|---|
| `closure-merge` | sync | — | — |
| `closure-identity` | sync, blocking | Hackage | `--offline`, `--no-hackage-lookup` |
| `closure-twin-merge` | sync | — | — |
| `closure-ecosystem-identity` | async | deps.dev confirm | `--offline`, `--no-deps-dev`, `--no-deps-dev-license`, `--enrich-sources` |
| `closure-contents` | async | deps.dev confirm | as above |
| `closure-backport-identities` | sync | — | — |
| `closure-graph-edges` | sync | — | — |
| `closure-root-heuristic-warning` | sync, log only | — | — |

Then `Point(ClosureJoin)`, where part 3a's list starts.

**Guarantees:**
- **No join pass can end the scan.** None is `may_fail`, and none has a fatal path.
- **A join pass returns at once unless the closure resolved.** `closure-merge` alone also logs a degraded closure's WARN.
- **Moved log lines keep `target: "waybill::cli::scan_cmd"`.**

## The input

- `pass:closure-compilers` declares `inputs() = [nix_closure]`. `PreJoinState::INPUTS = [nix_closure]`, and `status()` returns the closure read's status carried out of the scan.
- On `Deselected`, C255 gains `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}`; on `Lost`, the same with `input-unavailable`. Otherwise nothing.

## `execute` after the change

1. `scan_fs::scan` and the result's destructure, now including `nix_closure_status`.
2. Configuration and summaries (spec 1720 R2).
3. `PreJoinState`, `admit`, and `run_passes_async(..).await.map_err(PassError::into_anyhow)?`.
4. Take back the values (research R3), then derive the boot-library set.
5. Part 3a: `CommandState`, `admit`, `run_passes`, summaries.

`execute` names no join step.
