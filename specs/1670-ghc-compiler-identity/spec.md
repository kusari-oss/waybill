# Feature Specification: GHC compiler identity reaches the compiler's advisories

**Feature Branch**: `1670-ghc-compiler-identity`
**Created**: 2026-11-28
**Status**: Draft
**Input**: GHC compiler advisories are unreachable from any closure component's identity (#1707). Refs #1696.

## Background

OSV publishes advisories against the GHC compiler in a separate `GHC`
ecosystem, keyed on the name `ghc` and carrying no purl. On 2026-11-25 it held
three: HSEC-2024-0007, HSEC-2024-0008 and HSEC-2025-0001
(`specs/1655-reachable-boot-libraries/measurements/identity-probe.md`).
Runtime-system defects are filed under `ghc` as well (`rts` has 0 advisories).

A Nix closure document represents the compiler in up to three places: the boot
library `ghc` (`pkg:hackage/ghc@<version>`), the compiler's Nix derivation
(`ghc-<version>`), and the bootstrap compiler. OSV resolves the Hackage purl
to the `Hackage` ecosystem, which returns none of the three. The derivation
carries no identity that reaches the `GHC` ecosystem either. A scanner given a
closure document therefore cannot find a single compiler advisory, whatever
compiler was built.

**Boundary.** Waybill does not match vulnerabilities. Scanners own matching
and advisory databases. This feature adds no advisory table, no CVE-specific
test, and no OSV query at scan time. It changes only what identity the
document carries.

## Clarifications

### Session 2026-11-28

- Q: How many scanners must read a field for it to carry the compiler identity? → A: At least one probed scanner, measured; the probe record names the scanners that do not read it.
- Q: What must the positive control return if OSV has added GHC advisories since 2026-11-25? → A: A superset: every known advisory for the release must be present; any others are recorded with the probe date.
- Correction (measured, research R2): GHC 9.6.6 is affected by none of the three advisories, and no release is affected by all three. The positive controls use 9.4.2 and 9.12.1, and 9.6.6 is the negative control.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A scanner reaches the compiler's advisories (Priority: P1)

A security engineer scans a Haskell project's Nix closure with waybill and
hands the document to a vulnerability scanner. The project was built with an
affected GHC release. Today the scanner reports nothing for the compiler. After
this feature, the document carries an identity for the compiler that the
scanner, or a manual OSV query built only from that identity, can use to reach
the compiler's `GHC`-ecosystem advisories.

**Why this priority**: it is the whole point. A closure SBOM that hides the
compiler from vulnerability management fails the use case it is built for.

**Independent Test**: scan a closure fixture built with GHC 9.4.2. Build an OSV
query from the chosen identity alone, using no knowledge outside the document.
Its result includes HSEC-2024-0007 and HSEC-2024-0008. A 9.12.1 fixture reaches
HSEC-2025-0001. No single release is affected by all three (research R2).

**Acceptance Scenarios**:

1. **Given** a closure fixture with GHC 9.4.2, **When** it is scanned to CDX,
   SPDX 2.3 and SPDX 3, **Then** each document carries the same compiler
   identity on the same component, naming version 9.4.2.
2. **Given** that identity, **When** it is turned into an OSV query by the
   rule the spec records, **Then** the result includes that release's advisories (9.4.2: HSEC-2024-0007,
   HSEC-2024-0008; 9.12.1: HSEC-2025-0001).
3. **Given** a closure fixture at GHC 9.6.6, which is outside all three
   advisories' affected ranges, **When** the same query is built, **Then** it returns none.

**Status of User Story 1 (2026-11-28): not met.** Research R2 and R3
(`measurements/probe-2026-11-28.txt`) found no purl type, CPE or property that
OSV's API, osv-scanner 2.7.1 or grype reads that addresses OSV's `GHC`
ecosystem. Under FR-006 no compiler identity is emitted, and FR-010's C249
statement is delivered instead. This story reopens if the ecosystem gains a
purl type, or if a scanner starts reading another field that reaches it.

### User Story 2 - Existing Hackage matching is unchanged (Priority: P1)

A scanner that already matches boot libraries through their Hackage purls
keeps doing so. The `pkg:hackage/ghc` identity stays, and the
`pkg:hackage/base` and `pkg:hackage/process` controls return the advisories
they return today.

**Why this priority**: adding the compiler identity must not cost an identity
that already works.

**Independent Test**: diff the boot-library purls of every closure corpus
golden between main and the branch. Re-run the two Hackage controls.

**Acceptance Scenarios**:

1. **Given** any closure document, **When** scanned on the branch, **Then**
   every `pkg:hackage/*` purl present on main is present and unchanged.
2. **Given** the Hackage controls, **When** queried, **Then**
   `pkg:hackage/base@4.17.0.0` returns HSEC-2023-0007 and
   `pkg:hackage/process@1.6.17.0` returns HSEC-2024-0003.

### User Story 3 - When no consumable identity exists, the document says so (Priority: P2)

If measurement shows that no field a scanner reads can address a purl-less
ecosystem, the operator still learns that the compiler's advisories are out
of reach and why, rather than reading silence as "no advisories".

**Why this priority**: this is the fallback deliverable. It only applies if
User Story 1 cannot be met.

**Independent Test**: on a closure document, the document-level statement
names the compiler, the ecosystem it would need, and why no identity is
emitted.

**Acceptance Scenarios**:

1. **Given** FR-004 finds no consumable field, **When** a closure is scanned,
   **Then** the document states that the compiler's `GHC`-ecosystem advisories
   are not addressable from it, in all three formats, and adds no other
   compiler-identity field.

