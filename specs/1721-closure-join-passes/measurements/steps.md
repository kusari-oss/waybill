# The closure join at `7aa8cc3` (T001)

All lines are in `waybill-cli/src/cli/scan_cmd.rs`. Research R1's 8 passes hold as written. The steps:

| Lines | Step | Becomes |
|---|---|---|
| 4477–4487 | the held-over `closure_ecosystem_identity`, `closure_contents`, `closure_package_set_available` | state fields, set by passes 28, 29, 26 |
| 4493–4500 | `Some(Err(reason))`: the degradation WARN | pass 25 (`closure-merge`) |
| 4502–4518 | `emit::components`, `merge_closure_components`, the `Path → NixClosure` kind, the INFO line | pass 25 |
| 4541–4612 | the package set, the boot set, the Hackage lookup's three states, `reclassify`, the INFO line | pass 26 (`closure-identity`) |
| 4619–4630 | `twin_merge::merge`, its INFO line, C174's adjustment | pass 27 |
| 4645–4651 | `run_closure_ecosystem_identity(..).await` | pass 28 (async) |
| 4660–4668 | `run_closure_contents(..).await`, its edges, the summary | pass 29 (async) |
| 4690–4705 | `qualify_backport_identities`, `apply_renames`, the INFO line, `log_backport_census` | pass 30 |
| 4706–4727 | `closure::graph::relationships`, the INFO and WARN lines, the edges | pass 31 |
| 4733–4741 | the deferred `warn_if_root_heuristic_outranked` (`--nix-closure` and online) | pass 32 (log only) |
| 4752–4758 | the boot-library set for part 3a | stays in `execute`, between the lists |

## Confirmations

1. **No join step can fail (FR-009).** Every fallible call degrades in place:
   - `load_package_set` returns `Degraded(reason)`, logged at INFO;
   - `boot_set` returns `Result`, taken with `unwrap_or_default`;
   - `reclassify`, the ecosystem-identity run and the contents run return records;
   - `graph::relationships` reports `unanchored` by WARN.

   The group's one `?` (4567) is inside an `Option` closure (`project_in_table()?`). No pass is `may_fail`, and none has a fatal path.
2. **The switches (R5), read from the code:**
   - Hackage: `if offline { Offline } else if args.no_hackage_lookup { OptedOut } else { Source(&hackage_http) }` (4589–4595);
   - deps.dev: both async passes take `(enrich_cfg.deps_dev && !offline).then_some(&deps_dev_source)` (4649, 4664).

   Every switch stops requests; none skips the pass.
3. **The dispatcher gap (R2), probed.** `dispatch.rs::tests::s1721::s1721_a_deselected_unwalked_cataloger_has_a_status` runs `run_unwalked(SCAN_WIDE_CATALOGERS)` with `nix_closure` deselected. At the base it finds exactly one C255 entry, `("nix_closure", Deselected, None)`, and **no status**. T005 inverts its last assertion.
4. **The deselected closure's C255 today** (`tests/fixtures/pre_join_passes/closure-deselected.cdx.json`): `[{"cataloger":"nix_closure","reason":"deselected"}]`.
5. **The contents pass's askable members (for T016).**
   - `run_closure_contents` asks deps.dev about every `contents::read` finding whose identity is not settled and that keys to an `EnrichmentKey`.
   - `closure/contents.rs`'s tests make such findings from `binary::embedded::fixtures::go_binary` and `cargo_binary`, written into a temp store at a member's output path.

   So both async passes can be tested in process with a real classified closure (`contents.rs`'s `classified` helper) and no stub `nix`.

## Suites that exercise each join pass

Found by `find_suites.sh`; the full lists are in `sites/`.

| # | Pass | Files |
|---|---|---|
| 25 | closure-merge | 48 |
| 26 | closure-identity | 22 |
| 27 | closure-twin-merge | 17 |
| 28 | closure-ecosystem-identity | 1 |
| 29 | closure-contents | 4 |
| 30 | closure-backport-identities | 6 |
| 31 | closure-graph-edges | 9 |
| 32 | closure-root-heuristic-warning | 1 (`root_selection_integration.rs`, not a closure suite; T018 decides whether the deferred call is exercised) |

## Tests naming a join call

`sites/tests-naming-join-calls.txt`: 14 lines, all in `cataloger_reachability.rs`.
- **`the_nix_passes_and_joins_keep_their_order`** (spec 1701) searches `scan_cmd.rs` for the join's calls. It changes.
- **`s1720_execute_calls_no_pre_join_pass_by_name`** allows the join's `apply_renames(` and the second warning call in `execute`. It changes, to 0.
- **`the_1701_search_finds_the_calls_there_were`** and **`s1720_the_pre_join_search_finds_every_call_there_was`** hold base lines only. Unchanged.

## T002's cases

- **Added:** `closure-hackage-online` and `closure-hackage-opted-out` (`s1721_the_closure_join_with_hackage_asked_and_opted_out`), run as `closure_haskell_overlay.rs` runs them, with three formats, the log lines, the `nix` calls and the Hackage requests (3 and 0) saved at the base.
  - **Found while saving:** `NixStub` does not set `NO_COLOR`, so its log lines carry ANSI escape codes and the first save captured none. The suite now strips escape codes, and the case asserts that it read a join log line.
- **Dropped: `closure-degraded`.** `nix_closure_cataloger.rs` already pins degraded closures byte for byte: `closure-eval-error`, `closure-no-nix`, and `closure-ifd-refused`, warnings included.

## The deferred root warning (T007)

No committed test exercised pass 32 where it fires. The warning fires only when the heuristic chose between main modules, and every closure baseline either names its root or resolves its closure (its subject is then the root).

**Measured on the base binary** (`target/release/waybill-base-1721`) on `closure_role_scope/project` with a second project (a synthetic crate in `sub/`), counting `operator override recommended` in stderr:

| Flags | Warnings | Site |
|---|---|---|
| `--nix-closure --catalogers=-nix_closure` (online) | 1 | deferred |
| none | 1 | first |
| `--nix-closure --catalogers=-nix_closure --offline` | 1 | first |
| `--nix-closure --catalogers=-nix_closure --root-name x --root-version 1` | 0 | — |

The first row is `s1721_the_deferred_root_warning_fires_once`.
