# Feature Specification: Binary hashes in the hash fields, and CMake's other version-file spellings

**Feature Branch**: `1711-binary-hashes-version-files`
**Created**: 2026-12-09
**Status**: Draft
**Input**: User description: "Binary hashes in the hash fields, and CMake's other version-file spellings (#1904, #1919)."

## Clarifications

### Session 2026-12-09

- Q: Does a version file that a config `include()`s by literal path beside it supply the package's version? → A: Yes, narrowly. Only when the config `include()`s it as `${CMAKE_CURRENT_LIST_DIR}/<file>` (literal, no other variable) and the file is in the config's own directory. The record states that its version came from an included file.

## Background (measured)

All figures are from the ROCm SDK (gfx1150 7.14.0a20260612, local sha256-verified copy) scanned at `main` `d26b5360`, unless stated otherwise.

**#1904: the hash is only inside the package URL.** 1,868 of 2,692 file-level binary components carry their SHA-256 only in the package URL (`pkg:generic/<file>?file-sha256=<hex>`), and have no hash entry:
- 1,668 ELF, Mach-O or PE files;
- 109 offload bundles;
- 91 LLVM bitcode files.

So the hash is absent from CycloneDX `components[].hashes`, SPDX 2.3 `checksums` and SPDX 3 `verifiedUsing`, the fields consumers read. Static libraries (820, spec 1709) and archives (4, spec 1683) already carry it there.

The omission is deliberate. The helper that builds these components leaves a comment that hashes are omitted until a later change can carry them. The entry type has since gained a hash field.

`docs/cisa-2026-coverage.md` marks CISA elements 12 and 13 (Component Hash Value, Component Hash Algorithm) as covered. Its check passes when any one component in a document has a hash, so it cannot see that 69% of the SDK's file-level binaries have none.

Corpus: one golden component changes (`image-postgres16`, one ELF). No other golden has a hashless `file-sha256` component.

**#1919: CMake version files.** CMake's `find_package` reads a version file named `<config-file>-version.cmake` or `<config-file>Version.cmake`, where `<config-file>` is the config file's name without `.cmake` (cmake.org, `find_package`, "Config Mode Version Selection"). Across `<Name>Config.cmake` and `<name>-config.cmake` that gives four spellings:

| Config file | Version file | Read today |
|---|---|---|
| `<Name>Config.cmake` | `<Name>ConfigVersion.cmake` | yes |
| `<Name>Config.cmake` | `<Name>Config-version.cmake` | **no** |
| `<name>-config.cmake` | `<name>-config-version.cmake` | yes |
| `<name>-config.cmake` | `<name>-configVersion.cmake` | **no** |

On the SDK, `*version.cmake` files by spelling: 34 `<Name>ConfigVersion`, 50 `<name>-config-version`, 1 `<Name>Config-version`, 0 `<name>-configVersion`, and 3 others.
- The one unread spelling is `lib/cmake/mxDataGenerator/mxDataGeneratorConfig-version.cmake` (`PACKAGE_VERSION` 0.1.0), so the package has no record. Its export set is header-only (`INTERFACE IMPORTED`, no `IMPORTED_LOCATION`), so it names no location: the record is missing, not any file's owner.
- C225 `version-file-present` is 6 on the SDK (measured, `measurements/base.md`): rdc's 5 libraries (its `rdc-config-version.cmake` sets `PACKAGE_VERSION ""`) and rocprofiler-systems' 1.
- Of the 3 others, `lib/cmake/rocprofiler-systems/rocprofiler-systems-version.cmake` (`PACKAGE_VERSION` 1.7.0) is not a name CMake searches for. `rocprofiler-systems-config.cmake` `include()`s it explicitly (line 12, `${CMAKE_CURRENT_LIST_DIR}/rocprofiler-systems-version.cmake`).
- The other two are CMake modules, not version files: `share/rocmcmakebuildtools/cmake/ROCMSetupVersion.cmake` and `lib/llvm/lib/cmake/llvm/CheckCompilerVersion.cmake`. Both directories also hold a recognised version record, so spec 1710's guard, which matches any name ending `version.cmake`, changes nothing there.

The corpus cache holds no CMake files (0 `.cmake` and 0 `CMakeLists.txt` across the 18 cached targets), so no corpus golden changes from this part.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A binary's hash is where consumers read hashes (Priority: P1)

