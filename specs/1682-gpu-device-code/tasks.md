# Tasks: GPU device code is recorded as device code, with its target

**Input**: `specs/1682-gpu-device-code/` (spec, plan, research R1–R9, data-model, contracts/device-code.md, quickstart)
**Tests**: requested by the spec (synthetic fixtures, `assert_parity`, mutations, SDK re-measure, corpus dispatch).

Paths are relative to the repository root. `[P]` means a different file with no dependency on an unfinished task.

## Phase 1: Setup (measurement record)

- [X] T001 Record the fourth census run (47048016793, `llvm-bcanalyzer` operand decoding) in `specs/1682-gpu-device-code/research.md` R4: the triple per bitcode file, its sha256 and fixture commit. If any of the 97 is not a GPU triple, update the counts in R1, the plan Summary and SC-002 in `spec.md`.
- [X] T002 [P] Commit `specs/1682-gpu-device-code/measurements/devicecode.py` as the fixture repository's current `census/devicecode.py` (byte-identical, compared with `cmp`), and run `measurements/analyze.py` on the final census plus `branch.cdx.json` of run 47027100226. Save the output to `specs/1682-gpu-device-code/measurements/census.md`, with the date and input sha256s.

## Phase 2: Foundational (readers; blocks every story)

- [X] T003 Create `waybill-cli/src/scan_fs/binary/device_code.rs`. Register it in `binary/mod.rs` and add:
  - `DeviceCodeKind { CodeObject, LlvmBitcode, OffloadBundle }`;
  - `CompressionMethod { Zlib, Zstd, Unknown(u16) }`;
  - `CompressedHeader { version, method, size: Option<u64>, uncompressed_size }`;
  - `DeviceCode { kind, targets: Vec<String>, triple: Option<String>, entries: Vec<String>, compressed: Option<CompressedHeader> }`.

  Follow data-model.md.
- [X] T004 In `device_code.rs`, add the `EF_AMDGPU_MACH` table as a `const` slice of `(u8, &str)`:
  - the 62 `amdgcn` rows of LLVM's `AMDGPU_MACH_LIST` at commit `44c81b66d0fd`;
  - plus `0x40 gfx940` and `0x4b gfx941` (removed in `8615f9aaffd4`).

  Write the provenance in a doc comment. Then implement `code_object_target(e_flags: u32, abi_version: u8) -> String`:
  - processor from `e_flags & 0xff`, or `unknown-mach-0x<hex>`;
  - V4+ (abi ≥ 2): `:sramecc±` then `:xnack±`, only for the on or off values;
  - V3 (abi 1): bits 0x200 sramecc and 0x100 xnack mean on;
  - older: no suffix.

  Research R3 has the bit values.
- [X] T005 In `device_code.rs`, implement `bundle(bytes: &[u8]) -> Option<DeviceCode>`:
  - uncompressed: the 24-byte magic, a `u64` count capped at 4096, then per entry `u64` offset, `u64` size, `u64` length and the triple bytes. Reject the header when a triple runs past the end. Targets are the text after `--` of each non-`host-` entry, sorted and deduplicated.
  - `CCOB`: versions 1, 2 and 3 per research R5; method 0 zlib, 1 zstd, otherwise unknown.
- [X] T006 In `device_code.rs`, implement `bitcode(bytes: &[u8]) -> Option<DeviceCode>`, a bounded LLVM bitstream reader:
  - an optional wrapper (`0x0B17C0DE`, offset and size), then the magic `BC\xC0\xDE`;
  - top-level abbreviation width 2;
  - `ENTER_SUBBLOCK`: skip by length unless the block is `BLOCKINFO` (0) or `MODULE` (8);
  - inside `MODULE`: `DEFINE_ABBREV` (literal, fixed, vbr, array, char6, blob), `UNABBREV_RECORD`, abbreviated records, nested blocks skipped by length;
  - return at the first `MODULE_CODE_TRIPLE` (2).

  Every read is bounds-checked, and the reader returns `None` on any inconsistency. A file is device code only when the triple's architecture (before the first `-`) is `amdgcn`, `r600`, `nvptx`, `nvptx64` or `spirv64` (research R4).
