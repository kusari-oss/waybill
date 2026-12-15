# Feature Specification: Canonical identity data, first slice: the curated libraries as data (#1667)

**Feature Branch**: `1962-curated-library-data`
**Created**: 2026-12-15
**Status**: Draft
**Input**: #1667 (a canonical identity dataset), first slice. Teaching waybill a new library, or a new name or banner for one it knows, becomes a data change, not a code change.

## Context

**waybill names a library inside a built binary by evidence it carries:** a version banner such as `OpenSSL 3.0.13`, a second anchor that versions a bare string, the names the library is built under. For 18 curated libraries, that evidence is hand-written code today. Adding a library, or a name or banner for one it knows, has meant a code change and a release (specs 1643, 1644 and 1645 each did).

**The pattern for data already exists, but not here.**
- CPE mappings are a data table with evidence per row and an operator overlay (spec 1491).
- Symbol fingerprints can come from an external, pinned corpus repository (milestones 108 and 110).
- Banners, anchors and names are still code.

**Measured at `a3e18cb`** (re-derived at plan time):
- **The 18 curated libraries:**
  - 15 named banners: zlib, expat, ncurses, OpenSSL, BoringSSL, SQLite, curl, PCRE2, PCRE, GnuTLS, LibreSSL, LLVM, OpenJDK, PHP, Node;
  - 3 anchored: bzip2 (text `bzip2/libbzip2`), GMP (text `GNU MP:`), liblzma (symbols `lzma_version_string`, `lzma_version_number`).
- **Nine version grammars cover the 15 banners:**
  - a dotted triple: curl, GnuTLS, LibreSSL, PHP, Node, and expat (which also requires a NUL right after);
  - zlib;
  - ncurses (patch date kept);
  - OpenSSL;
  - a git SHA (BoringSSL);
  - SQLite;
  - PCRE (PCRE and PCRE2);
  - LLVM (suffix kept, `23.0.0git`);
  - OpenJDK (two schemes).
- **Where each library's facts live:** its prefix and parser in one function, and its slug, names, boundary class, anchor and whole-string membership as exhaustive matches. Order matters once: `PCRE2 ` is tried before `PCRE `.
- **Coupling is contained:** outside the banner module, code uses a library only by its slug or by iterating over all of them.
- **The corpus repository** (`kusari-sandbox/waybill-fingerprints`) is public. It holds 7 libraries' symbol records, an index and a schema, pinned by `tests/fingerprints.rev`. Scans read it only with `--fingerprints-corpus`. Its README says embedded version strings stay inside waybill; this feature changes that.

## Decisions already made (2026-12-15)

1. **The first slice is the 18 curated libraries.** Each becomes one entry, one per library: names, banner (a prefix plus one of a fixed set of grammars), anchor, and evidence.
2. **The corpus repository is the canonical home.** Its scope widens from symbol fingerprints to identity data; #1832's records move there too. A waybill release commits a snapshot of a pinned corpus commit and embeds it.
3. **Updates are explicit, never automatic.** A stale corpus fails gently: a newer library goes unidentified, as it was before. So the default is the release's snapshot; `waybill corpus update` takes newer data on purpose; no scan fetches by itself. Auto-update is out of this slice.
4. **Every document records the corpus commit it used**, in a native place where a format has one.
5. **Other sources are opt-in,** layered in order. A local directory is a source, so a private corpus needs no authentication from waybill.
6. **What stays where it is.** CPEs stay in their table, joined by slug. Symbol fingerprints wait for #1832. AMDGPU machine names, GPU architectures, test-runner frameworks, TheRock's sysdeps names and the vendored-tree alias come in later slices.
7. **The engine stays code:** grammars, boundary rules, verdicts, the banner/record merge and the census. Entries choose from fixed sets and carry no code.

## Clarifications

### Session 2026-12-15

