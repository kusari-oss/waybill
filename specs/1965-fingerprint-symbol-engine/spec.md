# Feature Specification: Fingerprint records as library evidence, the engine and the migration (#1999, slice 2 of 3)

**Feature Branch**: `1965-fingerprint-symbol-engine`
**Created**: 2026-12-16
**Status**: Draft
**Input**: #1999, slice 2. Make waybill read the own symbol sets in the identity corpus (kusari-sandbox/waybill-fingerprints@ada683a), match files against each library's own sets, move all 29 fingerprint records into the corpus, and retire milestone 110's version-2 code. Spec 1963 decided the model (`specs/1963-fingerprint-record-model/design.md`); slice 1 measured and derived the data (kusari-sandbox/waybill-fingerprints#5, reported on #1999). Slice 3 adds the output rows and versions.

## Context

**What a symbol fingerprint does.** When a binary carries no version banner and no package record names it, waybill can still identify a library compiled into it by the functions it defines. Today that knowledge is 29 records in waybill's code:
- 7 built-in records (openssl, zlib, libcurl, sqlite, pcre, pcre2, gnutls);
- 15 bundled records (spec 1685: expat, gmp, libblkid, libcap, libdrm, libdw, libelf, liblzma, libmount, libnl, libva, mpfr, ncurses, numactl, zstd);
- 7 external records, identical to the built-in 7, read only under `--fingerprints-corpus` (milestone 110's version-2 code).

**Measured** (spec 1963 and slice 1; re-derived at plan time):
- **The `openssl` record identifies the wrong library.** Every OpenSSL, LibreSSL and BoringSSL `libcrypto` the census read defines 7 of its 10 symbols. It matches only LibreSSL's own two tools, and no OpenSSL file (spec 1963 `census.md` section 8).
- **Own symbol sets separate the three forks.** An own set is the symbols every observed build of a library defines and no other library's builds define. At `ada683a`:
  - **The sets:** OpenSSL `libcrypto` 534 and `libssl` 151; LibreSSL `libcrypto` 62, `libssl` 4 and `libtls` 89; BoringSSL `libcrypto` 289 and `libssl` 180.
  - **Held out:** 64 of 64 builds narrowed to their own library, own share at least 0.903, others at most 0.017.
  - **Out of sample:** 13 of 88 files reach a library, every one the right one; own share at least 0.667, others at most 0.149.
  - **The 21 curated sets** carried over from waybill's records: 19 meet the own-set definition at the pinned commit (`f7cf3e7`, kusari-sandbox/waybill-fingerprints#9). An old zstd build (Ubuntu 16.04's 1.3.1) lacks one of zstd's 12 symbols but defines 11, above its threshold of 6; `libva` has no build to check.
