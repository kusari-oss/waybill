# Feature Specification: One component per shipped library file, and linkage that resolves to it

**Feature Branch**: `1681-symlinked-library-identity`
**Created**: 2026-12-02
**Status**: Draft
**Input**: #1805. Related: #1543 (identifying components in built artifacts), #1056 and #958 (paths at their resolved location), spec 1536 (owned binaries' links).

## Context

On an installed tree, a shared library usually ships as a symlink chain: `libamd.so → libamd.so.3 → libamd.so.3.3.3`. The development name and the soname are links, and the last name is the file.

A directory scan turns each link into its own component today:
- **Binary discovery** accepts every walked path that leads to a binary, links included.
- **Path resolution** (#1056) resolves a path's parent directory, so a file reached through a symlinked directory is reported at one stable location. A file that is itself a link keeps its own name.
- **The result:** each link becomes a separate `pkg:generic/<link-name>?file-sha256=<hash>` component, all carrying the same file hash.

Separately, each library another binary needs (each soname in its dynamic section) becomes one versionless `pkg:generic/<soname>` component, whose occurrences are the binaries that need it.
- **When it is suppressed today:** only when the soname resolves, through a fixed list of system library directories, to a path a package-database reader claimed.
- **What is never matched:** a library the binary tier itself found in the tree. The binary's own search path (`RUNPATH`/`RPATH`, often `$ORIGIN/../lib`) is not followed.

### Measured on main (`f7c7c35`, 2026-12-02)

The data is the ROCm SDK fixture (`kusari-sandbox/waybill-fixture-therock-sdk`, `measure-full` run 47001054898, full extract). The SDK was never fetched or scanned locally. These counts come from an exploratory pass over that run's output; FR-001 commits the probe that reproduces them.
- **Symlinks:** the tree's listing has 302.
- **Symlink-only components:** 265 components exist only as a symlink (every occurrence is a link path).
- **Duplicated files:** 180 files are represented by more than one component, 302 extra components out of 3,281.
- **Versions in filenames:** 123 unversioned components have a full `x.y` version in their filename, for example `libcholmod.so.5.3.0`, `libamd_smi.so.26.5.0` and `libamdhip64.so.7.14.60850-1b2a555677`.
- **Linkage-named components:** 49 more unversioned `pkg:generic/lib*.so*` components have no file hash. They are named from another binary's dynamic section (for example `libamdhip64.so.7`, needed by `bin/MIOpenDriver` and others) and are not tied to the file that soname reaches.
- **No regression:** v0.18.0 produces the same document.

FR-001's measurement, done during planning, is in `research.md` (R1–R4) and `measurements/`. It settles the open questions: no link leads outside the root, dangles or loops; `RUNPATH` is in scope (29% of resolved pairs); no corpus golden is predicted to change; filename versions are not used.

## Clarifications

### Session 2026-12-02

- Q: When a soname resolves to a library file in the tree, how does that library record which binaries need it? → A: Each needing binary's component gains a runtime dependency edge to the resolved library component (CycloneDX `dependsOn`, SPDX 2.3 `DEPENDS_ON`, the SPDX 3 equivalent). The library's occurrences stay its own file and link paths.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One component per shipped library file (Priority: P1)

A security engineer scans an installed SDK. Each shared library appears once, as the file that ships, with every name it is reachable by recorded on that one component. Before, it appeared up to three times. A consumer counting libraries, or matching advisories, no longer sees `libamd.so`, `libamd.so.3` and `libamd.so.3.3.3` as three things.

**Why this priority**: it removes about 300 duplicate components from a 3,281-component document, and every consumer of the inventory is affected.

**Independent Test**: scan a synthetic tree holding a three-link chain to one shared library. Exactly one component represents that library, and its occurrences list all three paths, identically in all three formats.

**Acceptance Scenarios**:

1. **Given** `lib/libx.so → libx.so.1 → libx.so.1.2.3`, where the last is a shared library, **When** the tree is scanned, **Then** one component represents it, named for `libx.so.1.2.3`, and its occurrences are the three paths.
2. **Given** a link whose target is outside the scan root, **When** scanned, **Then** the link is reported as today.
3. **Given** a dangling link, **When** scanned, **Then** it produces no component, as today.
4. **Given** a link to a file a package-database reader claimed, **When** scanned, **Then** the result is as today.
5. **Given** the same tree scanned repeatedly, or with directory entries listed in a different order, **When** the documents are compared, **Then** they are identical.

---

### User Story 2 - A needed library resolves to the file in the tree (Priority: P2)

The same engineer looks at what a binary needs. When the library it needs ships in the same tree, the binary depends on that library's component, through the format's native dependency relationship. There is no second, versionless component named after the soname.

**Why this priority**: 49 versionless components on the SDK duplicate libraries the tree already holds, and identity or version found for the file never reaches them.

**Independent Test**: scan a synthetic tree where `bin/tool` needs `libx.so.1`, which ships as `lib/libx.so.1 → libx.so.1.2.3`, both through a system-style directory and through `$ORIGIN/../lib`. `bin/tool`'s component depends on the `libx.so.1.2.3` component in all three formats, the library's occurrences are only its own paths, and no `pkg:generic/libx.so.1` is emitted.

**Acceptance Scenarios**:

1. **Given** a binary needing a soname that resolves in the tree to a binary-tier component, **When** scanned, **Then** the binary's component has a runtime dependency edge to that component, the component's occurrences are only its own file and link paths, and no separate soname component exists.
2. **Given** a soname that resolves nowhere in the tree, **When** scanned, **Then** the soname component is emitted as today.
3. **Given** a soname that resolves to a claimed path, **When** scanned, **Then** the result is as today.
4. **Given** a soname that resolves for one needing binary (through its `RUNPATH`) but not for another, **When** scanned, **Then** the first binary has the edge, and the soname component remains with only the second binary as its occurrence.

---

### User Story 3 - Nothing else moves (Priority: P3)

A maintainer regenerates the corpus goldens. Every change is one FR-001's predictions explain: a link component folded into its file's component, or a soname component folded into a file component. No component changes version, scope or tier for any other reason.

**Why this priority**: the change must not move documents it does not concern.

**Independent Test**: regenerate the goldens through the public-corpus dispatch and diff them against FR-001's predictions. There are no mismatches and no misses.

**Acceptance Scenarios**:

1. **Given** a tree with no file symlinks and no in-tree soname resolution, **When** scanned, **Then** the document is byte-identical to today's.
2. **Given** an image scan, **When** scanned, **Then** OS-managed directories are skipped exactly as today.

---

### Edge Cases

- **A chain whose middle link points outside the root and back in:** it is resolved by the final target. If that target is under the root, the case is User Story 1's.
- **A link loop:** it produces no component and does not hang. The walk's existing loop guard covers directories; FR-004 covers file links.
- **Two different links to one file, in different directories:** one component, both paths as occurrences.
- **Several sonames resolving to one file** (for example `libx.so.1` and `libx.so`): each needing binary has one dependency edge to that one component, however many of its sonames reach it.
- **A soname that resolves to a file which is not a supported binary:** today's soname component is kept.
- **A link to a binary the binary tier skips, collapses or drops:** the link's path goes wherever the target's path goes. That is the target's own component, or the collapsed runtime component for a CPython or OpenJDK install. If the target produces no component (a test input, excluded, out of size bounds, a build intermediate), neither does the link. A claimed target is FR-008's case.
- **A Windows host:** file links that cannot be followed keep today's behaviour.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first)**: Before any behaviour change, a probe committed beside this spec and run as `python3 -I -B`, with its date and input sha256s recorded, MUST measure:
  - (a) for every symlink in the SDK fixture's listing: whether its target is inside the root, dangling or claimed, whether the target is a discovered binary, the chain length, and the number of components each case produces today;
  - (b) for every linkage-named component: whether its soname resolves to an in-tree binary-tier component through the system library directories, through the needing binary's `RUNPATH`/`RPATH` (with `$ORIGIN`), or not at all;
  - (c) the same counts on every public-corpus golden with binary-tier components, images included, as golden-churn predictions written before any code change;
  - (d) for the 123 filename-versioned components: the filename's version against the version any other evidence gives (pkg-config, CMake version file, banner, manifest).
  Measurement on the SDK runs only in the fixture repository's CI.
- **FR-002**: A file symlink whose final target is a supported binary under the scan root MUST NOT be a component of its own. The target's component MUST record the link's path as an occurrence, in every format that carries occurrences.
- **FR-003**: A link whose final target is outside the scan root keeps today's behaviour.
  - **Reversed by spec 2020 (#2212):** that behaviour read the host file through the link. Now no file outside the root is read. A link out of the root is skipped, or the shared walker reads its target as resolved against the root.
- **FR-004**: A dangling link, or a link loop, MUST produce no component and MUST NOT stall the scan.
- **FR-005**: Collapsing a chain MUST NOT depend on walk order. Repeated scans of one tree, and scans with directory entries in a different order, MUST give identical documents (#958, #1056).
- **FR-006**: A soname that resolves in the tree to a binary-tier component MUST NOT produce a separate soname component. Each needing binary's component MUST gain a runtime dependency edge to the resolved component, in all three formats (CycloneDX `dependsOn`, SPDX 2.3 `DEPENDS_ON`, the SPDX 3 equivalent). The needing binaries MUST NOT become occurrences of the resolved component, whose occurrences stay its own file and link paths. Resolution routes:
  - always the system library directories already probed today;
  - then the needing binary's `RUNPATH`/`RPATH`, with `$ORIGIN` expanded to its directory and kept only under the root. Research R2 measured this route at 29% of resolved pairs; 17 of the 25 fully resolving soname components resolve only through it.
- **FR-007**: Resolution is per (needing binary, soname). For each needing binary for which the soname resolves nowhere in the tree, today's soname component is kept. It lists exactly those binaries, and it exists only if at least one remains.
- **FR-008**: Package-database claims are unchanged. A link, or a soname, that resolves to a claimed path behaves as today.
- **FR-009**: No new dependency-edge kind is introduced: FR-006's edges are the existing runtime dependency. An edge that spec 1536 already draws for an owned binary is not duplicated.
- **FR-010**: Filename versions MUST NOT be used as component versions. Research R4 found they disagree with the release version in 12 of 40 comparable cases (the name carries the ABI version), and no class of files could be stated for which they are reliable.
- **FR-011**: Directory symlinks keep #1056's handling. Images' OS-managed directory skip is unchanged.
- **FR-012**: No new Cargo dependencies.

### Key Entities

- **Library file**: a regular file under the scan root that the binary tier identifies as a binary. It is one component.
- **Link**: a file symlink. It is recorded as an occurrence of its final target's component when that target is a library file under the root.
- **Soname reference**: a name in a binary's dynamic section. It resolves to a library file when one is found by the routes FR-006 names, and then becomes a runtime dependency edge from the needing binary to that file's component.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the SDK fixture, no component exists only as a symlink to an in-root file (today 265).
- **SC-002**: On the SDK fixture, no two components carry the same file hash because of links (today 180 files, 302 extra components). Remaining duplicates have a cause recorded in the measurements.
- **SC-003**: On the SDK fixture:
  - every soname component that resolves for all its needing binaries is gone (today 25);
  - every one that resolves for some lists only the binaries it does not resolve for (today 12);
  - each resolved pair is a dependency edge to the file component, agreeing across the three formats.
  The counts before and after are recorded.
- **SC-004**: Regenerated corpus goldens match FR-001(c)'s predictions, with 0 mismatches and 0 misses.
- **SC-005**: Documents of trees without file symlinks or in-tree soname resolution are byte-identical.
- **SC-006**: Three repeated scans of the synthetic fixtures, and of the SDK fixture, give identical documents.

## Assumptions

- **A1.** The fixture's file listing (`listing/all-files.txt`) records each symlink and its target faithfully. FR-001(a) checks it against the scan's own occurrences.
- **A2.** A link's path is an occurrence of the file, not a separate artifact. A consumer that installs or deploys by link name finds the name in the component's occurrences.
- **A3.** The binary tier already hashes each link's target, so collapsing changes no component's file hash.
- **A4.** Waybill does no vulnerability matching. Fewer duplicates change what a scanner is given, not how it matches.
