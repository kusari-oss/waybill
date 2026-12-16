# Feature Specification: File-level components name the technique that identified them (#2000)

**Feature Branch**: `1964-file-hash-technique`
**Created**: 2026-12-16
**Status**: Draft
**Input**: #2000. A file-level binary component, `pkg:generic/<file>?file-sha256=…`, says its identity came from `manifest-analysis`. It came from the file itself, its name and its SHA-256, not from a manifest. Make it say `hash-comparison`, as the file tier's components already do.

## Context

**What the identity evidence says.** Each component's identity evidence names the technique that established it:
- CycloneDX: `evidence.identity[].methods[].technique`;
- SPDX 2.3 and SPDX 3: the identity-evidence annotation, catalog row D1.

A reader uses that technique to judge how the identity was reached.

**Measured at `03e7381b`** (re-derived at plan time):
- **Committed fixtures.** All 381 components with a `?file-sha256=` package URL across the 160 committed CycloneDX documents under `waybill-cli/tests/fixtures` name `manifest-analysis`, and none names anything else (`measurements/predict.py`). The first count, 382 in 161, included a gitignored failed-test output.
  - By type: 227 `library`, 103 `application`, 52 `file`.
  - All are `waybill:sbom-tier` `analyzed` and carry a `waybill:binary-class`.
  - Source: spec 1963 `measurements/output_audit.py` and `output_audit.txt`.
- **The file tier already says `hash-comparison`.** Its 313 committed components have no package URL and are of type `file`. Each says `hash-comparison` at confidence 1.0.
- **A fresh scan agrees.** Scanning one Homebrew `libcrypto.3.dylib` gives two components:
  - the file component names `manifest-analysis`, at 0.85;
  - the `openssl@3.6.5` component found inside it by its banner names `binary-analysis`.
- **Why.** These components are built with no evidence kind. Spec 1648's rule chooses a technique from the evidence kind, so they keep the package-database technique every package entry starts with. CycloneDX writes that as `manifest-analysis`, and SPDX's D1 annotation as `package-database`.

## Decisions already made

1. **The technique is `hash-comparison`** (Mike, 2026-12-16), the same as the file tier's.
   - **Why:** the identity is the file's own hash, and nothing about it comes from a manifest.
   - **The alternative, `binary-analysis`,** describes evidence that reads a binary's contents (banners, symbols, linkage). These components don't.
2. **Confidence 1.0** (Mike, 2026-12-16: chose `/speckit-plan` when it was offered as "if you take 1.0"). It matches the file tier: the package URL names the file by its hash, so the identity is certain.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A file-level component says how it was identified (Priority: P1)

A person reading an SBOM looks at a file-level component, a binary named by its own hash. The identity evidence says the identity came from comparing the file's hash, not from a manifest, in every format waybill writes.

**Why this priority**: The technique is how a consumer weighs an identity. Today it says something false for every file-level component waybill emits.

**Independent Test**: Scan a tree holding one binary. In every format, the binary's file-level component names `hash-comparison`, and a component identified from the same file's contents (for example a banner) keeps `binary-analysis`.

**Acceptance Scenarios**:

1. **Given** a scanned ELF, Mach-O or PE binary, **When** the document is written, **Then** its file-level component names `hash-comparison` in CycloneDX and in both SPDX formats.
2. **Given** GPU device code, a static library, an archive, or a binary contained in a package, **When** each is emitted as a `file-sha256` component, **Then** each names `hash-comparison`.
3. **Given** a component identified from a file's contents (banner, symbol fingerprint, linkage stand-in, embedded source path), **When** the document is written, **Then** its technique is unchanged.
4. **Given** the file tier's components, **When** the document is written, **Then** they are unchanged.

---

### User Story 2 - Nothing else moves (Priority: P1)

A maintainer regenerating the committed documents sees exactly the predicted change and nothing else.

**Why this priority**: The deduplicator ranks techniques and keeps the higher confidence. A changed technique could change which of two merged components wins, which would be an unintended change.

**Independent Test**: Before regenerating, list each committed document and the components in it predicted to change, and where. After regenerating, a diff that masks only those predicted fields shows no difference anywhere.