- **Where the data is.** `symbols/<slug>.json` in the corpus repository: 24 files, 31 sets, 1,544 distinct symbols, no symbol in two libraries' sets, 84,092 bytes, with its own schema and no index or format version yet. The corpus has since added OpenSSL's release series as a `versions` field (kusari-sandbox/waybill-fingerprints#7, `4bfd0d1`: sets unchanged, `symbols/` 273,075 bytes). Versions are slice 3's. The 7.3 MB of per-build symbol lists in `observations/` are review data.
- **What waybill reads today.** Only the corpus's `libraries/` directory, whose decoder refuses any unknown field. A `libraries/` entry must have a banner or an anchor. 11 of the libraries with symbol sets have no `libraries/` entry: libblkid, libcap, libdrm, libdw, libelf, libmount, libnl, libva, mpfr, numactl, zstd.
- **Which symbols count today.** A file's own definitions: ELF dynamic symbols, Mach-O defined globals, PE exports (spec 1688). An ELF file's full symbol table is read only behind a gate, for two specific purposes (specs 1647, 1706), because it can be large. The model also counts its global and weak definitions, the only place statically linked code shows (design section 3).
- **No committed document holds a fingerprint match.** None of the committed fixtures, the public-corpus goldens included, contains a component whose evidence kind is `symbol-fingerprint` (checked with a positive control: the same filter finds `embedded-version-string` components). The identity changes below are therefore seen on new synthetic fixtures and on real roots through the census, not as golden churn.

## Decisions already made

From spec 1963's clarify (Mike) and design sections 2, 7 and 8:
1. **All 29 records move to the corpus.** None stays in waybill's code. The 7 external records duplicate the built-in 7 and simply go.
2. **The version-2 code is replaced, not built on.** It is retired, apart from the corpus fetch helpers spec 1962 already uses and the symbol-set matcher. Design section 7 also kept the checked confidence value (`Confidence`) for slice 3; nothing outside the retired module uses it, so it goes too, and slice 3 adds the confidence type it uses (decided at analyze; no second component can observe it).
3. **Old flags and commands** follow design section 8's tables:
   - `--fingerprints-rev` becomes a deprecated alias of `--corpus-rev` for one release;
   - `--fingerprints-corpus`, `--fingerprints-source` and `--fingerprints-source-no-default` are deprecated with a warning;
   - `waybill fingerprints fetch` becomes an alias of `waybill corpus update`; `list` and `cache-clear` are deprecated;
   - the separate fingerprint-corpus pin is retired: the identity snapshot carries its own.
4. **`libcurl` is named `curl`**, the name the banner, the CPE table and the Nix closure tier already use. The curl entry also lists `libcurl` as a name.
5. **Matching:** a file is a candidate for a library when it defines at least that set's share (`min_share`) of one of its sets. Two libraries whose sets share a symbol are refused when the data is loaded.

From this spec (Mike, 2026-12-16):
6. **The sets keep their own directory,** `symbols/<slug>.json`, beside `libraries/`. Every waybill built since spec 1962 reads only `libraries/` (no release has the identity corpus yet; the 2026-12-16 nightly is the first build that does), so those builds keep updating their corpus unaffected, and no release has to come first.
7. **Each library whose own set a file reaches is its own component,** as today and as design section 2 says (Mike, 2026-12-16, correcting the first answer). Own sets share no symbol, so a file reaching two sets contains both libraries (zlib and OpenSSL linked into one program), not two guesses. Alternatives, one piece of evidence fitting several libraries, need a shared set; this slice has none, so they cannot arise. Slice 3's candidate row is for them.
   - The first answer ("no component for a file with several candidates") rested on a question that confused the two cases; it would have dropped co-resident libraries waybill finds today.
8. **A fingerprint `curl` and a banner `curl@<version>` in the same file are one component,** the versioned one.
9. **Milestone 109's attribution is retired** with the version-2 code (Mike, 2026-12-16). It rewrote a fingerprint match to the CMake FetchContent package that built it, only under `--fingerprints-corpus`, and its end-to-end tests skip everywhere (they need a binary from a sibling repository). Later specs tie binaries to CMake fetches by other evidence (1534 embedded paths, 1673 compile edges, 1705). The flag's deprecation warning says it is gone.
10. **The corpus change this slice needs is made in the corpus repository first** (by its own session; Mike, 2026-12-16): record names on the 11 symbols-only libraries, `libcurl` among curl's names, and a `symbols/index.json` carrying a format version, as `libraries/` has. The snapshot is then pinned to that commit.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - OpenSSL, LibreSSL and BoringSSL are told apart (Priority: P1)

A scan of a tree holding an OpenSSL, a LibreSSL or a BoringSSL library, or a program statically linked with one, names the library it is, from that library's own symbols. Today the OpenSSL record names LibreSSL's tools as OpenSSL and finds no OpenSSL file at all.

**Why this priority**: it is the defect that started this work: a wrong identity for one of the most security-relevant libraries there is.

**Independent Test**: scan synthetic binaries defining each fork's own symbols, and the census roots through the fixture repository's workflow. Each file is named for its own fork; none is named for another.

**Acceptance Scenarios**:

1. **Given** a library defining OpenSSL's own `libcrypto` symbols, **When** it is scanned, **Then** it is identified as OpenSSL, and not as LibreSSL or BoringSSL.
2. **Given** LibreSSL's own tools (the files today's record calls OpenSSL), **When** they are scanned, **Then** they are identified as LibreSSL, and no component calls them OpenSSL.
3. **Given** a BoringSSL `libcrypto` or `libssl`, **When** it is scanned, **Then** it is identified as BoringSSL.
4. **Given** a file that defines too few of any set's symbols (a stripped program, or a program that uses one hash function), **When** it is scanned, **Then** no fingerprint identification is made for it.

