# Base measurements (spec 1714, before any change)

## Environment

- **SDK:** ROCm SDK gfx1150 `7.14.0a20260612`, the local sha256-verified copy (`specs/1713-installed-tree-licences/measurements/environment.md`).
- **Binary:** built at `bd36ec61`, whose production code is that of `main` at `47599362`. `main` has since gained only test and configuration changes (`b77571a2`, `b677be48`).
- **Scan:** `--offline sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json`, no root named. This is the spec 1713 after-run (`specs/1713-installed-tree-licences/measurements/sdk-after.md`).
- **Queries:** `unowned.jq` and `listed_unowned.jq` beside this file, run on that CycloneDX document.

## Orphan reasons on listed binaries

- **3,293** components carry `waybill:orphan-reason` `unowned-binary`.
- **1,432** of them are binary file components that a package or a TheRock submodule lists in C227 `waybill:embedded-path-binaries` (`listed_unowned.jq`). Example: `bin/rocminfo`, listed by `pkg:github/rocm/rocm-systems@1b2a5556…`.
- **Why:** `generate/orphan_reason.rs` gives `unowned-binary` to any unreachable component produced by reading a binary, unless it is under test data or is an archive. A listing is not a graph edge, so a listed binary is unreachable, and the rule never consults C227.
- **Largest listers:** `rocthrust` 333, `rocm-systems` 84, `rocprim` 71, `rocrand` 54, `hipcub` 47, `llvm-project` 44, `hipblaslt` 43, `rocm-libraries` 34.
- **Invariant I7** requires every orphan to carry a reason, so removing the reason alone would fail it unless the binary becomes reachable.

## Unowned runtime host binaries: 179

`unowned.jq` counts binaries that are runtime, have no edge to a package with a version (or a declared absence of one), are listed by nothing, and are not GPU device code.

**How #1914's figure came about.** #1914 said "about 499". That counted only edges. A listing on a package (spec 1534) or on a submodule (spec 1705) is attribution too. An earlier version of this query counted listings on submodules only and gave 454.

### By what waybill's own reader finds

A throwaway ignored test ran `binary::scan::scan_binary` and `embedded_paths::extract_with` on each of the 179 files, with TheRock's 10 submodule paths and an empty set of package names. It was not committed; a committed probe is a plan task. The four kinds of result:
- `no-scan`: the file does not parse as an ELF, Mach-O or PE binary, such as static archives and bitcode;
- `no-paths`: no absolute source path in `.rodata` or `.data.rel.ro`;
- `toolchain-only`: only compiler-runtime paths;
- `paths-no-match`: paths that name neither a submodule nor, with the real name set, a package.

| Group | Files | Reader result |
|---|---:|---|
| `lib/llvm` | 37 | 32 no-scan, 3 no-paths, 1 paths-no-match, 1 toolchain-only. Spec 1710: no usable evidence. |
| `share/hip` (catch tests) | 22 | toolchain-only |
| `lib/rocprofiler-systems` | 20 | 11 no-paths, 9 paths-no-match |
| `lib/rocm_sysdeps` | 23 | 12 no-paths, 8 paths-no-match, 3 no-scan |
| `bin/` | 34 | 15 paths-no-match, 10 toolchain-only, 9 no-paths |
| `share/rocprofiler-systems/examples` | 11 | no-paths |
| `lib/` (top level) | 11 | 6 no-paths, 3 paths-no-match, 2 toolchain-only |
| others | 21 | `lib/roctracer` 3, `lib/hipdnn_plugins` 3, `share/rdc/rdctst_tests` 2 (`libgtest`, `libgtest_main`), `lib/rocsparse` 2, `libexec/hipblaslt-samples` 2, `lib/python3.1x` 4 (`libpyrocpd`), and singles |

### pkg-config link names

