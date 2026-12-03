# Research: GPU device code (spec 1682)

## Inputs

All measured in CI on `kusari-sandbox/waybill-fixture-therock-sdk`, never locally.

| Input | Identity |
|---|---|
| SDK tarball | `sdk.tar.gz` sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` |
| Census, first run (2026-12-03, fixture `d2ec1fe`) | run 47046339379; `devicecode.json` sha256 `4504ce4d59e39b961683b7a847d9935c7be7e09ae7323a769e01e5eb5507cba5` |
| Census, second run (fixture `404a54b`: `llvm-dis` triples, ABI version, ctest references) | run 47047143408; sha256 `6ab3d94c8ab17381618eba55f86f160119ac0fcb78074633ea094ccede6d2764` |
| Census, third run (`llvm-bcanalyzer`, no string extracted) | run 47047603116 |
| Census, fourth run (`llvm-bcanalyzer` operands decoded) | run 47048016793; sha256 `97408a682fcfed8b0a3440c01ceb985546d3acb3a02eb7bb2660048a41ef2321` |
| Today's output | `measure-full` run 47027100226, `branch.cdx.json` (waybill at spec 1681, now main `2a898cb`) |
| LLVM `llvm/include/llvm/BinaryFormat/ELF.h` | commit `44c81b66d0fd` (2026-12-01); sha256 `3bfb981ad57954770fa4e71cd6447b5174316a62d306aee696b86cd7df1a6c8a` |
| LLVM `llvm/lib/Object/OffloadBundle.cpp` | latest commit `274a34579ffd` |

**Scripts:**
- **Probe:** `measurements/devicecode.py`, a copy of the fixture repository's `census/devicecode.py`.
- **Tables:** `measurements/analyze.py`, which joins the census with the scan.

## R1: What is in the tree (FR-001 a–c)

| Kind (by magic) | Files | Where |
|---|---|---|
| AMDGPU ELF (`e_machine` 224) | 433: 430 `.hsaco`, 2 `.bin`, 1 `.co` | `share/rocrtst` 297, `lib/rocblas` 55, `lib/rdc` 48, `share/hsa-amd-aqlprofile` 27, … |
| NVIDIA ELF (`e_machine` 190) | 0 | n/a |
| LLVM bitcode (`BC\xC0\xDE`) | 97; no wrapper form | `lib/llvm/amdgcn` 70, `lib/librocshmem_device_gfx*.bc` 27 |
| Uncompressed offload bundle | 40: `.code` 35, `.hipfb` 2, `.hsaco` 2, `.spv` 1 | `share/hip` 37, `tests/rocm-debug-agent` 2, `lib/hipblaslt` 1 |
| Compressed offload bundle (`CCOB`) | 69: `.co` 67, `.code` 2 | `lib/hipblaslt` 47, `lib/rocblas` 20, `share/hip` 2 |
| Host ELF with `.hip_fatbin` | 713, all `ET_DYN`, one section each | across `bin/`, `lib/`, `share/hip`, … |
| `.dat` files | 125, magic matches none | not device code; out of scope |

**Details:**
- **AMDGPU ELF:**
  - Every one is `ET_DYN`.
  - `EI_ABIVERSION` is 2 (code object V4) for 343, 3 (V5) for 4 and 4 (V6) for 86.
  - Feature bits are `0x000` (284), `0x100` (76) or `0x500` (73), so XNACK and SRAMECC are only ever unsupported or "any".
  - The generic version is 0 everywhere.
  - 432 carry an `amdgcn-amd-amdhsa--gfx…` string. The one that doesn't is `extop_gfx1150.co`, so the flags are the only target source for every file.
- **Uncompressed bundles:**
  - 36 have 28 entries (1 host + 27 device), 3 have 2 and 1 has 9.
  - Entry triples: `hipv4-amdgcn-amd-amdhsa--gfx…` 982, `host-x86_64-unknown-linux-gnu-` 40, `hip-spirv64-amd-amdhsa` 1.
- **Compressed bundles:** every one is header version 3, method 1.
- **Embedded sections:**
  - 170 are uncompressed bundles: 81 with 1 device entry, 74 with 27, the rest 10–35.
  - 543 are compressed (version 3, method 1).
  - They total 1,670,919,593 bytes (median 75,913, max 403,635,128).
- **Test declarations:** none of the 28 `CTestTestfile.cmake` files names a device-code path or directory (FR-001(e)).

## R2: What waybill emits today (FR-001 d)

From `analyze.py` against run 47027100226:

| Kind | Emitted |
|---|---|
| AMDGPU ELF | 433 present, every one `type: library` with `waybill:linkage-kind=dynamic` and no target. 3 are test-scoped (`excluded`). |
| Bitcode | 97 absent |
| Offload bundles | 40 + 69 absent |
| Hosts with `.hip_fatbin` | 713 present as host components, with nothing about the device code |

**Spec correction:** the spec's Context said "432 `.hsaco` … `library` (432) or `application` (3)". The measured figures are 433 AMDGPU ELF, all `library`. The 432 `.hsaco` names include 2 offload bundles. The spec is corrected to match.

**Corpus (FR-001(d), churn prediction):**
- **Device-code components:** no committed golden (28 targets, 84 files) has one. No component name ends `.hsaco`, `.co`, `.hipfb`, `.code`, `.spv` or `.bc`.
- **Local checkouts:** a magic scan of the 18 checkouts cached locally finds no AMDGPU ELF, bitcode or bundle.
- **image-postgres16:** the one target with bitcode. Its golden lists about 950 `.bc` paths under `/usr/lib/postgresql/16/lib/bitcode/`, which is PostgreSQL's LLVM JIT bitcode, all belonging to the `postgresql-16` deb.
  - **Why it won't change:** binary discovery skips OS-claimed paths before reading magic (`binary/discover.rs:126`), so these never reach the device-code reader.
  - **Inference, not measured:** these files carry a host triple, which R4 would also reject.

**Prediction:** all 84 golden files byte-identical. The dispatch verifies it (SC-004).

## R3: GPU target of a code object: the metadata note first, the ELF flags as fallback

**Revised 2026-12-03, at review.** The first decision read only the flags through a compiled-in table. Every GPU newer than that table would come out as `unknown-mach-0x…` until the table was updated, so the target now comes from what the file says about itself.

**Decision:**
- **Primary source, the note:** the `amdhsa.target` string of the file's `NT_AMDGPU_METADATA` note (ELF note type 32, owner `AMDGPU`, a msgpack map). The text after `amdgcn-amd-amdhsa--` is the target ID exactly as the compiler wrote it, feature suffixes included (`gfx90a:sramecc+:xnack-`). A new GPU needs no change to waybill. The msgpack reader finds that one key and skips every other value by its encoded length. It is bounded at 32 levels of nesting, and any inconsistency gives no note target.
- **Fallback, the flags:** used only when no note names a target. That is code object V2, a stripped note, or the one SDK file without the string. The flags are read as follows.
- **Processor:** from `EF_AMDGPU_MACH = e_flags & 0xff`, looked up in a table embedded in the binary:
  - LLVM's `AMDGPU_MACH_LIST` at the commit above (78 rows, 62 `amdgcn`, including 9 `-generic` targets);
  - plus the two rows LLVM removed in `8615f9aaffd4` (2025-02-19, "Replace gfx940 and gfx941 with gfx942"): `0x40 gfx940` and `0x4b gfx941`, added in `2e2e64df4a4f` and `1fc70210a6a5`. Machine values are never reused, so keeping retired rows is safe.
- **Unknown value:** recorded as `unknown-mach-0x<hex>`.
- **Features:** with `EI_ABIVERSION` ≥ 2 (V4+), XNACK is `e_flags & 0x300` (0x000 unsupported, 0x100 any, 0x200 off, 0x300 on) and SRAMECC is `e_flags & 0xc00` (0x000, 0x400, 0x800, 0xc00 likewise). `:xnack+` / `:xnack-` / `:sramecc+` / `:sramecc-` is appended only for on or off, in LLVM target-ID order (`sramecc` before `xnack`). With V3 (`EI_ABIVERSION` 1), bits `0x100` (xnack) and `0x200` (sramecc) mean *on*; no "off" is encodable. Older versions get no suffix.

**Rationale:**
- **A table goes stale; the note does not:** LLVM assigns a new MACH value for every new GPU.
- **The table's long-term home:** it is identity data, and belongs in the canonical identity dataset (#1667) with the other tables compiled into waybill. Until that exists it stays in code, which matches the plan for #1667 and #1545.
- **Measured:** the INFO line counts `targets_from_note` and `targets_from_flags`. The SDK re-measure records which source named each target (`measurements/after.md`).
- **Flags agree with the target strings:** the census found 39 distinct MACH values. All 39 agree with the target string in the same file, and 37 with LLVM's current table; the other 2 are the retired rows.
- **Every file has flags:** the flags are present in all 433 files, while the string is missing from one.
- **Features:** none of the SDK's files sets on or off, so the suffix never appears there. It exists so a code object built for `xnack+` is not recorded as the generic processor.

**Alternatives rejected:**
- **Flags only** (the first decision): stale for every GPU newer than the table. It was rejected at review.
- **Reporting a disagreement between note and flags:** the note is the compiler's own statement, and the census found no disagreement in 432 files. A disagreement would show up as a C250 target that differs from the flags, which `after.py` checks against the census.
- **A raw byte search for the target string:** the string can be absent (1 of 433) and could appear inside any data section.

## R4: LLVM bitcode, and which bitcode is device code

**Decision:**
- **Reader:** a bounded LLVM bitstream reader takes the module's `MODULE_CODE_TRIPLE` record (module block id 8, record code 2). It handles abbreviation definitions local to the block and the `BLOCKINFO` block, and skips every other sub-block by its length word. It stops at the triple or at the end of the module block's top-level records. It also handles the wrapper header (`0x0B17C0DE`, offset and size fields).
- **Classification:** a file is device code when the triple's architecture is a GPU architecture (`amdgcn`, `r600`, `nvptx`, `nvptx64`, `spirv64`). It is then recorded with that triple and no processor targets.
- **Everything else:** host triples, unreadable files and modules without a triple stay absent, as today (FR-008), and are counted.

**Rationale:**
- **The magic does not identify device code.** The corpus's one bitcode population (postgres's JIT bitcode) is host code.
- **A byte search for the triple misses files:** it found the triple in only 69 of the 97 SDK files, because the triple record is usually unabbreviated and each character is a 6-bit VBR value, which is not byte-aligned.
- **`llvm-dis` failed on 31 files** (run 47047143408) because they were written by a newer LLVM than the runner's.
- **The bitstream container is version-independent.** That is why `llvm-bcanalyzer` is the ground truth (third run) and why reading only the container is safe.

**Census, bitcode triples:**
- `llvm-dis`: `amdgcn-amd-amdhsa` 66, failed 31.
- `llvm-bcanalyzer` (fourth run, 47048016793, fixture `census/devicecode.py` decoding the record's operands; `devicecode.json` sha256 `97408a682fcfed8b0a3440c01ceb985546d3acb3a02eb7bb2660048a41ef2321`): `amdgcn-amd-amdhsa` for all 97. It agrees with `llvm-dis` on the 66 that `llvm-dis` read. The third run (47047603116) found the record in all 97 but extracted no string, because LLVM 18 prints operands, not a `record string`.
- **Result:** all 97 SDK bitcode files are GPU device code, so SC-002's 206 is confirmed.

**Alternatives rejected:**
- **Calling `llvm-dis` or `llvm-bcanalyzer` at scan time:** an external tool on the scan path, and version-dependent.
- **Treating every bitcode file as device code:** wrong for postgres.
- **Using the processor from function attributes (`target-cpu`):** it needs IR-level decoding of attribute groups. It is per-function, not per-file, and the 27 rocshmem files are per-processor by name only. Names are not used (FR-007).

## R5: Offload bundles

**Decision:**
- **Uncompressed:** read the header (24-byte magic, entry count, then per entry: offset, size, triple length, triple). Record each entry's ID in file order, and as targets the processor after `--` in each non-host entry.
- **Compressed (`CCOB`):** read only the header. The layout is clang's `RawCompressedBundleHeader`:
  - V1: magic, version, method, `u32` uncompressed size, `u64` hash;
  - V2: `u32` size, `u32` uncompressed size, hash;
  - V3: `u64` size, `u64` uncompressed size, hash.
  - The method is `llvm::compression::Format`: 0 zlib, 1 zstd.
  - Record version, method, size and uncompressed size, and mark the entries as not read.
- **Limits:** entry count is capped at 4096; a triple past the end of the data rejects the header (FR-008).

**Rationale:**
- **Both layouts are documented.** They are clang's on-disk formats (`llvm/lib/Object/OffloadBundle.cpp`), and the census parsed all 40 + 170 uncompressed and all 69 + 543 compressed headers with them.
- **Every compressed bundle uses zstd** (method 1). No zstd decoder is in the dependency tree (`Cargo.lock` has none), and adding one is a new dependency (FR-011). Decompression is follow-up #1808.
- **Zlib is not handled either:** zlib through the existing `flate2` would read none of the 612 files measured, so it is left out of scope.

## R6: Representation (FR-003, Principle V audit)

**Native fields audited:**

| Fact | CycloneDX 1.6 | SPDX 2.3 | SPDX 3.0.1 |
|---|---|---|---|
| What the file is | `component.type`: `library`, `file`, … (no "device code" or "archive") | `primaryPackagePurpose`: `LIBRARY`, `FILE`, `ARCHIVE`, … | `software_primaryPurpose`: `library`, `file`, `archive`, … |
| Which GPU it runs on | none (no architecture or target field) | none | none |
| Bundle entries, compressed header | none | none | none |
| PURL `arch` qualifier | — | — | — |

**Decision:**
- **Type:**
  - A code object keeps the type its header gives through the existing A13 mapping. All 433 are `ET_DYN`, which gives `library` / `LIBRARY` / `library`. That is accurate: the runtime loads a code object as a shared object of GPU kernels.
  - Bitcode and bundles get role `Object`, so `file` / `FILE` / `file` through A13.
- **Target and contents:** in a new row, C250 `waybill:device-code`, a JSON object (contract). The justification clause names the missing native field: no format has a target-architecture field.
- **Embedded device code:** a host binary's embedded device code goes in C251 `waybill:embedded-device-code`.
- **Binary class:** C10 `waybill:binary-class` gains `llvm-bitcode` and `clang-offload-bundle`, so the existing "which container format" row covers the new files.
- **Linkage:** C12 `waybill:linkage-kind` is absent on every device-code component.

**Rationale:**
- **Type:** keeping the A13 mapping means one source of truth for the type and no new parity mapping.
- **Linkage kind** describes host dynamic linking. A code object has no `DT_NEEDED` the host loader resolves, so it is wrong there (FR-002).

**Alternatives rejected:**
- **A new `BinaryRole` variant:** the types it would map to already exist, and it changes `waybill-common` for no wire difference.
- **`ARCHIVE` / `archive` for bundles:** CycloneDX has no counterpart, so the A13 extractor would need a per-format mapping. A bundle is also a linker and loader input, not a collection a consumer unpacks.
- **A PURL `arch` qualifier:** it changes the identity of 433 components, it holds one value where a bundle has up to 35, and no consumer reads it for `pkg:generic`.
- **Two rows (one for targets, one for kind):** they are read together, and one JSON value keeps them consistent across formats.

## R7: Device code inside host binaries (FR-005)

**Decision:** record it on the host only, as C251. Embedded images do not become components.

**Rationale:**
- **Mostly unreadable:** 543 of the 713 sections are zstd-compressed (R5), so their images are unreadable here. Components for them would have no contents to show.
- **Too many for what they add:** the 170 readable sections hold 3,500 device entries (sum of the entry counts). Each would be a component with no identity beyond (host, triple), and the targets already say everything they would.
- **No ownership question:** an embedded image is part of its host file, which is already a component.

**Alternative rejected:** a nested component per entry, which gives about 3,500 components with no information beyond C251's targets.

## R8: Test kernels (FR-006)

**Decision:** no new scoping. Device-code components stay eligible for spec 1533's test-scope pass:
- the pass's component kinds gain device-code files (C250), so bundles in `tests/rocm-debug-agent` are scoped by its existing `test-directory` rule;
- the 3 code objects scoped today keep their scope.

The 297 kernels under `share/rocrtst/gfx*/` are not scoped.

**Rationale:**
- **No rule identifies the rocrtst kernels:**
  - no `CTestTestfile.cmake` names them (R1, 28 files, 0 references);
  - `share/rocrtst` is not a test-directory name;
  - the declared test `bin/rocrtst64` is scoped by `ctest-declaration` (measured: `excluded`).
- **Linking kernels to `rocrtst64`** would need data-file ownership, which is #1807. The rocrtst case is added there.

## R9: What does not change

- **Host binaries:** identity, linkage and spec 1681 edges are unchanged. The 713 hosts gain C251 only.
- **Discovery:** discovery accepts three more magics. It already reads 4 bytes of every candidate, so there is no new I/O for other files.
- **Claimed paths:** OS-claimed paths are skipped before the magic check, as today.

## Follow-ups filed

- **#1807** (existing): ownership, now also covering the rocrtst kernels.
- **#1808**: read zstd-compressed offload bundles (612 on the SDK), which needs a decoder and is therefore a dependency decision.
