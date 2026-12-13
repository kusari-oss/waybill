# Research: Cataloger pass hooks, part 3b-2

Read at `7aa8cc3`. Line numbers are in `waybill-cli/src/cli/scan_cmd.rs` unless another file is named.

## R1. The join as passes

Appended to spec 1720's list after `nixpkgs-haskell-edges` (clarification 1), in base order. Each pass returns at once unless the closure resolved (`Some(Ok(classified))`); the first also handles `Some(Err(_))`.

| # | Pass | Lines | Kind | Reads | Writes |
|---|---|---|---|---|---|
| 25 | `closure-merge` | 4491–4528 | sync | NixClosure, Components, ScanTarget | Components, ScanTarget, AppendedIdentities |
| 26 | `closure-identity` | 4541–4612 | sync, blocking network (Hackage) | NixClosure, Components, Relationships, Root, ClosureCompilers, NixpkgsHaskellSummary, NixpkgsConfig, HackageConfig, Offline | Components, Relationships, ClosurePackageSetAvailable |
| 27 | `closure-twin-merge` | 4619–4630 | sync | NixClosure, Components, Relationships, NixpkgsHaskellSummary | Components, Relationships, NixpkgsHaskellSummary |
| 28 | `closure-ecosystem-identity` | 4645–4651 | async (deps.dev confirm) | NixClosure, Components, AppendedIdentities, Enrichment, Offline | Components, ClosureEcosystemIdentity |
| 29 | `closure-contents` | 4660–4668 | async (deps.dev confirm; reads the store) | NixClosure, Components, Relationships, Enrichment, Offline | Components, Relationships, ClosureContents |
| 30 | `closure-backport-identities` | 4690–4705 | sync | Components, Relationships, NixClosure | Components, Relationships |
| 31 | `closure-graph-edges` | 4706–4727 | sync | NixClosure, Components, Relationships | Relationships |
| 32 | `closure-root-heuristic-warning` | 4733–4741 | sync, log only | Components, ScanTarget, RootConfig, ClosureConfig, Offline | — |

**`closure-merge` handles both arms.** `Some(Err(reason))` is the degradation WARN (4493–4500). `Some(Ok(classified))` is `emit::components`, `merge_closure_components`, the `Path → NixClosure` kind change and the INFO line.

**`closure-identity` keeps its two cache-only loads.** It loads the package set (from the nixpkgs-haskell summary, else `load_package_set` with no fetch) and the boot set. The Hackage lookup's three states (`Offline`, `OptedOut`, `Source`) stay inside the pass, as do `reclassify` and its INFO line.

**The boot-library set** (4752–4758) stays in `execute`, between the lists. It is derived from two values taken back (the nixpkgs-haskell summary and the Stack outcome) and starts part 3a's state; no pass writes it (spec 1718 clarification 2).

**Decision:** 8 passes. Their ids collide with none of the existing ones (checked against all five lists).

## R2. The closure read's status, and a gap in the dispatcher

**Measured:**
- `scan_path_with` runs the scan-wide catalogers (`run_unwalked`), resolves `nix::closure::READ`, and calls `finish()` without `take_statuses()` (`scan_fs/mod.rs:1726–1733`). No status reaches `ScanResult`.
- `finalize_unwalked` handles a deselected cataloger before `finalize_all` runs (`dispatch.rs:470–479`). It pushes the C255 `deselected` entry, does not register the cataloger, and does not pass it to `finalize_all`, so **a deselected `nix_closure` has no status at all**. Lost catalogers (`rejected`) do get `Lost`.
- Without `--nix-closure` the read is registered and runs, returning nothing (spec 1718 measured this), so its status is `Ran`, which records nothing.

