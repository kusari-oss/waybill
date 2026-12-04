# Census (spec 1686, T001, T003)

## The SDK's discovery scripts (FR-001a)

**Probe:** `catch_discovery.py`, sha256 `2201a388…74956d8`, byte-identical to the fixture repository's `census/catch_discovery.py` at `18fbf8e`. It reads files only, runs nothing, and evaluates no CMake.

**Input:** the ROCm SDK fixture `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` (`versionId nC_zQeaccuo2uqpYvvLJV2rismYLhW5t`). This is `measure-full`'s pin, through `census-catch.yml`'s defaults. CI only.

| Run | Probe commit | Result |
|---|---|---|
| 47236988461 | `549cf99` | **Superseded.** It took the executable's name from the script's file name (`RTC-b12d07c` from `RTC-b12d07c_include.cmake`). That name carries a hash suffix and names no file, so the run reported 0 executables. The zero came from the probe, not the tree. |
| 47237354993 | `18fbf8e` | **The measurement.** 2026-12-04T00:37:21Z; `catch.json` sha256 `ec68acdb…46843be`. |

**Run 47237354993:**
- **One CTest file holds `include()` lines:** `share/hip/catch_tests/CTestTestfile.cmake`, with 54 `include(script/<S>_include.cmake)`, all 54 scripts present.
- **One shape.** Every script has exactly one `TEST_EXECUTABLE`, of the form `${EXE_PATH}/<name>`. Once the script name and the executable name are abstracted, all 54 are the same text, beginning:
  ```cmake
  file(REAL_PATH ${CMAKE_CURRENT_LIST_FILE} FULL_FILE_PATH)
  get_filename_component(CTEST_CURRENT_DIR ${FULL_FILE_PATH} DIRECTORY)
  file(REAL_PATH ${CTEST_CURRENT_DIR}/.. EXE_PATH)
  ```
  The `TEST_EXECUTABLE` sits inside a `catch_discover_tests_impl(...)` call.
- **Each names one existing ELF file:** `share/hip/catch_tests/<name>`, 54 of 54, 0.485 GB. None is missing, and none is named twice.
- **Not every executable is named:** of the 78 ELF files under `catch_tests/` (0.505 GB), 24 are named by no script.

**Joined with spec 1534's census** (`specs/1534-embedded-path-attribution/measurements/census.json`, by path):
- **#1574's population:** 56 binaries (0.488 GB) have embedded source paths only under `hip-tests`. The 54 named here are all among them.
- **The other 2** carry `hip-tests` paths but are named by no script: `hipSquareGenericTargetOnly` and `hipSquareGenericTargetOnlyCompressed`. Only option A would reach them.
- **The remaining 22 helpers** carry no project path at all.
- **No binary** mixes `*-tests` paths with another project's.

**The 24 helpers no script names** stay unscoped (FR-006):

```
ChkPtrdiff_t_Exe chkUUIDFrmChildProc_Exe chkUUIDInGrandChild_Exe getDeviceCount
getUUIDfrmRocinfo hipDeviceGetP2PAttribute_exe hipDeviceSetGetScratchExe
hipGetFuncBySymbol_exe hipGetLastErrorEnv_Exe hipMemAdviseTstAlignedAllocMem
hipPeekAtLastErrorEnv_Exe hipSquareGenericTargetOnly hipSquareGenericTargetOnlyCompressed
hipStreamLegacy_exe multipleUUID printfFlagsNonHost_exe printfFlags_exe
printfLength_exe printfSpecifiersNonHost_exe printfSpecifiers_exe setEnvInChildProc
setuuidGetDevCount testhipModuleLoadUnloadFunc_exe uuidList
```

## Golden prediction (FR-001c, T003)

Checked 2026-12-04 at `main` `88f59aa9`:
- **Goldens carrying C226:** `grep -rl test-scope-coverage waybill-cli/tests/fixtures/public_corpus/` finds **0** files, across the 28 targets.
- **Corpus trees with a CTest file:** `find ~/.cache/waybill/corpus -name CTestTestfile.cmake` finds **0**. The one image target, `image-postgres16`, has no C226 in its golden either.

**Prediction:** **0 golden changes.** No golden carries C226, so the new `scoped` key appears in none of them, and no corpus tree holds an `include()` to resolve.