- Q: What may a later source do to a built-in library? → A: Add new libraries and override built-in ones, every override recorded in the document. No disabling.
- Q: Should waybill fetch authenticated private remotes in this slice? → A: No. Private corpora come from local directories, which the operator fetches with their own credentials; authenticated remotes are a follow-up issue.
- Q: How do the new commands relate to milestone 110's `--fingerprints-*` flags, and does the repository keep its name? → A: New `waybill corpus` commands and `--corpus-*` scan flags for this data; `--fingerprints-*` unchanged until #1832 folds them in. The repository keeps its name.
- Q: What does a scan do when `--corpus-rev` names a commit that is not cached? → A: It fetches that commit into the cache and scans with it, without making it the machine's default (only `update` does that). Under `--offline` it refuses, naming `waybill corpus update --rev <commit>`.
- Q: What format do the library entries use? → A: JSON, one file per library as the corpus has today, validated by a JSON Schema; #1832's symbol records join the same file. waybill reads entries through a format-independent boundary, so another encoding (for example a compiled binary form) can be added later.

### Decided at plan (2026-12-15)

- **Baselines (user):** under the debug-only test placeholder switch, the corpus record (C332, CycloneDX's `data` tool components and `evidence.identity[].tools` references, and C333) is left out, so none of the 1,144 committed baselines changes. A release build always writes it; dedicated tests pin each part in the formats that carry it.
- **Prefix order:** no banner prefix is a prefix of another (measured), so an overlap is refused and no ordering rule exists.
- **Where entries live:** a new `libraries/` directory in the corpus repository, because its v1 records and waybill's reader refuse unknown fields.
- **Native places:** CycloneDX records the corpus in `metadata.tools` as a `data` component; SPDX 2.3 and 3 have no place for data a tool used, so all three formats carry row C332.
- **The staleness note:** 90 days by default; `WAYBILL_CORPUS_STALE_DAYS=0` turns it off.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Teach waybill a library with data alone (Priority: P1)

A maintainer, or an operator with their own libraries, adds an entry (its names, its banner, its evidence) and waybill identifies that library in binaries, with no change to waybill's code and no release.

**Why this priority:** this is the point of #1667. Every new library or alias has cost a spec and a release.

**Independent test:** put an entry for a contrived library (banner `waybill-fixture-lib X.Y.Z`, a dotted-triple grammar) in a local-directory source, scan a binary carrying that banner, and find the library identified at its version, with the source recorded.

**Acceptance scenarios:**
1. **Given** an entry for a library waybill does not know, **when** a binary carrying its banner is scanned with that entry's source, **then** the library is identified at the banner's version.
2. **Given** an entry adding a name for a library waybill knows, **when** a package record under that name is scanned beside a binary carrying the banner, **then** the two are joined as one library, as built-in names are today.
3. **Given** an entry whose sample does not match its own banner, or matches another entry's, **when** its source is loaded, **then** it is refused before the scan, naming the source and the entry.

---

### User Story 2 - Existing scans do not change (Priority: P1)

Someone who upgrades waybill gets the same identifications as before.

**Why this priority:** moving facts from code to data must not move any result.

**Independent test:** scan every committed fixture with the default data, and compare against the committed baselines, which are unchanged.

**Acceptance scenarios:**
1. **Given** the release's embedded snapshot, **when** any committed fixture is scanned, **then** every identification, version, name join and CPE is byte-identical to before; a release build's document gains only the corpus record.
2. **Given** the 18 entries, **when** each library's committed positive controls are scanned, **then** each is identified exactly as today. That includes the version as stated (ncurses' patch date, LLVM's suffix), the boundary verdicts, and the anchored libraries' second anchor.

---

### User Story 3 - A document says which data produced it, and the scan can be repeated (Priority: P1)

Someone reading an SBOM can tell which corpus commit identified its components, and can rescan with exactly that data.

**Why this priority:** data that changes between scans is only acceptable if every document says which data it used.

**Independent test:** scan, read the recorded commit, rescan with `--corpus-rev <commit>`, and compare identifications.

**Acceptance scenarios:**
1. **Given** any scan, **when** its document is read, **then** it names the corpus commit used, in all three formats.
2. **Given** a document naming commit `abc123`, **when** the same target is rescanned with `--corpus-rev abc123`, **then** the identifications are identical.
3. **Given** an identification made by an entry from a local source, **when** the document is read, **then** that identification names its source, by the digest of its entries (CycloneDX natively in `evidence.identity[].tools`, SPDX through C333).

---

### User Story 4 - Taking newer data on purpose (Priority: P2)

An operator brings their machine's identity data up to date when they choose, sees what changed, and checks what is in use.

**Why this priority:** corrections and new libraries should reach users between waybill releases, without surprising anyone.

**Independent test:** run `waybill corpus update` against a test corpus repository at a newer commit, check that it prints the old and new commits, that `waybill corpus status` reports the new one, and that the next scan records it.

**Acceptance scenarios:**
1. **Given** a fresh install, **when** `waybill corpus status` runs, **then** it reports the embedded snapshot's commit, its date, and that it is the embedded one.
2. **Given** a newer commit upstream, **when** `waybill corpus update` runs, **then** it fetches that commit into the local cache, prints the old and new commits, and later scans use it.
3. **Given** no update, **when** any number of scans run, **then** none makes a network request for corpus data.
4. **Given** data in use older than the staleness threshold, **when** a scan runs, **then** one INFO line says how old it is and names `waybill corpus update`, computed without network.

---

### User Story 5 - Private and local sources (Priority: P2)

A team adds its own libraries, such as a renamed private fork or an in-house library, from a directory it controls, and keeps them private.

**Why this priority:** #1832 and #1667 both name private records; a local directory makes that possible with no authentication in waybill.

**Independent test:** layer a local-directory source holding one new entry and one override of a built-in entry, and check both take effect, visibly.

**Acceptance scenarios:**
1. **Given** a local-directory source, **when** a scan names it, **then** its entries are layered over the corpus in the order the sources are given.
2. **Given** a source with a malformed entry, **when** it is loaded, **then** the scan stops before reading anything, naming the source and the entry.
3. **Given** a source entry that overrides a built-in library, **when** a scan uses it, **then** the override is recorded, naming the source, and the identification records its source.

---

### User Story 6 - The corpus repository is the place to contribute (Priority: P3)

A contributor adds or corrects a library in the corpus repository, with evidence, and the next waybill snapshot carries it.

**Why this priority:** one canonical place, reviewed like code, keeps the built-in data honest.

**Independent test:** in the corpus repository, the 18 entries validate against the schema and the generated tests pass. In waybill, the snapshot check passes on the pinned commit and fails on a modified copy.

**Acceptance scenarios:**
1. **Given** the corpus repository, **when** its CI validates the entries, **then** each conforms to the schema and has evidence (where observed, a committed sample, a source for every alias), slugs are unique, the index lists exactly the files present, and no prefix overlaps another.
2. **Given** the embedded snapshot, or any local source as it loads, **when** waybill checks the entries, **then** each sample yields its own entry at its stated version and no other entry. The repository cannot run waybill's grammars, so this half is waybill's.
3. **Given** waybill's snapshot, **when** it differs by one byte from the pinned commit, **then** the check fails.

### Edge Cases

- **Two entries' prefixes overlap** (one equals or begins the other): the later entry is refused, naming both. Today's 15 prefixes do not overlap; `PCRE ` cannot match `PCRE2 `.
- **An entry uses a grammar or anchor kind this waybill does not know** (a newer corpus than the binary): the entry is skipped, and the document records it as unread; the rest of the corpus is used.
- **A corpus whose format version this waybill cannot read:** `waybill corpus update` refuses it and keeps the data in use, naming the version.
- **`waybill corpus update` with no network, or under `--offline`:** it fails, and the data in use is unchanged.
- **`--corpus-rev` names a commit that does not exist upstream:** the scan stops before reading anything, naming the commit.
- **Two sources define the same slug:** the later source wins, and the document records that override.
- **An archive member's scan** uses the same corpus as its parent scan.
- **A library identified both by a built-in entry and by an override** in another source: one identification, from the winning entry, with the override recorded.
- **The cached update is deleted or corrupt:** scans fall back to the embedded snapshot and say so, and `waybill corpus status` reports it.

## Requirements *(mandatory)*

### Functional Requirements

**The entries**
- **FR-001**: Each curated library MUST be one data entry, holding:
  - its slug and names;
  - its banner: a prefix, a grammar from a fixed set, and a terminator or boundary rule;
  - its anchor: a kind from a fixed set, plus its text or symbols;
  - evidence: where the banner was observed (build, version, date), a committed sample string, and a source for every alias.
- **FR-002**: Grammars, boundary rules, verdicts, the banner/record merge and the census MUST stay in waybill. An entry chooses from fixed sets and carries no code.
- **FR-003**: Entries MUST be validated:
  - against a schema;
  - by generated tests: each entry's sample matches its own entry and no other's;
  - duplicate slugs refused;
  - an entry whose prefix equals or begins another entry's refused (no ordering rule exists: measured, no two of today's 15 prefixes overlap).
  The generated tests replace the exhaustive-match tests that guard the curated libraries today.
