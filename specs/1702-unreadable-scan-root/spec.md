# Feature Specification: Refuse a scan root the scanner cannot read

**Feature Branch**: `1702-unreadable-scan-root`
**Created**: 2026-12-06
**Status**: Draft
**Input**: #1879. Related: #1864 (partial losses), spec 1700 (where the gap was measured).

## Context

**The gap.** A scan of a directory waybill cannot read exits 0 and writes a document that says the graph is complete. Today the scan checks only that `--path` names an existing directory ("--path must be an existing directory"). A directory with mode 000 passes that check, because its metadata can still be read. Every part of the scan then treats it like any other unreadable directory, which by design is skipped quietly, so nothing is found and nothing is recorded.

Measured in spec 1700 on such a root:
- zero components;
- `waybill:graph-completeness` is `complete`;
- no unreadable-file count, no cataloger-failure record, no warning.

A readable control gives one component.

**Why it matters.** A document that says "complete" about a tree that was never read is a false statement in the SBOM, worse than an error (Principle III, fail closed). Neither CI nor `--fail-on-lost-reader` can tell anything went wrong.

**The fix the issue suggests.** Refuse the scan before any reader runs, the way a missing directory is refused: an error naming the path, a non-zero exit status, and no document. A tree that cannot be read in part (one unreadable subdirectory) is a partial loss and stays out of scope (#1864).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A scan of an unreadable directory fails instead of claiming completeness (Priority: P1)

An operator, or a CI job, scans a directory it cannot read. The scan stops with an error that names the directory and says it cannot be read. It exits with a non-zero status and writes no document.

**Why this priority**: this is the defect. A false "complete" is the worst outcome an SBOM tool can produce for this input.

**Independent Test**: scan a directory the test makes unreadable. Check the exit status, the error text, and that no output file exists. A readable control produces its document as before.

**Acceptance Scenarios**:

1. **Given** a directory the scanner cannot list, **When** it is scanned, **Then** the scan fails with an error naming the path, the exit status is 1, and no document is written.
2. **Given** a directory the scanner can list but whose entries it cannot examine, **When** it is scanned, **Then** the same happens, if the measurement (FR-002) shows the scan finds nothing there today.
3. **Given** a readable directory, **When** it is scanned, **Then** the document, warnings and exit status are exactly what they were.
4. **Given** a readable root holding one unreadable subdirectory, **When** it is scanned, **Then** the result is exactly what it was: a partial loss, out of scope here (#1864).

---

### User Story 2 - Every command that takes a scan root behaves the same (Priority: P2)

An operator who points any of waybill's commands at an unreadable directory gets the same refusal, not a quiet empty result.

**Why this priority**: the same check belongs wherever a scan root is taken, or the gap moves to the next command.

**Independent Test**: for each command or option that takes a scan root, a measured verdict (same gap or not), and a test for each place the check is applied.

**Acceptance Scenarios**:

1. **Given** each command and option that takes a scan root, **When** the measurement is written, **Then** it says, for each, whether an unreadable root gives a quiet empty result today.
2. **Given** one that has the same gap, **When** it is pointed at an unreadable directory, **Then** it is refused in the same way, or the gap is filed as its own issue with the reason it was not fixed here.

### Edge Cases

- **A root that is a symbolic link to an unreadable directory.** It is treated as the directory it points to.
- **A root readable only by another user, or only through a group.** The test is what the scanner can do as the user it runs as, not the mode bits. This is also what makes the check portable to systems without Unix permissions.
- **A directory listable but not enterable (mode 444), or enterable but not listable (mode 111).** The measurement decides which of these the scan cannot use and states why.
- **An archive member's directory.** Created by the scan itself, and always readable. The measurement confirms this and does not add the check there unless a gap is found.
- **An image scan's extraction directory.** Also created by the scan. Measured, as above.
- **An empty readable directory.** Not an error: it is scanned and gives an empty document, as today.

## Requirements *(mandatory)*

### Measured first

- **FR-001**: Before any change, record what a scan does today with its root at each of these modes, predicting each outcome in writing before checking it: 000, 444, 111 and 555 (control). Also record:
  - a readable root whose only subdirectory is unreadable;
  - a root that is a symbolic link to an unreadable directory;
  - an empty readable directory.

  For each, give the exit status, the component count, `waybill:graph-completeness`, the warnings, and whether a document is written.
- **FR-002**: From FR-001, decide which kinds of root count as unreadable, and why: a root of which the scan's walkers would see nothing because it cannot be listed, or its entries cannot be examined. Express the test as what the scanner can do, not as mode bits.
- **FR-003**: Before any change, list every command and option that takes a scan root: `sbom scan --path`, `repo report --path`, `--image` (its extraction directory), `--helm-chart`, `--cmake-build-tree`, and the archive descent's member directories. Add any other the search finds. For each, measure whether an unreadable root gives a quiet empty result today.

### Behaviour

- **FR-004**: A scan root FR-002 counts as unreadable MUST be refused before any reader runs. The refusal is an error naming the path, in the same wording style as the existing "--path must be an existing directory" message, with exit status 1 and no document written.
- **FR-005**: Each command or option FR-003 finds with the same gap MUST be refused the same way, or the gap MUST be filed as its own issue with the reason it is not fixed here.
- **FR-006**: For every readable root, every document, warning set and exit status MUST be unchanged. That covers the format goldens, the corpus goldens and the existing test suites.
- **FR-007**: A readable root with an unreadable subdirectory MUST give exactly what it gives today (#1864).
- **FR-008**: The refusal MUST be pinned by a test with a readable control. Tests that set permission modes run on Unix only, gated for the whole file.
- **FR-009**: No new dependency is added.

## Success Criteria *(mandatory)*

- **SC-001**: A scan of a root FR-002 counts as unreadable ends with exit status 1, an error naming the path, and no output file, in 100% of the measured cases.
- **SC-002**: Every readable root's result is byte-identical to before, including the corpus goldens after regeneration.
- **SC-003**: Every command or option that takes a scan root has a written verdict, and each one with the gap is either fixed or filed.
- **SC-004**: There are zero prediction mismatches, or each is explained and the prediction corrected before the change.
- **SC-005**: A mutation that removes the refusal is caught by a test.

## Assumptions

- "Cannot read" is judged as the scanning user, at the moment the scan starts. A root that becomes unreadable mid-scan is a partial loss (#1864).
- Exit status 1 is what a refused scan returns today (anyhow errors). No new exit code is introduced.
- The error is printed the way the existing root check prints its error.
- Windows has no mode bits. The check is written in terms of whether the directory can be listed and its entries examined, so it applies there unchanged. The tests that set modes are Unix-only.

## Out of Scope

- Partial losses inside a readable root (#1864).
- Changing how walkers treat an unreadable directory below the root.
- #1880 and #1881.