---

### User Story 2 - The other libraries keep being found, and in more places (Priority: P1)

The 21 other records, now data in the corpus, find what they find today. They also find the same libraries in Mach-O and PE files and in statically linked code, which the records could not see before.

**Why this priority**: moving the records must not lose an identification, and the measured gains (design section 8) are the point of the model.

**Independent Test**: for each of today's records, a synthetic binary that today's record matches is matched the same way after the move. A Mach-O, a PE and a statically linked ELF defining a bundled library's symbols are now matched too.

**Acceptance Scenarios**:

1. **Given** any file today's 21 carried-over records match (OpenSSL's shared record is replaced, User Story 1), **When** it is scanned after the move, **Then** the same library is identified.
2. **Given** a Mach-O or PE file defining a bundled library's symbols, **When** it is scanned, **Then** that library is identified (today it is not).
3. **Given** a statically linked ELF program whose full symbol table defines a library's set, **When** it is scanned, **Then** that library is identified.
4. **Given** a file defining curl's symbols, **When** it is scanned, **Then** the identification is named `curl`, not `libcurl`.

---

### User Story 3 - The corpus is the one source of fingerprint data (Priority: P2)

An operator can see which corpus commit the fingerprint data came from, reproduce a scan with `--corpus-rev`, update it with `waybill corpus update`, and add a private set with `--corpus-source`, the same way as for banners (spec 1962). A waybill built before this change keeps updating its corpus as before.

**Why this priority**: one source, pinned and recorded, is what makes identifications reproducible; a second copy in code is how today's records drifted.

**Independent Test**: scan with the embedded snapshot, with an updated cache, with `--corpus-rev`, and with a local source adding a set. Each document names the corpus commit (and any local source), and the identifications follow the data used.

**Acceptance Scenarios**:

1. **Given** the default build, **When** a scan runs offline, **Then** fingerprint matching uses the embedded snapshot's symbol sets and the document records that snapshot's commit.
2. **Given** a local corpus source holding a symbol set for a new library, **When** a scan uses it, **Then** files defining that set are identified, and the source is recorded as it is for banners.
3. **Given** a corpus commit published after this change, **When** a waybill built before it (spec 1962 onward) runs `waybill corpus update`, **Then** the update still succeeds, because that waybill reads only `libraries/` (Decision 6).
4. **Given** the embedded snapshot, **When** waybill's own binary is scanned, **Then** waybill is not identified as any library whose symbol names the snapshot holds.

---

### User Story 4 - Old flags and commands keep working for one release (Priority: P2)

An operator's scripts that pass `--fingerprints-*` flags or run `waybill fingerprints` commands keep running, each with one warning naming what replaces it.

**Why this priority**: a removal without warning breaks pipelines; one release of warnings is the decided migration (design section 8).

**Independent Test**: run each deprecated flag and command. Each prints one warning; each alias gives the same document as the flag or command it stands for.

**Acceptance Scenarios**:

1. **Given** `--fingerprints-rev <commit>`, **When** a scan runs, **Then** it behaves exactly as `--corpus-rev <commit>`, and one warning names `--corpus-rev`.
2. **Given** `--fingerprints-corpus`, `--fingerprints-source` or `--fingerprints-source-no-default`, **When** a scan runs, **Then** one warning says what replaces it (or that nothing does), and the scan completes.
3. **Given** `waybill fingerprints fetch`, **When** it runs, **Then** it does what `waybill corpus update` does, with one warning; `list` and `cache-clear` each print a warning naming what to use instead.

---

### Edge Cases