- **FR-004**: With the default data, every identification (library, version, name join, boundary verdict, CPE) MUST be byte-identical to today's.
- **FR-022**: Entries MUST be JSON, one file per library in the corpus repository, validated by a JSON Schema; #1832's symbol records join the same file.
- **FR-023**: waybill MUST read entries through one boundary that decodes a format into a typed model of entries. The engine, the sources, the layering and the recording MUST work only on that model, so another encoding (for example a compiled binary form built from the JSON) can be added by adding a decoder, with nothing else changed.

**Where the data lives**
- **FR-005**: The corpus repository MUST hold the entry format, its schema and the 18 entries, and its README MUST describe the wider scope.
- **FR-006**: A waybill release MUST embed a snapshot of a pinned corpus commit. A script MUST refresh it, and a check MUST fail when the snapshot differs from the pinned commit.

**Updates and recording**
- **FR-007**: On a fresh install, scans MUST use the embedded snapshot.
- **FR-008**: `waybill corpus update` MUST fetch the corpus repository's newest commit into the local cache and print the old and new commits; later scans on that machine MUST use it. It MUST be the only command that fetches corpus data by itself.
- **FR-009**: `waybill corpus status` MUST show the commit in use, its date, and its origin (the embedded snapshot or the cache).
- **FR-010**: `--corpus-rev <commit>` MUST scan with exactly the data that commit holds. A commit not in the cache MUST be fetched into it for that scan, without becoming the machine's default. Under `--offline` the scan MUST refuse before reading anything, naming `waybill corpus update --rev <commit>`.
- **FR-010a**: `waybill corpus update --rev <commit>` MUST fetch that commit and make it the machine's default, as `update` does with the newest.
- **FR-011**: A scan MUST log one INFO line when the data in use is older than a threshold, computed from the data's own date, with no network.
- **FR-012**: Every document MUST record the corpus commit it used. **Principle V audit (research R9):**
  - **CycloneDX 1.6/1.7 (native):** a `data` component in `metadata.tools.components[]`, "the tool(s) used in the creation, enrichment, and validation of the BOM", with the commit as its version.
  - **SPDX 2.3:** no native place: `creationInfo.creators` names who created the document, not data a tool read.
  - **SPDX 3.0.1:** no native place: `Tool` has no version property, and no relationship type states "built from data".

  So C332 `waybill:identity-corpus` carries the full record (commit, date, origin, sources, overrides, skipped) in all three formats; in CycloneDX it bridges parity beside the native component. Under the debug-only test placeholder switch the record MUST be left out, so committed baselines do not change; a release build MUST always write it.
