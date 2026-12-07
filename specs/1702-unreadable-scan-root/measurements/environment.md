# Environment

| | |
|---|---|
| Base commit | `7826bf3a` (`main`). The branch's commits before the change touch only `specs/1702-*/` |
| Toolchain | rustc 1.98.1 (48a229cea 2026-09-01) |
| Host | macOS 27.2.1, arm64 |
| Effective user | uid 501 (not root); can list a mode-000 directory: no |
| Base release binary | `target/release/waybill-base-1702`, not committed |

Whether CI's runners can list a mode-000 directory is checked at T015 from the lanes' logs (the skip marker `S1702-MODE-TESTS-SKIPPED` must be absent).
