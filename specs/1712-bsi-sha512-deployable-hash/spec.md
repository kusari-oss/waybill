# Feature Specification: BSI TR-03183-2's hash of the deployable component

**Feature Branch**: `1712-bsi-sha512-deployable-hash`
**Created**: 2026-12-09
**Status**: Draft
**Input**: User description: "BSI TR-03183-2's hash of the deployable component: SHA-512 for every file waybill hashes, in the place the guideline maps it (#1905, #1906)."

## Clarifications

### Session 2026-12-09

- Q: Is the BSI placement (the CycloneDX `distribution` reference and `bsi:component:filename`, and the SPDX 3 `hasDistributionArtifact` file) always emitted, or only on request? → A: Only on request, through a BSI profile (`--profile bsi-tr-03183`). The SHA-512 in the standard hash fields is always emitted. The profile is the place later BSI-only output (#1907, #1926) can join.
- Q: Does the document record that the BSI profile was used? → A: Yes. One document-scope annotation (a new C-row) names the profile, present only when the profile is on. It names the profile requested and claims no conformance.

## Background

### What the guideline requires

BSI TR-03183-2 v2.1.0 (2025-08-20), read from the PDF:

- **§3.2.1:** a component is "a logical component, a single executable file or an archive file", and these MUST be represented as components. **§8.1.4:** executable files include compiled binaries, shared libraries and interpreted code (Python, Shell, Java).
- **§5.2.2, Table 3** ("For each component included in an SBOM, at least the following information MUST be provided"): "Hash value of the deployable component: cryptographically secure checksum (hash value) of the deployed/deployable component (i.e. as a file on a mass storage device) as SHA-512". SHA-512 is the only algorithm named. The hash belongs to each executable file and each archive file.
- **§3.2.2:** a logical component (an installed package, application or operating system) addresses no hash and no filename. **§3.2.1:** information not available because of how a component is assembled "has to be omitted", for example for a statically linked library.
- **§5.1, §3.2.4:** dependencies outside the scope of delivery are only identified, with no hash.
- **§8, notes:** additional hash values may be included, so SHA-256 stays.
- **§8.2, Table 9,** maps the field:
  - CycloneDX 1.6: `externalReferences[{type: "distribution", hashes: [{alg: "SHA-512", …}]}]` on the component, and the filename as the property `bsi:component:filename`.
  - SPDX 3.0.1: the package → a `Relationship` of type `hasDistributionArtifact` (completeness `complete`) → a `software_File` carrying `name` and `verifiedUsing [{algorithm: "sha512"}]`.
  - SPDX 2.3 is not mapped; v2.1.0's minimum is SPDX 3.0.1.

### Measured at `main` `df5ecc20`

- **The TR's CycloneDX example is not valid as written.** It omits `url`, but `externalReference` requires both `url` and `type` in the 1.6 and 1.7 schemas (vendored in `tests/fixtures/schemas`). `url` is an `iri-reference`, so a relative path to the file is valid. Copying the example as written would make the document schema-invalid.
- **What waybill hashes today.** Every hash waybill computes itself is SHA-256. On the ROCm SDK (gfx1150 7.14.0a20260612, local copy) the scan hashes 2,796 file components, 11.92 GiB counting one copy each:
  - 1,668 ELF files (7.58 GiB);
  - 820 static libraries (4.26 GiB);
  - 91 LLVM bitcode files, 109 offload bundles and 4 archives;
  - 104 file-tier files.

  None of them carries SHA-512.
- **Cost probe** (`measurements/hashbench/`). Setup: `sha2` 0.10.9 as waybill builds it, 1.28 GiB of SDK libraries held in memory, aarch64 Apple M5 Max, median of 3 runs.
  - Throughput: SHA-256 558 MiB/s, SHA-512 881 MiB/s, both in one pass 344 MiB/s. Adding SHA-512 costs about 1.6× SHA-256 alone.
  - At 881 MiB/s, the SDK's 11.92 GiB is about 14 s of CPU on this host. That figure is derived from the probe, not measured.
  - x86-64 CI runners are not measured.
- **Corpus.** 13 of 28 goldens hold file components, 187 in all:

  | Golden | File components |
  |---|---|
  | `image-postgres16` | 119 |
  | `haskell-language-server` | 29 |
  | `maven-guice` | 13 |
  | `nix-closure-slacklinker`, `rust-ripgrep` | 7 each |
  | `nix-closure-slack-web` | 3 |
  | `haskell-aeson`, `pants-example-golang` | 2 each |
  | `go-opentelemetry`, `npm-express`, `pants-example-django`, `pants-example-jvm`, `pants-example-python` | 1 each |

  `pants-example-javascript` already carries 302 SHA-512 values from npm `integrity`.

### What this does not achieve

This feature does not make a document fully conformant to the TR on its own. The TR also wants every delivered executable file to be a component, interpreted code included (#1926). On the SDK, 845 interpreted-code files (842 of them `.py`) appear nowhere in the document. This feature hashes the files waybill already reports as components, and the documents and documentation must not claim more.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Each file component carries its SHA-512 (Priority: P1)

A consumer preparing an SBOM for BSI TR-03183-2 needs the SHA-512 of every executable or archive file the document lists as a component. waybill already reads each such file to compute its SHA-256, but emits no SHA-512, so the consumer must re-read every file or give up conformance for this field.

**Why this priority**: SHA-512 is a required field of every component the TR fully describes, it is the only algorithm the TR names, and waybill already has each file's bytes in hand.

**Independent Test**: Scan a synthetic tree with one of each kind of file component. Each component carries a SHA-512 equal to the file's own SHA-512, computed independently, next to its existing SHA-256.

**Acceptance Scenarios**:

1. **Given** an unowned ELF library, an ELF program, a static library, a tar archive, an AMDGPU code object, an offload bundle, a GPU bitcode file and a file-tier file, **When** the tree is scanned in each format, **Then** every one of those components carries exactly one SHA-512 and exactly one SHA-256, each equal to the digest of its file.
2. **Given** two identical copies of a library folded into one component (spec 1709), **When** the tree is scanned, **Then** the component carries one SHA-512.
3. **Given** a tree with no file component (a lockfile-only project), **When** it is scanned, **Then** the output is byte-identical to before.
4. **Given** a lockfile that records SHA-512 values (npm `integrity`), **When** the tree is scanned, **Then** those values are unchanged and nothing is added to those components.
5. **Given** the hashes-off option, **When** the scan runs, **Then** no component carries a SHA-512.

---

### User Story 2 - The hash is where the guideline puts it (Priority: P2)

A consumer reading a waybill SBOM with BSI's mapping (TR-03183-2 §8.2, Table 9) looks for the deployable hash in the CycloneDX `distribution` reference and in SPDX 3's `hasDistributionArtifact` file. It looks for the filename in `bsi:component:filename` and in that file's `name`.

**Why this priority**: The TR states where each field goes. A SHA-512 in a different slot is not found by a consumer following the TR. It depends on US1 for the digest.

**Independent Test**: With the BSI profile requested, for each file component in the synthetic tree, the CycloneDX component carries one `distribution` reference with the SHA-512 and a schema-valid `url`, plus `bsi:component:filename`. Each file-level binary's SPDX 3 package links through `hasDistributionArtifact` (completeness `complete`) to one file element carrying the filename and the SHA-512. A file-tier component is already an SPDX 3 file carrying its name and SHA-512, and gets no second element. Every document validates against its schema.

**Acceptance Scenarios**:

1. **Given** a file component and the BSI profile, **When** it is emitted in CycloneDX 1.6 or 1.7, **Then** it carries exactly one external reference of type `distribution` whose hashes are its SHA-512, whose `url` is the file's path relative to the scan root, and the document validates against that version's schema.
2. **Given** the same component, **When** it is emitted, **Then** it carries `bsi:component:filename` equal to the file's name, without its directory.
3. **Given** a file-level binary (an SPDX 3 package) in SPDX 3, **When** it is emitted, **Then** one `software_File` named by the filename, carrying the SHA-512, is the target of one `hasDistributionArtifact` relationship (completeness `complete`) from the package, and the document passes `spdx3-validate`. A file-tier component (already a `software_File`) gets no second element; its own element carries its name and SHA-512.
4. **Given** a component with several paths (copies folded, or links), **When** it is emitted, **Then** the filename and `url` name one path, chosen the same way in every scan and every format.
5. **Given** SPDX 2.3 output, with or without the profile, **When** the component is emitted, **Then** it carries the SHA-512 as a checksum and nothing else new.
6. **Given** a component that is not a file of its own (a package read from a database or lockfile, or a library found statically linked inside a binary), **When** it is emitted, **Then** it carries no `distribution` reference, filename property or `hasDistributionArtifact` (TR §3.2.1, §3.2.2).
7. **Given** no profile, **When** any tree is scanned, **Then** no `distribution` reference, `bsi:component:filename`, `hasDistributionArtifact` or profile annotation appears.
8. **Given** an unknown profile name, **When** the scan is started, **Then** it is refused with a message naming the known profiles, before anything runs.
9. **Given** the BSI profile and a tree with no file component, **When** it is scanned, **Then** the document carries the profile annotation and no placement.

---

### User Story 3 - The checks hold the claim (Priority: P3)

A maintainer wants the corpus and the coverage documentation to fail when a file component loses its SHA-512 or its BSI placement. The documentation must state what the TR conformance covers and what it does not.

**Why this priority**: Spec 1711 showed that a check passing on one example cannot see a gap. This feature's claim needs the same guard I17 gives the SHA-256.

**Independent Test**: Invariant I17 fails on a document where a `file-sha256` component lacks its SHA-512 or carries a different one. A coverage statement names #1926 as the part of conformance not delivered.

**Acceptance Scenarios**:

1. **Given** a document where one file component lacks its SHA-512, **When** the invariants run, **Then** I17 reports a violation.
2. **Given** a document where one file component's `distribution` reference or SPDX 3 file disagrees with its SHA-512, **When** the invariants run, **Then** a violation is reported.
3. **Given** the documentation of BSI coverage, **When** a reader reads it, **Then** it states that SHA-512 and its placement cover the files waybill reports as components, and that listing every delivered executable file is not yet done (#1926).

---

### Edge Cases

- **A file component's PURL names only its SHA-256.** The SHA-512 lives only in the hash fields; the identity is unchanged.
- **Files inside an opened archive** (`<archive>!/<member>`) are file components with their own SHA-512. The `url` and filename use the member's path as the document already spells it.
- **A file-tier component listing several paths** with one content: one SHA-512, and one deterministically chosen path for `url` and filename.
- **A component already carrying a SHA-512 from a lockfile** (npm): unchanged; it is not a file waybill hashed.
- **Soname stand-ins, bundled trees, version-string and fingerprint identities** have no file of their own: no SHA-512, no placement (§3.2.1).
- **An archive component that is not opened** (spec 1683): it is a file and gets its SHA-512 like any other.
- **Hashes off with the BSI profile:** no digest anywhere. The filename property, the `distribution` reference's `url` and the SPDX 3 file's name stay, because the TR's filename is a separate field from its hash (research R8).
- **A file that cannot be read a second time** is never re-read: both digests come from the one read that exists today.

## Requirements *(mandatory)*

### Functional Requirements

**SHA-512 (#1905)**

- **FR-001**: Every component that is a file waybill hashes itself MUST carry that file's SHA-512 beside its SHA-256. This covers file-level binaries (ELF, Mach-O, PE, GPU code objects, offload bundles, LLVM bitcode), static libraries, archives and file-tier files.
- **FR-002**: Both digests MUST come from the same read of each file. No file is read more often than today.
- **FR-003**: The SHA-512 MUST appear in every format's hash field: CycloneDX `hashes`, SPDX 2.3 `checksums`, SPDX 3 `verifiedUsing`. A component MUST NOT carry more than one SHA-512.
- **FR-004**: Components that are not a file waybill hashed MUST NOT gain a SHA-512. This covers packages read from databases, lockfiles or manifests, and identities found inside a binary. Hashes a lockfile records MUST stay as they are.
- **FR-005**: The hashes-off option MUST remove the SHA-512 as it removes every other hash.

**Placement (#1906)**

- **FR-006**: Each such component MUST carry, in CycloneDX, exactly one external reference of type `distribution` whose `hashes` hold its SHA-512 and whose `url` is a schema-valid reference to the file: its path relative to the scan root. It MUST also carry the property `bsi:component:filename`, the file's name.
- **FR-007**: In SPDX 3, each such package MUST be the source of exactly one `hasDistributionArtifact` relationship (completeness `complete`) to one `software_File` element carrying the file's name and its SHA-512.
- **FR-008**: SPDX 2.3 MUST carry the SHA-512 only as a checksum. The TR does not map SPDX 2.3.
- **FR-009**: When a component has several paths, the path used for `url`, filename and the SPDX 3 file MUST be chosen deterministically and identically in every format.
- **FR-010**: The placement (FR-006, FR-007) MUST be emitted only when the BSI profile is requested (`--profile bsi-tr-03183`, with an environment-variable form like waybill's other scan options). Without it, documents carry the SHA-512 in the hash fields (FR-001 to FR-005) and nothing else new. The profile MUST NOT change anything else in this feature; a scan with an unknown profile name MUST be refused before anything runs.
- **FR-011**: Every document MUST remain valid against its format's schema (CycloneDX 1.6 and 1.7, SPDX 2.3, SPDX 3.0.1).
- **FR-011a**: When the BSI profile is requested, the document MUST carry one document-scope annotation, a new C-row in every format, naming the profile (`bsi-tr-03183`). It MUST be absent without the profile. It names what was requested and MUST NOT state or imply conformance to the TR. A consumer can then tell "profile not requested" from "profile requested, no file component to place".

**Checks and documentation**

- **FR-012**: Invariant I17 MUST also require exactly one SHA-512 on each `file-sha256` component in every format. It MUST also require that the `distribution` reference and SPDX 3 file, where present, carry the same SHA-512.
- **FR-013**: `docs/cisa-2026-coverage.md` and the BSI documentation MUST state what this delivers and what it does not (#1926). Where the CISA recipes count hashes by algorithm, they MUST show SHA-512.
- **FR-014**: The `bsi:component:filename` name, the `distribution` reference and `hasDistributionArtifact` MUST be documented in the format mapping as the TR's own mapping (Principle V), with the `url` deviation from the TR's example stated.

**Global**

- **FR-015**: Output MUST be byte-identical on trees with no file component.
- **FR-016**: Every changed golden and every SDK count, size and time MUST be predicted, with the reason, before it is regenerated or measured.
- **FR-017**: Tests MUST use synthetic `waybill-fixture-*` trees.
- **FR-018**: Zero new Cargo dependencies.

### Key Entities

- **File component:** a component that is one file waybill read and hashed, with a PURL `pkg:generic/<file>?file-sha256=<hex>` or a file-tier component. It gains a SHA-512 and, per FR-010, the BSI placement.
- **Deployable file (SPDX 3):** a `software_File` element for the file a file-level binary's package is deployed as, carrying its name and SHA-512, linked by `hasDistributionArtifact`. A file-tier component is its own deployable file and gets none.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the SDK, 2,796 of 2,796 file components carry a SHA-512 equal to their file's SHA-512, in every format. No other component gains one.
- **SC-002**: On the SDK with the BSI profile: every file component's CycloneDX `distribution` reference carries the same SHA-512 as its hash field (2,796 of 2,796); every file-level binary's SPDX 3 distribution file does too (2,692 of 2,692); and the 104 file-tier `software_File` components carry their own SHA-512. Without the profile, no placement appears.
- **SC-003**: Added hashing cost on the SDK is at most the measured cost of SHA-512 per GiB hashed on the measuring host. For example, at 881 MiB/s, 11.92 GiB adds at most about 14 s of CPU. Wall time is reported over 3 runs, alternating base and branch.
- **SC-004**: Corpus (scanned without the profile, as the harness does): only the 13 goldens with file components change, and only by one SHA-512 on each of their 187 file components, per file and format as predicted. The other 15 are byte-identical.
- **SC-005**: Every document produced on the SDK and in the corpus validates against its schema.
- **SC-006**: Document size growth on the SDK is measured and stated for each format, without and with the BSI profile.

## Assumptions

- The TR's text (v2.1.0) is as quoted above; it was read from the BSI PDF on 2026-12-09.
- The `url` of the `distribution` reference is the file's path relative to the scan root. A relative IRI reference is valid under the schema, and no deployable location is known to waybill (inference, settled at planning).
- Listing every delivered executable file as a component, interpreted code included, is #1926, and out of scope here.
- Registry artifacts in source trees (#1908), the hash of OS packages' contents (occurrences, not components; the installed package is a logical component, §3.2.2), and the executable, archive and structured properties (#1907) are out of scope.
- The SDK copy used by spec 1711 is the measuring tree; counts are re-taken at implementation and predicted first.