**Decision:**
1. **The missing status.** `finalize_unwalked` records `CatalogerStatus::Deselected` for each cataloger it filters as deselected, through a new `CatalogOutputs::set_status` (`pub(super)`). It does not hand them to `finalize_all`, whose own deselected branch would push a second C255 entry and change the order of `failures`.
2. **Carrying it out.** `scan_path_with` takes the statuses from the scan-wide outputs and puts `nix_closure`'s on `ScanResult.nix_closure_status: Option<CatalogerStatus>`. The archive merge (spec 1683's per-field table) keeps the parent's, as it keeps `nix_closure`; a member's closure is off.

**Effect:** none on any document. The status is read only by the declaring pass (R4), and `run_resolved` (the file tier), the other caller of `finalize_unwalked`, never reads a status. The one change is the new C255 entry R4 predicts.

## R3. Where the passes go (clarification 1)

The join's passes follow `nixpkgs-haskell-edges` in `PRE_JOIN_PASSES`, and `Point(ClosureJoin)` moves after `closure-root-heuristic-warning`. `PreJoinState` gains the values in R1's table, and `execute` takes back what part 3a's list and the summaries read:
- the scan-target kind;
- `closure_contents`, `closure_package_set_available` and `closure_ecosystem_identity`;
- the nixpkgs-haskell summary, adjusted by the twin merge;
- `nix_closure`.

**Spec 1720's four `before: [ClosureJoin]` anchors are removed.** They stood for "the join, which cannot declare reads, reads what each writes". The join's passes now declare those reads, so the order is data flow. *(Amended at T007: data flow does not hold `closure-merge` after the Haskell passes; one anchor on it does. See R6.)* One test changes: `s1720_the_last_haskell_pass_precedes_the_join` is replaced by the data-flow check in R6.

## R4. Declaring the input (clarification 2)

- `PreJoinState::INPUTS = &[ReaderId::NIX_CLOSURE]`, and `status()` returns `nix_closure_status` for it.
- `CLOSURE_COMPILERS.inputs()` returns `&[ReaderId::NIX_CLOSURE]`. `run_passes_async`'s `before_pass` then applies spec 1717's rule (`inputs::input_state`) before the pass runs.

| Status | Record |
|---|---|
| `Ran` (requested and read, degraded or not; or not requested) | none |
| `Deselected` | `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}` |
| `Lost` (registration failed) | the same with `input-unavailable` |
| `KeptOut` | none (the read is never kept out today; it runs and returns nothing) |
| `None` (nothing dispatched) | none |

**C105 is unchanged on deselection,** as for spec 1717's `pants_go`: an `input-deselected` entry is `Loss::InputChosen`, which adds no reason code. The deselected cataloger's own `cataloger-deselected` reason is already there.

**The later readers** (`stack-compiler` and passes 25–31) read the `NixClosure` resource and declare nothing.

## R5. The network passes

| Pass | Service | Runs as | Switches (effect) |
|---|---|---|---|
| `closure-identity` | Hackage (`HttpHackage`, blocking on its own thread; `WAYBILL_HACKAGE_URL` redirects it) | sync | `--offline` (stops requests: `HackageLookup::Offline`), `--no-hackage-lookup` (stops requests: `OptedOut`) |
| `closure-ecosystem-identity` | deps.dev `confirm` | async | `--offline`, `--no-deps-dev`, `--no-deps-dev-license`, `--enrich-sources` (each stops requests: the source is passed only when `enrich_cfg.deps_dev && !offline`) |
| `closure-contents` | deps.dev `confirm`; the store | async | as above |

**Every join switch stops requests; none skips the pass.** Without Hackage the identity pass still reclassifies. Without deps.dev, the ecosystem-identity pass still records why, and the contents pass still reads the store. Spec 1720's four enrichment passes are the opposite, since their source switches skip them. So the switch test expects each pass's own effects, from a table, where today it hard-codes "only `--offline` stops requests" (a predicted test change).

**A blocking network pass.** `Network` gains a runner: `Async(fn -> PassFuture)` or `Blocking(fn -> Result)`. `is_async` is true only for `Async`. A `Blocking` network pass runs through `run`, and so through the default `run_async`. The interface is unchanged.

## R6. Order (FR-008)

The admitted order equals the list (spec 1720 R8). Constraints:

