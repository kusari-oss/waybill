# Feature Specification: GPU device code is recorded as device code, with its target

**Feature Branch**: `1682-gpu-device-code`
**Created**: 2026-12-03
**Status**: Draft
**Input**: #1533. Related: #1543 (identifying components in built artifacts), #1564 (test scope on installed trees), spec 1681 (one component per library file).

## Context

GPU SDKs ship device code beside their host binaries:
- **AMDGPU code objects:** ELF files whose machine is `EM_AMDGPU`, with the GPU target (`gfx…`) in the ELF flags.
- **LLVM bitcode device libraries:** bitcode files with their own magic, not ELF.
- **Clang offload bundles:** a container of one or more device images, possibly with a host entry; the newer form is compressed.
- **Device code embedded inside host binaries:** fat-binary sections.

This is the vendor's own output, not third-party code. So the goal is an accurate inventory: say what each file is and which GPU it runs on. It is not identity matching.

### Measured on main (`2a898cb`, 2026-12-03)

The data is the ROCm SDK fixture (`kusari-sandbox/waybill-fixture-therock-sdk`, `measure-full` run 47027100226), measured in CI only. These counts come from the fixture's file listing and waybill's output. FR-001 commits the probe that reproduces and extends them.

- **AMDGPU code objects (433: 430 `.hsaco`, 2 `.bin`, 1 `.co`; census, research R1–R2):** recorded as ordinary ELF binaries, all type `library`. Each is unversioned, with `waybill:linkage-kind=dynamic`, no GPU target, and the compiler stamps waybill already reads. 3 are test-scoped. An earlier reading of "432 `.hsaco`, 3 `application`" was wrong: 2 of the 432 `.hsaco` names are offload bundles. Nothing in the binary tier reads the ELF machine or the target in the ELF flags.
- **Missing entirely:**
  - **`.bc` files (97):** 70 of them under `lib/llvm/amdgcn`.
  - **Offload bundles (109):** 40 uncompressed (`.code` 35, `.hipfb` 2, `.hsaco` 2, `.spv` 1) and 69 compressed (`.co` 67, `.code` 2). All 69 compressed bundles are zstd.
  - **Host binaries embedding device code (713):** present as components, but the device code in their `.hip_fatbin` sections is not recorded.

  Bitcode and bundles have no ELF magic, so discovery never returns them. The census (research R1) replaced the earlier guess that the `.co` files are bundles: 67 of the 68 are.
- **Test kernels:** per-GPU test kernels look like product code. 297 of the 433 code objects are under `share/rocrtst`.
- **Where the rest sits:** in package directories: `lib/rocblas` (75), `lib/hipblaslt` (50), `lib/rdc` (48), `lib/llvm` (70 bitcode files), `share/hsa-amd-aqlprofile` (27). Directly in `lib/` there are 27 per-target `librocshmem_device_gfx*.bc` files.
- **Not device code:** the tree also holds 125 `.dat` files under the same library directories. Whether any of those are device code is unmeasured.

Not yet measured, and required before design (FR-001):
- each file's magic, ELF machine and GPU target;
- each offload bundle's entries;
- how much device code sits inside host binaries;
- what waybill emits today for each kind;
- which public-corpus goldens contain any device code.

## Clarifications

### Session 2026-12-03

- Q: Does device code get tied to the package that ships it (containment or an edge from the host library)? → A: No. Ownership is out of scope; device-code components stand alone, as today. Tracked in #1807 with the measured counts of device code under each package directory.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A device code object says it is device code, and for which GPU (Priority: P1)

A security engineer scans an installed GPU SDK. Each AMDGPU code object appears as device code with its GPU target, for example `gfx1150`, not as a host shared library with dynamic linkage. Someone asking "what runs on the GPU, and on which GPUs" gets an answer from the document.

**Why this priority**: the 433 code objects are already in the document, labelled wrongly. Fixing the label and adding the target is the largest correction for the least change.

