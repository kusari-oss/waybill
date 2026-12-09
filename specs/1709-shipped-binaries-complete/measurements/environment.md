# Environment (T001)

- Base: `a6ea799f6cfcfe89d6089ab027d7988171ad30b4` (main). The branch changes no file under `waybill-cli`, `waybill-common`, `Cargo.*` or `rust-toolchain.toml` against it, so the release build at the branch's HEAD before T005 is the base build, saved as `target/release/waybill-base-1709`.
- `waybill 0.20.1-dev`, rustc 1.98.1 (48a229cea 2026-09-01)
- Host: Darwin arm64, 18 cores
- SDK: the local extracted copy of `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` (sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a`, verified at download), on a case-sensitive APFS image (FR-010).