- **The records:** the tree's own `libnl-3.0.pc`, `libnl-genl-3.0.pc`, `libnl-idiag-3.0.pc`, `libnl-nf-3.0.pc`, `libnl-route-3.0.pc`, `libnl-xfrm-3.0.pc`, `libcap.pc` and `libpsx.pc` (all in `lib/rocm_sysdeps/lib/pkgconfig/`) state `Libs: -L${libdir} -l<x>`.
- **11 of the 179 match by file name:** `lib<x>.so` (a link to `librocm_sysdeps_<x>…`) or `lib<x>.a` in that `libdir`. They are the six libnl libraries, `libcap.so`, `libcap.a`, `libpsx.so` and `libpsx.a`, plus grpc's `lib/rdc/grpc/lib/libcares.a`. This is an upper bound: file name only, not a resolver.
- **Variables:** `libnl-3.0.pc` reaches `libdir` through two variables (`exec_prefix=${prefix}`, `libdir=${exec_prefix}/lib`). `libcap.pc` sets `exec_prefix=${pcfiledir}/../..` independently. `zlib.pc` has `libdir=${prefix}/lib` and `Libs: -L${libdir} -lz`.
- **No component, no edge:** the file component `librocm_sysdeps_nl_3.so.200` (source paths `libnl-3.so` and `librocm_sysdeps_nl_3.so.200`) has no dependency. `pkg:generic/libnl-3.0@3.12.0`'s only source is its `.pc` file.
- **A fingerprint is no substitute:** the versionless `pkg:generic/libnl` is spec 1685's symbol fingerprint (12 of 12 symbols), tied to the file only by `waybill:source-files`, with no edge.

### Vendored-tree builds

The paths below lie in the reader's region, counted among the strings that contain `/TheRock/TheRock/`:

| File (`lib/rocprofiler-systems/`) | TheRock paths | All under |
|---|---:|---|
| `libdyninstAPI.so` | 100 | `…/rocprofiler-systems/external/dyninst/` |
| `libparseAPI.so` | 92 | same |
| `libpcontrol.so` | 27 | same |
| `libsymtabAPI.so` | 26 | same |
| `libstackwalk.so` | 23 | same |
| `libinstructionAPI.so` | 18 | same |
| `libcommon.so` | 17 | same |
| `libpatchAPI.so` | 11 | same |
| `libdynDwarf.so` | 5 | same |
| `libdynElf.so` | 1 | same |
| `libgotcha.so` | 4 | `…/external/timemory/external/gotcha/`, a nested vendored tree |

`libpfm.so`, `libtbb.so`, `libtbbmalloc.so`, `libtbbmalloc_proxy.so` and the five `libunwind*.so` have no source paths in the region.

### TheRock's own sysdeps paths

- **Where the paths point:** the renamed system libraries' paths name the upstream project, as `output/build/third-party/sysdeps/linux/libnl/source` (94 in `librocm_sysdeps_nl_3.so.200`) and `…/linux/elfutils/build` (173 in `librocm_sysdeps_asm.so.1`). These counts are from `strings`, which also reads debug sections. The reader's region holds such paths too (`third-party/sysdeps` in `libasm`, `xmlwf` and the six libnl libraries).
- **The table:** spec 1705's `SYSDEPS_NAMES` has 22 rows (blkid, drm, drm_amdgpu, dw, elf, expat, formw, gmp, hwloc, liblzma, menuw, mnl, mount, mpfr, ncursesw, numa, panelw, pciaccess, sqlite3, va, z, zstd). It has no row for asm, bz2, cap, psx, gallium_drv_video or the nl libraries. This scan logged `sysdeps_named=2`.
- **The stem read:** `join.rs::name_sysdeps` reads the stem from the component's first source path only. Since spec 1681 a link can sort first (`libdrm.so` before `librocm_sysdeps_drm…`). Whether that drops a row today is to be measured.

### No usable evidence (stay unowned)

- **Programs in `bin/`:** `hipcc`, `hipconfig`, `hipify-clang`, `clinfo`, `rdci`, `rcclras`, `rocshmem_info`, `hipdnn_list_engines`, `hipsparse_mtx2csr`, `rocsparse_mtx2csr`.
- **Libraries in `lib/`:** `libOpenCL.so`, `libcltrace.so`, `libfftw3_threads.so`, `libfftw3f_threads.so`, `libgoamdsmi_shim64.so`, `libhiprtc-builtins.so`, `libhipsolver_fortran.so`, `librocjitsu_kmd.so`, `librocprof-sys-dl.so`, `libroctracer64.so`, `libroctx64.so`.
- **Python extensions:** `libpyrocpd` (4, CMake-installed). There is no `dist-info` anywhere in the tree.
- **TheRock's own metadata does not help:** `share/therock/` holds only `therock_manifest.json` and `dist_info.json` (`{"dist_amdgpu_targets": "gfx1150"}`).

