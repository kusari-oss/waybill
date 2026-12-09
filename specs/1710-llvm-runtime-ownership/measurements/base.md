# Base measurement (before the spec)

`main` `02d303b1` (spec 1709 landed), release build, `--offline sbom scan` of the local sha256-verified ROCm SDK copy (gfx1150 `7.14.0a20260612`), `--root-name rocm-sdk-gfx1150 --root-version 7.14.0a20260612`. Queries: `jq` over the CycloneDX document, and `strings` for evidence the scan does not yet read.

## `lib/llvm` binary components: 845

| Kind | Count | With an edge to an LLVM record |
|---|---|---|
| static libraries | 686 | 626 |
| programs | 68 | 65 |
| shared libraries | 27 | 12 |
| device bitcode | 64 | 0 |

The edges are to `mlir` 414, `llvm` 144, `clang` 104, `flang` 34 and `lld` 7, all CMake records at `23.0.0git` (`flang` `23`).

## The 142 without an edge

| Group | Count | Today |
|---|---|---|
| OpenMP: `libomp` (folded with `libgomp`, `libiomp5`), `libomptarget`, `libLLVMOffload`, `libarcher` | 4 | **attributed**: listed on the TheRock `llvm-project` submodule component (spec 1705) by `compiler/amd-llvm/` source paths |
| compiler-rt shared libraries, `lib/clang/23/lib/linux` | 9 of 10 | **attributed**, as above |
| device-library bitcode, `amdgcn/bitcode` | 64 (70 files) | none. `lib/cmake/AMDDeviceLibs/AMDDeviceLibsConfig.cmake` (hand-written, own prefix variable `AMD_DEVICE_LIBS_PREFIX`) names all 70 as `IMPORTED_LOCATION`. There is no version file. The bitcode carries only the compiler stamp. |
| static runtimes (compiler-rt, device runtimes, `libunwind.a`, `libc++abi.a`, `libarcher_static.a`) | 60 (61 files) | none. **54 files carry `compiler/amd-llvm/…` source-file paths** in their bytes, but static libraries are never read past their headers (spec 1709). 7 carry none. |
| `libunwind.so` | 1 | none: its two paths are `.hpp` source headers, header-only under spec 1534 |
| compiler-rt shared library | 1 | none |
| programs: `clang-build-select-link`, `llvm-omp-kernel-replay`, `llvm-offload-device-info` | 3 | none; no paths |

**OpenMP's CMake package** (`lib/cmake/openmp`): `openmpTargets-release.cmake` names `lib/libomp.so`, and there is no `ConfigVersion` file. It counts in C225 `exported-targets.no-package-version` (7 locations across the tree).

## Version evidence, and its traps

- **The compiler stamp** "AMD clang version 23.0.0git (…llvm-project.git 52226beb…+PATCHED…)" is in every LLVM runtime and in non-LLVM libraries. It names the compiler, not the owner (#1914).
- **`libomp.so`** says "LLVM OMP version: 5.0.20140926": the OpenMP runtime interface version, not a release.
- **Sonames** `libomptarget.so.23.0git` and `libLLVMOffload.so.23.0git` carry LLVM's version.
- **The device libraries** carry no version of their own.

## Not in scope, counted

- `bin/` holds 246 unowned programs: about 219 with test, example or benchmark names (inference by name; #1913) and about 27 products.
- Other packages' GPU code objects: `share/rocrtst` 273, `lib/rocblas` 75, `lib/hipblaslt` 50, … (#1807).
