# Environment

- Base commit: `dee52f9a` (main, spec 1705 landed). Base binary built from a separate worktree: `target/release/waybill-base-1706` (`waybill 0.20.1-dev`).
- Toolchain: `rustc 1.98.1 (48a229cea 2026-09-01)`.
- Local host: macOS 27.2.1, arm64. Synthetic trees only.
- Real trees: fixture repository `kusari-sandbox/waybill-fixture-therock-sdk`, CI only (`ubuntu-24.04`), workflow `census-1706.yml`.
- The census reads ELF in pure Python (`census/test_runners.py`, standard library only), checked locally on synthetic ELF files built by the test helpers: imported, `.dynsym`-defined and `.symtab`-defined runner symbols and a framework string, each found.
