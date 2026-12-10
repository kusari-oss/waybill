# Environment (spec 1713)

- **Base:** `main` `2fce5c36` (spec 1712 and the Dependabot configuration merged). `git diff --stat 2fce5c36 -- waybill-cli waybill-common` was empty when the base binary was built.
- **Base binary:** `target/release/waybill-base-1713` (`waybill 0.20.1-dev`).
- **Toolchain:** `rustc 1.98.1`, pinned by `rust-toolchain.toml`.
- **Host:** macOS 27.2.1, arm64, Apple M5 Max, 18 cores (6 performance, 12 efficiency), 48 GiB.
- **SDK copy:** ROCm SDK gfx1150 `7.14.0a20260612`, on a case-sensitive sparse image, from tarball sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a`.
- **Homebrew:** `/opt/homebrew/Cellar`, 174 kegs, census in `homebrew_census.txt`.
