# Contract: the pre-join pass list and async passes

Internal interface (no operator surface changes). This contract holds for this spec and is what spec 1721 builds on.

## Async passes

```rust
pub(crate) type PassFuture<'a> = Pin<Box<dyn Future<Output = Result<(), PassError>> + 'a>>;

pub(crate) trait PassState {
    // existing items unchanged
    /// Spec 1720: whether this state's list may hold async passes; such a
    /// list runs through `run_passes_async`.
    const ASYNC: bool = false;
}

pub(crate) trait Pass<S: PassState>: Send + Sync {
    // existing items unchanged
    /// Spec 1720: an async pass awaits a service. It runs only through
    /// `run_passes_async`; `admit` refuses it in a state that is not `ASYNC`.
    fn is_async(&self) -> bool { false }
    /// The default runs `run` and returns a ready future of its result.
    fn run_async<'a>(&'a self, state: &'a mut S) -> PassFuture<'a> {
        Box::pin(std::future::ready(self.run(state)))
    }
}

pub(crate) async fn run_passes_async<S: PassState + 'static>(
    order: &[Step<S>],
    state: &mut S,
    failures: &mut Vec<CatalogFailure>,
) -> Result<(), PassError>;
```

**Guarantees:**
- **The same bookkeeping as `run_passes`.** Input records happen before each pass, the save before a `may_fail` pass, restore and C255 `pass-failed` on a recoverable error, and an immediate return on a fatal one. Both functions call the same helpers.
- **Futures are awaited in the caller's future,** in list order, one at a time. A pass's own concurrency (the enrichment `JoinSet`s) is inside it.
- **An async pass's `run`** returns `PassError::fatal("pass:<id> is async; it runs only through run_passes_async")`. `admit` refuses such a pass in a non-async state, so this is unreachable; a unit test pins both.
- **No `Send` bound** on the future (research R3).

## Fatal errors with a cause

```rust
impl PassError {
    /// Spec 1720: the scan ends with `error` exactly as it would have been
    /// returned without the pass: same top line, same `Caused by:` chain.
    pub(crate) fn fatal_from(error: anyhow::Error) -> Self;
    /// The original error when there is one; otherwise this error, which
    /// renders as its message alone (spec 1719's fatal errors, unchanged).
    pub(crate) fn into_anyhow(self) -> anyhow::Error;
}
```

**Display** is the message; for `fatal_from` that is the original's top line. **`PartialEq`** compares kind and message.

## The list

`cli::pre_join_passes::PRE_JOIN_PASSES` holds research R1's 24 passes, then `Point(ClosureJoin)`. `list()` returns it, plus test passes under `#[cfg(test)]` as the other places do.

| Pass | Can end the scan | Async |
|---|---|---|
| `mark-uncontained`, `root-heuristic-warning` | — | — |
| `deps-dev-licences`, `clearly-defined`, `deps-dev-graph` | — | yes |
| `enriched-dedup` | — | — |
| `deps-dev-licences-post-graph` | — | yes |
| `enriched-design-source-reconcile`, `early-tier-filter` | — | — |
| `pkg-alias` | yes (`fatal_from`) | — |
| `bind-to-source` | yes, with cause | — |
| `identifiers` | — | — |
| `user-metadata` | yes (three sites) | — |
| `supplement` | yes, with cause (load, merge) | — |
| `reader-root-anchors`, `layer-digest`, `workspace-member`, `project-discovery`, `conclude-licenses` | — | — |
| `nix-eval-config` | yes | — |
| `closure-compilers`, `stack-compiler`, `nixpkgs-haskell`, `nixpkgs-haskell-edges` | — | — |

**Network passes declare their switches** (FR-003a) as `switches: &'static [Switch]`, where `Switch { flag: &'static str, effect: SwitchEffect }` and `SwitchEffect::{Skips, StopsRequests}`. A unit test checks each flag against `sbom scan`'s long options.

| Pass | Skips it | Stops its requests |
|---|---|---|
| `deps-dev-licences` | `--no-deps-dev`, `--no-deps-dev-license`, `--enrich-sources` without `deps-dev` | `--offline` (serves its disk cache when enabled; otherwise returns at once) |
| `clearly-defined` | ClearlyDefined is off unless `--clearly-defined`, or `--enrich-sources` with `clearly-defined`, turns it on; `--no-clearly-defined` | `--offline` (returns at once; its source is still built when enabled) |
| `deps-dev-graph` | `--no-deps-dev`, `--no-deps-dev-graph`, `--enrich-sources` without `deps-dev-graph` | `--offline` (returns at once) |
| `deps-dev-licences-post-graph` | as `deps-dev-licences`; it also runs only when `deps-dev-graph` added components | `--offline` |

`--clearly-defined` is the one switch that enables rather than skips; it is declared `Skips` with that meaning written in the pass's comment ("absent: skipped").

## `execute` after the change

1. `scan_fs::scan`, and the result's destructure.
2. Configuration and summaries (research R2), the `--exclude-path` guard, the closure read's destructure.
3. Build `PreJoinState`. Then:
   - `admit(&pre_join_passes::list())`, expecting the built-in list to be admitted;
   - `run_passes_async(..).await.map_err(PassError::into_anyhow)?`.
4. Take the state apart:
   - the values above;
   - the guards, bound to locals held to the end;
   - `non_closure_compilers`;
   - `cataloger_failures = failures` extended by the recorded list (empty here).
5. The closure join, inline and unchanged (spec 1721).
6. Part 3a: `CommandState`, `admit`, `run_passes`, and the summaries, unchanged.

`execute` names none of the 24 passes' helpers. `tests/cataloger_reachability.rs` checks this against the base commit's call lines.
