# SDK after (T016)

`waybill-1710` (branch head), same local SDK copy and flags as `base.md`. The counts come from `sdk_query.jq` over both CycloneDX documents; sizes come from spec 1709's `sdk_measure.sh`.

| Measure | Predicted (`sdk-before.md`) | Measured | |
|---|---|---|---|
| versionless packages | `amddevicelibs`, `openmp` | `amddevicelibs`, `openmp` | held |
| components depending on `amddevicelibs` | 64 | 64 | held |
| components depending on `openmp` | 1 | 1 (`libomp.so`) | held |
| `lib/llvm` runtime components with no owner and no listing | 129 − 64 − 28 = 37 | **37** | held |
| static runtimes listed by `llvm-project` | 28 (T012) | 28 | held |
| bundled trees under static libraries | 77 | **73** | explained (1) |
| records newly given `llvm-project`'s source | `llvm`, `clang` and/or `mlir` | **none** | explained (2) |
| directories guarded | 4 | **2** | explained (3) |
| self-deriving package configs read | 3 | **19** | explained (4) |
| C225 `file-package-edges.added` | +65 | 925 → 990 (+65) | held |
| C243 in-tree searches pairing | 2 | `in-tree` [`amddevicelibs`, `openmp`] → []; `paired.installed` 194 → 196 | held |
| components | | 3,907 → 3,982 (+2 packages, +73 bundled trees) | |
| CycloneDX / SPDX 2.3 / SPDX 3 size | small | 17,924,335 → 18,319,546 (+2.2%) / 15,082,898 → 15,140,948 (+0.4%) / 21,401,498 → 21,475,262 (+0.3%) bytes | |

**Explanations:**

1. **Bundled trees, 73 not 77.** The T012 probe counted every tree a static library's paths name. Four of those are named like their own library, and the library is listed by that package's record: `protobuf` in `libprotobuf.a`, `libprotobuf-lite.a` and `libprotoc.a` (`protobuf@31.1.0`), and `re2` in `libre2.a` (`re2@9.0.0`). Spec 1705's `join_bundled` joins a nested tree to a same-named record that lists its container, removes the nested copy, and records C227 `{"bundled": true}` on the record. Both records now carry that C227: existing behaviour, applied to static libraries as to shared ones.
2. **No record newly sourced.** The 15 static libraries attributed to `llvm-project` that a record already owns all belong to `flang@23` (`libFIR*`, `libFortran*`, `libHLFIR*`, `libMIF*`, `libFlang*`). `flang` already had `llvm-project`'s source from its shared libraries. The prediction named `llvm`, `clang` and `mlir` without checking which records own those files.
3. **Two guarded directories, not four.** Base C225 `no-package-version` was 7: `openmp` 1 and 6 in `mxDataGenerator` and `rocprofiler-systems`, which are now `version-file-present` 6 (#1919; the key was `unread-version-file` in this run's binary, renamed at T017). `amd-dbgapi` and `utf8_range` were never among the 7: spec 1532's same-prefix, same-name rule already attaches them to their pkg-config records. T005 listed directories without version files without checking which locations were unattached.
4. **19 configs read, not 3.** "Read" counts every package config that derives a variable from `${CMAKE_CURRENT_LIST_FILE}`. That is a common idiom (`<name>_CMAKE_DIR`) in configs that name no location, which is how these 16 read and contribute nothing. `package-config.locations` is 70, all `AMDDeviceLibs`, all versionless.

**C225 `embedded-paths`, base → after:**
- **`read`** 1,762 → 1,697 (−65): the 64 bitcode components and `libomp` now have an owner, so this step skips them, as it does any binary a record already holds.
- **`with-paths`** 1,014 → 1,045 (+31): 32 `lib/llvm` static runtimes with paths, minus `libomp`.
- **`submodule`** 165 → 192 (+27): 28 static runtimes, minus `libomp`, now owned by `openmp`.
- **`no-versioned-match`** 70 → 74 (+4): the 4 paths-only static runtimes.
- **`static-libraries`:** 63.

**Not moved, as predicted:** the five LLVM files with no usable evidence, and the 12 soname stand-ins.

## Time (`sdk_timing.sh`, alternating base and branch, 3 runs each)

    base run 1: 45.5 s  discover_ms=5183 prepare_wall_ms=8748 
    branch run 1: 53.6 s  discover_ms=9225 prepare_wall_ms=10490 
    base run 2: 49.7 s  discover_ms=5837 prepare_wall_ms=9845 
    branch run 2: 53.1 s  discover_ms=9192 prepare_wall_ms=10256 
    base run 3: 49.5 s  discover_ms=5889 prepare_wall_ms=9927 
    branch run 3: 52.5 s  discover_ms=9300 prepare_wall_ms=10029 

- **Discovery:** 5.2–5.9 s → 9.2–9.3 s, about **+3.4 s**. This is reading the members' read-only sections of all 820 static libraries on up to 8 threads (the single-threaded T012 probe took 29 s over the same files). It covers the 1.76 GB `libdevice_conv_operations.a` too, through the read cache.
- **Wall time:** medians 49.5 s → 53.1 s (**+3.6 s, +7%**). The branch's 52.5–53.6 s is outside the base's 45.5–49.7 s.
- **SC-005:** measured and stated rather than within noise. Every library is read, owned ones included, because the owned ones carry the findings their records' sources and the gRPC bundled trees come from.