| Constraint | Expressed as |
|---|---|
| `closure-compilers` → `closure-identity` | data: ClosureCompilers |
| `nixpkgs-haskell` → `closure-identity` | data: NixpkgsHaskellSummary (the package set); milestone 1035 measured that the reverse downgrades PURLs |
| `nixpkgs-haskell-edges` → `closure-merge` | data: Relationships via Components; was the `before` anchor |
| `closure-merge` → `closure-identity` → `closure-twin-merge` → `closure-ecosystem-identity` → `closure-contents` → `closure-backport-identities` → `closure-graph-edges` | data: Components, Relationships; `closure-ecosystem-identity` also reads AppendedIdentities, written only by `closure-merge` |
| `closure-graph-edges` after the identity passes | data: Components (the edge join reads the final PURLs, milestone 1280) |
| `closure-root-heuristic-warning` after `closure-merge` | data: ScanTarget (the kind is final only after the merge) |

No anchors are needed in the join. The old ones (R3) are replaced by data flow, and a unit test lists each join pass before its predecessor to show the data refuses the order or moves it back.

**Amended at T007 (measured):** false as written. `admit` adds edges only from earlier-listed writers, so a join pass listed before its predecessor is refused only where that predecessor is the sole writer of something it reads (`Unprovided`, 3 of R6's rows). Elsewhere it is admitted as listed: the list is the data flow (spec 1704), and the order test is the guard. Without an anchor, `closure-merge` listed before the Haskell passes would be admitted there, which is milestone 1035's measured hazard. So one anchor replaces the four removed ones: `closure-merge` `after: [pass:nixpkgs-haskell-edges]`. See `measurements/order.md`.

## R7. Predictions (FR-004)

- **Documents:**
  - byte-identical everywhere, except scans with `--nix-closure` and `--catalogers=-nix_closure`, which gain R4's one C255 entry and nothing else;
  - committed baselines that change: `tests/fixtures/pre_join_passes/closure-deselected.{cdx,spdx,spdx3}.json` (the C255 annotation in each format);
  - `cataloger_selection.rs::s1703_removing_a_flag_enabled_cataloger_is_a_deselection` asserts `contains` and stays green.
- **The stub `nix` call logs:** unchanged.
- **Test changes:**
  - `pre_join_passes.rs` unit tests: the list order, the async set (now six), the no-inputs test (one now), the switch test (R5), and the `before` test (R3);
  - `cataloger_reachability.rs`: `s1720_execute_calls_no_pre_join_pass_by_name` now expects 0 matches (it allowed the join's `apply_renames(` and the second warning call), and spec 1701's `the_nix_passes_and_joins_keep_their_order` follows the join into the list.

## R8. Tests and baselines (FR-011)

- **What already pins the join byte for byte** is confirmed per pass at T001. The candidates:
  - `command_passes.rs`'s two stub closure cases (three formats plus the call log);
  - `nix_closure_cataloger.rs`'s baselines;
  - the closure suites (`closure_*`, `nix_closure_*`);
  - the five nix-closure corpus targets (CI).
- **New cases** in `tests/pre_join_passes.rs`, saved at `7aa8cc3`:
  - `closure-hackage-online`: a stub closure whose members Hackage is asked about, against a `wiremock` Hackage at `WAYBILL_HACKAGE_URL`, saving the requests in order;
  - `closure-hackage-opted-out`: the same with `--no-hackage-lookup`, which makes no request;
  - `closure-degraded`: `--nix-closure` with a stub that fails the derivation query, so C190 is recorded and nothing else.

  T001 drops any of the three that a committed suite already pins byte for byte.
- **deps.dev confirmation:** mock-server unit tests in `cli/pre_join_passes.rs` for passes 28 and 29, as spec 1720's T016.
- **Mutations** run on the targeted subsets only.

## R9. Timing (SC-006)

The join adds 8 passes and their boxed futures. No per-component work changes. Predicted: within noise on a stub closure scan and on the SDK, where the join does nothing.