- **FR-013**: No scan MUST make a network request for corpus data unless the operator asked for it. Naming an uncached commit with `--corpus-rev` is such a request.

**Other sources**
- **FR-014**: Local directories MUST be accepted as sources, layered over the corpus in the order given. waybill MUST NOT fetch a source that needs credentials; a private corpus is a local directory the operator keeps up to date.
- **FR-015**: Every source MUST be checked before the scan reads anything, and each refusal MUST name the source and the entry.
- **FR-016**: An entry from a later source MUST add a library or override one with the same slug; the document MUST record each override, naming the source. A source MUST NOT disable a library.
- **FR-017**: Each identification made by an entry from a local source MUST record that source, by the digest of its entries (a local directory has no commit). **Principle V audit:**
  - **CycloneDX 1.6/1.7 (native):** `evidence.identity[].tools` lists by bom-ref the tools that determined an identity, and banner identifications already write `evidence.identity`. The identity points at a `data` tool component for that source (`metadata.tools.components[]`, version `local:<digest>`).
  - **SPDX 2.3 and 3.0.1:** no per-package field names what determined an identity, so C333 `waybill:identity-source` (`local:<digest>`) bridges SPDX only.

  The same placeholder rule as FR-012 applies.
- **FR-018**: An entry using a grammar or anchor kind this waybill does not know MUST be skipped and recorded, not refused with its whole source.
- **FR-021**: The commands and scan flags for this data MUST be a `corpus` family (`waybill corpus update`, `waybill corpus status`, `--corpus-rev`, a `--corpus-source` for local directories). Milestone 110's `--fingerprints-*` flags MUST keep their behaviour unchanged; #1832 folds them in. The repository `kusari-sandbox/waybill-fingerprints` keeps its name.

