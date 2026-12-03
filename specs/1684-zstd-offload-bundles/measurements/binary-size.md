# Binary size (spec 1684, research R4)

`cargo build --release -p waybill`, `stat -f %z target/release/waybill`, on macOS arm64, 2026-12-03.

| Build | Commit | Bytes |
|---|---|---|
| Before (no `ruzstd`) | `4881ce96` (main) | 30,608,512 |
| After (`ruzstd` 0.9.1, `default-features = false, features = ["std"]`, plus spec 1684's code) | branch working tree | 30,818,768 |
| Difference | | +210,256 (+0.69%) |

**Dependency tree:** `cargo tree -p waybill -i ruzstd` shows `ruzstd` with no dependencies of its own. `Cargo.lock` adds exactly one package.
