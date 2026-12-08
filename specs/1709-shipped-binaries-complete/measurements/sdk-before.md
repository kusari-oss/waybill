# SDK before (T002)

## Predictions (written before the run)

From the SDK SBOM at `3d943fbc` (spec Context). The base `a6ea799f` adds specs 1707 and 1708, neither of which touches the binary tier.
- **Stand-ins:** 24 components carry `waybill:evidence-kind` `dynamic-linkage`, of which 11 have a file of that name in the tree.
- **Static archives:** 0 components with `waybill:binary-class` `ar`; 822 archives in the tree.
- **Copies:** 79 file components share 36 `file-sha256` values.
- **Size:** CycloneDX about 16.5 MB.
- **Time:** about 52 s on this host.

## Measured (`waybill-base-1709`, local SDK copy; `sdk_measure.sh`)

| Measure | Predicted | Measured | |
|---|---|---|---|
| `dynamic-linkage` stand-ins | 24 | 24 | held |
| stand-ins naming a file shipped in the tree | 11 | **12** | **failed** |
| `ar` components | 0 | 0 | held |
| components sharing a `file-sha256` | 79 over 36 | 79 over 36 | held |
| components | | 3,142 | |
| CycloneDX / SPDX 2.3 / SPDX 3 size | about 16.5 MB | 16,453,535 / 12,917,852 / 18,242,785 bytes | held |
| scan time | about 52 s | 62 s | |

**Why 12, not 11:** the shipped stand-ins are `libLLVM.so.23.0git`, `libomp.so`, `libomptarget.so.23.0git`, and **nine** `librocm_sysdeps_*`: `drm`, `drm_amdgpu`, `dw`, `expat`, `mnl`, `nl_3`, `nl_genl_3`, `numa` and `sqlite3`. The spec and #1915 said "eight", which was a miscount when the list was first read. Corrected in the spec (SC-001) and on #1915.

**The "shipped" check:** a stand-in's name equals some file's name in the tree. That is a proxy, used here only to count; the code uses `DT_SONAME`.

**Binary tier timing:**

    waybill::scan_fs::binary: binary tier timing candidates=1914 aliases_folded=274 sonames_resolved_standard=985 sonames_resolved_runpath=260 sonames_unresolved=5637 mib_read=7843 discover_ms=3298 prepare_wall_ms=10628 worker_read_ms=12503 worker_parse_ms=4941 worker_hash_ms=16131 worker_strings_ms=1178 symbols_ms=77 serial_ms=2059
