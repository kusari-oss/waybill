# Implementation Plan: GPU device code is recorded as device code, with its target

**Branch**: `1682-gpu-device-code` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1682-gpu-device-code/spec.md`. Refs #1533, #1543. Follow-ups #1807, #1808.

## Summary

**The problem.** On the ROCm SDK, GPU device code is mislabelled or missing:
- **AMDGPU code objects (433):** recorded as host shared libraries with `linkage-kind=dynamic` and no GPU target.
- **Missing entirely:** 97 LLVM bitcode files and 109 offload bundles.
- **Embedded device code:** 713 host binaries carry a `.hip_fatbin` section, which the document never mentions.

**Measured** (research R1–R2; census runs 47046339379, 47047143408 and 47047603116, joined with `measure-full` run 47027100226):
- **Targets:** every code object's target is recoverable from its ELF flags. 39 distinct values all agree with the files' own target strings, and with LLVM's table once two retired rows are restored.
- **Compression:** every compressed bundle (69 files, 543 sections) is zstd, which no dependency can decode, so its entries stay unread (#1808).
- **Bitcode triples:** all 97 SDK bitcode files are `amdgcn-amd-amdhsa` (census run 47048016793).
- **Bitcode is not all device code:** the corpus's only bitcode, in the postgres16 image, is host JIT code. A bitcode file is device code only by its triple.

**One new module, three hooks:**
1. **`binary/device_code.rs`:** pure functions over bytes.
   - `note_target(notes)`: the `amdhsa.target` of the `NT_AMDGPU_METADATA` note, the primary source of a code object's target (R3, revised at review);
   - `code_object(e_flags, abi_version) -> DeviceCode`, the fallback, using an embedded MACH table (which belongs in #1667);
   - `bitcode(bytes) -> Option<DeviceCode>`, a bounded bitstream reader for `MODULE_CODE_TRIPLE`;
   - `bundle(bytes) -> Option<DeviceCode>`, both forms;
   - a wire encoder for C250 and C251.
2. **Discovery** (`binary/discover.rs::detect_format`) accepts the bitcode, bundle and `CCOB` magics.
3. **Scan** (`binary/scan.rs`, `binary/mod.rs`):
   - an `EM_AMDGPU` ELF gets C250, loses its linkage kind and contributes no linkage observations;
   - a host ELF with `.hip_fatbin` gets C251;
   - bitcode and bundle files become file-level components through a new `make_device_code_component` in `entry.rs`, with role `Object` and C10 `llvm-bitcode` / `clang-offload-bundle`.
4. **Test scope** (`scan_fs/test_scope.rs::kind`) treats a C250 component as a binary file, so the existing rules apply to it (R8).

**What stays as it is:**
- **Host binaries:** identity, linkage and spec 1681 edges are unchanged; they gain C251 only.
- **The rocrtst kernels:** not test-scoped (R8; #1807).
- **Ownership:** out of scope (FR-012; #1807).

## Technical Context

- **Language/version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only:
  - `object` 0.36, for ELF header fields and `section_by_name(".hip_fatbin")`;
  - `serde_json`, for the C250/C251 values;
  - `tracing`, for the counters line.
  - The bitstream and bundle readers are byte parsing in std. **Zero new Cargo dependencies** (FR-011).
- **Storage:** N/A. In process per scan.
- **Testing:** `cargo nextest` plus doctests through `scripts/pre-pr.sh`, with synthetic files built at test time (quickstart):
  - unit tests of each reader against hand-assembled bytes;
  - an integration test asserting C250/C251, C10 and the native types in all three formats with `assert_parity`;
  - mutation tests on target extraction, the triple check and classification.
- **Target platform:** all hosts (the readers are platform-independent byte parsing).
- **Project type:** single Rust workspace (`waybill-cli`).
- **Performance goal:** SDK scan time within the run-to-run spread of `base` (spec 1681: median 22.9 s). Bitcode and bundle files are read whole (97 + 109 files). A host's `.hip_fatbin` is read only for its header (≤ 32 bytes for `CCOB`, the entry table for a bundle).
- **Constraints:**
  - no version from a name or target (FR-007);
  - no scan-time network or external tool;
  - every reader is bounded (entry cap 4096; bitstream reader stops at the module's top-level records).
- **Scale:** on the SDK, 433 + 97 + 109 device-code files and 713 host sections. On the corpus, 0 (R2).

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass: no dependency. zstd decoding is deferred to #1808 rather than adding a C library. |
| III. Fail closed | Pass: an unreadable header leaves the file as today and is counted; the scan never fails on one (FR-008). |
| IV. Type-driven correctness | Pass: `DeviceCodeKind` and the compression method are enums; the readers are total functions returning `Option`. |
| V. Specification compliance | Pass, with audit: research R6 audits all three formats. Native `type` / `primaryPackagePurpose` / `software_primaryPurpose` carry what the file is. The two new `waybill:` rows carry only the target and contents, for which no format has a field, and the justification is written into each row. |
| VII. Test isolation | Pass: synthetic fixtures built at test time, `waybill-fixture-*` names, no SDK bytes in the repository. |
| VIII. Completeness | Improved: 206 files that were absent are now present (97 bitcode, all with GPU triples per R4, plus 109 bundles). |
| IX. Accuracy | Improved: 433 code objects lose a false `linkage-kind`; host bitcode is never mislabelled. |
| X. Transparency | Pass: a compressed bundle says `"entries-read": false`, so the document never claims to have read what it could not. |

No violations, and nothing to record under complexity tracking.

## Project Structure

### Documentation (this feature)

```text
specs/1682-gpu-device-code/
├── spec.md
├── plan.md
├── research.md          R1–R9
├── data-model.md
├── quickstart.md
├── contracts/device-code.md
├── checklists/requirements.md
├── measurements/
│   ├── devicecode.py    census probe (copy of the fixture repository's census/devicecode.py)
│   └── analyze.py       FR-001 tables: census joined with a scan
└── tasks.md             (/speckit-tasks)
```

### Source code

```text
waybill-cli/src/scan_fs/binary/
├── device_code.rs        NEW: MACH table, code_object(), bitcode(), bundle(), C250/C251 encoding
├── discover.rs           detect_format: three more magics
├── scan.rs               BinaryScan.device / .embedded_device; EM_AMDGPU and .hip_fatbin
├── entry.rs              make_file_level_component_hashed: device ELF; make_device_code_component
└── mod.rs                prepare_held: device files; no linkage for device ELF; counters line
waybill-cli/src/scan_fs/test_scope.rs           kind(): C250 components are binary files
waybill-cli/src/generate/cyclonedx/builder.rs   C10 debug_assert set
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs   C250, C251
docs/reference/sbom-format-mapping.md           C10 values, C250, C251
docs/reference/binary-identity.md               "GPU device code" section
waybill-cli/tests/common/installed_lib.rs       builders: AMDGPU ELF, bitcode, bundles, .hip_fatbin host
waybill-cli/tests/gpu_device_code.rs            NEW: integration tests
```

**Structure decision:** device-code reading is one module of pure functions, so each reader can be tested on bytes without a filesystem. It is called from the two places a binary is already read (`scan_binary` for ELF, `prepare_held` for the rest).

## Phase order

1. **Readers:** `device_code.rs`, with unit tests on hand-assembled bytes. Record the MACH table's provenance (LLVM commit plus the two retired rows) in a doc comment, with a test that pins all 39 SDK pairs.
2. **ELF hook:** C250 on `EM_AMDGPU`, no linkage. C251 on `.hip_fatbin`.
3. **Discovery and file components:** bitcode and bundles.
4. **Test-scope eligibility.**
5. **Catalog rows and extractors:** C10 values, C250 and C251, in the same change (the extractor gate is in the lib target).
6. **Integration test**, then mutations.
7. **Docs, CHANGELOG, CLAUDE.md** (by hand; the agent-context script truncates it).
8. **Gate**, then SDK re-measure (`measure-full`) and the corpus dispatch against R2's zero-change prediction.

## Complexity Tracking

None.
