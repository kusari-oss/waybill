# Census tables (spec 1682, FR-001)

Generated 2026-12-03 by `python3 -I -B analyze.py devicecode.json branch.cdx.json ELF.h`.

| Input | sha256 |
|---|---|
| `devicecode.json`, census-devicecode run 47048016793 (fixture `aa90de3`) | `97408a682fcfed8b0a3440c01ceb985546d3acb3a02eb7bb2660048a41ef2321` |
| `branch.cdx.json`, measure-full run 47027100226 | `467fe7f4bf74209c58b19c0317eb69103d7b8d7cbd568cfe0feb232956c51da8` |
| LLVM `ELF.h` at `44c81b66d0fd` | `3bfb981ad57954770fa4e71cd6447b5174316a62d306aee696b86cd7df1a6c8a` |
| SDK tarball | `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` |

```text
## (a) Kinds

{'bitcode': 97, 'device-elf': 433, 'elf': 562, 'host-embedding': 713, 'offload-bundle': 40, 'offload-bundle-compressed': 69, 'other': 125}

## (a) Device ELF

e_machine: {224: 433}
e_type: {3: 433}
EI_ABIVERSION: {4: 86, 2: 343, 3: 4}
feature bits (e_flags & 0xf00): {'0x0': 284, '0x100': 76, '0x500': 73}
generic version (e_flags >> 24): {0: 433}
target strings per file: {1: 432, 0: 1}
by extension: {'hsaco': 430, 'co': 1, 'bin': 2}
by directory: [('share/rocrtst', 297), ('lib/rocblas', 55), ('lib/rdc', 48), ('share/hsa-amd-aqlprofile', 27), ('share/rocprofiler-sdk', 3), ('lib/hipblaslt', 2), ('share/roctracer', 1)]

LLVM AMDGPU_MACH_LIST: 78 rows; observed pairs 39, agreeing 37
not in the current list: [('0x40', 'gfx940'), ('0x4b', 'gfx941')]

## (b) Offload bundles

uncompressed: 40 by extension: {'hsaco': 2, 'code': 35, 'spv': 1, 'hipfb': 2}
entries per bundle: [(2, 3), (9, 1), (28, 36)]
entry triple prefixes: [('hipv4-amdgcn-amd-amdhsa', 982), ('host-x86_64-unknown-linux-gnu-', 40), ('hip-spirv64-amd-amdhsa', 1)]
compressed: 69 header (version, method): {(3, 1): 69}
compressed by directory: {'lib/hipblaslt': 47, 'lib/rocblas': 20, 'share/hip': 2}

## (a, d) LLVM bitcode

files: 97 kinds: {'bitcode': 97}
llvm-bcanalyzer triple: {'amdgcn-amd-amdhsa': 97}
llvm-dis triple: {'<llvm-dis failed>': 31, 'amdgcn-amd-amdhsa': 66}
plain-byte amdgcn triple seen: {False: 28, True: 69}

## (c) Host ELF embedding device code

hosts: 713 e_type: {3: 713}
sections: {'.hip_fatbin': 713} per host: {1: 713}
form: {'compressed v3 m1': 543, 'bundle': 170}
device entries per uncompressed section: [(1, 81), (10, 1), (21, 1), (23, 12), (27, 74), (35, 1)]
section bytes: total 1670919593, min 1004, median 75913, max 403635128

## (e) CTestTestfile.cmake references to device code

files: 28 naming device code: {}

## (d) Emitted today

(category, present, type, linkage-kind, scope): count
  ('bitcode', 'absent', '-', '-', '-'): 97
  ('device-elf', 'present', 'library', 'dynamic', '-'): 430
  ('device-elf', 'present', 'library', 'dynamic', 'excluded'): 3
  ('host-embedding', 'present', 'application', 'dynamic', '-'): 147
  ('host-embedding', 'present', 'application', 'dynamic', 'excluded'): 71
  ('host-embedding', 'present', 'library', '-', '-'): 495
  ('offload-bundle', 'absent', '-', '-', '-'): 40
  ('offload-bundle-compressed', 'absent', '-', '-', '-'): 69
```
