# Feature Specification: Compressed GPU offload bundles record their targets

**Feature Branch**: `1684-zstd-offload-bundles`
**Created**: 2026-12-03
**Status**: Draft
**Input**: #1808. Related: #1533 (spec 1682, GPU device code), #1530 (spec 1683, archives in a scanned tree), #1543 (identifying components in built artifacts).

## Context

Clang can compress the offload bundles that hold GPU device code. A compressed bundle starts with the `CCOB` magic and a small header (version, compression method, sizes, a hash), followed by the compressed payload. The payload is an ordinary uncompressed bundle: it lists the bundle's entries, and the entries name the GPU targets.

### What waybill records today (main `4881ce96`)

Spec 1682 reads a compressed bundle's header only:
- a standalone bundle file gets C250 `waybill:device-code`;
- a host binary's `.hip_fatbin` section gets C251 `waybill:embedded-device-code`.

Both carry `compressed` (version, method, size, uncompressed size) and `"entries-read": false`. Neither has entries or targets: the document cannot say which GPUs that code runs on.

### Measured (spec 1682, census-devicecode run 47046339379, ROCm SDK fixture, CI only)

| Where | Compressed bundles | Header |
|---|---|---|
| Standalone files: `lib/hipblaslt` 47, `lib/rocblas` 20, `share/hip` 2 | 69 | all version 3, method 1 (zstd) |
| `.hip_fatbin` sections of host binaries | 543 of 713 | all version 3, method 1 (zstd) |

- **Unknown targets:** 612 device-code payloads, as counted by spec 1682 (first bundle per section). The census below corrects this to 2,785.
- **Largest compressed `.hip_fatbin` section:** 403,635,128 bytes.
- **No decoder:** the workspace has no zstd decoder, so reading these payloads needs one (Constitution Principle I governs which).

Spec 1683 hit the same gap. A zstd stream in a scanned tree is reported as `unsupported-compression`, because without a decoder the scan cannot tell whether it holds a tar.

### Measured for this spec (FR-001; research R1–R2; `census-ccob` runs 47183352344 and 47184302572)

The figures above came from spec 1682's census, which read only the **first** bundle of each section. Reading every bundle changes them:
- **Compressed bundles: 2,785,** not 612. 69 are standalone files and 2,716 sit in 546 host sections. Every one is version 3 and zstd.
- **Every payload decodes.** Each declares a frame content size equal to its header's uncompressed size.
- **Concatenation:** 253 of the 713 sections hold more than one bundle, up to 508. 66 of them are uncompressed-only, and today their C251 lists one bundle's entries.
- **Size and cost:** decoded payloads total 7.28 GB, and the largest is 4.0 GB. Decoding all of them costs 19.3 s with the C `zstd` tool. The entry tables a reader needs are at most 2,132 bytes.
- **zlib:** none.

### Measured before design (FR-001)

- Each payload's actual decompressed size, and whether it matches the header.
- The entries and targets inside each payload.
- Whether a `.hip_fatbin` section holds more than one bundle (concatenated bundles).
- The time and peak memory to decompress the largest payload.
- Which public-corpus goldens contain a compressed bundle or a zstd stream.

## Clarifications

None yet.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A compressed device-code file names its GPU targets (Priority: P1)

A security engineer scans an installed GPU SDK. A compressed offload bundle shipped as a file is recorded with its entries and GPU targets, exactly as an uncompressed bundle with the same contents would be. Someone asking "which GPUs does this library's device code run on" gets an answer for compressed bundles too.

**Why this priority**: 69 standalone files hold the device code of two major libraries (`hipblaslt`, `rocblas`), and today none of them names a target.

**Independent Test**: scan a synthetic tree holding a compressed bundle (one host entry, two device entries for different targets). Its component lists the three entries and the two targets, keeps the header facts, and agrees across the three formats.

**Acceptance Scenarios**:

