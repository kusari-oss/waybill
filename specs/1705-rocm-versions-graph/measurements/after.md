# After: SC-001 to SC-005 on the SDK and three wheels

Run [47983310033](https://github.com/kusari-sandbox/waybill-fixture-therock-sdk/actions/runs/47983310033): waybill `b501c243` against the base `0328ccb0`, fixture commit `3471437`, the inputs of `baseline.md` (each wheel's sha256 enforced). One scan each; the times are not a measurement.

`b501c243` predates one fix the run itself found (US2, below). The run is repeated at the PR's head.

## SDK

| | base | after | prediction (`baseline.md`, `manifest.md`, `sysdeps.md`, `bundled.md`) | |
|---|---|---|---|---|
| components | 3,132 | 3,142 | — | |
| commit-pinned | 0 | **11** (TheRock and its 10 submodules) | 11 | held |
| packages with a pinned source (`vcs` `git+<repo>@<pin>`) | 0 | **34** | 35 | failed by one |
| C225 `no-versioned-match` | 223 | **70** | ≤60 | **failed** (70) |
| C225 `submodule` (attributed to their submodule) | — | 165 | — | |
| C225 `header-only` | 69 | 57 | — | 12 header-only binaries matched a submodule through compiled sources |
| file → package edges (C225 `file-package-edges`) | — | **170 added, 0 ambiguous** | — | |
| files one package lists, with an edge | 0 of 775 | 169 of 775 | — | the other ~605 are embedded-path attributions, which FR-010 leaves out (170 + 605 = 775) |
| renamed libraries listed by a record, with an edge | 0 of 23 | 22 of 23 | 23 | **failed**: zlib (below) |
| bundled trees joined / candidates | — | 2 / 9 (7 `container-not-listed`, 2 `several-records`) | 2 / the rest | held |
| nested PURLs whose copies all sit in non-runtime containers | — | **0** | — | see SC-005 |
| scan time | 41.0 s | 24.2 s | | one run each |

**zlib, found by this run.** The SDK ships two identical copies of `librocm_sysdeps_z.so.1.3.2`, under `lib/rocm_sysdeps/lib/` and `lib/rdc/grpc/lib/rocm_sysdeps/lib/`, each beside a `zlib.pc`. The record's name is `zlib`; the library is `libz`, so no name match reaches the file. The rule specific to the renamed libraries then named it a versionless `zlib` beside `zlib@1.3.2`. It was reproduced locally from synthetic files. Fixed in `6fe8edbe`: the file depends on the tree's records of the upstream name when they state one version. Test `s1705_us2_a_renamed_library_reaches_its_record_by_upstream_name`, mutation M15.

**SC-005.** All 480 unscoped components nested in test binaries belong to 4 PURLs whose copies disagree:
- **abseil-cpp, fmt, ptl:** also compiled into runtime libraries (rocprofiler-sdk, rocpd, rccl). They are shipped, so they stay unscoped, correctly.
- **googletest:** 435 copies in test-scoped binaries and 10 in binaries the test-scope pass (spec 1533) does not mark: `bin/hipblaslt-test`, `bin/hipfft-test`, `bin/rocfft-test`, `bin/rccl-UnitTests`, `bin/rocblas-bench`, `bin/rocblas-gemm-tune`, `bin/hipsparse-bench`, `share/rdc/rdctst_tests/rdctst`, and rdctst's own `libgtest.so` / `libgtest_main.so`. Every one is a test or benchmark program no installed CTest file or test package declares. googletest stays unscoped because of that gap, not because it ships. Filed separately.

## Core wheel

| | base | after |
|---|---|---|
| commit-pinned | 0 | **12** (TheRock and 11 submodules) |
| C225 `no-versioned-match` | 77 | **26** (51 attributed to a submodule) |
| renamed libraries named | 0 | **20** versionless upstream components (no record ships in this wheel). Predicted 21: `dw` → `libdw` is not among them. Not checked; possibly already identified otherwise. |

## Libraries and devel wheels

- **Libraries:** unchanged (no manifest, no records).
- **Devel:** 1 file → package edge, 1 bundled tree joined (`flatbuffers` in `flatc`). Its binaries are inside `_devel.tar`, so the census reads none on disk.
