# Base measurements (spec 1711)

- waybill: `main` `d26b5360`, release build.
- Tree: ROCm SDK gfx1150 7.14.0a20260612, local copy on a case-sensitive sparse image; tarball sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a`.
- Command: `waybill sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json --offline` (57.1 s wall, one run; not a timing measurement).
- Sizes: CycloneDX 18,320,352 B; SPDX 2.3 14,859,281 B; SPDX 3 20,518,341 B.

## Hashes (`hash_coverage.py`, `hashless_per_document.py`)

| | CycloneDX | SPDX 2.3 | SPDX 3 |
|---|---|---|---|
| components with `file-sha256` and no hash | 1,868 | 1,868 | 1,868 |

CycloneDX detail: 3,982 components; 2,692 carry `file-sha256`; 1,868 have no hash (C10 `elf` 1,668, `clang-offload-bundle` 109, `llvm-bitcode` 91; 1,868 distinct digests); 824 have one (`ar` 820, `archive` 4), every one equal to its PURL's digest. Components with any hash: 928 of 3,982 (application 0 of 1,050, file 108 of 308, library 820 of 2,624). File-tier components: 104; whose hash equals a hashless binary's: 0.

Corpus goldens (28 targets): only `image-postgres16` has a hashless `file-sha256` component (1, `elf`); its 117 file-tier components share no hash with it.

## CMake (C225 `waybill:installed-library-coverage`)

- `exported-targets`: attached 906, locations 917, no-package-version 6, not-shipped 4, owned-by-os-package 0, read 149, unresolved-location 0, version-file-present 6, versionless 1.
- `package-config`: read 19, locations 70, versionless 70, others 0.
- `cmake-version`: read 84, emitted 75. `pkg-config`: read 254, emitted 254.
- `skipped`: computed-version 9, others 0. `file-package-edges`: added 990, ambiguous 2.

The six `version-file-present` locations, from a temporary `eprintln!` probe in the `VersionFilePresent` arm (reverted with `cp`, `cmp` clean):
- `lib/cmake/rdc` (5): `librdc_bootstrap.so.1.3`, `librdc_client.so.1.3`, `librdc.so.1.3`, `rdc/librdc_rocp.so.1.3`, `rdc/librdc_rocr.so.1.3`. Its `rdc-config-version.cmake` sets `PACKAGE_VERSION ""`.
- `lib/cmake/rocprofiler-systems` (1): `librocprof-sys-user.so.1.7.0`.

`lib/cmake/mxDataGenerator`'s export set declares `roc::mxDataGenerator INTERFACE IMPORTED` with no `IMPORTED_LOCATION`: 0 locations. Its `mxDataGeneratorConfig-version.cmake` line 19: `set(PACKAGE_VERSION "0.1.0")`, top level. `rocprofiler-systems-version.cmake` line 13: `set(PACKAGE_VERSION "1.7.0")`, top level.

`*version.cmake` files by spelling (exact-case suffix): 34 `ConfigVersion`, 50 `-config-version`, 1 `Config-version`, 0 `-configVersion`, 3 others (`rocprofiler-systems-version.cmake`; the modules `ROCMSetupVersion.cmake` and `CheckCompilerVersion.cmake`, each in a directory that also holds a recognised version record).

No base component has a PURL naming `mxdatagenerator` or `rocprofiler-systems`.

## CMake behaviour (`cmake_probe.sh`, CMake 4.5.1, case-sensitive volume)

```
-- read FooConfig-version.cmake
-- Foo_VERSION=[2.0]
-- read bar-config-version.cmake
-- bar_VERSION=[4.0]
-- Qux_VERSION=[]
-- Baz_VERSION=[] PACKAGE_VERSION=[5.0]
-- Baz with a version request: Baz_FOUND=[0]
```