1. **Given** a compressed bundle file whose payload decodes to a bundle with entries for `gfx90a` and `gfx942`, **When** scanned, **Then** its component records those entries and the targets `gfx90a` and `gfx942`, alongside its header facts.
2. **Given** the same bundle uncompressed, **When** scanned, **Then** the two components record the same entries and targets; only the compression facts differ.

---

### User Story 2 - Embedded compressed device code names its GPU targets (Priority: P1)

A host binary whose embedded device-code section is compressed records the embedded entries and targets, as one with an uncompressed section already does.

**Why this priority**: 546 host sections hold 2,716 compressed bundles: the larger share of the unknown targets.

**Independent Test**: scan a synthetic host binary whose `.hip_fatbin` section is a compressed bundle. Its C251 record lists the entries and targets. The host's own identity, linkage and edges are unchanged.

**Acceptance Scenarios**:

1. **Given** a host binary with a compressed `.hip_fatbin` section holding entries for two GPU targets, **When** scanned, **Then** its record names both targets and the section size, and the host component is otherwise unchanged.

---

### User Story 3 - A bad or oversized payload never misleads and never breaks the scan (Priority: P1)

A payload can be damaged, can lie about its size, or can be large enough to exhaust memory. The scan bounds decompression, cross-checks the result against the header, and when anything is wrong it keeps today's header-only record and counts why.

**Why this priority**: reading untrusted compressed data must not make a scan unsafe or make the document claim entries it did not read.

**Independent Test**: scan synthetic compressed bundles, one for each condition in FR-005:
- an unknown method;
- a zstd window over the bound;
- a payload that does not decode (truncated, or garbage after the magic);
- a frame whose declared content size is absent or differs from the header's;
- an entry table longer than the head bound;
- an entry lying outside the declared size.

Each keeps the header-only record (`"entries-read": false`), its reason is counted, and the scan completes.

**Acceptance Scenarios**:

1. **Given** a compressed bundle whose zstd frame declares a window above the bound, **When** scanned, **Then** nothing is decoded, the record is header-only, and the reason `window-too-large` is counted.
2. **Given** a compressed bundle whose frame declares a content size different from the header's uncompressed size, **When** scanned, **Then** the record is header-only and the reason `content-size-mismatch` is counted.
3. **Given** a truncated payload, **When** scanned, **Then** the record is header-only, the reason `undecodable` is counted, and the scan completes.
4. **Given** a payload whose entry table is incomplete within the head bound, or names an entry outside the declared size, **When** scanned, **Then** the record is header-only, with `table-incomplete` or `entry-out-of-range` counted.

---

### User Story 4 - zstd streams in a scanned tree are looked inside (Priority: P2)

With a zstd decoder available, a zstd-compressed stream in a scanned tree is treated as spec 1683 treats gzip:
- a stream holding a tar is opened, within the archive budget;
- a compressed single file is not reported;
- a stream that does not decode is listed as `unreadable` (research R7). `unsupported-compression` remains for xz, bzip2, lz4 and lzip.

**Why this priority**: it removes false "not opened" reports and their coverage cap (spec 1683, FR-004) for zstd. It is secondary to the device-code gap that motivates the decoder.

**Independent Test**: scan a tree with a zstd-compressed tar holding a pkg-config file, and a zstd-compressed text file. The tar's members appear with `<archive>!/<member>` paths, the text file is not reported, and no C252 entry names either.

**Acceptance Scenarios**:

1. **Given** a zstd-compressed tar, **When** scanned, **Then** its members are inventoried as for a gzip-compressed tar.
2. **Given** a zstd-compressed single file, **When** scanned, **Then** it is neither a component nor listed as not opened.
3. **Given** a zstd stream that does not decode, **When** scanned, **Then** it is listed as `unreadable` (research R7), as an undecodable gzip stream is.

---

### Edge Cases