**Constraints**
- **FR-019**: No new Cargo dependency.
- **FR-020**: Fixtures use synthetic `waybill-fixture-*` names.

### Key Entities

- **Identity corpus**: the corpus repository's identity data, the subject of this feature. Distinct from milestone 108's symbol-fingerprint corpus (until #1832 joins them) and from the public-corpus test harness. Prose and docs say "identity corpus".
- **Library entry**: one library's identity facts: slug, names, banner, anchor, evidence. Held in waybill as a typed model, independent of the file encoding (JSON today).
- **Grammar**: one of a fixed set of version forms waybill parses (dotted triple, zlib, ncurses, and so on); an entry names one.
- **Anchor**: the second piece of evidence that versions a bare string, of a fixed kind (text or symbols).
- **Corpus snapshot**: a pinned commit of the corpus repository, with its date; embedded in a release or fetched into the cache.
- **Source**: where entries come from: the embedded snapshot, the updated cache, or a local directory. Sources are layered in order.
- **Corpus record**: what a document says about the data that identified its components: the commit, and for each non-default identification, its source.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A library waybill did not know is identified from a data entry alone: a test adds a contrived library through a local source, and a scan identifies it at its version with no code change.
- **SC-002**: Every committed baseline is unchanged (the record is left out under the test placeholder switch), and the new suite pins the record in all three formats.
- **SC-003**: Rescanning with the commit a document names gives identical identifications.
- **SC-004**: No scan reaches the network for corpus data unless asked: a scan with every network path refused succeeds, with the default data.
- **SC-005**: Each of the 18 entries has evidence and a sample that matches its own entry and no other.
- **SC-006**: The binary tier's string-scanning time on a large binary tree (its `worker_strings_ms`, which contains the banner scan) does not regress beyond run-to-run noise, median of at least 3 runs before and after, and the scan finds the same components. Wall time is reported too but varies too much (about ±13%) to judge by.
- **SC-007**: The snapshot check fails on a copy that differs by one byte from the pinned commit (control).
- **SC-008**: Every mutation at the plan's decision points is caught by a test.

## Assumptions

- The corpus repository is public, and maintainers can push to it.
- `waybill corpus update` may use the network and may shell out to `git`, which the project already assumes.
- The evidence for the 18 entries (observed builds, samples) can be taken from the existing tests and fixtures that pin each library today.
- CPE behaviour tied to specific libraries (ncurses' patch date in the CPE update field, for one) keeps working through the slug join.

## Deferred to plan

- **The staleness threshold:** default 90 days, unless the plan finds a reason otherwise; whether the note can be turned off.
- **Prefix order:** an explicit priority, or a longest-prefix-first rule (replacing "PCRE2 before PCRE"), chosen from what the 18 entries need.

## Measure at plan

- #1667 design question 1: classify the last ~20 identity specs (1643–1648, 1681–1688, 1705, 1706, 1709, 1710, 1714, and 1367/1375/1491) as "a data entry would have sufficed", "engine change" or "new parser".
- Which grammars are one parser shared as-is, and which need a parameter (expat's NUL, ncurses' date, LLVM's suffix).
- How each exhaustive-match test maps to a generated test.
- Banner-scan time with data-driven prefixes against today's, on a large binary tree (median of at least 3).
- What milestone 110's source plumbing does today (multi-source merge, cache, `--fingerprints-rev`, the discarded token), and which of it the new commands can reuse.
- The corpus repository's schema (v1/v2 records, index), and whether a library entry can hold banners and symbols together without breaking the existing readers.
- Native places for the corpus record in CycloneDX 1.6/1.7, SPDX 2.3 and SPDX 3 (Principle V).

## Out of scope

- Symbol fingerprint records (#1832, next).
- The other compiled-in tables (AMDGPU machine names, GPU architectures, test-runner frameworks, TheRock's sysdeps names, the vendored-tree alias).
- Moving CPEs out of their table.
- Auto-update on scan.
- Authenticated private remotes (a follow-up issue). Milestone 110's per-source token stays parsed and discarded.
