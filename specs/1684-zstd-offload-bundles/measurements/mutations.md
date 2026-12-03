# Mutations (SC-007)

**Date:** 2026-12-03.

**Method:** each mutation was applied to the working file and the named test was run with `cargo nextest run -p waybill`. The file was then restored from a copy with `cp` and checked with `cmp`; all four printed `restored`. The gate (T026) rebuilt from the restored sources.

| ID | Mutation | File | Test that failed | Result |
|---|---|---|---|---|
| M1 | Content-size cross-check removed (`if false && …`) | `src/scan_fs/binary/device_code.rs` | `s1684_each_unread_reason` (unit) | `1 test run: 0 passed, 1 failed` |
| M2 | Window bound removed (`new_with_max_window_size(payload, u64::MAX)`) | `src/scan_fs/binary/device_code.rs` | `s1684_each_unread_reason` (unit) | `1 test run: 0 passed, 1 failed` |
| M3 | zstd archive peek removed (a zstd tar classified as an unopened `Stream(Zstd)`) | `src/scan_fs/archive/detect.rs` | `zstd_tar_is_opened` (`tests/archives.rs`) | `1 test run: 0 passed, 1 failed` |
| M4 | Bundle walk stops after the first uncompressed bundle (`if true \|\| …`) | `src/scan_fs/binary/device_code.rs` | `s1684_us2_two_plain_bundles_both_read` (`tests/gpu_device_code.rs`) | `1 test run: 0 passed, 1 failed` |