- **Several bundles in one section (measured: 253 sections, up to 508 bundles):** every bundle's entries and targets are recorded (research R5). The record says how many bundles it covers, and how many compressed ones were not read. A count is never silently short. This also corrects spec 1682's first-bundle-only reading of uncompressed sections.
- **Methods other than zstd:** none was measured (FR-006). zlib (method 0) and an unknown method keep the header-only record (`unknown-method`), with `method` written as today (`zlib`, `unknown-<n>`).
- **Header versions:** versions 1, 2 and 3 are already parsed (spec 1682). An unknown version keeps today's treatment.
- **Hash field:** the header carries the low 8 bytes of the MD5 of the uncompressed payload (measured in all 2,785, research R6). It is not verified, because that needs the whole payload decoded (FR-004), and no field claims it was.
- **Host-triple-only bundles:** a decoded payload with only a host entry records that entry and no device targets, as an uncompressed one does.
- **OS-owned paths:** unchanged (spec 1682 and 1683 exclude them before reading).
- **Determinism:** entries are recorded in the order the decoded bundle lists them; the document does not depend on decode timing or thread order.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first, CI only)**: Before any design is fixed, a probe committed beside the spec, run as `python3 -I -B` in `kusari-sandbox/waybill-fixture-therock-sdk` workflows (never against the SDK locally), MUST record, with the date and every input's sha256:
  - **a.** For every compressed bundle, standalone and in `.hip_fatbin` sections:
    - header version, method, and declared compressed and uncompressed sizes;
    - the actual decompressed size (decoded with the `zstd` command-line tool);
    - the decoded bundle's entries and targets;
    - how many bundles each section holds.
  - **b.** What waybill emits today for each (C250/C251 with `"entries-read": false`), joined with `measure-full` output.
  - **c.** Which public-corpus goldens contain a compressed bundle or a zstd stream, and the predicted change to each. The public-corpus census may run locally over the targets' pinned trees.
  - **d.** The largest decompressed size, and the wall time and peak memory to decompress it on the runner.
- **FR-002**: A compressed bundle whose payload decodes, passes the bound and matches its declared size MUST be recorded with the entries and targets of the decoded bundle, by the same rules as an uncompressed bundle. Standalone files use C250; host sections use C251.
- **FR-003**: The header facts (`compressed`) MUST stay on a decoded bundle's record. When its entries are read, `entries-read` MUST be removed; `"entries-read": false` stays only on a record whose entries were not read. Decided in research R5, against spec 1682's contract, and specified in `contracts/device-code.md`. Both formats' parity extractors move with it.
- **FR-004** (amended by research R3/R4): Decoding MUST be bounded:
  - **Decoded bytes:** at most 64 KiB per payload. Only the entry table is read; a payload is never decoded in full, since its largest is 4.0 GB.
  - **Window:** at most 256 MiB, refused before any allocation.

  Both bounds come from FR-001's measurements. No operator flag is needed: nothing scales with payload size.
- **FR-005** (amended by research R3): A payload MUST keep today's header-only record (`"entries-read": false`) when any of these holds:
  - its method is not read, or its window is over the bound;
  - its frame does not decode;
  - its frame's declared content size is absent, or differs from the header's uncompressed size;
  - its entry table is incomplete within the bound;
  - an entry lies outside the declared size.

  The reason MUST be counted in the binary pass's INFO line. The scan MUST NOT fail on one.
- **FR-006**: zlib-compressed bundles (method 0) keep today's header-only treatment. FR-001a found none (research R1).
- **FR-007**: The decoder dependency MUST be decided in research against Constitution Principle I:
  - prefer a pure-Rust decoder, with decode-only features;
  - a crate that compiles C is allowed only if no pure-Rust option is viable, with the alternatives and the reasons recorded, and it must link statically;
  - research records the change in binary size and the added dependency tree.
