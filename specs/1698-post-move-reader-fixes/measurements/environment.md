# Environment

- Base commit: `5da4d0a56cd0fef0497308bcd8a7a13bee190839` (`main`), branch `1698-post-move-reader-fixes`.
- Toolchain: `rustc 1.98.1 (48a229cea 2026-09-01)`, `cargo-nextest 0.9.151`.
- Host: Darwin arm64. Baselines are written by `waybill-cli/tests/post_move_reader_fixes.rs` and hold no host path (the scan root is masked as `<root>`).
- The base binary reports version `0.20.1-dev`; documents in baselines state the placeholder version.
- Every scan: `--offline --no-deep-hash`, an empty `PATH`, a temporary `HOME`, a fixed timestamp, and a named root unless the case is about root inference.