- **A file reaching several libraries' sets.** It contains each of them, and each is its own component (Decision 7). Measured out of sample, no file reached the wrong library.
- **A set with no observed build** (`libva`). It is matched like the others; the corpus records that no build was checked.
- **A corpus commit with no symbol sets.** `--corpus-rev` at a commit older than the symbol sets (for example spec 1962's pin `8dad4d6c`) gives a scan with no fingerprint identifications. The document records that commit.
- **A local source overriding a set.** It replaces the corpus's set for that library and is recorded, as a banner override is (spec 1962).
- **A file with no symbols at all** (stripped, or vendored code with symbols hidden). Nothing is identified by fingerprint. Banners and embedded paths are unchanged.
- **Unknown data in a symbol-set file.** A field waybill does not know, or an index version it does not know, is refused at load with a message naming the file. Unlike spec 1962's grammars, the symbols format has nothing open-ended to skip.

## Requirements *(mandatory)*

### Functional Requirements

**Reading the data**
- **FR-001**: waybill MUST take every symbol set from the identity corpus in use (the embedded snapshot, the cache, `--corpus-rev`, and local sources layered on top, as spec 1962). No symbol set MAY remain in waybill's code.
- **FR-002**: The embedded snapshot MUST include the symbol sets, pinned to one corpus commit, and the snapshot drift check and refresh script MUST cover them. Per-build observation data MUST NOT be embedded.
- **FR-003**: Embedding the symbol sets MUST NOT make waybill identify its own binary as any library.
- **FR-004**: Loading MUST refuse two libraries whose sets share a symbol, naming both, for curated and derived sets alike.
- **FR-005**: waybill MUST read the symbol sets from the corpus's `symbols/<slug>.json`, a directory of its own beside `libraries/`, with its own format version (Decision 6). Fetching a corpus commit, the cache, `--corpus-rev` and local sources MUST cover it. A waybill built before this change, which reads only `libraries/`, MUST be able to keep running `waybill corpus update` against corpus commits made after it. A cache entry written by such a build (no `symbols/` directory) MUST NOT be taken for a commit that has none. No scan fetches by itself (spec 1962), so a scan using `current.json`'s entry treats it as unreadable and falls back to the embedded snapshot with a WARN naming `waybill corpus update`. `--corpus-rev` at it fetches it again when online and is refused offline, as for an uncached commit. `waybill corpus update` replaces it.
- **FR-006**: A library with symbol sets and no banner or anchor (11 today) MUST be identifiable by its sets alone, named `pkg:generic/<slug>` as today's bundled records are, and joined with a banner or anchor entry of the same slug where one exists. Its record names (for joining installed-library records, spec 1685) MUST come from the corpus: today's bundled table's names (`blkid`, `mount`, `numa`, `libnl-3.0`, …) carried as data.

**Matching**
- **FR-007**: A file MUST count as a candidate for a library when it defines at least `min_share` of one of the library's sets. Only symbols the file *defines* count: ELF dynamic definitions, ELF full-symbol-table global and weak definitions, Mach-O defined globals, and PE exports.
- **FR-008**: Each library whose own set a file reaches MUST be identified on that file, one component each, as today (Decision 7). A file reaching two libraries' sets yields both.
- **FR-009**: Each of today's 21 records that is carried over (the 22 built-in and bundled ones but OpenSSL's shared record, which the own sets replace) MUST identify exactly the files it identifies today, measured on synthetic fixtures for every record before the derived sets are added.
- **FR-010**: Reading ELF full symbol tables MUST be measured on the TheRock SDK (through the fixture repository's workflows) and on a local root of ELF files that have a `.symtab` and no package database (a Homebrew Cellar is Mach-O, which has none), with the number of files whose `.symtab` was read reported as a positive control, by phase and over at least three runs, and gated if that cost is not acceptable.

**Identities**
- **FR-011**: The curl library MUST be named `curl` (`libcurl` is one of its names). When a fingerprint names `curl` and a banner names `curl@<version>` in the same file, the document MUST hold one component for it, the versioned one with its CPE, and no versionless `curl` beside it (Decision 8).
- **FR-012**: Every identity change MUST be predicted per file before the change, and checked after it, on the new synthetic fixtures, the committed fixtures and the census roots. Anything that moves outside the prediction is a finding to explain before the PR.

**Migration**
- **FR-013**: Milestone 110's version-2 code MUST be retired, keeping only the corpus fetch helpers spec 1962 uses and the symbol-set matcher (Decision 2), and milestone 109's attribution with it (Decision 9). waybill MUST no longer read or write the old fingerprint cache directory.
- **FR-014**: The deprecated flags and commands MUST behave as Decision 3 says. Each prints exactly one warning; each alias gives a document identical to the flag or command it stands for.
- **FR-015**: The separate fingerprint-corpus pin and its build-time embedding MUST be retired.
- **FR-016**: Output shapes MUST NOT change in this slice. A fingerprint identification is emitted as today (component, evidence kind, technique and confidence); slice 3 adds the candidate and version rows.
- **FR-017**: No new Cargo dependency.
- **FR-018**: Data in a symbol-set file this slice does not use (the `versions` field, slice 3) MUST be decoded and checked like the rest, never refused for being present and never used for matching.

### Key Entities

- **Symbol set**: the symbols a library file defines that identify it (`file`, `defined`, `min_share`), with the builds it was derived from, or the waybill record it was carried over from (`curated`).
- **Library**: an identity in the corpus, keyed by slug, with names, and any of a banner, an anchor and symbol sets.
- **Candidate**: a library one of whose sets a file meets.
- **Identity corpus commit**: the corpus revision a scan's data came from, recorded in every document (spec 1962, C332).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the census roots, 0 LibreSSL files are identified as OpenSSL (today: LibreSSL's two tools are), and the OpenSSL, LibreSSL and BoringSSL library files the census lists are identified as their own fork.
- **SC-002**: For each of today's 21 carried-over records, the synthetic files it matches today are matched by the corpus data after the move: 21 of 21 (`measurements/curated_parity.md`).
- **SC-003**: The Mach-O, PE and static-code identifications design section 8 predicts appear on the census roots, and every other difference against a scan with today's waybill is explained.
- **SC-004**: 0 symbol sets remain in waybill's Rust code (the pinned snapshot's JSON is corpus data), and 0 files under milestone 110's version-2 module remain, apart from what FR-013 keeps.
- **SC-005**: Each deprecated flag and command prints exactly 1 warning, and each alias's documents are byte-identical to its replacement's.
- **SC-006**: Committed documents change only as predicted (FR-012), checked by a masked diff with controls.
- **SC-007**: A scan of waybill's own binary identifies no library from the embedded symbol sets.

