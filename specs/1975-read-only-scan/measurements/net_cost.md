# The test-suite check's cost (T012, SC-005)

`net_cost.sh`: `cargo nextest run -p waybill --tests --no-fail-fast`, built once first, then 6 runs alternating between the check on (as `.cargo/config.toml` sets it) and off (`WAYBILL_CHECK_SCAN_ROOT_UNCHANGED=` empty). Branch at `fa880976f`, on the development machine. Wall time in seconds:

| | run 1 | run 2 | run 3 | median |
|---|---|---|---|---|
| on | 285.3 | 278.5 | 261.6 | 278.5 |
| off | 296.9 | 262.8 | 292.7 | 292.7 |

- **The ratio of medians**, on to off, is 0.95.
- **Noise dominates:** the spread within each arm (35 s off, 24 s on) is larger than any difference between the arms, so the check's cost is below what these runs can resolve.
- **Every run passed:** 11,045 tests, 0 failed, 62 skipped, in every run of both arms.

**Coverage:** the check is on for every test whose `waybill` child inherits the environment. T002 found one test that clears the child's environment, `go_proxy_fetch_bounds.rs`, and it now sets the variable itself (T011). So no scanning test runs without the check.
