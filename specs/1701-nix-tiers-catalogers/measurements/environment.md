# Environment

| | |
|---|---|
| Base commit | `f61f95c1` (`main`). The branch's commits before the change touch only `specs/1701-*/`; `git diff --stat f61f95c1 HEAD -- waybill-cli/src Cargo.toml Cargo.lock` is empty |
| Toolchain | rustc 1.98.1 (48a229cea 2026-09-01) |
| Test runner | cargo-nextest 0.9.151 |
| Host | macOS 27.2.1, arm64 |
| Real `nix` | on PATH; never used by these tests, which put a stub first |
| Base release binary | `target/release/waybill-base-1701`, not committed |