## Assumptions

Recommendations from the prompt, taken as defaults; clarify may revisit them.
- **Embedded data:** the symbol-set files (278,114 bytes at the pinned `f7cf3e7`, OpenSSL's versions included) are embedded the way `libraries/` is, stored so waybill does not identify itself; `observations/` never is.
- **Overlap check:** it covers curated and derived sets alike. No two libraries' sets share a symbol at the pinned commit (measured).
- **No minimum set size in the engine.** LibreSSL's 4-symbol `libssl` set narrowed 6 of 6 held out; the corpus repository's review check owns each set's quality.
- **The shared-set case:** a static LibreSSL program computing one SHA-256 defines 0 of LibreSSL's 62 own symbols. Measure first whether its banner identifies it; no family entry is added unless it does not.
- **Confidence and technique** of a fingerprint identification stay as today until slice 3.
- **The census** is the fixture repository's `census-1963` workflow, which already scans every root with waybill at a given commit as a known-answer check.

## Out of Scope

- **Slice 3:** `waybill:identity-candidates` and `waybill:version-range`, their catalog rows; CycloneDX `evidence.identity[]` per candidate, `concludedValue`, confidence 0.8; the `versions` field and per-release sets.
- Discriminators; AWS-LC.
- The corpus repository's own housekeeping, and removing its `corpus/` directory (which waybill stops reading).

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in any new fixture.
- TheRock only through the fixture repository's workflows, never cloned or scanned locally.
- The snapshot is pinned with `scripts/refresh-identity-snapshot.sh` to the corpus commit this slice reads.
- Goldens regenerated locally per suite; corpus goldens refreshed only through `public-corpus.yml` with `regen_goldens`, then a final read-only run with the PR.
