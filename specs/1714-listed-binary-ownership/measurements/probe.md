# Reader probe (spec 1714)

`s1714_probe` (`waybill-cli/src/scan_fs/binary/probe_1714.rs`) runs the binary reader's own `scan_binary` and `embedded_paths::extract_with` over a list of files. The base run below covers the 179 unowned runtime host binaries of `base.md` T001. Submodule paths come from the SDK's `therock_manifest.json`; the package-name set is empty, so no file is attributed to a package here.

## Base run

| Result | Files |
|---|---:|
| no-paths | 54 |
| paths-no-match | 46 |
| toolchain-only | 43 |
| no-scan | 36 |

| Group | Files | Results |
|---|---:|---|
| `lib/llvm` | 37 | no-scan 32; no-paths 3; paths-no-match 1; toolchain-only 1 |
| `bin` | 34 | paths-no-match 15; toolchain-only 10; no-paths 9 |
| `lib/rocm_sysdeps` | 23 | no-paths 12; paths-no-match 8; no-scan 3 |
| `share/hip` | 22 | toolchain-only 22 |
| `lib/rocprofiler-systems` | 20 | no-paths 11; paths-no-match 9 |
| `share/rocprofiler-systems` | 11 | no-paths 11 |
| `lib` | 11 | no-paths 6; paths-no-match 3; toolchain-only 2 |
| `lib/roctracer` | 3 | toolchain-only 3 |
| `lib/hipdnn_plugins` | 3 | toolchain-only 2; paths-no-match 1 |
| `share/rdc` | 2 | paths-no-match 2 |
| `lib/rocsparse` | 2 | paths-no-match 2 |
| `libexec/hipblaslt-samples` | 2 | toolchain-only 2 |
| `share/hipblaslt` | 1 | no-paths 1 |
| `lib/rdc` | 1 | no-scan 1 |
| `lib/rocprofiler-sdk` | 1 | paths-no-match 1 |
| `lib/rocrtst` | 1 | no-paths 1 |
| `lib/python3.10` | 1 | paths-no-match 1 |
| `lib/python3.11` | 1 | paths-no-match 1 |
| `lib/python3.12` | 1 | paths-no-match 1 |
| `lib/python3.13` | 1 | paths-no-match 1 |
| `lib/rocfft` | 1 | toolchain-only 1 |

No file of the 179 has a submodule finding: each one the reader places under a submodule is already listed by it, which is why it is not among the unowned.

## After run (T023)

The probe now also prints `sole_tree` (the chain, `>`-joined) and `sysdeps_dir`. It was run over the same 179 files with the same 10 submodule paths from the SDK's manifest, at commit `48467c8e` (all four stories).

**`sole_tree`, 16 files:**

| Chain | Files | Predicted at T004 |
|---|---:|---|
| `rocprofiler-systems>dyninst` | 10 (the Dyninst libraries) | yes |
| `rocprofiler-systems>timemory>gotcha` | 1 (`libgotcha.so.2.4.2`) | yes |
| `rocprofiler-sdk>gotcha` | 1 (`libgotcha.so.3.0.0`) | **no**: T004 said a record attributes it |
| `build>fftw3` | 2 (`libfftw3_threads`, `libfftw3f_threads`) | **no** |
| `build>googletest` | 2 (`share/rdc/rdctst_tests/libgtest`, `libgtest_main`) | **no** |

**Why T004 missed five:**
- T004 looked only at the eleven `external/` builds the spec's input named. FR-010 covers every marker, and `_deps` and `third_party` reach four more.
- Its claim that a record attributes `libgotcha.so.3.0.0` was wrong. In T001's document the file has no `dependsOn` edge and carries `unowned-binary`, and it is among the 179.

**Predictions for T025, made now and from waybill's own base reachable set** (`base-unreachable.txt`; `rocprofiler-systems@1.7.0` is unreachable, `rocprofiler-sdk@1.3.1` reachable):
- **The 11 rocprofiler-systems builds** are contained in `rocprofiler-systems@1.7.0`, and are `contained-in-orphan`.
- **`libgotcha.so.3.0.0`** is contained in `rocprofiler-sdk@1.3.1`, and is reachable with no orphan reason.
- **The four `build>…` files** have project `build`, which names no record. They stay top-level with `unrecorded-vendoring-project`, where they had `unowned-binary`. That is a closer reason, though "build" is the build directory, not a project: for `_deps/<x>-src` the directory before `_deps` names the build, as CMake lays it out.

**`sysdeps_dir`, 8 files:**
- `libnl` ×6: attributed to their records by US2's `-l` first, so `name_sysdeps` skips them.
- `elfutils` ×1: `libasm.so`, as predicted (SC-004).
- `expat` ×1: `lib/rocm_sysdeps/bin/xmlwf`. It is not a `librocm_sysdeps_*` file, so it is not named (contract).
