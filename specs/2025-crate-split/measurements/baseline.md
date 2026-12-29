# Baseline on main 4ab99a5e1 (2026-12-29)

`baseline.sh` on an 18-core Mac, three runs each. These are our crates' test builds (`cargo test --workspace --no-run`), with dependencies warm and the peak memory of each `rustc` from `rss-wrap.sh`.

| Run | Time | Largest rustc |
|---|---|---|
| jobs3, run 1 | 79s | 5.45 GB |
| jobs3, run 2 | 78s | 5.63 GB |
| jobs3, run 3 | 79s | 5.77 GB |
| all-cores, run 1 | 60s | 6.21 GB |
| all-cores, run 2 | 58s | 6.25 GB |
| all-cores, run 3 | 61s | 5.80 GB |

The largest compile in every clean run is the `waybill` binary's unit-test build. The binary itself peaks at 3.72 GB, and `it` at 2.66 GB.

**An edit:** one line appended to `waybill-cli/src/scan_fs/package_db/dpkg.rs`, then an incremental `cargo test --workspace --no-run` with the default profile:

| Run | Time | Recompiled |
|---|---|---|
| 1 | 21s | 1 units: waybill  |
| 2 | 20s | 1 units: waybill  |
| 3 | 19s | 1 units: waybill  |

Every target of `waybill` recompiles: the binary, its unit tests, the library and `it`.

**Targets:** SC-001, an edit rebuild under 10 s, half of 19–21 s. SC-002, no compile above 2.5 GB.
