# Predictions (T004)

Written at the base `d94b93ab`, before any production change. Each item is marked held or failed after its run.

## Documents

- **P1. No document changes:** every committed baseline, the format goldens, the corpus goldens and T002's 39 baseline files (research R5: no pass declares a cataloger input, so C255 and C105 gain nothing).
  - *Held or failed:* T006 (the fatal kind alone), T010 (the move).
- **P2. No stub `nix` call log changes,** in order. That covers T002's two closure cases and `nix_closure_cataloger`'s saved call logs (which are sorted).

## Log lines

- **P3. Text, payload and condition unchanged.** Three INFO lines are emitted later than today (R8): `nix-closure: artifact-presence classification`, `nix-closure: patch attribution` and `source-provenance references emitted`. Every `.info.txt` is sorted, so none changes.
- **P4. The `owner_census` DEBUG events** (`anchor_seed`, `dev_only_main_module`) are unchanged in text and payload. They stay inside `propagation-seeds`.

## Scan-ending cases

- **P5.** `root-cpe-no-subject.{stderr,status,files}.txt` and `nix_closure_cataloger`'s `require-root-contents-missing.{stderr,status,nix-calls}.txt` are unchanged.
- **P6. The base and branch release binaries agree** on each case: stderr byte for byte, exit status, and the files written (T014).

## Tests

- **P7. Compile-level changes only:**
  - the three `PassError { message }` constructions (`catalog/passes.rs:470`, `:734`; `package_db/entry_passes.rs:370`) become `PassError::recoverable`;
  - test calls of `run_passes` (11 of the 14 sites in `run-passes-sites.txt`) take its `Result`.

  **No assertion changes.**
- **P8. No new failure.** Any test failure not named here is a bug, never a baseline to refresh.

## Corpus

- **P9. 0 changes,** for the same reason as P1.
