# Feature Specification: pkg-config `Name:` as identity evidence (#2005)

**Feature Branch**: `1969-pkgconfig-name-identity`
**Created**: 2026-12-16
**Status**: Draft
**Input**: #2005. A pkg-config module's file name does not always say which library it belongs to: LibreSSL ships `openssl.pc`, `libcrypto.pc` and `libssl.pc` for compatibility, so waybill reports LibreSSL as OpenSSL. Each file's `Name:` line says which project it is. This spec reads it.

## Clarifications

### Session 2026-12-16

- Q: What does a record become when its `Name:` names a different library than its file name? → A: It is named after the `Name:` library (`pkg:generic/libressl@4.4.1`), merged with that library's other components, and carries its CPE.
- Q: Does `Name:` decide the shared names `libcrypto` and `libssl`? → A: Yes. Each is identified as the library its `Name:` names, and so merges with that library's component.
- Q: What is `Name:` matched against? → A: The identity corpus's existing library slugs and names, the whole value or its part before the first `-`. No corpus data change.
- Q (raised by the census, T022: libnl's sub-library modules, whose file names the corpus does not list, merged into `libnl` by their `Name:` prefix): does a file name the corpus does not list count as "a different library"? → A: No. The rule fires only when the file name resolves to a different corpus library or is a shared name. A sub-library becoming its project is a separate decision.

## Context

**Measured** (2026-12-16, main `0ebb326`; to be re-derived at plan time).

**The defect (#2005):**
- The census-1963 Homebrew Cellar (LibreSSL 4.4.1 installed) gives `pkg:generic/openssl@4.4.1` with `cpe:2.3:a:openssl:openssl:4.4.1`.
  - Its only versioned source is `libressl/4.4.1/lib/pkgconfig/openssl.pc`. OpenSSL has no 4.4.1.
  - A vulnerability matcher reading that CPE applies OpenSSL's advisories to LibreSSL.
- The same Cellar has three more LibreSSL records from pkg-config:
  - `libcrypto@4.4.1` and `libssl@4.4.1`, with no CPE, because two libraries in the identity corpus use those names (`libressl`, `openssl`);
  - `libtls@4.4.1`, with `openbsd:libressl`, because only LibreSSL uses that name.

  LibreSSL found by its version banner, `libressl@4.4.1`, is correct.

**The cause, read from the code:**
- A pkg-config record is named after its file name, and the reader reads `Version`, `Requires`, `Requires.private` and `Libs`, never `Name`.
- LibreSSL's `openssl.pc` has no `Libs:` line (only `Requires: libssl libcrypto`), so no shipped library file is attributed to it either.

**What the files say** (LibreSSL portable `v4.4.1` templates; Homebrew `openssl@3` 3.6.5):

| Module | LibreSSL `Name:` | OpenSSL `Name:` |
|---|---|---|
| `openssl.pc` | `LibreSSL` | `OpenSSL` |
| `libcrypto.pc` | `LibreSSL-libcrypto` | `OpenSSL-libcrypto` |
| `libssl.pc` | `LibreSSL-libssl` | `OpenSSL-libssl` |
| `libtls.pc` | `LibreSSL-libtls` | none |

**`Name:` is free text, so it cannot simply replace the file name:**
- 97 of 502 `.pc` files in a local Homebrew Cellar have a `Name:` other than their file name (`GLib` for `glib-2.0`).
- Matched against the identity corpus's libraries (the whole `Name:`, or its part before the first `-`), only OpenSSL's `libcrypto` and `libssl` files name a library their file name does not. `sqlite3.pc` (`Name: SQLite`) names the library its file name already resolves to.
- The identity corpus has two names that two libraries share: `libcrypto` and `libssl`.

**What else it reaches:**
- OpenSSL's own `libcrypto` and `libssl` records have no CPE today, because their names are shared: the Cellar's 3.5.10 and 4.1.1, and Strawberry Perl's 3.3.0. Their `Name:` (`OpenSSL-libcrypto`) settles which library they are.
- No committed document has a pkg-config OpenSSL-family record, and neither does the ROCm SDK, so only census documents are expected to change.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - LibreSSL is not reported as OpenSSL (Priority: P1)

A team scans a machine that has LibreSSL installed. Their vulnerability matcher reads the document's CPEs. No component carries OpenSSL's CPE because of a LibreSSL file, so OpenSSL's advisories are not applied to LibreSSL.

**Why this priority**: a false CPE on a curated name is the most damaging identity error a document can carry: it is read as authoritative and drives advisories onto the wrong library.

**Independent Test**: scan a tree with LibreSSL's four pkg-config modules at LibreSSL's version. No component carries an OpenSSL CPE, and LibreSSL is identified as LibreSSL.

**Acceptance Scenarios**:

1. **Given** LibreSSL's `openssl.pc` (`Name: LibreSSL`, version 4.4.1), **When** the tree is scanned, **Then** no component has an OpenSSL CPE, and the record is part of one `pkg:generic/libressl@4.4.1` component with LibreSSL's CPE.
2. **Given** OpenSSL's `openssl.pc` (`Name: OpenSSL`), **When** the tree is scanned, **Then** the OpenSSL component and its CPE are unchanged.
3. **Given** a module whose `Name:` names no library the identity corpus knows (`glib-2.0.pc`, `Name: GLib`), **When** the tree is scanned, **Then** its component is unchanged.

---

### User Story 2 - The shared module names say whose they are (Priority: P2)

A team scans a machine with OpenSSL, LibreSSL or both. The `libcrypto` and `libssl` records are identified as the library their `Name:` names, and get that library's CPE, instead of no CPE.

**Why this priority**: today these records are reported with no CPE at all, so a matcher misses real advisories for them. Less damaging than a false CPE, but the same evidence settles it.

**Independent Test**: scan a tree with OpenSSL's and LibreSSL's `libcrypto.pc` and `libssl.pc`. Each is identified as its own library, with that library's CPE.

**Acceptance Scenarios**:

1. **Given** OpenSSL's `libcrypto.pc` (`Name: OpenSSL-libcrypto`, 3.5.10), **When** the tree is scanned, **Then** it is identified as OpenSSL 3.5.10, one component with OpenSSL's `openssl.pc` record of that version.
2. **Given** LibreSSL's `libcrypto.pc` (`Name: LibreSSL-libcrypto`, 4.4.1), **When** the tree is scanned, **Then** it is identified as LibreSSL 4.4.1, one component with LibreSSL's other records of that version.
3. **Given** a `libcrypto.pc` whose `Name:` names neither library, **When** the tree is scanned, **Then** it is unchanged: no CPE, as today.

---

### Edge Cases

- **No `Name:` line:** the record is unchanged.
- **`Name:` names the library the file name already resolves to** (`OpenSSL` in `openssl.pc`, `SQLite` in `sqlite3.pc`): unchanged.
- **`Name:` matches a corpus library only by its part before the first `-`** (`LibreSSL-libcrypto`): counts as naming that library. A name with no `-` is matched whole.
- **Case:** `Name:` is matched without regard to case (`LibreSSL` matches the library `libressl`).
- **Two forks installed side by side** (OpenSSL and LibreSSL in one Cellar): each record is identified by its own `Name:`; neither takes the other's identity.
- **BoringSSL**, which ships no pkg-config modules in the measured installs: unaffected.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The pkg-config reader MUST read a module's `Name:` line, with the same variable expansion the other fields get.
- **FR-002**: A module's `Name:` MUST be matched against the identity corpus's libraries, by slug or listed name, ignoring case, as the whole value or, failing that, its part before the first `-`. A `Name:` matching no library, or matching more than one, names nothing.
- **FR-003**: When a module's `Name:` names a library other than the one its file name resolves to, the record MUST be identified as the `Name:` library. A file name the identity corpus does not list resolves to no library, and its `Name:` decides nothing (clarification 4). Its component is named after that library (`pkg:generic/libressl@4.4.1` for LibreSSL's `openssl.pc`), merges with that library's other components of the same version, and carries that library's CPE.
- **FR-004**: When a module's file name is one the identity corpus lists for more than one library (`libcrypto`, `libssl`), its `Name:` MUST decide which library it is, when it names one of them. The record then becomes that library's, as in FR-003. A shared name whose `Name:` names none of its libraries stays as it is today, without a CPE.
- **FR-005**: A module whose `Name:` names no library, or the same library its file name resolves to, MUST produce exactly the component it produces today.
- **FR-006**: No component MUST carry a library's CPE when the only evidence for it is a module whose `Name:` names a different library.
- **FR-007**: The document MUST show that an identification came from a module's `Name:` line, using a standards-native field where one carries that meaning (Principle V audit, recorded at plan time) and a `waybill:` record only where none does.
- **FR-008**: `Name:` values MUST be matched against the identity corpus's existing library slugs and names (FR-002). No identity corpus data is added or changed.
- **FR-009**: Every document change MUST be predicted per component before regeneration and verified by a masked diff with controls.

### Key Entities

- **pkg-config record**: one `.pc` file, with its file name, version, and now its `Name:`.
- **Identity corpus library**: a library the corpus knows, with its slug, its other names, and its CPE pairs.
- **Name evidence**: the library a record's `Name:` names, when it names exactly one.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the census Homebrew Cellar, no LibreSSL pkg-config record carries an OpenSSL CPE (before: 1 of 4).
- **SC-002**: Every component whose only versioned evidence is a pkg-config module carries the CPE of the library its module belongs to, or none; never another library's.
- **SC-003**: Modules whose `Name:` names no corpus library, or the library their file name already names, produce byte-identical components: no committed document changes, and every census change is one predicted per component.
- **SC-004**: OpenSSL's and LibreSSL's `libcrypto` and `libssl` records in the census are each identified as their own library, merged with its component of the same version (before: 8 records with no CPE, 6 in the Homebrew Cellar and 2 in Strawberry Perl).

## Assumptions

- **`Name:` is the project's own statement:** the measured LibreSSL and OpenSSL modules set it from their build templates. A `Name:` that names a corpus library is taken as that library's.
- **The corpus is the scope:** a `Name:` is evidence only for libraries the identity corpus knows. Teaching waybill new libraries is corpus data work (#1667), not this spec.
- **The prefix rule** (the part before the first `-`) follows the measured shape `<Project>-<module>`. A project whose own name contains `-` is matched whole first.

## Out of Scope

- #2008 (cached `.gem` archives read as projects).
- `Name:` for libraries the identity corpus does not know.
- CMake config files, which have no `Name:`.

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in new fixtures, except where the defect needs the real `openssl.pc`/LibreSSL names: the `Name:` lines are the evidence.
- Documents change only as predicted, verified by a masked diff with controls.
- Corpus goldens change only through `public-corpus.yml` `regen_goldens` (none predicted to change), then a final read-only run with the PR.
- Iteration: build-time subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Closes #2005").
- Mutations only on the decision points, after the PR opens:
  - reading `Name:`;
  - the match, whole and by prefix;
  - the rule firing only when the libraries differ or the name is shared;
  - what the record becomes;
  - the `GLib` control.