**Independent Test**: scan a synthetic tree holding an AMDGPU code object with a known target. Its component is classified as device code with that target, has no host linkage kind or host role, and agrees across the three formats.

**Acceptance Scenarios**:

1. **Given** an ELF file whose machine is AMDGPU with target `gfx90a`, **When** scanned, **Then** its component carries the device-code classification and target `gfx90a`, has no host linkage kind, and is not versioned.
2. **Given** a host shared library in the same tree, **When** scanned, **Then** its component is unchanged.

---

### User Story 2 - Device code outside ELF is in the inventory (Priority: P2)

The same engineer finds the LLVM bitcode device libraries and the offload bundles in the document, each recorded as device code with the targets it holds. A bundle lists its entries.

**Why this priority**: 206 device-code files (97 bitcode, 109 bundles) are missing from the document entirely today.

**Independent Test**: scan a synthetic tree holding a bitcode file, an uncompressed offload bundle with one host and two device entries, and a compressed bundle. Each appears with its kind and targets; the uncompressed bundle lists its three entries.

**Acceptance Scenarios**:

1. **Given** an LLVM bitcode file whose module triple names a GPU architecture, **When** scanned, **Then** it is a component recorded as device code, with that triple.
2. **Given** an LLVM bitcode file with a host triple, **When** scanned, **Then** it is absent, as today.
3. **Given** an uncompressed offload bundle with a host entry and two `gfx` entries, **When** scanned, **Then** its component lists the three entries and the two device targets.
4. **Given** a compressed bundle, **When** scanned, **Then** its component records at least the facts its header gives, and the document does not claim to have read entries it could not.

---

### User Story 3 - Device code inside a host binary is visible (Priority: P3)

A host binary that carries embedded device code says so: which GPU targets it holds, and how much. Whether the embedded images also become components of their own is decided from the measurement.

**Why this priority**: it completes the inventory, but its size on the SDK is unmeasured (FR-001(c)).

**Independent Test**: scan a host ELF carrying an embedded fat-binary section with two device targets. Its component records the targets and the embedded size.

**Acceptance Scenarios**:

1. **Given** a host binary with an embedded fat-binary section, **When** scanned, **Then** its component records the embedded targets and size. Its identity, linkage and dependency edges are unchanged.

---

### User Story 4 - Nothing else moves (Priority: P4)

A maintainer regenerates the corpus goldens. Every change is one FR-001's predictions explain. Host binaries, their linkage and spec 1681's edges are unchanged.

**Why this priority**: the change must not move documents it does not concern.

**Independent Test**: regenerate the corpus goldens through the dispatch and diff them against FR-001's predictions, with no mismatches and no misses.

**Acceptance Scenarios**:

1. **Given** a tree with no device code, **When** scanned, **Then** the document is byte-identical to today's.

---

### Edge Cases

- **A code object for several targets, or a generic target:** every target is recorded, and a generic target is recorded as given.
- **An AMDGPU ELF with flags this version does not know:** the target is recorded as unknown with its raw value, never guessed.
- **A truncated or malformed bundle or bitcode header:** the file keeps today's treatment (absent, or an ordinary binary), and the reason is counted. The scan does not fail.
- **A bundle entry for a host triple:** listed as the host entry, not as device code.
- **NVIDIA device code (`EM_CUDA`, cubin, fatbin):** handled the same way if FR-001 finds any. Otherwise it is recorded as out of scope, with the count.
- **Per-GPU test kernels:** they get the test scope only if FR-001(a) shows that #1564's existing declaration rules, or a stated directory fact, identify them. No new path guess.
- **Device code reached through a symlink:** spec 1681 applies. It is one component, with the link as an occurrence.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first)**: Before any behaviour change, a probe committed beside this spec and run as `python3 -I -B`, with its date and input sha256s recorded, MUST measure on the SDK fixture, in the fixture repository's CI only:
  - (a) per file: magic (ELF, LLVM bitcode raw or wrapped, offload bundle, compressed bundle); for ELF, the machine, type and GPU target from the flags (and the AMDGPU note metadata if present); counts by kind, size and directory;
  - (b) per offload bundle: its entries (host and device triples, targets), and whether it is compressed;
  - (c) host binaries embedding device code: which, how many, how large;
  - (d) what waybill emits today for each, by joining with `measure-full`'s output, and which public-corpus goldens contain any device code, as churn predictions written before any code change.
