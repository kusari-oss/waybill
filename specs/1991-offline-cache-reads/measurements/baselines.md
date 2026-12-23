# Baselines and the suite (T005, T009, T013, T015)

| Checkpoint | Suite | Changed |
|---|---|---|
| T005 (C340 an array) | `cargo_host_reads` and `repository_document` with the helper's unit tests: 36/36 after the change | 3 `assert_eq!` values gained brackets (`cargo_host_reads.rs` 2, `repository_document.rs` 1). No fixture file names C340 |
| T009 (US1) | 11,942 run: 11,939 passed, 3 failed | the 3 are `truthful_licences.rs`, which seeds a deps.dev cache and scans `--offline`; it now passes `--deps-dev-offline-cache` (16/16). No baseline file changed |
| T013 (US3) | 11,946 run, 11,946 passed | none |
| T015 (US4), 3 runs | 11,947 run, 11,947 passed, each run | none |

## Scratch roots left in `$TMPDIR` by one full `cargo nextest run --workspace`

| State | New `waybill-scratch-*` directories |
|---|---|
| spec 1990's branch (measured during spec 1990) | 29 |
| T014's 27 per-test guards | 4, all from `waybill repo report` (attributed by `NEXTEST_ATTEMPT_ID` and the process's arguments): a production command without the guard |
| the guard in `main` too | 2, each a removed root recreated by Go's telemetry uploader (only `home/Library/Application Support/go/telemetry/{local,upload}`) |
| Go's telemetry mode `off` in the scan's home too | **0, 0, 0** (three consecutive full runs) |

**SC-005 holds.**
