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