### Edge Cases

- **Several compilers in one closure** (the bootstrap compiler and the built
  one, or more than one GHC): each gets the identity for its own version. None
  inherits another's.
- **A compiler whose version cannot be read from the closure**: it gets no
  compiler identity, rather than a guessed or ranged version. The measurement
  records whether this case occurs in the corpus.
- **No GHC in the closure**: nothing changes. Non-Haskell closure documents are
  byte-identical to main.
- **The `GHC` ecosystem gains a purl type upstream**: the live re-probe
  (FR-002) records the state on the probe date. A later change is a follow-up,
  not this feature.
- **Scanners disagree**: if one scanner reads a field and another does not,
  the spec records both. The field is chosen only if a scanner actually reads
  it.

## Requirements *(mandatory)*

### Functional Requirements

**Measurement, before any design (recorded next to the spec, re-runnable):**

- **FR-001**: On main, over every closure corpus target and one synthetic
  closure fixture, record each component that represents a GHC compiler (the
  `ghc` boot library, the compiler derivation, the bootstrap compiler) with
  its purl, CPEs, `waybill:*` identity annotations and scope, in CDX, SPDX 2.3
  and SPDX 3.
- **FR-002**: Re-probe OSV live and record: whether the `GHC` ecosystem is
  still purl-less, its advisory count for `ghc`, and whether a query by
  ecosystem, name and version returns the expected advisories for an affected
  and an unaffected release.
- **FR-003**: Keep the probe as a committed, re-runnable script with its dated
  output, and say in it what each query sent.
- **FR-004**: Determine which document fields can address a purl-less
  ecosystem for OSV's purl mapping, osv-scanner and grype. Candidates are a
  purl qualifier, a `pkg:generic` purl, a CPE, a CycloneDX property and an
  SPDX external reference. Label each finding as measured (with the command
  and output) or inference (with the cited source).

**Identity, decided from the measurement:**

- **FR-005**: The spec records which component carries the compiler identity:
  the boot library, the compiler derivation, or both, with the reason drawn
  from FR-001–FR-004.
- **FR-006**: The chosen identity uses only a field that FR-004 measured at
  least one probed scanner (OSV's purl mapping, osv-scanner or grype) reading.
  The probe record names each probed scanner that does not read it. If no
  field qualifies, FR-010 applies instead and no compiler-identity field is
  added.
- **FR-007**: The identity names the exact version the closure built, never a
  range, and each compiler in the closure carries its own.
- **FR-008**: The existing `pkg:hackage/ghc` identity, and every other
  `pkg:hackage/*` purl, is unchanged.
- **FR-009**: For each format, the native construct is considered before any
  new `waybill:*` row (Principle V). If a new row is needed, its catalog entry
  and extractors land together, and CDX, SPDX 2.3 and SPDX 3 agree on it under
  the parity check.

**Fallback:**

- **FR-010**: If no consumable identity exists, the document carries a
  document-level statement that the compiler's `GHC`-ecosystem advisories are
  not addressable from it, and why. The statement is identical in meaning
  across the three formats.

**Boundaries:**

- **FR-011**: No advisory data, CVE-specific test, or scan-time network
  request is added. The OSV queries are development-time probes and test
  controls run by hand, not part of the build or the scan.
- **FR-012**: Zero new Cargo dependencies.

### Key Entities

- **Compiler component**: a component in a closure document representing a
  GHC compiler. Attributes: kind (boot library, derivation, bootstrap), name,
  exact version, purl, CPEs, scope.
- **Compiler identity**: the field, chosen per FR-005/FR-006, that lets a
  scanner address the `GHC` ecosystem for one compiler at one version.
- **Probe record**: the dated, re-runnable measurement of OSV and scanner
  behaviour that justifies the choice.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001** *(not met, research R3)*: For a GHC 9.4.2 closure fixture, an OSV query built only from
  the document's compiler identity returns HSEC-2024-0007 and HSEC-2024-0008.
  For 9.12.1 it returns HSEC-2025-0001. Any further advisories are recorded
  with the probe date and do not fail the criterion. If no identity qualifies,
  FR-010's statement is present and SC-001 is reported as not met, with the
  reason.
- **SC-002**: For a fixture at GHC 9.6.6, which no advisory affects, the same
  query returns 0 advisories.
- **SC-003**: 0 `pkg:hackage/*` purls change across all closure corpus
  goldens, and the two Hackage controls return the same advisories as on
  main.
- **SC-004**: The three formats agree on the compiler identity (delivered as C249) under the
  parity check, on the fixture and on every closure corpus golden.
- **SC-005**: A mutation that removes or alters the compiler identity field (C249)
  makes at least one test fail. Reverting it makes them pass.
- **SC-006**: Corpus goldens change only on closure targets, and every changed
  line is explained by the measurement. Non-closure goldens are byte-identical.
- **SC-007**: Every FR-004 finding is labelled measured or inference, and no
  chosen field rests on an inference alone.

## Assumptions

- The five closure corpus targets (moat, openai, shellcheck, slack-web,
  slacklinker) are the corpus population for FR-001.
- osv-scanner and grype are the scanners probed. Their versions are pinned in
  the probe record. Other scanners are out of scope.
- The OSV state measured on 2026-11-25 is the starting point. FR-002 re-checks
  it rather than trusting it.
- Whether to emit each compiler's whole boot-library set (#1709) and boot
  library scope (#1708) are separate issues and out of scope.
- Corpus goldens are regenerated only through the `public-corpus.yml`
  dispatch.
