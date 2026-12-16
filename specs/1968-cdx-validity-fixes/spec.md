# Feature Specification: CycloneDX validity fixes (#2007, #1928, #1633)

**Feature Branch**: `1968-cdx-validity-fixes`
**Created**: 2026-12-16
**Status**: Draft
**Input**: #2007 and #1928. Two independent defects that each make a waybill CycloneDX document fail the CycloneDX schema: one package written as two components with the same `bom-ref`, and a `license.id` the schema's own license list does not contain. Both are small and touch different code, so they are fixed together.

## Clarifications

### Session 2026-12-16

- Q: How does one Maven package get one name? → A: The Gradle readers name a Maven component by its artifact, as the pom reader and the package URL do, with every Gradle dependency edge still resolving; the deduplicator's order becomes deterministic.
- Q: Where does a license identifier the CycloneDX version's list lacks go? → A: `license.name`, one entry per license, so listed identifiers stay in `license.id`; the plan checks first which consumers read `license.name`.
- Q (raised at T008, which found 9 committed documents already repeating a `bom-ref`, all #1633): fold #1633 into this spec, or narrow SC-003 to #2007's cause? → A: Fold it in. A root the selector picks from several main modules is `metadata.component` only (US3, FR-009).
- Q (raised by the gate after the #1633 fix: the removed twin had carried the root's identity evidence in 3 documents, and its true `workspace-root` role): how to handle the subject's evidence, given single-root documents with no occurrences never had it? → A: The subject always gets the evidence its `components[]` entry would carry, and its own role (FR-010).

## Context

**Measured** (2026-12-16, main `daf77d68`, v0.22.0; re-derived at plan time).

**#2007: one Maven dependency becomes two components with one `bom-ref`.**
- **Reproduction:** a `build.gradle` declaring `implementation 'com.amazonaws:aws-lambda-java-core:1.2.0'` and a `pom.xml` declaring the same dependency, in one tree. Three scans each gave two components with package URL and `bom-ref` `pkg:maven/com.amazonaws/aws-lambda-java-core@1.2.0`, in either order:
  - one named `com.amazonaws:aws-lambda-java-core`, at tier `design`;
  - one named `aws-lambda-java-core`, at tier `source`.

  The third scan put them in the opposite order.
- **Seen in the wild:** the `census-1963` Homebrew Cellar root (aws-sam-cli's project templates), at two commits, in opposite orders.
- **Cause, read from the code:**
  - The Gradle readers name a Maven component `group:artifact`; the pom reader names it by artifact, as the package URL does.
  - The deduplicator groups components by a key that includes the name, so the two never merge.
  - It walks its groups in an unspecified order, so copies sharing a package URL come out in either order.
- **Dependency names:** the Gradle readers also write a component's dependencies as `group:artifact`, and Maven edges resolve through `group:artifact` pairs (spec 1669). A name change must keep every edge resolving.
- **Scale:** 6 committed documents (of 52 holding Maven components) contain 17 Maven components named `group:artifact`.

**#1633: a root picked from several main modules appears twice** (added at implementation, T008).
- **Measured:** 9 committed test baselines (and none of the corpus goldens, which name their root) repeat a `bom-ref`. In each, the root selector picked one of several main modules (`repo-root-main-module`, `ecosystem-priority`, `longest-common-prefix`). That module is `metadata.component` and also a `components[]` entry under the same `bom-ref`.
- **Reproduced:** a Cargo workspace whose root crate has two members, with no `--root-name`.
- **Cause, read from the code:** the CycloneDX builder holds a main module back from `components[]` only when it is the only one (or, since spec 1618, a CMake subject), while `metadata.rs` promotes whichever main module is the subject.
- **Why no test saw it:** CycloneDX requires every `bom-ref` to be unique, but its JSON schema cannot express that, so the documents validate.

**#1928: `license.id` holds identifiers the schema's list lacks.**
- **The code:** the CycloneDX writer puts any identifier the SPDX License List waybill uses (3.27.0) lists in `license.id`.
- **The schema's list:** `license.id` is an enumeration in the schema's own copy of the SPDX list, and each CycloneDX version ships its own copy. CycloneDX 1.6's lacks 69 identifiers waybill's list has; 1.7's lacks 7.
- **Committed documents fail:** `image-postgres16`'s corpus golden fails the official 1.6 schema, with 5 `licenses` violations from `SMAIL-GPL` and `Artistic-dist`. Re-measured at plan time (research R6), 2 of 417 committed CycloneDX documents carry an identifier their version's list lacks: that golden (`Artistic-dist` ×8, `SMAIL-GPL` ×2) and `installed_tree_licences/brew_forms.cdx.json` (`HPND-export2-US` ×1), which is newer than #1928.
- **Why no test sees it:** the test validator replaces the schema's license list with "any string".
- **A shape constraint:** in CycloneDX 1.6 a component's `licenses` holds either license entries or one expression, never both. So an unlisted identifier among listed ones cannot simply move to the expression form.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One package, one component (Priority: P1)

A team's repository holds both a Gradle build and a Maven build that declare the same library. The CycloneDX document waybill writes for it lists that library once, under one name and one `bom-ref`, and two scans of the same tree give the same document.

**Why this priority**: two components with one `bom-ref` make the document invalid CycloneDX, and a dependency entry naming that `bom-ref` is ambiguous. An unstable order means two scans of one tree disagree, which breaks diffing and attestation.

**Independent Test**: scan a tree with a Gradle build and a Maven build declaring the same dependency, three times. Each document has one component for the package, all three are byte-identical, and each validates against the CycloneDX schema.

**Acceptance Scenarios**:

1. **Given** a `build.gradle` and a `pom.xml` declaring the same Maven dependency, **When** the tree is scanned, **Then** the document has one component for it, and no two components share a `bom-ref`.
2. **Given** a Gradle-only project, **When** it is scanned, **Then** each Maven component has the same name the pom reader would give it, and every dependency edge the scan wrote before still resolves to the same component.
3. **Given** any tree, **When** it is scanned twice, **Then** the two documents are identical (with the scan's timestamp and serial number fixed).

---

### User Story 2 - Every license identifier is one the schema accepts (Priority: P1)

A consumer validates a waybill CycloneDX document against the official schema of the version it declares. Every `license.id` in it is on that version's license list. A license whose identifier the version's list lacks is still recorded, in a form the schema accepts.

**Why this priority**: a document that fails its own schema is refused by strict consumers. One committed golden already fails today.

**Independent Test**: scan a tree whose components carry `SMAIL-GPL` and `Artistic-dist`, writing CycloneDX 1.6 and 1.7. Both documents validate against the official schemas with the real license lists. In 1.6 neither identifier is in `license.id`; in 1.7, whose list has both, they are.

**Acceptance Scenarios**:

1. **Given** a component licensed `SMAIL-GPL`, **When** CycloneDX 1.6 is written, **Then** the license is recorded in a schema-valid form that is not `license.id`, and the document validates.
2. **Given** the same component, **When** CycloneDX 1.7 is written, **Then** `license.id` is `SMAIL-GPL`, because 1.7's list has it.
3. **Given** a component licensed `MIT AND SMAIL-GPL`, **When** CycloneDX 1.6 is written, **Then** `MIT` stays in `license.id`, `SMAIL-GPL` is recorded validly, and the document validates.
4. **Given** the test suite's validator, **When** it checks a document with an unlisted `license.id`, **Then** it refuses it, as the official schema does.

---

### User Story 3 - The document root appears once (Priority: P1)

A team scans a repository whose root project has member projects, without naming the root. The CycloneDX document names the root project as its subject (`metadata.component`) and lists it nowhere else, so every `bom-ref` in it is unique.

**Why this priority**: a repeated `bom-ref` makes the document invalid CycloneDX, as in US1, and a consumer resolving the root's `bom-ref` finds two components.

**Independent Test**: scan a Cargo workspace whose root crate has two members. The root is `metadata.component`, not a `components[]` entry; both members are in `components[]`; no `bom-ref` repeats.

**Acceptance Scenarios**:

1. **Given** a repository with several main modules and a root the selector picks from them, **When** it is scanned, **Then** the root appears once, as `metadata.component`.
2. **Given** a single main module, or `--root-name`, **When** it is scanned, **Then** the document is unchanged (those paths already list the root once).

---

### Edge Cases

- **An identifier on no list at all** (a `LicenseRef-`, prose): unchanged; it already goes to `license.name`.
- **An identifier the version's list has and the SPDX list has dropped:** none known. The gate is the version's own list, so such an identifier would still go to `license.id`.
- **A compound expression waybill writes as a single expression:** unchanged. The expression slot is a string the schema does not check against the list.
- **SPDX documents:** out of scope. SPDX has no such enumeration in its schema.
- **A Gradle dependency whose artifact name collides with another group's artifact of the same name:** the package URL still differs (its namespace is the group), so the two stay distinct. The plan checks that no edge resolves to the wrong one.
- **Components that differ only in tier:** a design-tier and a source-tier record of one package merge into one component, keeping the stronger evidence. The plan names which tier wins.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A Maven component MUST have one name whichever reader produced it: the Gradle readers name it by its artifact, as the pom reader and the package URL do.
- **FR-002**: Two records of one Maven package found by different readers MUST become one component in the document.
- **FR-003**: Every dependency edge the Gradle readers produce today MUST still resolve to the same component after the change.
- **FR-004**: The deduplicator's output order MUST be deterministic: the same input gives the same order, including between components that share a package URL.
- **FR-005**: The CycloneDX writer MUST put a license identifier in `license.id` only when the license list of the CycloneDX version being written contains it (1.6 by default, 1.7 with `--cyclonedx-version 1.7`).
- **FR-006**: An identifier the version's list lacks MUST still be recorded, in `license.name`, one entry per license as today; listed identifiers of the same component stay in `license.id`.
- **FR-007**: The test validator MUST use each version's real license list, so a document with an unlisted `license.id` fails the suite.
- **FR-008**: Every document change MUST be one predicted per component before regeneration. A masked diff with controls verifies it.
- **FR-009**: A main module the root selector makes the document's subject MUST appear only as `metadata.component`, never also in `components[]`, whatever the number of main modules (#1633).
- **FR-010**: `metadata.component`, when it is a resolved main module, MUST carry the `evidence` its `components[]` entry would carry and its own `waybill:component-role` (`workspace-root` for a synthesized workspace root), so removing the duplicate loses nothing.

### Key Entities

- **Version license list**: the identifiers a CycloneDX version's schema accepts in `license.id`, one list per supported version, taken from that version's schema.
- **Maven component name**: the name a Maven component carries, the same whichever reader produced it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every committed CycloneDX document validates against the official schema of the version it declares, with the real license lists (known answer before: 2 of 417 carry an unlisted `license.id`, research R6).
- **SC-002**: The reproduction tree gives one component for the shared dependency, and three scans give identical documents.
- **SC-003**: No component in a committed document has more than one entry sharing a `bom-ref` (known answer before: 9 under `tests/fixtures`, all #1633).
- **SC-004**: Every dependency edge in the 6 committed documents with Gradle-named Maven components still resolves after the change.
- **SC-005**: Documents change only as predicted: the Maven names and merges of US1, the license slots of US2, and the root's single placement of US3. A masked diff with a control shows nothing else moves.

## Assumptions

- **The list comes from the schema files:** each version's list is taken from its official `spdx.schema.json`, embedded at build time, with no network at scan time. The `spdx` crate's list stays the source of which identifiers are SPDX identifiers at all.
- **Consumers of `license.name`:** before committing to FR-006, the plan measures which consumers read `license.name` for a component's license.
- **SPDX License List updates** (#1929) are separate. This spec gates on what each CycloneDX version accepts, whatever list waybill itself carries.

## Out of Scope

- #2005 (pkg-config `Name:` as identity evidence) and #2008 (cached `.gem` archives read as projects), each its own spec.
- Updating the SPDX License List waybill uses (#1929).
- SPDX documents.

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in new fixtures; real Maven coordinates only where the reproduction needs them.
- Corpus goldens change only through `public-corpus.yml` `regen_goldens`, then a final read-only run with the PR.
- Iteration: build-time subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Closes #2007, Closes #1928").
- Mutations only on the decision points, after the PR opens:
  - the Gradle name;
  - dependency names resolving;
  - the deduplicator's order;
  - the license gate per version;
  - where an unlisted identifier goes;
  - the real license list in the validator.
