# Contract: the resolved phase, the file tier, and the scan's entry point

Internal interface with no stability promise. It extends `specs/1689-cataloger-trait/contracts/cataloger.md`.

## The resolved phase

- `Cataloger::phase() -> Phase` defaults to `Phase::Tree`. A cataloger returns `Phase::Resolved` when what it reports depends on the components the scan already holds.
- `dispatch::run_resolved(catalogers, ctx)` runs `inputs::admit_in(Phase::Resolved, ..)`, then `finalize_all` with no walk. The same rules hold as in the tree phase: a recoverable error loses the output and is recorded in C255, and a fatal one ends the scan.
- **Phase checks.** A resolved-phase cataloger in a tree list, or a tree cataloger in a resolved list, is rejected with `registration-failed` and does not run.
- **Walking.** A resolved-phase cataloger registers `ReaderRegistration::no_walk`. If it needs a walk, it walks the tree itself, as the binary tier does.
- **Context.** `ctx.resolved` holds what is in hand. `ctx.inputs` is empty, and `ctx.claims` and `ctx.os_claims` are empty: no resolved-phase cataloger reads another cataloger's output this slice.
- **Output.** A resolved-phase cataloger returns components with `CatalogOutput::with_components`, and facts. It returns no package entries, because the passes that turn entries into components have already run.
  - **Decided at T017:** an output carrying package entries is discarded whole, under the existing reason `undeclared-fact`, as an output with an undeclared fact or claim is (specs 1690, 1696). No C255 vocabulary change.
- **No main modules.** A resolved-phase output holds no main module (`root_selector::is_main_module`). `run_resolved` discards an output that does, whole, and records `undeclared-fact`. This is why a scan-site resolved-phase failure does not take part in root containment (research R5).

## FileTierCataloger

| Declaration | Value |
|---|---|
| `id` | `ReaderId::FILE_TIER` (wire id `file`) |
| `phase` | `Resolved` |
| `registration` | `no_walk` |
| `covers`, `inputs`, `claims`, `reads_claims` | none |

`finalize` behaves as research R4 says. It always returns `WALKER_STATS`, except under `Off` and when the root is excluded, as today: no counters at either.

## The scan's entry point

- `scan_fs::scan(&ScanRequest) -> Result<ScanResult, ScanError>` runs `scan_path`, then `archive::descend` with `Rescan` = `scan_member`. It is the only caller of `archive::descend` outside tests.
- `scan_member(&ScanRequest, dir)` runs `scan_path` with `request.for_member()`, then `run_resolved(RESOLVED_CATALOGERS)` over that member's result.
- The scan command calls `scan_fs::scan` once and `run_resolved` once, at the point the file tier ran before. It names neither `walk_file_tier` nor `archive::descend`. `tests/cataloger_reachability.rs` pins this, with a control built from the base commit's three calls.

## Unchanged

`walk_file_tier`, the file-tier classifiers and de-duplication, `archive::descend`'s body, `level`, `merge`, the C252 vocabulary, and the budget defaults. The walker-audit allowlist entry for `walk_file_tier` stays, because the function keeps its name and file.
