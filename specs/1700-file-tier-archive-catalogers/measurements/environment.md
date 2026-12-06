# Environment

| | |
|---|---|
| Base commit | `890c212f` (`main`). The branch's first three commits change only `specs/1700-*/`; `git diff --stat 890c212 HEAD -- waybill-cli/src Cargo.toml Cargo.lock` is empty |
| Toolchain | rustc 1.98.1 (48a229cea 2026-09-01), pinned by `rust-toolchain.toml` |
| Test runner | cargo-nextest 0.9.151 |
| Host | macOS 27.2.1, arm64 |
| Base release binary | `target/release/waybill-base-1700` (`waybill 0.20.1-dev`), not committed |

Baselines are written by `waybill-cli/tests/file_tier_archive_catalogers.rs` from the debug build of the base source, before any change under `waybill-cli/src`.
