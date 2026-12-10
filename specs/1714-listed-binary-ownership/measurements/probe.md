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
