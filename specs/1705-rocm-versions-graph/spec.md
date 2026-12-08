# Feature Specification: ROCm's shipped components have versions, and the graph reaches them

**Feature Branch**: `1705-rocm-versions-graph`
**Created**: 2026-12-08
**Status**: Draft
**Input**: #1541, #1894, #1820 and #1893, combined. Measured only in the fixture repository's CI (`kusari-sandbox/waybill-fixture-therock-sdk`); ROCm is never fetched or scanned locally.

## Context

An SBOM of ROCm's installed SDK, or of its Python wheels, is used to answer two questions: what does this ship, at what version, and what uses it? Today two gaps stop it answering them.

**Most of what TheRock builds has no version.**
- On the core nightly wheel, 1 of 296 binary components has one (#1541).
- On the SDK, 223 binaries carry embedded source paths that match no versioned component (C225 `no-versioned-match`, the last full run).
- Yet the artifacts say what they were built from:
  - **TheRock's manifest**, `share/therock/therock_manifest.json`, records every submodule's repository and pinned commit.
  - **Each binary's embedded build path** names its subproject.
  - **33 system libraries ship renamed** to `librocm_sysdeps_<name>.so`, with their symbols versioned `AMDROCM_SYSDEPS_1.0`. The rename defeats identification by library name.

**Versions Waybill does find are out of the graph's reach.**
- **Linkage edges point at file components that have no version (#1894).** On the SDK, `libamdhip64` has 886 incoming linkage edges from binaries and no version. `hip@7.14.60850`, which exported targets attribute that file to, has 22, and none of them come from a binary.
- **Bundled copies stay versionless (#1820).** Copies of protobuf, abseil and re2 statically linked into `rdc` sit next to installed records of the same libraries, which do have versions.
- **Test scope stops at the binary (#1893).** 445 googletest trees are nested in binaries, 435 of them inside binaries marked as test, and none of the 445 carries a scope.

So a consumer filtering by version or by runtime scope, or following edges to a package, gets wrong or empty answers.

## Clarifications

### Session 2026-12-08

- Q: When TheRock's manifest and an installed record describe the same project, is that one component or two? → A: One. The installed record keeps its release version and PURL, and the manifest's repository and pinned commit are added to it as its source. A manifest entry with no matching record becomes its own commit-pinned component.
- Q: How does a binary's linkage edge reach the versioned package that attributes the linked file? → A: An edge is added from the file component to that package (dependsOn / DEPENDS_ON). The binary → file edge stays, so traversal goes binary → file → package; nothing is redirected.
- Q: Is TheRock's ROCm release version (from the manifest) ever a component's version? → A: Never. It is recorded once, on the document and the TheRock root component; each project keeps its own release version or its commit pin.
- Q: What shape does a renamed sysdeps library's upstream identity take? → A: A package component for the upstream library (`pkg:generic/zlib[@version]`, with its curated CPE) is added, and the renamed file's component gains an edge to it, as in Clarification 2. Nothing existing is renamed.

## User Scenarios & Testing *(mandatory)*

The users are consumers of an SBOM of a ROCm SDK or wheel: a security team matching vulnerabilities, ROCm's own maintainers, and anyone asking "which shipped binaries use X at version Y".

### User Story 1 - What TheRock builds has a pinned identity (Priority: P1)

A consumer scans a TheRock-built SDK or wheel. Each TheRock subproject and submodule is a component identified by its repository at the commit TheRock pinned. Each installed binary built from one is attributed to it.

**Why this priority**: it is the largest gap. Today nearly every binary TheRock builds has no version, though the manifest states exactly what each was built from.

**Independent Test**: on the SDK and the three wheels, count components that are versioned or commit-pinned before and after, and the C225 `no-versioned-match` count. Both must move as predicted.

**Acceptance Scenarios**:

1. **Given** an installed tree with TheRock's manifest, **When** it is scanned, **Then** each submodule the manifest lists is represented once:
   - **when the binaries built from it all belong to one installed record** (pkg-config, CMake package version, exported targets): it is that record's component, which keeps its release version and PURL, and gains the submodule's repository and pinned commit as its source;
   - **when they belong to several records** (a monorepo): it is a component at its pinned commit, and each of those records gains its repository and pinned commit as its source;
   - **when they belong to no record:** it is a component at its pinned commit, with the identity a source scan's submodule reader gives the same submodule.
2. **Given** a binary whose embedded build path names a subproject, **When** it is scanned, **Then** the binary is attributed to that subproject's component.
3. **Given** an installed tree without TheRock's manifest, **When** it is scanned, **Then** nothing changes.

---

### User Story 2 - Renamed system libraries are named for what they are (Priority: P1)

A consumer sees `librocm_sysdeps_z.so.1` reported as zlib, at the version it was built from where the artifacts state it, not as an unknown generic library.

**Why this priority**: these are well-known libraries with well-known vulnerabilities. Under their renamed names, nothing matches them.

**Independent Test**: on the core wheel, the renamed libraries are identified as their upstream libraries, each with how that was decided. A version is given only where an artifact states it.

**Acceptance Scenarios**:

1. **Given** a renamed sysdeps library, **When** it is scanned, **Then**:
   - a component for the upstream library is present (`pkg:generic/zlib`, with its curated CPE, and its version only where an artifact states it), recording the evidence used;
   - the renamed file's component keeps its identity and hash, and gains an edge to it;
   - following edges from a binary that links `librocm_sysdeps_z.so.1` reaches zlib.
2. **Given** no artifact stating its version, **When** it is scanned, **Then** it has no version, and nothing is guessed.

---

### User Story 3 - Following an edge from a binary reaches the versioned package (Priority: P1)

A consumer asks which binaries need `hip` at `7.14.60850`, and following edges from the binaries that link `libamdhip64` reaches that package.

**Why this priority**: the version is already in the document, but no edge reaches it, so traversal-based tools can't see it.

**Independent Test**: on the SDK, count linkage edges that end at a versionless file component whose file a versioned package lists, before and after. The fixture from #1894 reproduces the shape.

**Acceptance Scenarios**:

1. **Given** a binary linking a library that exported targets or pkg-config attribute to a versioned package, **When** it is scanned, **Then**:
   - the file component gains an edge to that package, in all three formats;
   - the binary's edge to the file component stays, and the file keeps its hash;
   - following edges from the binary reaches the package through the file.
2. **Given** a library attributed to more than one package, **When** it is scanned, **Then** no edge is redirected, and the ambiguity is recorded.

---

### User Story 4 - A bundled copy is joined to its installed record only on evidence (Priority: P2)

A consumer sees the protobuf statically linked into `rdc` either joined to the installed `protobuf` record, because something beyond the name shows it is that build, or recorded as a candidate match with the reason it was not joined.

**Why this priority**: joining on the name alone would claim a statically linked copy is a particular build without evidence (#1820).

**Independent Test**: on the SDK, every bundled tree beside an installed record of the same library is either joined, with its evidence, or recorded as a candidate.

**Acceptance Scenarios**:

1. **Given** a bundled tree and an installed record that the measured evidence ties together, **When** it is scanned, **Then** the tree carries the record's version and the evidence.
2. **Given** a bundled tree and a same-named record with no such evidence, **When** it is scanned, **Then** the tree stays versionless, and the candidate is recorded.

---

### User Story 5 - What is compiled into a test binary is test too (Priority: P2)

A consumer who keeps only runtime components no longer keeps googletest because it sits inside a test binary.

**Independent Test**: on the SDK, every component nested inside a non-runtime component carries that scope. The fixture from #1893 reproduces it.

**Acceptance Scenarios**:

1. **Given** a component nested inside a component marked test (or optional), **When** it is scanned, **Then** it carries the same scope and lifecycle scope, with a derivation saying it was inherited, in all three formats.
2. **Given** a library bundled into both a test binary and a runtime binary, **When** it is scanned, **Then** each nested copy carries its own container's scope.

### Edge Cases

- **A manifest submodule with no repository URL, or a pin that is not a commit:** no forge identity; the component records why.
- **A subproject with no installed record and no commit pin of its own:** it stays versionless. The ROCm release is not borrowed as its version (Clarification 3).
- **A build path naming no subproject in the manifest:** no attribution; the binary is counted among what was not attributed.
- **A sysdeps library whose upstream cannot be established from the artifacts:** it keeps its current identity, and the reason is recorded.
- **A file attributed by two packages:** linkage edges are not redirected (US3 scenario 2).
- **A wheel scanned packed** is a zip and is not opened (#1887). Measurement uses unpacked or installed wheels.
- **An SBOM consumer that already follows edges to file components** keeps every current edge: the package is reached by one added edge from the file (Clarification 2).

## Requirements *(mandatory)*

### Measured first

All measurements run in the fixture repository's CI. Each count is predicted before the run.

- **FR-001**: On the pinned SDK tarball, and on the core, libraries and devel nightly wheels (versions pinned by the measurement), count:
  - components by version (versioned, versionless, commit-pinned);
  - C225's embedded-path outcomes;
  - linkage edges ending at a versionless file component whose file a versioned package lists;
  - bundled trees beside an installed record of the same library;
  - scoped components with unscoped nested components.
- **FR-002**: Record the manifest's structure (submodule URL and pin, patches, version and build fields), and how many binaries' embedded build paths map to a manifest entry.
- **FR-003**: For each renamed sysdeps library, record the evidence available for its upstream name and its version: names, symbol versions, version strings, any accompanying records. Decide from that evidence which libraries can be identified and versioned.
- **FR-004**: For each bundled tree beside a same-named installed record, record what evidence beyond the name exists (matching symbols, version strings, build paths). Decide the join rule from it.
- **FR-005**: Audit CycloneDX and SPDX for native fields for each new identity, attribution, join and inherited scope (Principle V).
- **FR-006**: If FR-001 to FR-005 show more than one change's worth, split before any code: versions first (US1, US2), then the graph and scope (US3 to US5). Say what is left.

### Behaviour

- **FR-007**: Each submodule in a TheRock-built tree's manifest MUST be represented by exactly one component. Which component depends on the binaries whose embedded source paths lie under the submodule's path (FR-008's match):
  - **Same project.** Those binaries all belong to one installed record (pkg-config, CMake package version, exported targets), and no other record's binaries are under that path. The submodule is that record's component, unchanged in PURL and version, with the manifest's repository and pinned commit recorded as its source.
  - **Several projects** (a monorepo such as `rocm-libraries`). The submodule is its own component, identified by its repository at the pinned commit (the identity the git-submodule reader gives a source scan). Each record whose binaries lie under its path keeps its own PURL and version and gains the submodule's repository and pinned commit as its source. These are not the same project, so nothing is merged.
  - **No record.** The submodule is its own commit-pinned component.

  A name alone never makes a submodule and a record the same project. Every decision is recorded with the evidence used, and the measurement (FR-002) reports the counts of each case.

  **TheRock itself** is one component, `pkg:github/rocm/therock@<the_rock_commit>`: the manifest is TheRock's own output, and its repository is fixed. This is "the TheRock root component" of Clarification 3, whatever root selection picks for the document.

  **The ROCm release version is never a component's version.** It is recorded once, as a property of the TheRock component (`measurements/native-audit.md`: no format has a native field for a distribution's release).
- **FR-008**: A binary whose embedded source paths contain a submodule's `submodule_path` as a run of whole path segments (`/<submodule_path>/`, anywhere in the path) MUST be attributed to that submodule's component, or to the record FR-007 made it. Paths that match no submodule are counted.
- **FR-009**: Where FR-003's evidence establishes a renamed sysdeps library's upstream library, a component for that library MUST be present, with its curated CPE, a version only where an artifact states one, and the evidence recorded. The renamed file's component MUST keep its identity and gain a dependency edge to it, in all three formats (the shape FR-010 uses).
- **FR-010**: When the versioned packages that attribute a file (through exported targets, or a pkg-config or CMake record matching the file's name or link name) all state one version, the file's component MUST gain a dependency edge to each of them. Packages stating different versions contradict each other: no edge, and the file is counted. Measured: `hip` and `hip-lang` both export `libamdhip64` at 7.14.60850, so "exactly one package" would have left #1894's own file without an edge (`measurements/baseline.md`). This applies to every such file, linked in the tree or not: an SDK's libraries are linked mostly by the user's own programs, so whether a file belongs to its package cannot depend on what in the tree links it (found while building the fixtures). The edge is added, in all three formats. Every existing edge stays, including the binary → file edge and the file's hash, so traversal from a binary reaches the package through the file.
- **FR-011**: A bundled tree MUST join an installed record only on FR-004's evidence beyond the name. Otherwise it records the candidate and why it was not joined.
- **FR-012**: A component nested inside a non-runtime component, with no scope of its own, MUST carry that scope and lifecycle scope, with an inherited derivation, in all three formats, **when every copy of its PURL is nested in a container of that same scope**. Found while implementing: copies of one versionless bundled tree share a PURL, and SPDX 2.3 and 3 hold them as one package. A copy compiled into a runtime binary is shipped, so that package is not test; scoping copy by copy would make SPDX 3 call a shipped package test and the formats disagree. In SPDX 2.3 it keeps the container's `CONTAINS`, and gains the container's non-runtime relationship type toward the same element the container's points to. SPDX 3 carries the same scope as the container's relationship (confirmed by FR-005). A component nested inside a runtime container is unchanged.
- **FR-013**: Every identity, attribution, join and inherited scope MUST record how it was derived, and MUST use a native field where FR-005 finds one. No version is ever guessed.
- **FR-014**: Format goldens and corpus goldens MUST change only where predicted, with every change listed with its reason.
- **FR-015**: No new dependency is added.

## Success Criteria *(mandatory)*

Every count is predicted before the change and measured after, on the SDK and the three wheels.

- **SC-001**: Versioned or commit-pinned components rise, and C225 `no-versioned-match` falls, each by the predicted amount.
- **SC-002**: The renamed sysdeps libraries that FR-003's evidence identifies are named as their upstream libraries. None is given an unstated version.
- **SC-003**: Versionless file components that a single versioned package lists and that have no edge to that package fall to 0. `libamdhip64` alone has 886 incoming linkage edges today. After the change, all of them reach `hip@7.14.60850` through the file.
- **SC-004**: Every bundled tree beside a same-named record is joined with evidence, or recorded as a candidate. None is joined on the name alone.
- **SC-005**: Every nested PURL whose copies all sit in non-runtime containers carries that scope: 0 such unscoped (base: counted by the census). PURLs with copies in runtime containers are counted and unchanged; googletest (10 of its 445 copies in binaries not marked test) is one, and what those 10 binaries are is reported.
- **SC-006**: Trees without TheRock's manifest, renamed libraries, exported targets or nested components give byte-identical documents.
- **SC-007**: Every mutation of each new rule is caught by a test.

## Assumptions

- The fixture repository's capture and measure workflows can extract and scan the three wheels, as they do the SDK.
- TheRock's manifest format is as #1541 describes; FR-002 confirms it.
- Identity rules specific to TheRock stay in code until the canonical identity dataset (#1667) and plugins (#1545) exist.

## Out of Scope

- Device-code ownership (#1807), packed wheels (#1887), archive-root naming (#1829).
- TheRock's source and build-tree catalogers (#1539, #1540).
- Scanning ROCm locally.
