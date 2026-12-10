# Spec 1715 T009: the committed probe on the SDK

`s1715_probe` (`waybill-cli/src/scan_fs/binary/probe_1715.rs`) calls the reader's own functions on each file: `scan_binary`, `file_names::named` and `extract_with`. It was run twice over `base.md`'s inputs: 654 test-scoped ELF files and 1,014 runtime ELF files, with the 3,012 binary paths as the tree's names. `predict_reach.py` then applied `contracts/naming-rule.md`.

| Figure | Research (throwaway probe) | Committed probe | Held |
|---|---|---|---|
| Files reached | 330 | 330, the same files | yes |
| `share/hip/catch_tests` | 58 | 58 | yes |
| `share/rocrtst` | 270 | 270 | yes |
| `tests/rocm-debug-agent` (already test-scoped) | 2 | 2 | yes |
| Held by a runtime namer | 0 | 0 | yes |
| Not named, beside reached files | 30 | 30 | yes |
| Files the probe could not scan | 0 | 0 | yes |

## How the 330 are reached

| Arm | Files |
|---|---|
| `same-directory` | 60 |
| `source-segment:rocrtst` | 270 |

| Namer | Files |
|---|---|
| `bin/rocrtst64` | 270 |
| `share/hip/catch_tests/ModuleTest` | 24 |
| `share/hip/catch_tests/DeviceTest` | 7 |
| `share/hip/catch_tests/PrintfTest` | 5 |
| `share/hip/catch_tests/UnitDeviceTests` | 4 |
| 7 more catch_tests programs | 2 each or fewer |
| 11 more, including the helper `testhipModuleLoadUnloadFunc_exe` (`kernel_composite_test.code`) | 1 each |
| `tests/rocm-debug-agent/rocm-debug-agent-test` | 2 |

The per-file list, with each file's arm and namer, is `predicted-reach.tsv`. The namer recorded is the first the model found; the scan's debug events (T014) name the one the binary chose.

## FR-002: names that match more than one file

Test-scoped binaries carry 100 distinct names, as whole strings or path segments, of files in the tree. Ten match more than one file:

| Name | Files |
|---|---|
| `gpuReadWrite_kernels.hsaco` | 51 (27 in `share/rocrtst/<gfx>/`, 24 in `lib/rdc/hsaco/<gfx>/`) |
| `atomicOperations_kernels.hsaco`, `cu_mask_kernels.hsaco`, `dispatch_time_kernels.hsaco`, `groupMemoryDynamic_kernels.hsaco`, `signal_operations_kernels.hsaco`, `test_case_template_kernels.hsaco`, `test_case_template_kernels_argpreload.hsaco`, `vector_add_debug_trap_kernels.hsaco`, `vector_copy_kernels.hsaco` | 27 each |

On the corpus the count is 0: no corpus target has a test-scoped binary (research R10).

## Not named (30)

- `share/hip/catch_tests/`: `chkUUIDInGrandChild_Exe`, `hipDeviceGetP2PAttribute_exe`, `uuidList`.
- `share/rocrtst/<gfx>/vector_add_memory_fault_kernels.hsaco`, in each of the 27 GPU-target directories.
