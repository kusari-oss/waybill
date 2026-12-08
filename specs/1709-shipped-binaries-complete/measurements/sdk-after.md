# SDK after (T016)

## Predictions (written before the run)

Same scan as T002 (`sdk_measure.sh`), at the branch after US1–US3.

| Measure | Before (T002) | Predicted after |
|---|---|---|
| `dynamic-linkage` stand-ins | 24 | **12**: the 12 shipped ones gone, the 12 external ones unchanged |
| stand-ins naming a file shipped in the tree | 12 | **0** |
| `ar` static-library components | 0 | **822**, minus any under a test-input directory (predicted 0 there) |
| static libraries with an edge to a versioned package | 0 | **758** (the listed ones), fewer where listing records state different versions |
| components sharing a `file-sha256` | 79 over 36 | **0**: every group is in one directory, so it folds (79 - 36 = 43 components fewer) |
| `soname-resolution` annotations | 0 | 0 (no ambiguous soname is known) |
| components | 3,142 | 3,142 - 12 + 822 - 43 = **3,909** |
| CycloneDX size | 16,453,535 | +6 to 10% (research R6) |
| scan time | 62 s | within noise; archives are hashed, not parsed |

The INFO line should report `sonames_resolved_soname` > 0, `static_libraries` = 822 and `copies_folded` = 43.

## Measured (`waybill-1709`, final branch binary, local SDK copy)

| Measure | Predicted | Measured | |
|---|---|---|---|
| `dynamic-linkage` stand-ins | 12 | 12 (all external: `ld-linux-x86-64.so.2`, `libatomic`, `libc`, `libdl`, `libgcc_s`, `libgfortran`, `libm`, `libnuma`, `libpthread`, `libquadmath`, `librt`, `libstdc++`) | held |
| stand-ins naming a shipped file | 0 | 0 | held |
| (binary, soname) pairs resolved by `DT_SONAME` | > 0 | 52 | held |
| ambiguous sonames | 0 | 0 | held |
| static-library components | 822 | **820** | explained: two pairs of identical archives in one directory fold (`libclang_rt.hwasan_{aliases_,}cxx-x86_64.a`, grpc's `libutf8_{range,validity}.a`) |
| static libraries with a package edge | 758 | **755** | explained: grpc's `libcares.a` and `libre2.a` are each listed by two records stating different versions (grpc 1.78.1 and c-ares 1.34.5 / re2 9.0.0), so spec 1705's single-version rule withholds the edge (by design); the two `utf8` archives are one component with one edge |
| components sharing a `file-sha256` | 0 | 0 | held, after a fix (below) |
| copies folded | 43 | **45** | explained: the base's 36 groups (43 extra components) plus the two archive pairs, which did not exist as components before |
| components | 3,909 | **3,907** | = 3,142 − 12 + 820 − 43 |
| CycloneDX / SPDX 2.3 / SPDX 3 size | +6–10% CDX | 17,924,335 (+8.9%) / 15,082,898 (+16.8%) / 21,401,498 (+17.3%) bytes | held for CycloneDX |

**Found on the first after-run, fixed:** 8 hashes still shared 16 components. Six pairs were GPU bitcode files (`oclc_isa_version_<n>.bc` and their `-generic` twin), which take the device-code path, and two pairs were static libraries, which have their own loop. Both paths now fold (`CopyFold`), with a test (`s1709_us3_copies_of_static_libraries_and_bitcode_fold`).

## Time (`sdk_timing.sh`, alternating base and branch, 3 runs each)

The first branch build hashed static libraries serially. Discovery took 10.8 / 11.2 / 11.0 s against the base's 2.3 / 1.1 / 1.1 s: 4.26 GiB in 822 files, about 450 MB/s. They are now hashed on up to 8 threads:

    base run 1: 45.8 s  discover_ms=1062 prepare_wall_ms=9357 
    branch run 1: 52.1 s  discover_ms=5785 prepare_wall_ms=11387 
    base run 2: 55.0 s  discover_ms=1428 prepare_wall_ms=10014 
    branch run 2: 53.0 s  discover_ms=6016 prepare_wall_ms=11270 
    base run 3: 51.8 s  discover_ms=1350 prepare_wall_ms=9837 
    branch run 3: 48.3 s  discover_ms=6081 prepare_wall_ms=10942 

- **Discovery** (which also covers spec 1683's archive hashing): about +4.7 s. That is the cost of reading 4.26 GiB, which hashing requires.
- **Wall time:** medians 51.8 s (base) and 52.1 s (branch), within the base's own spread (45.8–55.0 s).
