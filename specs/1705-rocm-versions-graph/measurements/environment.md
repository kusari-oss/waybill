# Environment

- Base commit: `0328ccb0c60dfd35ba38e847ca67ad0ce4e66ad9` (main, spec 1704 landed). The base binary was built from a separate worktree at that commit: `target/release/waybill-base-1705`, `waybill 0.20.1-dev`.
- Toolchain: `rustc 1.98.1 (48a229cea 2026-09-01)` (pinned by `rust-toolchain.toml`).
- Local host: macOS 27.2.1, arm64. Synthetic trees only.
- ROCm: fixture repository `kusari-sandbox/waybill-fixture-therock-sdk`, CI only (`ubuntu-24.04`), workflow `census-1705.yml` at fixture commit `b7825cd`.