A consumer of a waybill document wants to check each shipped file's integrity, or match it against a known-file database. For this they read the format's own hash field: CycloneDX `hashes`, SPDX 2.3 `checksums`, SPDX 3 `verifiedUsing`. Today, for most binaries, they find nothing there, although waybill computed the SHA-256 and put it in the package URL.

**Why this priority**: The value is already computed and is simply not written where every consumer and every completeness check looks. It affects 1,868 components on the SDK, and it makes the CISA coverage claim untrue for them.

**Independent Test**: Scan a tree containing a synthetic ELF, a synthetic offload bundle and a synthetic GPU bitcode file. Each file-level component carries a SHA-256 entry in all three formats equal to the `file-sha256` in its package URL and to the file's own digest.

**Acceptance Scenarios**:

1. **Given** a tree with one ELF shared library that no package owns, **When** it is scanned in each format, **Then** its file-level component has exactly one SHA-256 entry, equal to the file's digest and to its package URL's `file-sha256`.
2. **Given** an AMDGPU code object, a compressed and an uncompressed offload bundle, and an LLVM bitcode file with a GPU triple, **When** they are scanned, **Then** each component carries its file's SHA-256 in the hash field of all three formats.
3. **Given** a static library and an archive, which already carry their hash, **When** they are scanned, **Then** their output is unchanged (one hash entry each, not two).
4. **Given** two identical copies of a library in one directory, folded into one component by spec 1709, **When** they are scanned, **Then** the component carries the one shared SHA-256, once.
5. **Given** the scan is run with hashes turned off (`--no-hashes`), **When** the binary components are emitted, **Then** they carry no hash entry, as every other component does under that flag.
6. **Given** a tree with no file-level binary component (for example a lockfile-only project), **When** it is scanned, **Then** the output is byte-identical to before.

---

### User Story 2 - The coverage document measures hash coverage (Priority: P2)

A reader of `docs/cisa-2026-coverage.md` wants to know how far waybill meets CISA's hash elements, not only that the field can appear. The check for elements 12 and 13 reports the share of components carrying a hash, and names the kinds of component that don't.

**Why this priority**: The current check passed while 69% of the SDK's binaries had no hash. A check that cannot fail on the defect it is meant to catch is no check. It depends on US1 for the result to be worth reporting, but it can be written and tested independently.

**Independent Test**: Run the documented check on a document where some components lack a hash. It reports a share below 100% and the counts per component kind, rather than printing one hash and passing.

**Acceptance Scenarios**:

1. **Given** a CycloneDX, SPDX 2.3 or SPDX 3 document, **When** the documented check is run, **Then** it prints the number of components, the number with at least one hash, and the share, broken down by component kind.
2. **Given** the SDK document before this change, **When** the check is run, **Then** it shows the measured gap; after this change it shows the gap closed for file-level binaries.
3. **Given** the coverage table's rows 12 and 13, **When** a reader reads them, **Then** they state which components carry a hash and which by nature cannot (for example, a component known only by name from a manifest that records no digest).

---

### User Story 3 - Every version-file spelling CMake reads is read (Priority: P3)

An operator scanning an installed CMake package wants its declared version, whichever of CMake's four version-file names the package chose. A package that writes `<Name>Config-version.cmake` or `<name>-configVersion.cmake` should get the same record as one that writes `<Name>ConfigVersion.cmake`.

**Why this priority**: It is a small reader gap, one package on the SDK and none in the corpus, but it replaces a declared version with "a version file is present but not read".

**Independent Test**: Scan four synthetic installed packages, one per spelling, each with an export set naming a shipped file. Each yields a versioned record with the declared version, and its shipped file attaches to it.

**Acceptance Scenarios**:

1. **Given** `waybill-fixture-a` installed with `waybill-fixture-aConfig.cmake` and `waybill-fixture-aConfig-version.cmake` (`PACKAGE_VERSION` 1.2.3), **When** scanned, **Then** a record `waybill-fixture-a@1.2.3` exists and the export set's shipped files attach to it.
2. **Given** the same with `waybill-fixture-b-config.cmake` and `waybill-fixture-b-configVersion.cmake`, **When** scanned, **Then** a record `waybill-fixture-b@<declared>` exists and its files attach.
3. **Given** a directory holding both a recognised version file and a second spelling for the same config, **When** scanned, **Then** one record is produced, not two.
4. **Given** a version file whose version is computed rather than literal, under one of the new spellings, **When** scanned, **Then** it is treated as a recognised version file is today: no invented version, and its locations counted as spec 1710 counts them.
5. **Given** the SDK, **When** scanned, **Then** `mxDataGenerator` gains a record at 0.1.0. Its export set names no location, so nothing attaches and C225 `version-file-present` does not change on its account.

