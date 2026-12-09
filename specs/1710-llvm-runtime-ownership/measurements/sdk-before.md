# SDK predictions (T005)

Base numbers are in `base.md` (`main` `02d303b1`, local SDK copy). These are written before any production change. The static-library count is added at T012, from the new reader, before it is wired in.

| Measure | Base | Predicted after |
|---|---|---|
| versionless packages | 0 | **2**: `pkg:generic/amddevicelibs`, `pkg:generic/openmp` |
| components depending on `amddevicelibs` | 0 | **64** (70 files; 6 identical pairs folded by spec 1709) |
| components depending on `openmp` | 0 | **1** (the `libomp.so` component, which also stays listed by `llvm-project`) |
| directories given no versionless package by a guard | – | **4**: `mxDataGenerator`, `rocprofiler-systems` (unread version file, #1919); `amd-dbgapi`, `utf8_range` (versioned record of the same name) |
| hand-written configs read with a self-derived prefix | 0 | **3**: `AMDDeviceLibs` (70 locations), `rocprofiler-sdk` and `rocprofiler-sdk-tests`. The latter two derive `<name>_CMAKE_DIR` but name locations through `<name>_ROOT_DIR`, or through `set_property`, which is not read, so they contribute 0 attached. |
| `lib/llvm` components with no owner (no edge, no listing) | 129 | 129 − 64 − (static runtimes attributed, T012) − 0 (`libomp` was already listed) |
| static libraries listed by `llvm-project` | 0 | T012 |
| bundled-tree components under static libraries | 0 | T012; spec 1534's tree rules, SDK-wide |
| searches pairing with a new package | – | C243 `in-tree` names `amddevicelibs` and `openmp`. If those searches already make versionless `cmake-find-package` components (as `search_pairs_versionless` showed at T004), they merge with the new packages. The base document has no component named either, so **no merge is predicted**. |
| CycloneDX size | 17,924,335 | +small (2 components, ~65 edges, plus T012's) |
| time | branch 52.1 s median (spec 1709) | within the base's spread; the region read is seeks inside files already open for hashing |

## T012: static libraries, predicted with the new reader before wiring it in

`static_lib::string_region` plus spec 1534's `embedded_paths::extract_with` (submodule `compiler/amd-llvm`, no package names), run as the `#[ignore]` probe `s1710_probe_static_runtimes` over the local SDK.

**The 61 unowned static runtimes under `lib/llvm`:**

| | Count |
|---|---|
| attributed to `compiler/amd-llvm` | **28**: 23 in `clang/23/lib/linux`, 3 in `clang/23/lib/x86_64-unknown-linux-gnu`, 2 in `lib` |
| with paths but no submodule (headers or toolchain only) | 4: three compiler-rt `*_cxx`/`xray-profiling` archives, `libunwind.a` |
| no path in any read section | 29: 20 compiler-rt, 9 device archives |

**SC-002 is therefore predicted at 28, not 54.** The 54 counted raw bytes, debug sections included, which the rule does not read (research R3).

**All 820 static libraries** (29 s for the probe):
- **Attributed to `compiler/amd-llvm`:** 43, all under `lib/llvm`. The other 15 are already owned by an LLVM record. Spec 1705's join then gives those records `llvm-project`'s pinned source (`git+…llvm-project.git@52226beb…`). **Predicted:** the `llvm`, `clang` and/or `mlir` records gain that reference; which ones is counted after.
- **Bundled-tree components:** **77**, all in `lib/rdc/grpc/lib`: abseil-cpp (28), grpc (43), protobuf (3), boringssl (2, via spec 1687's alias), re2 (1). This is the same evidence their shared counterparts (`rdcd`, `librdc_client.so`) already yield, per clarification Q2.
- **No other static library carries a path in a read section.**
