# Feature Specification: The root does not change because a reader was lost

**Feature Branch**: `1695-root-when-reader-lost`
**Created**: 2026-12-05
**Status**: Draft
**Input**: #1851. Related: #1483, #1848, #1850. Builds on spec 1692.

## Context

**What happens today.** A scan chooses the document's root (its subject) by a ladder of rules. Some rules are told the subject: an operator override, an explicitly named image, the evaluated Nix package, a workspace root at the scan root. The others infer it from what the scan found: when exactly one project (main module) was found it is the subject, and when several were found, tiebreakers pick one or fall back to a placeholder named after the scanned directory.

The inferring rules assume the scan saw every project. Since spec 1692, a scan can record that it did not: a reader's whole output can be missing, and row C255 says which reader and, when the failure was about one file, which file.

**The defect** (measured at `main`, `b3f0b0a0`, with spec 1692's saved baselines):

| Tree | Projects the scan sees | Root |
|---|---|---|
| a cargo project in `rust/`, an npm project in `web/` | 2 | the placeholder, recorded as such |
| the same plus `legacy/` with a version 1 `package-lock.json` | 1: the npm reader contributes nothing for the whole scan | the cargo crate, with no record of how it was chosen |

A reader that was lost changed the document's subject. Spec 1692 stops that root being claimed complete; it does not stop it being the wrong root.

**Why "never promote when a reader was lost" is the wrong fix.** A project at the scan root with a stray unsupported lockfile somewhere beneath it is rightly the root today and must stay so.

**What a record tells us.** For a known gap (an unsupported input, which always names its file), the project the scan did not see is at that file's directory. For a failure, what was lost is not known, so the unseen project could be anywhere in the tree.

**Also measured:**

- The rule ladder is consulted at 11 places (3 in the scan command, 8 in the emitters and the completeness calculation), each with the same six arguments. They must all reach the same answer.
- The flag the ladder reads for "this project is at the scan root" is not that: it is deliberately false for a cargo crate that is not a workspace top-level, wherever the crate sits, because workspace members share the root's lockfile path. A rule about where projects are cannot be built on it as it stands.
- The public corpus does not exercise the inferring rules: its harness names the root on every scan, so all 28 targets take the operator-override rule. The corpus goldens are a regression check here, not a control.

## Clarifications

### Session 2026-12-05

- Q: What does a project get whose own directory cannot be derived from what its reader recorded? → A: It is treated as containing nothing, so it is never inferred as root when a reader was lost; the readers concerned are listed by the measurement and filed as follow-ups.
- Q: Does a reader that ran without an input (`input-unavailable`) count as a loss for root selection? → A: No. Its results are in the document, so no project is unseen.
- Q: Are a known gap and a failure treated alike? → A: No. Only a known gap's file locates the unseen project. A failure means the unseen project could be anywhere, whether or not its record names a file.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A lost sibling project does not hand the root to a survivor (Priority: P1)

Someone scanning a repository of several projects gets the same root whether or not one of the project readers could read its input.

**Why this priority**: the root is what the document is about. Consumers key on it: they attach the document to a product, compare versions of it, and read its dependency list as that product's.

**Independent Test**: scan the two trees in the Context table; compare roots in the three formats.

**Acceptance Scenarios**:

1. **Given** a cargo project in `rust/`, an npm project in `web/`, and `legacy/` holding a version 1 `package-lock.json`, **When** scanned, **Then** the root is the placeholder, as it is without `legacy/`, in all three formats.
2. **Given** that scan, **When** the document is read, **Then** it records that the root was not inferred because a reader's results are missing, and which reader.
3. **Given** the same tree with every lockfile readable, **When** scanned, **Then** the document is byte-identical to what it was before this change.

---

### User Story 2 - A project keeps its root when what was lost lies beneath it (Priority: P1)

Someone scanning one project that carries a stray unsupported lockfile in a vendored or test directory still gets that project as the root.

**Why this priority**: it is the common case, and the obvious fix would break it.

**Independent Test**: one project at the scan root with `third_party/x/package-lock.json` at version 1; and the same project one directory down, scanned from its parent, with the stray lockfile beneath it.

**Acceptance Scenarios**:

1. **Given** a single project at the scan root with an unsupported lockfile in a directory beneath it, **When** scanned, **Then** that project is the root, as today.
2. **Given** a single project in `app/` with an unsupported lockfile in `app/third_party/x/`, scanned from the parent directory, **When** scanned, **Then** that project is the root: what was lost lies inside it.
3. **Given** a single project in `app/` and an unsupported lockfile in `other/`, **When** scanned, **Then** the root is the placeholder: what was lost lies beside it.

---

### User Story 3 - A failure is treated as anywhere (Priority: P2)

When a reader failed, as opposed to meeting input it does not support, only a project that contains the whole scanned tree can be inferred as the root, whether or not the failure names a file.

**Why this priority**: no built-in reader can produce such a record today except by a registration failure, which no built-in can have; the rule must still be defined, and outside catalogers (#453) will reach it.

**Independent Test**: synthetic cataloger failures, with and without a file, against a project at the scan root and a project one directory down.

**Acceptance Scenarios**:

1. **Given** one project at the scan root and a failed reader, **When** scanned, **Then** that project is the root.
2. **Given** one project in a subdirectory and a failed reader, **When** scanned, **Then** the root is the placeholder, even when the failure names a file beneath that project.
3. **Given** one project in a subdirectory and a reader that ran without an input, **When** scanned, **Then** that project is the root, as with no record at all.

---

### User Story 4 - Every part of the scan agrees on the root (Priority: P1)

The three documents, the completeness calculation and the scan command's own passes all name the same root for one scan.

**Why this priority**: a root chosen differently in two places gives a document whose completeness claim is about one component and whose subject is another.

**Independent Test**: a search of the source for a root chosen without the lost-reader information; the three formats compared on every test tree.

**Acceptance Scenarios**:

1. **Given** any test tree of this feature, **When** scanned, **Then** the three formats name the same root, and the completeness rows are about that root.
2. **Given** a tree with a lost reader, **When** scanned, **Then** the root the scan command itself acts on (for the root's CPE seeding and its warning about a heuristic that was outranked) is the root the documents name.

---

### Edge Cases

- Several readers lost, some by a known gap and some by a failure: one failure is enough to require a project at the scan root.
- Two lost files in different directories, one inside the surviving project and one beside it.
- The lost file is in the surviving project's own directory (not beneath it): inside.
- The lost file's path is `<archive>!/<member>` (spec 1683): it locates the archive, and the unseen project is at the archive's directory in the outer tree.
- Several projects survive and a tiebreaker would pick one: the pick must also contain everything that was lost.
- A surviving project whose directory cannot be derived from what its reader recorded (FR-001 lists which): it contains nothing, so it is not inferred as root when a reader was lost; with no reader lost it is chosen as today.
- A workspace root at the scan root: unchanged, it does not infer from absence.
- `--split`: each split document's root is its subproject, as today, whatever was lost. Only the root of the document for the whole scan follows the new rule. The measurement states how a split document's root is chosen.
- An operator override, an explicit image, a Nix evaluated package: unchanged.
- A scan that lost a reader and found no project at all: the placeholder, as today.
- A reader that ran without an input (spec 1693's `input-unavailable`): its results are in the document, so it is not a loss for root selection, and the root is chosen as if the record were absent.

## Requirements *(mandatory)*

### Functional Requirements

**Measured before code**

- **FR-001**: For every reader that emits a main module, the measurement MUST state what it records as the module's location (a manifest file, a lockfile, a directory marker) and whether the module's own directory can be derived from it, and list the readers for which it cannot.
- **FR-002**: The measurement MUST record which rule fires, and which root results, on each corpus target scanned without a named root, at the base commit. This census, not the goldens, is what "unchanged" is measured against.
- **FR-003**: For each rule that infers from absence (the single-project rule and the three tiebreakers), a tree where a lost reader changes its answer MUST be saved as a baseline at the base commit, with the same tree without the loss as its control.
- **FR-004**: The measurement MUST list which failure reasons occur with a file and which without, and what the file names in each case, including inside an archive.
- **FR-005**: The measurement MUST state whether any two of the 11 places that consult the ladder can reach different answers on one scan today.

**The rule**

- **FR-006**: Each record of a lost reader stands for one unseen project. For a known gap (spec 1692: input waybill explicitly does not support), it is at the directory of the file the record names. For a failure, it could be anywhere in the scanned tree, whether or not the record names a file. A known gap with no file is treated as a failure is. An `input-unavailable` record stands for no unseen project.
- **FR-007**: A rule that infers the root from what the scan found MUST NOT choose a project unless that project's own directory contains every unseen project. A project at the scan root contains them all. A directory contains itself.
- **FR-008**: When an inferring rule's choice fails FR-007, the root MUST be what it is today when several projects compete and none wins (the placeholder, or the scan's Maven coordinate where that rule applies), and the projects that were not chosen MUST be listed as they are for those rules today.
- **FR-009**: Rules that are told the subject (operator override, explicit image, evaluated Nix package, workspace root at the scan root) MUST be unchanged. A split document's root (`--split`) MUST be unchanged.
- **FR-010**: A project whose own directory cannot be derived from what its reader recorded MUST be treated as containing nothing. The measurement's list of such readers (FR-001) MUST be filed as follow-ups. This change does not alter what any reader records in a document; a reader may record a location hint that is never emitted (plan research R3: the cargo reader does, so that a crate at the scan root is recognised as being there).
- **FR-011**: The document MUST record, in all three formats, that the root was not inferred because of a lost reader, and name the readers (cataloger identifiers, as C255 names them). Whether this is a new value of the existing root-selection record or an addition to it is a plan decision; no new row is added if the existing one can carry it.
- **FR-012**: The lost-reader records MUST reach the rule ladder at one place, so that every consumer gets the same answer; a test MUST show, on a tree with a lost reader, that the scan command's own uses of the root and the three documents name the same root.
- **FR-013**: Spec 1692's rule that a root is not claimed complete when a reader was lost MUST still hold, whichever root results.

**Unchanged**

- **FR-014**: A scan with no lost reader MUST produce the root, the root-selection record and the list of projects not chosen that it produces today, byte for byte.
- **FR-015**: No flag, environment variable or existing log line changes. No new dependency is added.

### Key Entities

- **Lost-reader record**: spec 1692's C255 entry: the reader, the reason, and sometimes a file.
- **Unseen project**: what a lost-reader record stands for in root selection; it has a directory, or none.
- **A project's own directory**: where its manifest is; what it is taken to contain.
- **Inferring rule**: a root-selection rule whose answer depends on which projects the scan found.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-000**: The measurement of FR-001 to FR-005 and the baselines are committed before the first production change.
- **SC-001**: The reproduction (Context table, second row) has the placeholder as its root in all three formats, with the reason recorded.
- **SC-002**: Every document from a scan with no lost reader is byte-identical: the format goldens, all 87 corpus goldens (from a corpus run on the branch whose scanned commit is verified), and the baselines' control trees.
- **SC-003**: The corpus census without a named root shows the same rule and the same root on every target before and after.
- **SC-004**: A project with a stray unsupported lockfile beneath it keeps its root, at the scan root and one directory down.
- **SC-005**: For each inferring rule, the saved tree with a lost reader no longer changes its root, and its control is byte-identical.
- **SC-006**: On every test tree the three formats name the same root, and three scans are identical.
- **SC-007**: Each mutation named under Testing is caught by at least one test.

## Testing

- The saved baselines as tests; `waybill-fixture-*` names only; no network.
- One tree per inferring rule, each with a control that has no lost reader.
- The stray-lockfile cases of User Story 2, including the lost file in the project's own directory.
- A failed reader (synthetic), with and without a file, against a project at the root and one below it; a reader that ran without an input.
- Several losses, mixed; a loss inside an archive.
- All three formats agree on the root; three scans identical.
- Mutations: the containment check (treated as always true; as always false), a failure treated as located at its file, an `input-unavailable` record treated as a loss, a project with no derivable directory treated as containing everything, each inferring rule's guard removed in turn, the reason not recorded, and one consumer consulting the ladder without the records.

## Assumptions

- The fix belongs in root selection, not in the readers: #1848 (npm skipping only the project with the version 1 lockfile) removes this reproduction and leaves the class.
- "Contains" is by directory path within the scanned tree, after resolving links, as the existing scan-root check does.
- The exit status of a scan that lost a reader is #1850, not this change.
- Whether a lost reader could have produced a project at all (some readers never emit a main module) is not modelled: any lost reader stands for an unseen project. The measurement (FR-001) lists which readers emit main modules; narrowing the rule to them is a possible refinement, not a requirement.
