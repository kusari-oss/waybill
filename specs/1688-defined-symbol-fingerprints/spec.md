# Feature Specification: The original 7 symbol fingerprints count only symbols a file defines

**Feature Branch**: `1688-defined-symbol-fingerprints`
**Created**: 2026-12-04
**Status**: Draft
**Input**: #1814. Related: #1527 (spec 1685, defined-symbol fingerprints for 15 bundled libraries), #1543.

## Context

**The rule today.** Seven built-in fingerprints (openssl, zlib, libcurl, sqlite, pcre, pcre2, gnutls; each needs 8 of its listed symbols) identify a library inside a file from the symbols the file lists. They read one list per file, and what that list holds depends on the format:

| Format | What the list holds today | Includes imports? |
|---|---|---|
| ELF | every `.dynsym` entry | **yes**: an undefined entry is an import |
| Mach-O | every global symbol table entry | **yes**: an undefined external is global |
| PE | the export directory's names | no: exports are defined by construction |

So an ELF or Mach-O program that merely **calls** a library is reported as **containing** it.

**The project already uses the other rule in two places:**
- **Spec 1644's version anchors** count only defined symbols, for ELF and Mach-O ("a program that merely links liblzma must not anchor it").
- **Spec 1685's 15 bundled-library fingerprints** match only symbols an ELF file defines (its FR-012). That spec left the original 7 alone by decision, and its list of defined symbols is ELF-only.

**Measured** (spec 1685's census, `specs/1685-bundled-lib-fingerprints/measurements/census.md`; a readelf-only probe with the 7 copied from the source; ELF only):

| Root | Files the 7 match on imports alone |
|---|---|
| ROCm SDK fixture (CI only) | 1: `lib/librocprof-sys.so.1.7.0` → sqlite |
| Ubuntu 24.04 runner `/usr` | 28: sqlite 11, libcurl 8, gnutls 5, pcre2 4 (for example `/usr/bin/curl` → libcurl, `gpg` → sqlite, `php8.3` → pcre2) |
| `postgres:16` | 3: `gpg` → sqlite, `libcrypto.so.3` → zlib, `liblastlog2.so.2.0.0` → sqlite |

**In today's SDK document:** `pkg:generic/sqlite` (fingerprint, 9/10) lists `lib/librocprof-sys.so.1.7.0` among its source files, beside the real `librocm_sysdeps_sqlite3.so`, because that program imports sqlite.

**Where a fingerprint match shows up:**
- **As its own identification:** a component with evidence technique `symbol-fingerprint` and the binary among its source files.
- **As corroboration:** when the version-string scanner has already identified the same library in the file, the match only adds `waybill:fingerprint-symbols-matched` (matched/total) to that component.
- **With the opt-in external corpus** (`--fingerprints-corpus`), its v1 records and its v2 matcher read the same list. The v2 matcher's input field is named `exported_symbols`.

**The public corpus:** no golden carries any fingerprint annotation (`waybill:fingerprint-symbols-matched`, `-confidence`, `-corpus-sha`, `-also-matched`) or the `symbol-fingerprint` technique (checked 2026-12-04, all 87 files). So no golden change is expected.

## Clarifications

### Session 2026-12-04

- Q: Does the opt-in external corpus (`--fingerprints-corpus`: its v1 records and its v2 matcher) follow the same defined-symbol rule as the 7? → A: Yes, one rule for every fingerprint. The v2 records and matcher already name their input `exported_symbols`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A program that calls a library is not reported as containing it (Priority: P1)

An operator scans a tree in which programs link a common library dynamically, such as `curl` against libcurl or `gpg` against sqlite. Today each such program is listed as a source of the library, which tells a vulnerability scanner that the program carries its own copy. After this change, only files that define the library's symbols are identified as containing it.

**Why this priority**: A false identification sends every advisory for the library to every program that calls it. Spec 1685 fixed this for the 15 new fingerprints; the original 7 still do it on ordinary Linux installs (28 files on the runner).

**Independent Test**: Scan a synthetic ELF and a synthetic Mach-O that import 8 or more of a fingerprint's symbols and define none. Neither is identified as that library.

**Acceptance Scenarios**:

1. **Given** an ELF program whose `.dynsym` holds 10 of sqlite's fingerprint symbols, all undefined, **When** it is scanned, **Then** no component names sqlite with that program among its source files.
2. **Given** a Mach-O program importing 10 of libcurl's fingerprint symbols, **When** it is scanned, **Then** no component names libcurl with that program among its source files.
3. **Given** the ROCm SDK, **When** it is scanned, **Then** `lib/librocprof-sys.so.1.7.0` is no longer among `pkg:generic/sqlite`'s source files, and `librocm_sysdeps_sqlite3.so` still is.

---

### User Story 2 - A file that contains one of the 7 libraries is still identified (Priority: P1)

A shared library or program that carries its own copy of one of the 7 libraries, and exports that copy's API, keeps its identification in every format. Where the version-string scanner identified it first, the fingerprint corroboration stays when the file defines enough symbols.

**Why this priority**: The change must remove only false identifications. Losing a real copy would be a worse defect than the one fixed.

**Independent Test**: Scan synthetic ELF, Mach-O and PE files that define 8 or more of a fingerprint's symbols. Each is identified as before, with the same matched/total count when all its matched symbols are defined.

**Acceptance Scenarios**:

1. **Given** an ELF shared library that defines 10 of zlib's fingerprint symbols, **When** it is scanned, **Then** it is identified as zlib, as today.
2. **Given** a Mach-O dynamic library that defines 10 of openssl's fingerprint symbols, **When** it is scanned, **Then** it is identified as openssl, as today.
3. **Given** a PE DLL that exports 10 of pcre2's fingerprint symbols, **When** it is scanned, **Then** it is identified as pcre2, as today.
4. **Given** a file the version-string scanner identifies as sqlite and that defines 9 of sqlite's fingerprint symbols, **When** it is scanned, **Then** its sqlite component carries `waybill:fingerprint-symbols-matched` with a matched count of 9.
5. **Given** every file FR-001's census finds matching one of the 7 on defined symbols alone, **When** its root is scanned after the change, **Then** each is still identified.

---

### Edge Cases

- **A file that defines some fingerprint symbols and imports the rest:** only the defined ones count. It is identified at the required count (8) and not below it.
- **A version-string identification whose defined count falls below 8:** the identification stays, since it comes from the version string. Only `waybill:fingerprint-symbols-matched` is removed.
- **Two fingerprints matching one file** (the also-matched path): both are evaluated on the same defined symbols.
- **A weak definition** counts as defined: the file provides the symbol.
- **A fat Mach-O:** its symbols are not read today, and that is unchanged.
- **A file that hides its copy's symbols** (a static copy not exported in `.dynsym`): never identified by a fingerprint today, and unchanged.
- **A PE export that forwards to another DLL:** export names are counted as today. PE behaviour is unchanged.
- **The file component and dynamic-linkage edges** of a program that loses an identification are unchanged: imports still drive linkage.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first)**: Before any code, re-run the census for the 7 and record per file today's match (any symbol) and the match on defined symbols only.
  - **FR-001a, the roots:** the ROCm SDK (CI only), the Ubuntu runner's `/usr` and `postgres:16` for ELF; a macOS runner's system and Homebrew binaries for Mach-O; a Windows runner's system and bundled-tool DLLs for PE.
  - **FR-001b, the comparison:** list every file whose identification goes away, and check that every file matched on defined symbols alone keeps its match.
  - **FR-001d, the corpus:** repeat the comparison with the external corpus's records (FR-006), at its pinned revision.
  - **FR-001c, the predictions:** predict every SDK document change and every golden change before code. The golden prediction is 0 (see Context).
