# Contract: GPU device code on the wire (spec 1682)

> **Amended by spec 1684** (#1808): compressed bundles are read, and files and sections holding several bundles are folded. See `specs/1684-zstd-offload-bundles/contracts/device-code.md`.

Three catalog changes in `docs/reference/sbom-format-mapping.md`, each with parity extractors in the same change.

**Encoding:** every value is carried the way the catalog already carries a `waybill:` row:
- CycloneDX: a component `properties[]` entry whose value is a JSON string;
- SPDX 2.3 and SPDX 3: a package annotation in the standard waybill annotation envelope.

All three formats carry the same canonical JSON (keys sorted, no insignificant whitespace), and parity is `SymmetricEqual`.

## C10 `waybill:binary-class` (extended)

| Value | Meaning |
|---|---|
| `elf`, `macho`, `pe` | unchanged |
| `llvm-bitcode` | **new**: an LLVM bitcode file (raw or wrapped) |
| `clang-offload-bundle` | **new**: a clang offload bundle, uncompressed or `CCOB` |

An AMDGPU code object is `elf`.

## C250 `waybill:device-code` (new)

**Scope:** a component that *is* GPU device code: an AMDGPU ELF, a bitcode file with a GPU triple, or an offload bundle.

```json
{"kind":"code-object","targets":["gfx1150"]}
{"kind":"code-object","targets":["gfx90a:sramecc+:xnack-"]}
{"kind":"code-object","targets":["unknown-mach-0x5a"]}
{"kind":"llvm-bitcode","triple":"amdgcn-amd-amdhsa"}
{"entries":["host-x86_64-unknown-linux-gnu-","hipv4-amdgcn-amd-amdhsa--gfx90a","hipv4-amdgcn-amd-amdhsa--gfx942"],"kind":"offload-bundle","targets":["gfx90a","gfx942"]}
{"compressed":{"method":"zstd","size":1000,"uncompressed-size":5000,"version":3},"entries-read":false,"kind":"offload-bundle"}
```

**Field rules:**
- **`kind`:** required: `code-object`, `llvm-bitcode` or `offload-bundle`.
- **`targets`:** sorted and deduplicated. Omitted when empty. Never derived from a file name.
  - **Code objects:** the target ID as the file's `NT_AMDGPU_METADATA` note writes it (`amdhsa.target`, after `amdgcn-amd-amdhsa--`). Without a note, it comes from `e_flags` and the embedded table, and an unknown value is `unknown-mach-0x<hex>`.
- **`triple`:** bitcode only.
- **`entries`:** an uncompressed bundle's entry IDs, in file order, including the host entry.
- **`compressed`:** present only for `CCOB`. `size` is absent for version 1, and `method` is `zlib`, `zstd` or `unknown-<n>`.
- **`entries-read`:** present, and `false`, only with `compressed`.

**Native fields on the same component:**

| Kind | CycloneDX `type` | SPDX 2.3 `primaryPackagePurpose` | SPDX 3 `software_primaryPurpose` |
|---|---|---|---|
| code-object (`ET_DYN`) | `library` | `LIBRARY` | `library` |
| llvm-bitcode, offload-bundle | `file` | `FILE` | `file` |

These come through row A13, unchanged. A test-scoped device-code file follows spec 1533: SPDX 3 `test`, with the role in `software_additionalPurpose`.

**Absent on every C250 component:** C12 `waybill:linkage-kind`, and any `version`.

**Justification (Principle V):** CycloneDX 1.6, SPDX 2.3 and SPDX 3.0.1 have no field for the target architecture of a component, and none for a container's entries. Audit in research R6.

## C251 `waybill:embedded-device-code` (new)

**Scope:** a host binary component whose file has a `.hip_fatbin` section that parses as a bundle (either form).

```json
{"entries":["host-x86_64-unknown-linux-gnu-","hipv4-amdgcn-amd-amdhsa--gfx1100"],"section":".hip_fatbin","size":75913,"targets":["gfx1100"]}
{"compressed":{"method":"zstd","size":75880,"uncompressed-size":412160,"version":3},"entries-read":false,"section":".hip_fatbin","size":75913}
```

**Field rules:**
- **`section`, `size`:** required; `size` is the section size in bytes.
- **Other fields:** as in C250.

The host's type, purl, linkage kind and edges are unchanged.

**Justification:** as for C250.

## Absent when

- **No device code:** a document of a tree with no device code has no C250 or C251, and C10 has only `elf` / `macho` / `pe` (FR-009).
- **A file that is not device code:** host-triple bitcode, an unreadable header or an OS-claimed path stays absent, as today.
- **Unparseable embedded data:** a `.hip_fatbin` section that parses as neither form adds no C251.

## Log

At the end of the binary pass, one INFO line in `waybill::binary` gives the counters from data-model.md.