- [X] T007 In `device_code.rs`, implement `DeviceCode::to_wire(&self) -> serde_json::Value` (C250) and `embedded_wire(section, size, &DeviceCode) -> Value` (C251), with the field rules of `contracts/device-code.md`:
  - keys sorted;
  - `targets` omitted when empty;
  - `entries-read: false` only with `compressed`.
- [X] T008 [P] Unit tests in the `device_code.rs` test module (guarded with `#[cfg_attr(test, allow(clippy::unwrap_used))]`):
  - every census pair from research R1 (39 MACH values → names, including 0x40 and 0x4b);
  - an unknown value gives `unknown-mach-0x…`;
  - feature suffixes for V4 on/off/any and V3;
  - an uncompressed bundle (host + 2 device entries);
  - `CCOB` v1/v2/v3 headers;
  - a truncated bundle, an over-cap count and a triple past the end each give `None`;
  - hand-assembled bitcode with an unabbreviated triple, an abbreviated char6 or array triple, a wrapper, a skipped sub-block before the module, and a host triple (classified non-device);
  - truncated bitcode gives `None`;
  - the wire shapes are exactly the contract's examples.

**Checkpoint:** readers are tested on bytes alone.

## Phase 3: User Story 1 — a code object says it is device code, and for which GPU (P1) 🎯 MVP

**Independent test:** a synthetic AMDGPU ELF with `e_flags 0x43` scans as `library` with C250 `{"kind":"code-object","targets":["gfx1150"]}` and no `waybill:linkage-kind`. A host library beside it is unchanged.