- **FR-002**: The 7 built-in fingerprints MUST count only symbols the file defines:
  - **ELF:** `.dynsym` entries that are not undefined;
  - **Mach-O:** global symbols that are not undefined, with the leading underscore stripped as today;
  - **PE:** export names, as today.
- **FR-003**: The 7 fingerprints' symbol lists and required counts MUST NOT change. The matched/total count a match reports counts defined symbols only.
- **FR-004**: A version-string identification MUST keep its identity whatever the fingerprint finds. Its `waybill:fingerprint-symbols-matched` corroboration follows FR-002: removed when the defined count is below the required count, and recounted otherwise.
- **FR-005**: When FR-002 removes an identification, nothing else about the file may change: its file component, its dynamic-linkage edges, and every other identification stay as they are.
- **FR-006**: The opt-in external corpus (`--fingerprints-corpus`) MUST follow FR-002 to FR-005 too: its v1 records and its v2 matcher count only defined symbols, in every format. One rule applies to every fingerprint.
- **FR-007**: Spec 1685's 15 bundled-library fingerprints MUST stay ELF-only, as its research R3 decided. If FR-001 finds Mach-O or PE files they would match on defined symbols, the count is recorded and a follow-up is filed.
- **FR-008**: The result MUST be deterministic. No new Cargo dependency and no scan-time network access.

### Key Entities

- **Fingerprint**: a library name, a symbol list and a required count. Seven are built in; spec 1685's 15 and the external corpus are separate.
- **A file's symbols**: all the names a file lists (today's input), and the defined subset (this spec's input).
- **Identification**: a component naming a library, with the file among its source files and technique `symbol-fingerprint`.
- **Corroboration**: `waybill:fingerprint-symbols-matched` on a component the version-string scanner made.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the ROCm SDK, `lib/librocprof-sys.so.1.7.0` is no longer among `pkg:generic/sqlite`'s source files, and every other fingerprint identification and corroboration matches FR-001c's prediction, file for file.
- **SC-002**: No file FR-001 finds matching one of the 7 on defined symbols alone loses its identification, on any measured root, when the root is scanned by waybill before and after the change: 0 real copies lost.
- **SC-003**: On each root FR-001 measured, scanned by waybill after the change, the identifications equal the defined-only prediction, file for file; every import-only identification it listed is gone.
- **SC-004**: The public-corpus goldens match FR-001c's prediction (0 changes expected).
- **SC-005**: Three scans of the SDK give identical documents once serial and timestamp are masked.
- **SC-006**: Restoring the any-symbol rule fails at least one test for each format whose rule changes (ELF and Mach-O), on the built-in path and on the corpus path (v1 and v2).

## Testing

- **Synthetic `waybill-fixture-*` files** in ELF, Mach-O and PE:
  - files that import a fingerprint's symbols: not identified;
  - files that define them: identified, unchanged from today;
  - a file that defines some and imports the rest, at the required count and one below;
  - a version-string identification with its corroboration, above and below the required count;
  - the same import and define cases through `--fingerprints-corpus`, for a v1 record and a v2 record.
- **Every scan** checks `assert_parity` on the written documents.
- **Mutation-test** the defined-symbol rule (SC-006).
- **Re-measure** on the SDK after the change (CI only). Regenerate goldens only through the `public-corpus.yml` dispatch.

## Assumptions

- **The required count stays 8 for each of the 7.** Spec 1685 measured a required count for its own 15; re-tuning the 7 is out of scope.
- **Static copies whose symbols are not exported stay unidentified by fingerprints.** Reading `.symtab` for the 7 is out of scope; spec 1647 does that only for liblzma's anchor.
- **The census probe reads symbol tables with binutils or the platform's own tools**, not with waybill, so the prediction is independent of the code it predicts.
- **One gate, one PR.**
