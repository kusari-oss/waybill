# Environment (spec 1711)

- Base: `main` `d26b5360`; `git diff --stat d26b5360 -- waybill-cli waybill-common` empty when the base binary was built.
- Base binary: `target/release/waybill-base-1711` (`waybill 0.20.1-dev`), the build `base.md` measured with.
- Toolchain: `rustc 1.98.1 (48a229cea 2026-09-01)`, pinned by `rust-toolchain.toml`.
- Host: macOS 27.2.1, arm64, Apple M5 Max, 18 cores, 48 GiB.
- SDK copy: case-sensitive sparse image, tarball sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a`.
- CMake used by `cmake_probe.sh`: 4.5.1 (Homebrew).