- **FR-008**: Spec 1683's archive detection MUST use the decoder: a zstd stream is peeked for a tar as a gzip stream is.
  - **A tar:** opened within the archive budget.
  - **A compressed single file:** not reported.
  - **A stream that does not decode:** reported as not opened, under the reason research assigns from spec 1683's closed set.
  - Spec 1683's reference documentation and FR-007 decision are updated to match.
- **FR-009**: Documents of trees with no compressed bundle and no zstd stream MUST be byte-identical to today's. Host binaries' identity, linkage and edges are unchanged.
- **FR-010**: All three formats MUST carry the decoded entries and targets with equal content (`assert_parity`).
- **FR-011**: No target or version is derived from a file name.

### Key Entities

- **Compressed bundle**: a `CCOB` header (version, method, declared sizes, hash) plus a compressed payload that decodes to an uncompressed bundle.
- **Decoded bundle**: the payload's entries (each a target triple, host or device) and the GPU targets they name.
- **Decoding bounds**: at most 64 KiB decoded per payload, and a zstd window of at most 256 MiB (FR-004, research R3/R4).
- **Unread reason**: why a payload kept the header-only record, a closed set: `unknown-method`, `window-too-large`, `undecodable`, `content-size-mismatch`, `table-incomplete`, `entry-out-of-range` (FR-005, data-model).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the SDK fixture, all 2,785 compressed bundles record the census's entries and targets: today 0 of 2,785. This covers 69 C250 records and the bundles behind 546 C251 records.
- **SC-002**: Every bundle FR-001a cannot decode, or that is over the bound, keeps the header-only record with its reason counted. The decoded and header-only counts add up to the census total.
- **SC-003**: On the SDK fixture, components with no compressed device code are unchanged, and host components change only in their C251 record.
- **SC-004**: Regenerated corpus goldens match FR-001c's predictions, with 0 mismatches.
- **SC-005** (amended): On the SDK fixture, the branch's median scan time is at most `main`'s median, plus `main`'s run-to-run spread (max − min), plus the median of the scan's own `head_read_seconds` (the time spent reading compressed payloads' heads, reported on the binary pass's INFO line). All are measured in the same `measure-full` run, three runs each. The cost is measured by the scan itself, never predicted (research R9).
- **SC-006**: Three scans of the same input produce identical documents once the serial number and timestamps are masked.
- **SC-007**: The synthetic fixtures in Testing pass in all three formats. A mutation of each of the following is caught by at least one test:
  - the bound check;
  - the size cross-check;
  - the archive peek.

## Testing

Synthetic `waybill-fixture-*` fixtures are built at test time:
- a `CCOB` version 3 zstd bundle with one host entry and two device entries, as a standalone file and inside a host ELF's `.hip_fatbin` section;
- a `CCOB` whose header understates the decompressed size;
- a truncated payload;
- a frame whose window is over the bound, and one whose entry table runs past the head bound;
- a zstd-compressed tar in a scanned tree, and a zstd-compressed single file.

Tests assert C250/C251 entries and targets, and the parity of all three formats through `assert_parity`. Mutation tests cover SC-007's list, and their results are recorded beside the spec. After the change, the SDK fixture is re-measured. Goldens are regenerated only through the `public-corpus.yml` dispatch and checked against FR-001c's predictions.

## Assumptions

- **The payload is an ordinary bundle:** a decoded payload has the uncompressed bundle layout spec 1682 already parses (clang's `OffloadBundle` format). FR-001a checks this against every real file.
- **zstd is the measured method:** every measured bundle is method 1. zlib support is conditional on the census (FR-006).
- **The decoder is new:** the workspace has no zstd decoder today (spec 1682 research R5), so this spec adds one dependency, justified under FR-007.
- **Device code is the vendor's own output:** recording targets accurately is the goal; identity matching and advisories for device code stay out of scope (spec 1682 A3).
- **Ownership stays out of scope:** device code is still not tied to the package that ships it (#1807).
- **One PR:** one gate, one PR. Refs #1808, #1533, #1530, #1543.
