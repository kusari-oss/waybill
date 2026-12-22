# Baselines and existing tests (T009, T010, T015)

## T009: the existing tests that warm a cargo cache

`git grep -n -E 'registry/src|git/checkouts' -- waybill-cli/tests` (outside `cargo_host_reads.rs`): 4 lines.

| Site | What it is | Change |
|---|---|---|
| `cargo_source_identity.rs:484` | `s1971_us1_registry_cache_authors_for_crates_io_only` writes a registry cache under `HOME` | passes `--cargo-host-cache`; its helper `scan_with_home` gains `extra` args and removes `CARGO_HOME` (below). Its expectation changes in T013 |
| `repository_document.rs:647` | `cached_checkout`, used by the `us5_*` tests through `scan_with_home` | `scan_with_home` passes `--cargo-host-cache` |
| `cargo_optional_feature_resolve.rs:510` | a comment: `cargo metadata` reads `registry/src` | none (research R9) |
| `optional_dep_cargo_e2e.rs:46` | the same | none |

**`CARGO_HOME` in tests:** cargo sets `CARGO_HOME` for every process it runs, test binaries included (measured: unset in the shell, `/Users/mlieberman/.cargo` in a binary run through `cargo run`). The registry read used to ignore it and read `HOME`; it now finds the cargo home as cargo does (FR-003). So `s1971_us1_…`, which set `HOME` only, read the developer's cargo home until its helper removed `CARGO_HOME`.

## T010: the US1 checkpoint

`cargo nextest run --workspace --no-fail-fast --color never`: 11,889 tests run, 11,887 passed, 63 skipped. **No committed baseline changed**, as predicted.

Two failures, both explained:
- `cargo_host_reads::us2_the_opt_in_records_authors_as_authors`: US2's red test (T011), by design.
- `annotation_key_audit::s1955_every_waybill_literal_is_listed_or_catalogued`: the suite's binaries were built (2.3 s) before T012's edits, and the audit reads source text at run time, so it saw `waybill:manifest-authors` in `host_cache.rs` while the compiled key list did not have it. Re-checked at T015.

## T015: the US2 checkpoint

`cargo nextest run --workspace --no-fail-fast --color never`: 11,891 tests run, 11,891 passed, 63 skipped. **No committed baseline changed** (`git status` lists no fixture file modified); the only changed expectations are T009's tests, edited by hand. T010's `annotation_key_audit` failure is gone, as explained there.