---

### User Story 4 - A version file the config includes (Priority: P3)

`rocprofiler-systems-config.cmake` declares its version by `include()`-ing `rocprofiler-systems-version.cmake` from its own directory. That name is not one `find_package` searches for, but the package states its version in it.

**Why this priority**: One package on the SDK. Clarified: waybill reads what a config explicitly loads from its own directory, because the package states its version there, and says so in the record.

**Independent Test**: Scan a synthetic config that `include()`s `${CMAKE_CURRENT_LIST_DIR}/waybill-fixture-c-version.cmake`, which sets `PACKAGE_VERSION` literally. A versioned record is produced and marked as read from an included file.

**Acceptance Scenarios**:

1. **Given** the synthetic config and included file above, **When** scanned, **Then** a record `waybill-fixture-c@<declared>` exists, its export set's shipped files attach to it, and the record states that its version came from a file the config includes rather than from a file `find_package` searches for.
2. **Given** the same included file but a config that never `include()`s it, **When** scanned, **Then** no record is read from it (it is not one of CMake's four names), and the locations are counted as spec 1710 counts them.
3. **Given** a config that `include()`s a file through any non-literal path (a variable other than `CMAKE_CURRENT_LIST_DIR`, or a path outside the config's directory), **When** scanned, **Then** it is never read as a version file.

---

### Edge Cases

- **Soname stand-ins** (spec 1709) and bundled-tree components (spec 1534) describe no file of their own, so they carry no hash. This is unchanged.
- **Files inside an opened archive** (`<archive>!/<member>`) carry their own SHA-256 like any other file-level binary.
- **Owned binaries** (spec 1536) are file-level components built by the same builder, so they carry their hash too. No pass merges a file-level component into a package record, so no package gains a single file's hash (research R2).
- **One hash only:** a component must never carry two SHA-256 entries, for example when an earlier pass already added one.
- **Version spellings:** names match with exact case, as CMake's do (measured: `QuxConfig-Version.cmake` is not read, research R4).
- **Stray modules:** a CMake module whose name merely ends `Version.cmake` (`ROCMSetupVersion.cmake`, `CheckCompilerVersion.cmake`) is not a version file. It must never become a record. Where it sits beside an export set with no record, it should not, on its own, stop a versionless package (spec 1710's guard). The SDK has no such directory, so this is pinned by a synthetic test only.
- **A version file with no config beside it** is treated as recognised version files are today.

## Requirements *(mandatory)*

### Functional Requirements

**Hashes (#1904)**

- **FR-001**: Every file-level binary component whose package URL carries `file-sha256=<hex>` MUST also carry that SHA-256 as a hash entry: CycloneDX `components[].hashes`, SPDX 2.3 `checksums`, SPDX 3 `verifiedUsing`. This covers ELF, Mach-O and PE files, GPU code objects, offload bundles and LLVM bitcode.
- **FR-002**: The hash entry's value MUST equal the package URL's `file-sha256` value. That value is the digest of the file's bytes, computed once and never recomputed.
- **FR-003**: A component MUST NOT carry more than one SHA-256 entry. Static libraries and archives, which already carry theirs, MUST NOT change.
- **FR-004**: The hashes-off option MUST remove these entries as it removes every other component's hashes.
- **FR-005**: Package URLs, `bom-ref`s, SPDX identifiers and every other field of these components MUST be unchanged; only the hash entry is added.
- **FR-006**: The comment that describes hashes on binary components as omitted MUST be removed or corrected.

**Coverage document**

- **FR-007**: The check for CISA elements 12 and 13 in `docs/cisa-2026-coverage.md` MUST report, per format, the number of components, the number with at least one hash, the share, and the counts by component kind (CycloneDX `type`, SPDX primary purpose), and the share among components whose package URL carries `file-sha256`. The recipe reports; the binding check is a corpus invariant (I17) that fails when any `file-sha256` component lacks its SHA-256, so coverage is never inferred from one component having a hash.
- **FR-008**: The table rows for elements 12 and 13 MUST state the measured share on a named reference document and which kinds of component carry no hash, with the reason.

**CMake version files (#1919)**

- **FR-009**: The installed-library reader MUST recognise all four version-file spellings CMake's `find_package` reads: `<Name>ConfigVersion.cmake`, `<Name>Config-version.cmake`, `<name>-config-version.cmake`, `<name>-configVersion.cmake`. The package name is the part before `Config` or `-config`.
- **FR-010**: A file under a newly recognised spelling MUST produce exactly what a file under a recognised spelling produces today: the same record kind, version reading, PURL form, attribution of export-set locations, and counts.
- **FR-011**: When two version files for the same config exist in one directory, the reader MUST produce one record. It MUST keep the one CMake reads: `<config>-version.cmake` over `<config>Version.cmake` (measured, research R4; CMake never opens the other).
- **FR-012**: A file that a config `include()`s as `${CMAKE_CURRENT_LIST_DIR}/<file>` (literal; no other variable, no `..`), located in the config's own directory, MUST be read as that package's version file, with the same version reading as FR-010. The resulting record MUST state, in the document, that its version came from an included file. An include in any other form MUST NOT be read. When the directory also holds a version file under one of the four names, FR-011 applies.
- **FR-013**: A CMake module whose name ends `Version.cmake` but is none of the four spellings, and is not covered by FR-012, MUST NOT become a record. It MUST NOT, on its own, block spec 1710's versionless package for its directory.

**Global**

- **FR-014**: Output MUST be byte-identical on trees with no hashless `file-sha256` component and no newly recognised CMake version file.
- **FR-015**: Every changed golden and every changed SDK count MUST be predicted, with the reason, before it is regenerated or measured.
- **FR-016**: Tests MUST use synthetic `waybill-fixture-*` binaries and CMake files.
- **FR-017**: Zero new Cargo dependencies.

### Key Entities

- **File-level binary component**: a component for one shipped file, identified by `pkg:generic/<file>?file-sha256=<hex>`. It gains a hash entry carrying the same digest.
- **CMake version record**: a package record read from a CMake version file, with a name and a declared version. It gains two more file spellings, and files its config includes from its own directory (marked as such).
- **Hash coverage**: per document, the share of components with at least one hash entry, by component kind.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the SDK, file-level binary components with `file-sha256` in their package URL but no hash entry fall from 1,868 to 0, in all three formats.
- **SC-002**: On the SDK, every hash entry added equals its component's `file-sha256` (1,868 of 1,868 checked), and no component has more than one SHA-256 entry.
- **SC-003**: Across the corpus goldens, exactly one component changes (`image-postgres16`, one ELF gaining a hash), in its three formats. Every other golden file is byte-identical.
- **SC-004**: The documented CISA hash check's `file-sha256` line, run on the SDK document before the change, reports 824 of 2,692 (below 100%). After the change, it reports 2,692 of 2,692.
- **SC-005**: On the SDK, `mxDataGenerator` is a versioned record at 0.1.0 with no attached location (its export set is header-only), so C225 `version-file-present` is unchanged on its account.
- **SC-006**: On the SDK, `rocprofiler-systems` is a versioned record at 1.7.0 marked as read from an included file, its one shipped location attaches, and C225 `version-file-present` falls 6 → 5 (rdc's 5 remain: it declares an empty version).
- **SC-007**: All four CMake spellings produce the same record from otherwise identical synthetic packages.
- **SC-008**: Document size growth on the SDK is stated (measured, not estimated). Scan time does not grow beyond run-to-run noise, since no new hashing is done.

## Assumptions

- The SHA-256 in the package URL is computed from the file's bytes during discovery (spec 1709's hashing pool), so no new hashing or file read is needed.
- `--no-hashes` is the existing option that suppresses component hashes; binary components follow it like every other component.
- SHA-512 (#1905) and BSI's deployable-form placement (#1906) are out of scope. This spec only moves the existing SHA-256 to where consumers read it.
- CMake's version-file names are those documented for `find_package` config mode. No other names are inferred.
- The SDK measurements are re-taken at implementation time on the same local copy, with counts predicted first.
