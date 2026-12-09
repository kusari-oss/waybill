# SDK after (spec 1711, T023)

Branch build after US1–US4 (working tree on top of `6236c252`), same SDK copy and command as `base.md`; one run (57.3 s wall; timing is T024).

## Hashes — held

| | Base | Predicted | After |
|---|---|---|---|
| `file-sha256` components with no hash, CycloneDX / SPDX 2.3 / SPDX 3 | 1,868 / 1,868 / 1,868 | 0 / 0 / 0 | **0 / 0 / 0** |
| hash equal to its PURL's digest | 824 of 824 | 2,692 of 2,692 | **2,692 of 2,692** (`elf` 1,668, `clang-offload-bundle` 109, `llvm-bitcode` 91, `ar` 820, `archive` 4) |
| CycloneDX components with a hash | 928 of 3,982 | 2,796 of 3,984 | **2,796 of 3,984** |
| file-tier components | 104 | 104 | **104** (none shares a binary's hash) |

## CMake — held

- **New components:** `pkg:generic/mxdatagenerator@0.1.0` (C55 `cmake-package-version`, no C261), and `pkg:generic/rocprofiler-systems@1.7.0` with C261 = `lib/cmake/rocprofiler-systems/rocprofiler-systems-config.cmake`. C261 is on exactly 1 component. No component was removed.
- **`exported-targets`:** `version-file-present` 6 → **5** (rdc's 5 remain), `no-package-version` 6 → **5**, `attached` 906 → **907**; others unchanged.
- **`cmake-version`:** read 84 → **86**, emitted 75 → **77**. `skipped` unchanged (computed-version 9). `file-package-edges.added` 990 → **991**.
- **Edges added:** 2. `librocprof-sys-user.so.1.7.0` → `rocprofiler-systems@1.7.0` (the export set's location), and the root → `mxdatagenerator@0.1.0`. The root edge is how every header-only record with no file is reached; the base root already depended on `hipcub@4.4.0`, `rocprim@4.4.0` and `nlohmann_json@3.12.0` the same way. No edge removed.

## Prediction misses

### 1. C225 `embedded-paths` (predicted unchanged)

| key | Base | After |
|---|---|---|
| `read` | 1,697 | 1,696 |
| `attributed` | 605 | 629 |
| `submodule` | 192 | 168 |
| `header-only` | 57 | 58 |
| `no-versioned-match` | 74 | 73 |

**Cause, measured** with `embedded_paths_probe.sh`: base and branch built in separate worktrees, with a temporary `eprintln!` at the classification in `resolve.rs`, both scanned. Of 1,045 classified binaries, 25 changed:
- **24** went from `m=0 sub=true` (attributed to the TheRock `rocm-systems` submodule, spec 1705) to `m=1`: their compiled source paths name `rocprofiler-systems`, which now has a versioned record, so spec 1534 attributes them to it. They are `bin/rocprof-sys-{attach,avail,causal,instrument,run,sample}`, `lib/librocprof-sys-rt.so.1.7.0`, four `libpyrocprofsys` extensions, and 13 programs in `share/rocprofiler-systems/examples/`. In the document they move from the `rocm-systems` submodule component to `rocprofiler-systems@1.7.0`, which also takes the submodule's `vcs` reference (spec 1705's join).
- **1**, `lib/librocprof-sys-dl.so.1.7.0`, went from `no-versioned-match` to `header-only`: its only `rocprofiler-systems` paths are headers, now of a versioned package.
- **`read` −1**: `librocprof-sys-user.so.1.7.0` is now in a package's evidence (the export set's location), so it is no longer examined.

R7 missed this because it did not consider that a new versioned record changes spec 1534's name-based attribution.

**Not explained:** `lib/librocprof-sys.so.1.7.0` matched one package in both runs (`m=1`, same flags), but the package changed from `rocprofiler-sdk@1.3.1` (base) to `rocprofiler-systems@1.7.0` (after). The library is rocprofiler-systems' own, by name and path, so the new owner is the more plausible one. Why the match moved rather than becoming `shared` was not traced.

### 2. Size (predicted +1% to +2% per format)

| | Base (B) | After (B) | Change |
|---|---|---|---|
| CycloneDX | 18,320,352 | 18,628,735 | +1.68% |
| SPDX 2.3 | 14,859,281 | 15,196,675 | **+2.27%** |
| SPDX 3 | 20,518,341 | 20,907,260 | +1.90% |

SPDX 2.3 exceeds the estimate. Its `checksums` entry (`{"algorithm": "SHA256", "checksumValue": …}` at package indentation) is about 180 bytes, and 1,868 × 180 ≈ 336 kB is 2.27% of a 14.9 MB document. The estimate assumed CycloneDX's entry size for every format.

## Timing (T024, SC-008)

Spec 1709's `sdk_timing.sh`, 3 runs each, base and branch alternating, CycloneDX only, same host (`environment.md`):

| | min | median | max |
|---|---|---|---|
| base `d26b5360` | 50.5 s | 51.7 s | 51.8 s |
| branch | 47.1 s | 51.7 s | 52.0 s |

Medians are equal; the spread (base 1.3 s, branch 4.9 s) exceeds any difference. No new hashing or file read was added (the digest is the one discovery already computed), and none shows. Raw lines:

```
base run 1: 50.5 s  discover_ms=10771 prepare_wall_ms=9851
branch run 1: 47.1 s  discover_ms=9478 prepare_wall_ms=8686
base run 2: 51.8 s  discover_ms=8953 prepare_wall_ms=10502
branch run 2: 52.0 s  discover_ms=9025 prepare_wall_ms=10303
base run 3: 51.7 s  discover_ms=9121 prepare_wall_ms=10527
branch run 3: 51.7 s  discover_ms=9407 prepare_wall_ms=10239
```