- **FR-002**: A device-code ELF (AMDGPU; NVIDIA if FR-001 finds any, and the census found none) MUST be classified as device code. It has no host linkage kind and contributes no host linkage observations, and it records its GPU target(s). Its type is the native one its ELF header gives (research R6: a code object is a loadable shared object, `library`).
- **FR-003**: The representation of FR-002 in CycloneDX, SPDX 2.3 and SPDX 3 MUST be decided in research against what each specification offers natively. A native field is preferred to a new `waybill:` row (Principle V). All three formats MUST agree (`assert_parity`).
- **FR-004**: LLVM bitcode files whose module triple names a GPU architecture, and offload bundles, MUST be discovered and recorded as device code with their targets. Bitcode with a host triple is not device code and stays absent (research R4: the corpus's only bitcode, in the postgres16 image, is host JIT code). An uncompressed bundle lists its entries. A compressed bundle records the facts its header gives, and is marked as not read beyond them.
- **FR-005**: A host binary that embeds device code MUST record, at minimum, the embedded targets and size. Whether embedded images become their own components is decided in research from FR-001(c), and the decision is recorded with its numbers.
- **FR-006**: Per-GPU test kernels get the test scope only when FR-001(a)'s data shows an existing rule (#1564) or a stated directory fact identifies them. The decision is recorded.
- **FR-007**: No device code is versioned from a file name or a target.
- **FR-008**: A malformed or unknown device-code header degrades to today's treatment, with the reason counted. The scan never fails on one.
- **FR-009**: Host binaries' identity, linkage and spec 1681's edges are unchanged. Documents of trees with no device code are byte-identical.
- **FR-010**: No identity matching is attempted for device code.
- **FR-011**: No new Cargo dependencies.
- **FR-012**: Ownership is out of scope (2026-12-03 clarification). A device-code component is not tied to the package that ships it, by containment or by an edge. Today's lack of a relationship is unchanged. #1807 tracks it.

### Key Entities

- **Device code object**: a file whose code runs on a GPU (an AMDGPU ELF; LLVM bitcode for a GPU triple). Attributes: kind, GPU target(s).
- **Offload bundle**: a container of entries, each a target triple and an image. It may be compressed.
- **Embedded device code**: a fat-binary section inside a host binary, holding device images for one or more targets.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the SDK fixture, every AMDGPU code object FR-001(a) finds is recorded as device code with its target(s): today 0 of 433.
- **SC-002**: On the SDK fixture, every GPU-triple bitcode file and every offload bundle FR-001(a) finds is in the document as device code: today 0 of 206.
- **SC-003**: No device-code component carries a host linkage kind or a version.
- **SC-004**: Regenerated corpus goldens match FR-001(d)'s predictions, with 0 mismatches and 0 misses.
- **SC-005**: Documents of trees with no device code are byte-identical. On the SDK fixture, host components differ only by C251: their identity, type, linkage and edges are unchanged.
- **SC-006**: Three repeated scans of the synthetic fixtures and of the SDK fixture give identical documents.

## Assumptions

- **A1.** The GPU target in an AMDGPU ELF's flags, and the entry triples in an offload bundle header, are documented formats, readable without new dependencies. FR-001 checks this against real files.
- **A2.** The fixture's file listing and the census are faithful to the pinned tarball, which is verified by its sha256.
- **A3.** Device code is the vendor's own build output. Recording it accurately is the goal, and advisory matching for it is out of scope.
- **A4.** Waybill does no vulnerability matching.
