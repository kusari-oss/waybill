# Data model: GPU device code (spec 1682)

Everything is in process for one scan. Nothing is cached or persisted beyond the emitted document.

## DeviceCode (new, `scan_fs/binary/device_code.rs`)

What one file, or one host binary's embedded section, says about the device code in it. It is read from bytes only (research R2–R5) and never from a file name.

| Field | Type | Source | Notes |
|---|---|---|---|
| `kind` | enum `CodeObject` \| `LlvmBitcode` \| `OffloadBundle` | magic | `CodeObject` is an ELF whose `e_machine` is `EM_AMDGPU` (224). |
| `targets` | `Vec<String>`, sorted, deduplicated | see below | Empty when nothing was read. |
| `triple` | `Option<String>` | bitcode `MODULE_CODE_TRIPLE` | Bitcode only. |
| `entries` | `Vec<String>` (bundle entry IDs, in file order) | uncompressed bundle header | Includes the host entry. |
| `compressed` | `Option<CompressedHeader>` | `CCOB` header | When set, `entries` and `targets` are empty and `entries_read = false`. |

**Targets, by kind:**
- **Code object:** one target ID. It is taken as written from the `amdhsa.target` string of the `NT_AMDGPU_METADATA` note when there is one (R3). Otherwise it comes from `e_flags`: the processor is looked up from `EF_AMDGPU_MACH` (`e_flags & 0xff`) in the embedded table. The `:xnack±` / `:sramecc±` suffix comes from the feature bits, only when the value is *on* or *off* (code-object V4+ encoding; V3 bits per R3). An unknown MACH value gives `unknown-mach-0x<hex>`, never a guess.
- **Bundle:** the processor part of each device entry's triple (`hipv4-amdgcn-amd-amdhsa--gfx90a` → `gfx90a`). Entries without a `--<processor>` part contribute none.
- **Bitcode:** none. A module has a triple, not a processor (R4).

## CompressedHeader

| Field | Type | Notes |
|---|---|---|
| `version` | `u16` | 1, 2 or 3 (clang `RawCompressedBundleHeader`) |
| `method` | `"zlib"` \| `"zstd"` \| `"unknown-<n>"` | `llvm::compression::Format` order: 0 zlib, 1 zstd |
| `size` | `Option<u64>` | V2/V3 `FileSize`; absent in V1 |
| `uncompressed_size` | `u64` | |

## Where it attaches

| Component | Field | Wire (contract C250/C251) |
|---|---|---|
| A device-code file: an AMDGPU ELF, a GPU-triple bitcode file, or an offload bundle | `PackageDbEntry.extra_annotations["waybill:device-code"]` | C250 |
| A host binary with a `.hip_fatbin` section | `extra_annotations["waybill:embedded-device-code"]` | C251 |

**Field changes on a device-code component** (R6):
- **Code object:**
  - `linkage_kind`: `None` (was `dynamic`);
  - `binary_class`: `elf`;
  - `binary_role`: from the header, as today (all 433 on the SDK are `ET_DYN`, so `library`);
  - no linkage observations, so no soname components and no spec 1681 edges from it.
- **Bitcode and bundles:**
  - `binary_class`: `llvm-bitcode` or `clang-offload-bundle` (C10 gains two values);
  - `binary_role`: `Object`, so the type is `file` in all three formats through the existing A13 mapping;
  - `linkage_kind`: `None`;
  - `purl`: `pkg:generic/<file name>?file-sha256=…`, like every other file-level binary component;
  - `version`: none (FR-007).

## Validation rules

- **Bitcode:** a bitcode file is device code only when its triple's architecture is a GPU architecture: `amdgcn`, `r600`, `nvptx`, `nvptx64` or `spirv64`. A host-triple file, an unreadable one, or one without a triple keeps today's treatment, which is absent (FR-008, R4). The census found only `amdgcn` in practice.
- **Bundles:** a bundle whose header does not parse (truncated, entry count > 4096, triple length past the end) keeps today's treatment, and the reason is counted (FR-008).
- **Code objects:** an ELF with `EM_AMDGPU` and an unparseable header keeps today's treatment.
- **Embedded sections:** a `.hip_fatbin` section that is neither form adds no C251 and is counted.

## Counters (one INFO line, FR-008)

Host bitcode is counted separately from unreadable files because it is out of scope, not malformed.

`device_code_objects`, `targets_from_note`, `targets_from_flags`, `device_bitcode`, `device_bundles`, `device_bundles_compressed`, `hosts_embedding`, `device_skipped_host_bitcode`, `device_skipped_unreadable`, with the reason counts.
