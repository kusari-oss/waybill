# Environment

- Base commit: `1593b8814df51cedd81eb168bf85db7576b7821c` (`main`), branch `1699-binary-tier-cataloger`.
- Toolchain: `rustc 1.98.1 (48a229cea 2026-09-01)`, `cargo-nextest 0.9.151`.
- Host: Darwin arm64.
- Baselines: the debug build of the base commit, through `waybill-cli/tests/binary_tier_cataloger.rs`. They hold no host path (the scan root is `<root>`).
- Timing: the release build of the base commit, kept as `target/release/waybill-base-1699` (not committed).
