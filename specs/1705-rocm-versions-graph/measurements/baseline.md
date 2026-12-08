# FR-001: the base, predicted then measured

Census: `census/rocm_1705.py` and `.github/workflows/census-1705.yml` in the fixture repository, run at waybill `0328ccb0` on four trees. The SDK is the pinned tarball `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz`. The three wheels are `rocm-sdk-{core,libraries,devel}` 10.1.0 from the stable index; each wheel's sha256 is recorded by this run and passed by every later one.

**Change from the spec:** the wheels are the stable index's 10.1.0, not nightlies. Stable releases stay downloadable at a fixed version, so before and after scan the same bytes. #1541 measured nightly `10.3.0a20261106`, so its counts are context, not a baseline.

## Predictions

Written before the run. Sources:
- SDK: fixture run 47273478711 (3,132 components; C225 attributed 605, no-versioned-match 223; exported targets attached 906; 445 googletest trees);
- #1541, #1893, #1894;
- the committed capture.

Ranges are guesses, labelled as such.

| | SDK | core | libraries | devel |
|---|---|---|---|---|
| a. components | ≈3,132; versioned ≈330 (313 installed-library components plus curated matches); commit-pinned 0 | ≈300; versioned ≤5 (#1541: 1 of 296 at a nightly) | ≈30, versioned ≤3 | thousands (the `_devel.tar` is opened); versioned ≈300 |
| b. C225 embedded-paths | no-versioned-match 223, attributed 605 | small or absent (needs a record) | absent | close to the SDK's |
| c. files one package lists | ≈900; with an edge to the package **0**; `libamdhip64` ≈886 incoming edges, `hip@7.14.60850` ≈22 | few | few | close to the SDK's |
| c. files several packages list | a few | 0 | 0 | a few |
| d. bundled tree beside a same-named record | 3–10 (protobuf, absl, re2 in rdc) | 0 | 0 | 3–10 |
| e. unscoped components nested in test containers | ≥435 | 0 | 0 | ≥435 if the tests ship in the tar, else 0 |
| e. nested in runtime containers | includes googletest's 10 | some | some | some |
| f. `librocm_sysdeps_*` files | ≈33 (#1541), every one with verdef `AMDROCM_SYSDEPS_1.0`; listed by a package ≈20 (those with exported targets or a `.pc` reached through a link name); unlisted ≈13 | ≈33 or 0 (only if core ships them) | 0 | ≈33 |
| g. manifest | `share/therock/therock_manifest.json`, 10 submodules | inside the core wheel's package directory | absent | absent |
| g. build paths `/build/<domain>/<subproject>/` | present in hundreds of ELF files | ≈92 (#1541's nightly) | ≈21 | hundreds |
| g. ELF files matching a submodule path | most of them under `rocm-libraries` and `rocm-systems`; `compiler/amd-llvm` for the LLVM tools | — | — | — |
| h. per submodule | `rocm-libraries`, `rocm-systems`: **several**. `llvm-project`: one or none. `half`, `libhipcxx`: none (header-only). `rocm-cmake`, `HIPIFY`, `rocgdb`, `spirv-llvm-translator`, `amd-mesa`: none | — | — | — |

## Measured

Run [47978455943](https://github.com/kusari-sandbox/waybill-fixture-therock-sdk/actions/runs/47978455943) (fixture commit `b7825cd`, waybill `0328ccb0`). Inputs, sha256 recorded by this run:

| input | sha256 | bytes |
|---|---|---|
| `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` | `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` | 3,317,540,625 |
| `rocm_sdk_core-10.1.0-py3-none-linux_x86_64.whl` | `a1a2433334ac61a526c6bae2f58f6bbc9b525f5a9e008e76a1a48d07f64f0703` | 419,364,838 |
| `rocm_sdk_libraries-10.1.0-py3-none-linux_x86_64.whl` | `ffb36d5e1d97e96c191052a10c39a1a7a4ddb4da4a88d3166ab4bf7bfdb94cf6` | 260,814,462 |
| `rocm_sdk_devel-10.1.0-py3-none-linux_x86_64.whl` | `05ae5a21df8909c37e692dd74477ce58b083a740be8b3d857b43ab0808ef4a1a` | 697,514,177 |

Scan times (one run each): SDK 38.0 s, core 1.8 s, libraries 1.6 s, devel 11.2 s.

| | SDK | core | libraries | devel | Prediction |
|---|---|---|---|---|---|
| a. total | 3,132 | 498 | 41 | 183 | held |
| a. versioned / commit-pinned / versionless / file | 400 / 0 / 817 / 1,915 | 8 / 0 / 133 / 357 | 0 / 0 / 16 / 25 | 100 / 0 / 39 / 44 | **failed** for the SDK (≈330 predicted: 400) and core (≤5: 8); held otherwise |
| b. C225 embedded-paths | attributed 605, no-versioned-match **223**, toolchain-only 116, header-only 69, shared 1, with paths 1,014 of 1,742 read | attributed 0, no-versioned-match 77, with paths 96 of 357 | absent | attributed 1, no-versioned-match 0 | held (SDK); core has 77, not "small or absent" |
| b. C225 exported-targets attached | 906 | absent | absent | 638 (most are static archives and headers in `_devel.tar`, which get no file component) | held |
| c. files one package lists / several | **775** / 2 | 0 / 0 | 0 / 0 | 2 / 0 | **failed**: 775, not ≈900 |
| c. with an edge to the package | 0 | 0 | 0 | 0 | held |
| c. incoming edges to files one package lists | 1,018. Largest: `libLLVM` 64 (`llvm@23.0.0git`), `libhsa-runtime64` 27, `libamd_comgr` 24, `librocm_sysdeps_z` 20 (`zlib@1.3.2`), `libclang-cpp` 17, `librocm_sysdeps_ncursesw` 16, `libamd_smi` 14, `librocm_sysdeps_zstd` 13 | — | — | — | — |
| c. `libamdhip64` | **not among the files one package lists**: `hip` and `hip-lang` both export `lib/libamdhip64.so.7.14.60850-1b2a555677` at 7.14.60850 (`sdk/lib/cmake/{hip,hip-lang}/*-targets-release.cmake:12` in the fixture capture). One of the 2 "several" files. | — | — | — | **failed**; FR-010 revised (below) |
| d. bundled beside a same-named record | **19** pairs | 0 | 0 | 1 (`flatbuffers` in `flatc`) | **failed** (3–10 predicted) |
| e. unscoped nested in test containers | **480** | 1 | 0 | 0 | held (≥435) |
| e. nested in runtime containers | 94 | 66 | 1 | 1 | held |
| f. `librocm_sysdeps_*` | 34 files, **23 listed**, 11 unlisted; every one has a verdef `AMDROCM_SYSDEPS_1.0…` | 32 files, **0 listed** (the core wheel ships no records) | 0 | 0 (inside the tar) | SDK held; core: the libraries are there but nothing reaches them |
| g. manifest | `share/therock/therock_manifest.json`; release `7.14.0a20260612`, commit `4230b2b5`; 10 submodules | `_rocm_sdk_core/share/therock/therock_manifest.json`; release `10.1.0`, commit `b324869f`; 11 submodules (adds `rocm-docs`) | absent | absent | held |
| g. ELF files / matching a submodule path / with source paths matching none | 1,705 / 938 / 172 | 282 / 61 / 47 | 25 / — / 17 | 0 on disk | held |
| g. build paths `/build/<domain>/<subproject>/` | `core/clr` 674, `math-libs/rocRAND` 40, `ml-libs/hipDNN` 24, `profiler/rocprofiler-systems-examples` 21, … | `third-party/sysdeps` 24, `compiler/amd-llvm` 11, `debug-tools/rocgdb` 7, … | `core/clr` 7, `math-libs/BLAS` 3, … | — | held |

**h. Per submodule (SDK):**

| submodule | binaries | without a package | packages | FR-007 case |
|---|---|---|---|---|
| `rocm-libraries` | 722 | 121 | 17 (hipcub 47, hipblaslt 44, rocblas 15, …) | several |
| `rocm-systems` | 182 | 134 | 16 (amd_smi, hip, hip-lang, hiprtc, hsa-runtime64, rccl, …) | several |
| `llvm-project` | 27 | 20 | 2 (`flang@23` 6, `llvm@23.0.0git` 1) | several |
| `rocgdb` | 7 | 7 | 0 | none |
| `half`, `rocm-cmake`, `HIPIFY`, `spirv-llvm-translator`, `libhipcxx`, `amd-mesa` | 0 | 0 | 0 | none |

Held, except `llvm-project`: predicted one or none, measured several. In the core wheel, `rocm-systems` 34, `llvm-project` 20 and `rocgdb` 7 binaries, all without a package (case none).

**Consequences:**
- **FR-010 is revised.** `libamdhip64` (#1894's file) is attributed by two packages of one release, so "exactly one package" would leave #1894's own case without an edge. The rule becomes: the file depends on every package that attributes it when they all state one version. Packages that state different versions contradict each other, so the file gets no edge and is counted.
- **The wheels split records from binaries.** pkg-config and CMake files ship in the devel wheel's tar; libraries and programs ship in core and libraries. A per-wheel scan cannot join them. Only the SDK tree holds both.
