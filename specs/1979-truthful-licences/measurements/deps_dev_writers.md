# Which tests write the deps.dev cache (T022, #2019)

Measured 2026-12-18 on this branch, macOS.

## The shared directory was wrong (R8, amended)

T004 first pointed every test at one directory, `.cargo/config.toml` `[env]` `WAYBILL_DEPS_DEV_CACHE_DIR = target/deps-dev-cache`. Two full suite runs from an empty directory left 31 entries in it.

The second run failed 9 tests, all Go documents: `cdx_regression_golang`, `spdx_regression` and `spdx3_regression` `golang_byte_identity`, `holistic_parity` `parity_golang`, `cbom_go` `s1961_us5_the_three_formats_agree`, `os_readers_on_trait` `a_real_go_binary_is_unchanged`, and three `cataloger_pass_hooks` `s1704_go_passes*` tests. Each scans offline, and an offline scan reads the cache. Every licence the Go components gained was a cached answer (go-spew `ISC`, yaml.v3 `MIT` and `Apache-2.0`, and so on). Before T004 each of those tests had its own empty cache, because it ran with a temporary `HOME`; the shared directory took that away.

So `.cargo/config.toml` now sets `WAYBILL_DEPS_DEV_NO_CACHE = "1"`: nothing cargo runs reads or writes any deps.dev cache. A test that needs a known answer seeds its own directory, sets `WAYBILL_DEPS_DEV_CACHE_DIR` and removes `WAYBILL_DEPS_DEV_NO_CACHE`, as `closure_ecosystem_identity` already did and `truthful_licences` does. With that, the nine pass again, along with every other binary that scans the same fixtures (139 tests, `-E` over the ten binaries).

## Who wrote the entries

Method: run test binaries with the cache enabled (`WAYBILL_DEPS_DEV_NO_CACHE=` and `WAYBILL_DEPS_DEV_CACHE_DIR=<empty dir>`), first all 502 in 8 groups of 63, then each binary of a group that wrote anything, alone. The groups wrote 32 entries; the binaries alone account for all 32.

| Binary | Entries | What it looked up |
|---|---|---|
| `warm_go_cache` | 13 | cobra v1.10.2 and its 10 dependencies, `stdlib` v1.21 and v1.26.1 |
| `optional_dep_cargo_e2e` | 8 | once_cell, proc-macro2, quote, serde, serde_core, serde_derive, syn, unicode-ident |
| `cargo_activated_dep_identity` | 6 | `waybill-fixture-*` crates, recorded as absent |
| `cargo_optional_feature_resolve` | 3 | `waybill_fixture_*` crates, recorded as absent |
| `go_fallback_count` | 1 | `stdlib` v1.21, absent |
| `scan_binary` | 1 | lodash 4.17.21 |

Each scans without `--offline` on purpose: `--offline` also skips `cargo metadata` (#771, #1272) and Go module fetching, which is what these tests are about. None asserts on anything deps.dev gives. The lookups were a side effect, and they reached the live service on every run.

## Fix

Each of the six adds `--no-deps-dev` to its scans: trivial, and inside T022's scope. Run again with the cache enabled and empty, the six binaries pass (53 tests, 2 skipped as before) and write 0 entries.

Not covered: a test could still reach deps.dev and write nothing (a failed request). None was seen, and the cache-off default means such a request can no longer change another test's document.
