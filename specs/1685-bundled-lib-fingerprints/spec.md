# Feature Specification: Symbol fingerprints for common bundled C libraries

**Feature Branch**: `1685-bundled-lib-fingerprints`
**Created**: 2026-12-03
**Status**: Draft
**Input**: #1527. Related: #1543 (identifying components in built artifacts), #1667 (canonical identity dataset), specs 1531 (installed-library records), 1643–1645 (version anchors, split library identity), 1681 (link names).

## Context

Projects that bundle private copies of system libraries ship them as ordinary shared libraries with full export tables. The copies are often renamed: a project prefix goes on the file name and soname, and a private symbol version is attached. The public API symbols stay unchanged. So identifying a library by the names it exports still works when lookup by soname or file name does not.

### What waybill does today (main `2e0a8c18`)

- **Built-in fingerprints:** 7, for openssl, zlib, libcurl, sqlite, pcre, pcre2 and gnutls. They ship in the binary and apply to every scan. A test locks the count at 7. Its comment allows a release to raise the count deliberately, provided the intent is written down.
- **The external corpus:** more fingerprints live in `kusari-sandbox/waybill-fingerprints`. It is used only with `--fingerprints-corpus`, which fetches it over the network, so a default scan never uses it.
- **What a match produces:** a component `pkg:generic/<library>`, with no version of its own and evidence kind `symbol-fingerprint`.

### What #1527 asks for

Fingerprints for zstd, expat, xz/liblzma, elfutils (libelf, libdw), libdrm, numactl, ncurses, gmp, mpfr, libnl, libcap, util-linux (libblkid, libmount) and libva: 15 libraries from 13 upstream projects.

### Not yet measured, and required before design (FR-001)

Since #1527 was filed, several specs may already identify some of these libraries on the ROCm SDK:
- spec 1531: pkg-config and CMake records;
- specs 1643–1645: version anchors and split library identity;
- spec 1681: link names. For example, `librocm_sysdeps_drm.so.2` reaches libdrm's record.

Not measured yet:
- which of the 15 libraries (13 upstream projects) the SDK actually ships, under which names;
- which of them waybill already identifies, and by what means;
- how precise each candidate fingerprint would be across the SDK and the public corpus;
- what the corpus goldens would gain.

## Clarifications

### Session 2026-12-03

- Q: Do imported (undefined) symbols count toward a fingerprint match? Today `scan.rs` feeds every dynamic-symbol entry, imports included, to the fingerprints. → A: New fingerprints count only symbols the file defines. The existing 7 are unchanged; FR-001 measures how often they match on imports alone, and a follow-up issue is filed if any do.
- Q: Are statically linked executables in scope (their library functions sit in `.symtab`, not the dynamic table)? → A: No. Fingerprints read the dynamic symbol table only. The static-application scenario becomes one shared library defining two target libraries' APIs. Static copies stay with the version-string scanner and spec 1647's `.symtab` anchor.
- Q: Where do the new fingerprints live? → A: Built in. The 7-entry guard is raised and its comment updated as it requires; each fingerprint records its upstream source and commit so #1667 can absorb it. The external corpus is not changed. *(Mechanism refined at planning, research R4: a second built-in table with its own guard, because the external corpus replaces the 7-entry table when opted in; see FR-005.)*
- Q (implementation, after T004's measurement): on the SDK, libblkid and libmount are identified only by records the project renamed (`pkg:generic/rocm_sysdeps_blkid@2.42.1`, `rocm_sysdeps_mount@2.42.1`), which no advisory matches, and the record lists the fingerprinted file. What happens when a fingerprint and a differently named record point at the same file? → A: The fingerprint names it. When exactly one record lists the file and that record's matched library files are that file alone, the record's component becomes `pkg:generic/<library>@<record version>`, and the record's declared name is kept in a new annotation (FR-013).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A renamed bundled library is identified (Priority: P1)

A security engineer scans an installed SDK that ships private copies of common C libraries under project-prefixed names. Each copy that nothing else identifies today is reported as the library it is, so it can be matched against advisories. The version still comes from where it comes today (an installed-library record or a version string), never from the fingerprint.

**Why this priority**: an unidentified bundled library is invisible to vulnerability matching. This is the gap #1527 reports.

**Independent Test**: scan a synthetic tree holding a shared library with a project-prefixed soname and a private symbol version that exports one target library's public API. It is identified as that library, and all three formats agree.

**Acceptance Scenarios**:

1. **Given** a shared library named `libwaybill-fixture_lzma.so.5` exporting liblzma's public API under a private symbol version, **When** scanned, **Then** the document identifies it as liblzma, with fingerprint evidence and no version taken from a name or symbol version.
2. **Given** the same library exporting one fewer of the fingerprint's symbols than it requires, **When** scanned, **Then** it is not identified as liblzma.

---

### User Story 2 - A library already identified is not duplicated (Priority: P1)

When the same library is already identified by a stronger means (an installed-library record or a curated version string), the fingerprint does not add a second component. It adds its evidence to the one already there.

**Why this priority**: a duplicate component with a weaker identity would make the document less accurate than today, not more.

**Independent Test**: scan a tree where a bundled library has both an installed-library record (pkg-config file) and a matching fingerprint. There is one component, carrying the record's identity and version, with the fingerprint listed as additional evidence.

**Acceptance Scenarios**:

1. **Given** a bundled libdrm with a pkg-config record and libdrm's exported API, **When** scanned, **Then** there is exactly one libdrm component: the record's, with its version, and fingerprint evidence added.

---

### User Story 3 - Fingerprints do not misidentify (Priority: P1)

A fingerprint never identifies a library that is not there. A shared library that defines the target library's API (alone, or alongside another library's) is a true match. A different library that exports a few of the same names is not.

