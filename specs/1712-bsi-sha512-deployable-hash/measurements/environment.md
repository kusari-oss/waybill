# Environment (spec 1712)

- Base: `main` `df5ecc20` (spec 1711 merged). `git diff --stat df5ecc20 -- waybill-cli waybill-common` was empty when the base binary was built.
- Base binary: `target/release/waybill-base-1712` (`waybill 0.20.1-dev`).
- Toolchain: `rustc 1.98.1`, pinned by `rust-toolchain.toml`.
- Host: macOS 27.2.1, arm64, Apple M5 Max, 18 cores, 48 GiB.
- SDK copy: case-sensitive sparse image, tarball sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a`.
- Hash probe (`hashbench/README.md`), `sha2` 0.10.9, 1.28 GiB in memory, median of 3: SHA-256 558 MiB/s, SHA-512 881 MiB/s, both in one pass 344 MiB/s.