**Acceptance Scenarios**:

1. **Given** every place a `file-sha256` component can merge with another component, **When** the technique and confidence change, **Then** the measured outcome (which one wins, and what the merged evidence records) is unchanged, or any change is predicted and stated.
2. **Given** the committed documents and the public-corpus goldens, **When** they are regenerated, **Then** each differs only in the predicted fields of the predicted components.

### Edge Cases

- **Merges with other components:** a `file-sha256` component merged with another component, for example a contained copy (spec 1714) or a folded identical copy (spec 1709). Where the merged component's evidence records several techniques, the record must stay consistent.
- **A banner component and a file component for the same file:** they stay two components with two techniques.
- **Archive members:** components from an opened archive (spec 1683) follow the same rule.
- **Imported cataloger documents** (spec 1958): a cataloger document carries no technique, and its entries go through the same conversion. So an imported entry whose package URL carries `?file-sha256=` names `hash-comparison` too: its package URL says it is named by its hash.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every component waybill builds whose package URL carries `file-sha256` MUST name `hash-comparison` as its identity technique, in CycloneDX 1.6, CycloneDX 1.7, SPDX 2.3 and SPDX 3.
- **FR-002**: The set of such components MUST be listed from the code before the change, with the technique and confidence each sets today. Components identified from a file's contents MUST keep their technique.
- **FR-003**: These components MUST carry confidence 1.0 (Decision 2), in the identity entry and its method alike, matching the file tier.
- **FR-004**: Before the change, every place a `file-sha256` component can merge with another MUST be found. Whether the new technique and confidence change the merge outcome MUST be predicted for each, and the prediction MUST be verified on the committed fixtures.
- **FR-005**: Before regenerating, the change to each committed document MUST be predicted: which components, which fields. This covers the CycloneDX identity method and confidence, the SPDX 2.3 and SPDX 3 D1 annotation, and the public-corpus goldens.
- **FR-006**: After regenerating, a diff that masks only the predicted fields MUST show no difference in any committed document. Anything else that moves is a finding and MUST be explained before the PR.
- **FR-007**: Every component's identity evidence MUST stay present in all formats (catalog row D1's agreement check, which tests presence). The technique MUST correspond across formats: `hash-comparison` in CycloneDX is `hash-match` in SPDX, the existing name of the same technique.
- **FR-008**: No new `waybill:` row, and no new Cargo dependency.

### Key Entities

- **File-level component:** a component waybill builds for a file, named by the file's SHA-256 (`?file-sha256=`): binaries, device code, static libraries, archives, contained binaries.
- **Identity technique:** the method a component's identity evidence names: `hash-comparison`, `binary-analysis`, `manifest-analysis` and others.
- **Merge:** the deduplicator combining two components with the same package URL, keeping one and recording the other's technique.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of `file-sha256` components in the regenerated committed documents name `hash-comparison`; today 0 of 381 do.
- **SC-002**: 0 components identified from a file's contents change technique.
- **SC-003**: The masked diff over every committed document and corpus golden shows 0 unpredicted differences.
- **SC-004**: The D1 agreement check passes on every document, and every `file-sha256` component names `hash-comparison` in CycloneDX and `hash-match` in both SPDX formats.

## Out of scope

- The confidence vocabulary (`waybill:confidence`).
- The techniques of banner, symbol-fingerprint, linkage and embedded-source-path components.
- #1999's identity candidates.

## Assumptions

- The file tier's choice (`hash-comparison`, 1.0) is right for components identified by their hash. This spec extends it to the rest of the file-level components.
- Corpus goldens contain file-level components, so they change and the corpus run is part of the PR.
- Where to set the technique (in each builder, or in one place that recognises a `file-sha256` package URL) is a plan decision made from what the code shows.

## Constraints

- Zero new Cargo dependencies.
- Native fields only.
- Synthetic `waybill-fixture-*` names in any new fixture.
- Documents change only as predicted, verified by the masked diff.
- Iteration:
  - build-time test subset per step, with the gate as the only full suite;
  - the PR opened together with the corpus dispatch;
  - mutations only on the decision points: the technique choice for a `file-sha256` component, and any merge interaction found.