**Why this priority**: a false identification produces false advisory matches. Precision matters more than coverage.

**Independent Test**: run every new fingerprint over every ELF file in the SDK fixture and the public corpus. The number of matches the measurement classifies as false is 0.

**Acceptance Scenarios**:

1. **Given** one shared library defining both zstd's and expat's public APIs, **When** scanned, **Then** both are identified.
2. **Given** a library exporting only a handful of a target library's symbol names, below the required count, **When** scanned, **Then** nothing is identified.

---

### Edge Cases

- **A program that calls the library:** a binary importing liblzma's API from a shared liblzma does not match liblzma's fingerprint (FR-012); only the file defining those symbols does.
- **Two target libraries in one file:** one shared library defining several of the libraries' APIs yields one identification per library.
- **Statically linked executables:** out of scope. Their library functions are not in the dynamic symbol table, so no fingerprint reads them; the version-string scanner and spec 1647's `.symtab` anchor stay their route.
- **libelf and libdw:** elfutils ships two libraries. Each gets its own fingerprint, and `libdw` re-exporting part of `libelf` is not a false libelf match unless the measurement shows libelf's full API there.
- **util-linux:** `libblkid` and `libmount` are separate libraries with separate fingerprints.
- **ncurses variants:** `ncursesw`, `tinfo` and split builds: the measurement decides whether one fingerprint covers the split or each part needs its own.
- **Stripped binaries:** a shared library always keeps its dynamic export table. Only that table is used, so stripping does not matter.
- **OS-owned files:** a file an OS package database owns keeps today's treatment (the package identifies it).
- **Determinism:** fingerprint order and symbol order never affect the output.
- **A library not found anywhere measured:** no copy on the SDK, the CI runner's own libraries or the corpus means nothing shows the fingerprint recognises a real build, so it is deferred, with the reason (FR-008).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first)**: Before any design is fixed, a probe committed beside the spec, run as `python3 -I -B`, MUST record, with the date and every input's sha256. The ROCm SDK is measured only in the fixture repository's CI; public-corpus trees and images may be measured locally.
  - **a.** On the SDK fixture, every ELF shared library whose dynamic export table contains the public API of one of the 15 libraries. The API is taken from each library's own headers or version script at a pinned upstream commit, recorded with its sha256. For each, record the soname, path, symbol version names, and how many of the library's public symbols it exports.
  - **b.** What waybill emits today for each (joined with `measure-full` output): identified or not, by which means (installed-library record, curated version string, soname, fingerprint), with which purl and version.
  - **c.** Precision: each candidate fingerprint run over every ELF file in the SDK fixture and the public-corpus trees and images. Count the matches that are not the library: a shared library defining its API (alone or alongside another library's) is a true match; a different library re-exporting a few names is a false one. Set each fingerprint's required count from this, so that 0 false matches are measured.
  - **d.** Which public-corpus goldens would change, as predictions written before any code change.
- **FR-002**: A fingerprint match MUST identify the library with the same identity form the existing fingerprint path uses (`pkg:generic/<library>`, or a distro purl where that path produces one). The fingerprint itself supplies no version; the version comes from the version-string scanner or an installed-library record, as today.
- **FR-003**: When the library is already identified by a stronger means (an installed-library record or a curated version string), the fingerprint MUST NOT add a second component. Its evidence is added to the existing component through the existing reconciliation (spec 1645).
- **FR-004**: Each fingerprint's symbol set and required count MUST come from FR-001's measurement, so that every new fingerprint has 0 measured false matches on the SDK fixture and the public corpus.
- **FR-005**: The new fingerprints MUST be built in, so every default scan uses them, and MUST also apply when the external corpus is in use. They live in a second built-in table with its own count guard and a comment saying why each entry was added. The existing 7-entry table and its guard are unchanged, because the external corpus replaces that table when an operator opts in, and it is documented as identical to the corpus's seed (plan research R4; amends the mechanism, not the intent, of Clarification Q3). Each fingerprint records its upstream source, commit and the sha256 of the file its symbols came from, so #1667 can absorb it. The external corpus (`kusari-sandbox/waybill-fingerprints`) is not changed. A default scan MUST NOT use the network.
- **FR-006**: Matching MUST be deterministic and bounded. The output does not depend on fingerprint order, symbol order or thread scheduling.
- **FR-007**: No version is derived from a file name, a soname or a symbol version name.
- **FR-008**: A library gets a fingerprint only if its upstream symbol list can be pinned **and** at least one measured copy is the library (on the SDK, the CI runner's own libraries or the corpus), so the fingerprint is shown to recognise a real build. Otherwise it is recorded as deferred, with the reason.
- **FR-009**: Documents of trees with no file matching a new fingerprint MUST be byte-identical to today's. OS-owned files keep today's treatment.
- **FR-010**: All three formats MUST carry the identification and its evidence with equal content (`assert_parity`).
- **FR-011**: No new Cargo dependency.
- **FR-013**: When a new fingerprint matches a file, exactly one installed-library record lists that file, that record's matched library files are that file alone, and the record's name is not one of the library's names, the record's component MUST take the fingerprint's library name with the record's version (`pkg:generic/<library>@<record version>`). The record's declared name MUST be kept in a new annotation, `waybill:record-declared-name` (C253), in all three formats. A record that matched several library files is never renamed.
- **FR-012**: A new fingerprint MUST count only symbols the file defines. A file that merely imports (calls) the library's API does not match. The existing 7 fingerprints keep today's rule. FR-001 also records, for each of them, the files they match on imported symbols alone; if there are any, a follow-up issue is filed.

### Key Entities

- **Fingerprint**: a library name, a set of its public exported symbols, and the number of them a binary must define (not merely import) to match. Its provenance is the upstream source and commit the symbols came from.
- **Candidate binary**: an ELF file whose dynamic symbol table defines enough of a fingerprint's symbols. Mach-O and PE files are not matched against the new fingerprints; ELF is the measured case.
- **Identification**: the component a match produces, or the evidence it adds to an existing component.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the SDK fixture, every copy FR-001b finds unidentified, of a library that gets a fingerprint, is identified after the change. Every deferred library (FR-008, FR-004) is listed with its reason and its count of unidentified copies. The counts before and after come from FR-001.
- **SC-002**: Across the SDK fixture and the public corpus, the new fingerprints produce 0 false identifications, as classified by FR-001c's rules.
- **SC-003**: No library that a stronger means already identifies gains a second component: on the SDK fixture, the count of duplicate identities is 0. The SDK's renamed libblkid and libmount records become `pkg:generic/libblkid@2.42.1` and `pkg:generic/libmount@2.42.1`, each carrying C253 (FR-013).
- **SC-004**: Regenerated corpus goldens match FR-001d's predictions, with 0 mismatches.
- **SC-005**: Scan time on the SDK fixture stays within `main`'s run-to-run spread plus the measured cost of the added matching, all measured in one run.
- **SC-006**: Three scans of the same input produce identical documents once the serial number and timestamps are masked.
- **SC-007**: The synthetic fixtures in Testing pass in all three formats. A mutation of each of these is caught by at least one test:
  - the required count;
  - the de-duplication against a stronger identification.

## Testing

Synthetic `waybill-fixture-*` ELF shared libraries are built at test time:
- each new fingerprint's symbol set, under a project-prefixed soname with a private symbol version;
- one exporting one symbol fewer than the required count;
- one shared library defining several of the libraries' APIs;
- one library with both a pkg-config record and a matching fingerprint, for de-duplication.

The tests assert the identifications, the absence of duplicates, and the parity of all three formats through `assert_parity`. Mutation tests cover SC-007's list. After the change, the SDK fixture is re-measured. Goldens are regenerated only through the `public-corpus.yml` dispatch and checked against FR-001d's predictions.

## Assumptions

- **Export tables survive bundling:** a renamed private copy keeps its public API exported, which is the premise of #1527. FR-001a checks it on real files.
- **Identity, not version:** fingerprints identify; versions keep coming from the existing scanners (#1527's own note).
- **The external corpus stays opt-in and unchanged:** this spec does not change `--fingerprints-corpus`'s default, its network behaviour, or its contents.
- **#1667 is the eventual home:** the canonical identity dataset may later absorb these fingerprints, consistent with keeping ROCm identity in code until it exists. This spec records their provenance so they can move.
- **One PR:** one gate, one PR. Refs #1527, #1543, #1667.