- [X] T009 [P] [US1] In `waybill-cli/tests/common/installed_lib.rs`, add `pub fn amdgpu_code_object(e_flags: u32, abi_version: u8) -> Vec<u8>`: a minimal ELF64, `ET_DYN`, `e_machine` 224, valid enough for `object::File::parse`. Reuse `elf_with_dynamic`'s section layout, or write a header with an empty section table.
- [X] T010 [US1] In `waybill-cli/src/scan_fs/binary/scan.rs`, read `e_machine` and `e_flags` from the ELF header (offsets 18 and 48 for ELF64, 36 for ELF32, in the file's endianness) and `EI_ABIVERSION` (byte 8). For `EM_AMDGPU`, set a new `BinaryScan.device: Option<DeviceCode>` from `code_object_target`, and clear `imports`, so no linkage observation, soname component or spec 1681 edge comes from it.
- [X] T011 [US1] In `waybill-cli/src/scan_fs/binary/entry.rs` `make_file_level_component_hashed`, when `scan.device` is set:
  - `linkage_kind: None`;
  - insert `extra_annotations["waybill:device-code"] = device.to_wire()` as a string value, the way other JSON-valued annotations are stored (check how C226 or C245 are inserted);
  - keep `binary_class` `elf` and the role from the header.
- [X] T012 [US1] Wire C250 through the three emitters: the `waybill:device-code` property in `waybill-cli/src/generate/cyclonedx/builder.rs`, and annotations in `waybill-cli/src/generate/spdx/annotations.rs` and `waybill-cli/src/generate/spdx/v3_annotations.rs`, following how an `extra_annotations` row like C226 reaches each format. Skip this task if `extra_annotations` already reach all three generically. Verify by reading, not by assumption. **Done, no code:** the CycloneDX builder (`builder.rs`, the bag loop) and both SPDX emitters (`annotations.rs`, `v3_annotations.rs`) pass every bag key through, which `assert_parity` and `row_all_formats("C250")` in `gpu_device_code.rs` confirm.
- [X] T013 [US1] Add row C250 to `docs/reference/sbom-format-mapping.md`, with the Principle V justification from the contract. Add C250 extractors in the same change:
  - `cdx_anno!(c250_cdx, "waybill:device-code", component)` in `waybill-cli/src/parity/extractors/cdx.rs`;
  - the SPDX 2.3 and SPDX 3 equivalents in `spdx2.rs` and `spdx3.rs`;
  - a `ParityExtractor` row in `waybill-cli/src/parity/extractors/mod.rs` (`SymmetricEqual`).
- [X] T014 [US1] Create `waybill-cli/tests/gpu_device_code.rs` (with `#![cfg(unix)]` if it uses symlinks or Unix paths; otherwise none) with three tests:
  - `us1_code_object_is_device_code_with_its_target`: the C250 value, `type: library`, no C12, no version, in all three formats, plus `assert_parity`;
  - `us1_feature_suffix_is_recorded`: `e_flags 0xe3f`, ABI 2, gives `gfx90a:sramecc+:xnack-`;
  - `us1_host_library_is_unchanged`: a host `.so` from `elf_with_dynamic` beside it masks byte-identical to a scan of the host alone.

**Checkpoint:** US1 is complete and testable alone.

## Phase 4: User Story 2 — device code outside ELF is in the inventory (P2)

**Independent test:**
- a GPU bitcode file appears as `file`, with C10 `llvm-bitcode` and C250 holding its triple;
- a host bitcode file does not appear;
- an uncompressed bundle lists 3 entries and 2 targets;
- a `CCOB` bundle records its header and `entries-read: false`.

- [X] T015 [P] [US2] In `waybill-cli/tests/common/installed_lib.rs`, add:
  - `pub fn llvm_bitcode(triple: &str) -> Vec<u8>`, a minimal bitstream with the module block and an unabbreviated `MODULE_CODE_TRIPLE` (the same encoder T008 uses; share it through a `#[cfg(test)]`-free helper only if the lib needs it, otherwise duplicate in tests);
  - `pub fn offload_bundle(entries: &[&str]) -> Vec<u8>`;
  - `pub fn ccob_header(version: u16, method: u16, size: u64, uncompressed: u64) -> Vec<u8>`.

  Every builder pads its output to at least 1,024 bytes, because discovery drops smaller files before the magic check (`elf::MIN_BINARY_SIZE_BYTES`, `binary/mod.rs:461`). Without the padding, a fixture would vanish at the size gate and its test would pass without reaching the parser. `amdgpu_code_object` (T009) and `host_with_hip_fatbin` (T022) obey the same floor.
- [X] T016 [US2] In `waybill-cli/src/scan_fs/binary/discover.rs` `detect_format`, accept `BC\xC0\xDE`, `\xDE\xC0\x17\x0B`, `__CLANG_OFFLOAD_BUNDLE__` (read 24 bytes for it) and `CCOB`. The claim skip stays before the magic check, unchanged. Grep every caller of `detect_format` and `is_supported_binary` for a format assumption, such as a match on `"elf" | "macho" | "pe"`.
- [X] T017 [US2] In `waybill-cli/src/scan_fs/binary/mod.rs` `prepare_held`: when `scan_binary` returns `None` and the magic is a bitcode or bundle form, set `Prepared.device_file: Option<DeviceCode>` from `device_code::bitcode` or `device_code::bundle`, plus `sha256`. A `None` result increments `device_skipped_host_bitcode` or `device_skipped_unreadable` (data-model.md counters) for T026.
- [X] T018 [US2] In `waybill-cli/src/scan_fs/binary/entry.rs`, add `make_device_code_component(path, sha256, &DeviceCode) -> PackageDbEntry`:
  - purl `pkg:generic/<file name>?file-sha256=<hex>`, the same form as `make_file_level_component_hashed` (reuse its PURL code);
  - `binary_class` `llvm-bitcode` or `clang-offload-bundle`;
  - `binary_role: Some(Object)`;
  - `linkage_kind: None`, no version;
  - C250 in `extra_annotations`;
  - the same evidence and source-file fields as other file-level binary components.

  In `binary/mod.rs` `read`, push it for each `device_file`, bypassing the "object files are dropped as build intermediates" path (find it by `object_files_are_dropped_as_build_intermediates`) and the linkage aggregation. Spec 1681 aliases apply to it as to any discovered file.
- [X] T019 [US2] Extend C10:
  - the `debug_assert!` set in `waybill-cli/src/generate/cyclonedx/builder.rs` (around line 1580), and any equivalent check in `spdx/annotations.rs` and `v3_annotations.rs`;
  - the C10 row text in `docs/reference/sbom-format-mapping.md` (values `llvm-bitcode`, `clang-offload-bundle`).

  Grep for `"macho" | "pe"` and `{elf, macho, pe}` across `waybill-cli/src` and fix every closed set.
- [X] T020 [US2] In `waybill-cli/src/scan_fs/test_scope.rs` `kind()`, treat a component carrying `waybill:device-code` as `Kind::BinaryFile`. Code objects already qualify, so this is for bitcode and bundles. Add a unit test there: a bundle under `tests/` gets C62 `test-directory`. **Done, no code:** bitcode and bundles carry `binary_class` and `binary_role`, so `kind()` already returns `BinaryFile`. Covered by `us2_bundle_in_a_test_directory_is_test_scoped`, which needs an installed tree (a pkg-config file), because a plain directory scan drops binaries under `tests/` before analysis (#1524), and the SDK is an installed tree.
- [X] T021 [US2] Integration tests in `waybill-cli/tests/gpu_device_code.rs`, each checked in all three formats with `assert_parity`:
  - `us2_gpu_bitcode_is_recorded_with_its_triple`;
  - `us2_host_bitcode_is_not_recorded`;
  - `us2_bundle_lists_its_entries_and_targets`;
  - `us2_compressed_bundle_records_its_header_only`;
  - `us2_truncated_bundle_keeps_todays_treatment`: absent, and the scan succeeds. The file is padded past 1,024 bytes and the test asserts that the `unreadable` counter goes 0 → 1, which proves the parser rejected it rather than the size gate (U1).

**Checkpoint:** US1 and US2 work independently.

## Phase 5: User Story 3 — device code inside a host binary is visible (P3)

**Independent test:** a host ELF with a `.hip_fatbin` section holding a 2-entry bundle gains C251 with `section`, `size`, `entries` and `targets`. Its type, purl, linkage kind and edges are unchanged.

- [X] T022 [P] [US3] In `waybill-cli/tests/common/installed_lib.rs`, add `pub fn host_with_hip_fatbin(payload: &[u8]) -> Vec<u8>`: an `elf_with_dynamic`-style host shared library with an extra `.hip_fatbin` section holding `payload`. Extend the existing builder with an optional extra section rather than copying it.
- [X] T023 [US3] In `waybill-cli/src/scan_fs/binary/scan.rs`, for a non-AMDGPU ELF, set `BinaryScan.embedded_device: Option<(u64, DeviceCode)>` from `file.section_by_name(".hip_fatbin")`. Read its data, parse with `device_code::bundle`, and count a section that parses as neither form. In `entry.rs` `make_file_level_component_hashed`, insert `waybill:embedded-device-code` = `embedded_wire(...)`.
- [X] T024 [US3] Add row C251 to `docs/reference/sbom-format-mapping.md`, and C251 extractors in `cdx.rs`, `spdx2.rs`, `spdx3.rs` and `mod.rs` (`SymmetricEqual`). Wire the emitters as in T012 if needed.
- [X] T025 [US3] Integration tests in `waybill-cli/tests/gpu_device_code.rs`:
  - `us3_host_records_its_embedded_device_code`: C251 is present and the host otherwise masks byte-identical to a copy without the section's C251;
  - `us3_compressed_embedded_section_records_its_header`.

## Phase 6: User Story 4 — nothing else moves (P4)

**Independent test:** trees without device code give byte-identical documents, and the corpus goldens match research R2's zero-change prediction.

- [X] T026 [US4] In `waybill-cli/src/scan_fs/binary/mod.rs`, add the counters from data-model.md to the end-of-pass INFO line (the `TierTiming`-style log, next to spec 1681's counters).
- [X] T027 [US4] Add `us4_no_device_code_is_byte_identical` to `waybill-cli/tests/gpu_device_code.rs`: a tree with only host binaries gives a document with no C250, no C251, and C10 values only from `elf`/`macho`/`pe`. Add `sc006_three_scans_identical` over the full synthetic tree, using `mask_nondeterministic`.
- [X] T028 [US4] Run the mutations and record each as caught or not in `specs/1682-gpu-device-code/measurements/mutations.md`. Revert each with `cp` from a saved copy, then `touch` and `cmp`; never `git checkout`. Mutations:
  - (M1) the `0x43` table row → `gfx1151`;
  - (M2) the V4 xnack mask 0x300 → 0x200;
  - (M3) the GPU-triple check accepts any triple;
  - (M4) the device ELF keeps `linkage_kind` `dynamic`;
  - (M5) bundle targets include the host entry;
  - (M6) `entries-read` omitted;
  - (M7) `test_scope::kind` ignores C250;
  - (M8) the `.hip_fatbin` lookup uses a wrong section name.

## Phase 7: Polish and verification

- [X] T029 [P] Add a "GPU device code" section to `docs/reference/binary-identity.md`: the kinds, targets from flags (with the retired rows), the bitcode triple rule, compressed bundles not read (#1808), ownership out of scope (#1807).
- [X] T030 [P] Add a Fixed (or Added) entry to `CHANGELOG.md` `[Unreleased]`, citing #1533 and the SDK numbers. Add a Recent Changes entry to `CLAUDE.md` by hand. Never run the agent-context script on it again; it truncates the file.
- [X] T031 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read `GATE_RESULT`, and the doctest `ok. N passed; 0 failed` lines.
- [ ] T032 Push the branch, then:
  1. Dispatch `measure-full` in `kusari-sandbox/waybill-fixture-therock-sdk` (`waybill_ref=<branch>`, `base_ref=main`).
  2. Run `measurements/analyze.py` on the census JSON and `branch.cdx.json`. Also compare, file by file, each component's C250 against the census: the code-object targets against the census's MACH-derived target, and each bitcode triple against `bcanalyzer_triple` (run 47048016793). Both must have 0 mismatches and 0 misses (C1).
  3. Write `specs/1682-gpu-device-code/measurements/after.md`:
     - SC-001 (433 with targets equal to the census);
     - SC-002 (GPU bitcode plus 109 bundles present);
     - SC-003;
     - SC-005 (host components differ from `base` only by C251, checked by a masked diff of host components);
     - SC-006 (3 runs identical);
     - median scan time against `base`.
- [ ] T033 Dispatch `public-corpus.yml` with `-f branch=<branch> -f regen_goldens=true`. Confirm the log's `scanned commit:` is the branch head. Compare against research R2's prediction (all 84 golden files byte-identical), record the result in `after.md`, and commit any regenerated goldens only if they match the prediction.
- [ ] T034 Privacy-grep every new or changed public file before pushing (synthetic names only, and no tool comparisons). Open the PR with "Refs #1533, #1543" and the disclosure line.

## Dependencies

- **Phases:** Phase 1 → Phase 2 → US1 (Phase 3) → US2 (Phase 4) → US3 (Phase 5) → US4 and Polish.
- **Within the stories:**
  - US2 depends on US1 only through T012's emitter wiring.
  - US3 uses T005 and T007 from Phase 2, and is independent of US2.
- **Files:**
  - `device_code.rs` tasks (T003–T008) are sequential in one file; T008 can be written alongside T004–T007.
  - `installed_lib.rs` builders (T009, T015, T022) can run in parallel with the scan work of their phases.
  - `gpu_device_code.rs` tests are sequential (one file).

## Parallel examples

- **Phase 2:** T008's byte fixtures while T004–T006 are implemented.
- **US1:** T009 (builder) while T010 (scan hook).
- **US2:** T015 (builders) while T016 (discovery).
- **Polish:** T029 and T030 together.

## Implementation strategy

- **MVP:** US1 alone corrects 433 components (the target, and no false linkage kind) and is shippable on its own.
- **Order:** US2 adds the 206 missing files, US3 annotates 713 hosts, and US4 proves nothing else moved.
- **Delivery:** one gate and one PR, per the spec. The SDK re-measure and the corpus dispatch come after the gate, before the PR is marked ready.