### Test, sample and benchmark payload (#1913)

- **By location:** 22 HIP catch tests, 11 rocprofiler-systems examples, 2 rdctst gtest libraries and 2 hipBLASLt samples.
- **By name only (inference):** about 20 programs in `bin/`: the rccl-tests `*_perf` programs, `benchmark_rocrand_*`, `hipblaslt-bench-extop-*`, `hipsolver-bench`, `hipsparselt-bench`, `rocblas-example-*`.

## T001: the base scan

**Setup.** Binary `target/release/waybill-base-1714`, built at the branch head, whose production code equals `b677be48`'s: `git diff b677be48 HEAD -- waybill-cli waybill-common` is empty. `bd36ec61..b677be48` changes test modules only. Scanned the SDK without `--root-name`.

**Results:**
- **Sizes:** CycloneDX 19,322,949; SPDX 2.3 16,179,397; SPDX 3 22,654,652. These equal spec 1713's after-run, the same production code.
- **C45:** `unowned-binary` 3,293; `test-data-binary` 60. No other value occurs.
- **`unowned.jq`:** 179. **`listed_unowned.jq`:** 1,432.
- **Nested components carrying `unowned-binary`:** 645.
- **`TheRock manifest joined`:** `merged=0 records_sourced=35 binaries_attributed=169 sysdeps_named=2`.
- **Pip-owned binaries also in a C227 list:** 0. The tree has no `dist-info`.
- **Two listers:** one binary, `share/amd_smi/tests/amdsmitst`, listed by the records `pkg:generic/amd_smi@26.5.0.99999` and `pkg:generic/rocm_smi@7.8.0.0-local-build-0-1b2a555677`. Spec 1534's path attribution named both packages in its compiled paths.
- **Lister reachability: corrected after T008.** The first version of this line said all 31 listers were reachable, because none has an orphan reason. That inference was wrong: an orphan that matches no classifier rule carries no reason.
  - **The document's own count:** "3625 component(s) not reachable from root", against 3,353 orphan reasons, so 272 unreachable components have none.
  - **Waybill's own set** (`RUST_LOG=waybill::graph_completeness::unreachable=debug`, a base build with only that debug line added, document byte-identical to this one): **7 of the 31 listers are reachable, and 24 are not.** A search from the document root alone gives 3,729 unreachable and the same 7 listers, but it misses waybill's other seeds, so waybill's set is the one used.
- **Where `contained-in-orphan` occurs:** on the 645 nested components whose container binary is an orphan, and on any listed binary whose lister is unreachable (24 listers). T006's `listed_under_orphan` tree is the first shape; `listed_by_record` turned out to be the second, because its records are unreachable (fixture document: "9 component(s) not reachable from root").

## T003: does the first-path stem read drop a sysdeps row? No

**The comparison.** One variable: a worktree at `b677be48` with only `therock/join.rs::name_sysdeps` changed. It read the stem from any `librocm_sysdeps_*` source path (`source_path` or `extra_source_paths`) instead of the first only. Built and scanned the SDK.

**Result: identical documents.**
- `sysdeps_named=2`, as in the base.
- All three documents are identical to T001's once the serial number, timestamps and document namespace are masked (CycloneDX `ed30614aa318`, SPDX 2.3 `a48614988069`, SPDX 3 `cf72dfd57c77`, `shasum` of the masked JSON).

**Why.** `name_sysdeps` only acts on a renamed file that no record lists. Every such file with a table row has its renamed path first: `librocm_sysdeps_z…` sorts before `libz.so`, for example. Files whose link sorts first are all listed by their records.

**Decision.** FR-012 is checked and left unbuilt (spec FR-012's own condition). Mutation (o) does not apply.
