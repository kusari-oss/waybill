# Feature Specification: CPE mappings in the identity corpus (#1667)

**Feature Branch**: `1967-cpe-identity-corpus`
**Created**: 2026-12-16
**Status**: Draft
**Input**: #1667. The identity corpus holds the curated libraries (spec 1962, `libraries/`) and the symbol sets (specs 1965–1966, `symbols/`). The CPE pairs a vulnerability matcher keys on are still compiled into waybill (`waybill-cli/src/generate/cpe_table.toml`, spec 1375, 84 rows). #1667's rule is one source of truth per fact: a library's names, evidence and CPE pairs belong in one dataset. This slice moves the CPE pairs into the corpus, and looks a component's CPE up by what it was identified as, not only by its name. #1667 stays open: the AMDGPU target table, the test-runner frameworks and project profiles are later slices.

## Clarifications

### Session 2026-12-16

- Q: Move all 84 rows into the corpus, or only the 17 corpus libraries' rows? → A: All 84, so waybill holds no CPE pair of its own; the corpus holds every curated `pkg:generic` CPE, Nix package names and tools included.
- Q: A corpus commit older than the CPE data (`--corpus-rev 9aa3669`)? → A: Refuse it, naming the first commit that has CPE data; never scan it silently without curated CPEs or mix two commits' data.
- Q: The 8 shared-name records (`libssl`, `libcrypto`)? → A: Leave them without a CPE, as today (spec 1965's guard). Taken as the recommended option: planning went ahead without an explicit answer; revisit at `/speckit-analyze` if wrong.

## Context

**How a `pkg:generic` component gets a CPE today.** The CPE pass looks the component's own `name` up in the curated table, exactly and case-sensitively. A row maps a slug to one or more NVD vendor and product pairs, the first the primary. Every built-in pair carries its evidence: the NVD dictionary entry count, the date it was observed, and two committed evidence files under `specs/1375-generic-cpe-table/`. An operator's `--cpe-map` file (spec 1491) layers over the built-in table, keyed by versionless package URL. The CPE's version is the component's own, with two rules (ncurses splits its patch date into the update field; OpenJDK drops its build suffix), and only a release-shaped version gets a CPE.

**Measured** (2026-12-16; re-derived at plan time). Inputs: fixture `census-1963` run 49791768636 (17 roots, at `c0529c4`, code-equal to main `f7772d3b`), the ROCm SDK (`measure-full` run 49791775650, head documents), and the 28 committed corpus goldens. Corpus names at `9aa3669`.
- **The table against the corpus:** of the 84 rows, 17 are corpus libraries (bzip2, curl, expat, gmp, gnutls, liblzma, libressl, llvm, ncurses, node, openjdk, openssl, pcre, pcre2, php, sqlite, zlib). The other 67 are mostly Nix closure package names and common tools (bash, coreutils, automake). 12 corpus libraries have no row: boringssl (deliberately: it has no release version), libblkid, libcap, libdrm, libdw, libelf, libmount, libnl, libva, mpfr, numactl, zstd.
- **Versioned `pkg:generic` components that are not files:** 2,832 in those documents, 435 with a CPE. Of the 2,397 without one:
  - **8 are named by a library that has a row,** under one of that library's corpus names: `sqlite3` ×3 (the SDK's and the census's `3.51.3`, the Homebrew Cellar's `3.54.1`), `libpcre2-8`, `-16`, `-32`, `-posix` (`10.49`), and `libtls` (LibreSSL `4.4.1`). Each version is the library's own release, read from pkg-config or CMake version files, so each CPE would be true. `sqlite3@3.51.3` is the record spec 1965 joined the `sqlite` symbol match into: the gap spec 1966 left open as "CPEs on joined records".
  - **8 carry a name two libraries list** (`libssl`, `libcrypto`: OpenSSL and LibreSSL). In the Cellar, the same versions already carry CPEs on the banner-identified `openssl@3.5.10`, `openssl@4.1.1` and `libressl@4.4.1` components. Strawberry Perl's `libcrypto@3.3.0` has only a `.pc` file.
  - **43 belong to the 12 corpus libraries with no row,** one of them BoringSSL's. Each of the other 11 libraries needs an NVD probe before it gets a row.
  - **2,333 have no identity data:** Nix closure package names (docbook-xml, patchutils, autoconf, Python packages built by Nix), build-tree records, and the Windows census's `OpenSSL@0.0.0` (a capitalised name, which is not the `openssl` slug, and a placeholder version).
  - **5 have a row and still no CPE:** `libedit` ×5 in the Nix closure goldens (its version `20251016-3.1` is not release-shaped).
  - The probe is `measurements/cpe_gap.sh`, its output `measurements/cpe_gap.txt`.
- **What released waybills read:** every release since spec 1962 reads `libraries/` with unknown fields refused, so a CPE field on a library entry would break `waybill corpus update` for each of them. A release reads only `libraries/` and `symbols/`, so a new directory is invisible to it. Spec 1965 added `symbols/` the same way, for the same reason.
- **A false CPE on main, not this spec's fix:** in the Cellar, `pkg:generic/openssl@4.4.1` carries `cpe:2.3:a:openssl:openssl:4.4.1`, read only from LibreSSL's compatibility file `libressl/4.4.1/lib/pkgconfig/openssl.pc`. OpenSSL 4.4.1 does not exist, so a matcher would apply OpenSSL's advisories to LibreSSL. The record's `Libs:` line names two libraries, so spec 1714's link-name match attributes no file to it and nothing contradicts the name. It is filed as its own issue.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A library's CPE follows what it was identified as (Priority: P1)

A security engineer feeds a CycloneDX document of a Homebrew Cellar to a CPE-based scanner. SQLite 3.54.1 is there, found through its pkg-config file `sqlite3.pc`, so its component is `pkg:generic/sqlite3@3.54.1`. The curated table has a row for `sqlite`, not `sqlite3`, so the component gets no CPE, and the scanner never checks SQLite's advisories. After this change the component carries SQLite's CPE, because the identity data says `sqlite3` is a name of the library `sqlite`.

**Why this priority**: a missing CPE looks the same as a clean component. The 8 measured components are real libraries at their real release versions, with no route to a CPE-keyed feed today.

**Independent Test**: scan synthetic trees holding a pkg-config record under a library's other name (`sqlite3`, `libpcre2-8`, `libtls`), a record that a symbol match joined, and controls (a name two libraries share, a name no library lists). Each named record carries its library's CPE pairs at its own version; the controls carry none.

**Acceptance Scenarios**:

1. **Given** a pkg-config record `sqlite3` at `3.54.1`, **When** it is scanned, **Then** its component carries the `sqlite` row's CPE at `3.54.1`, and its package URL and name are unchanged.
2. **Given** a record joined with a symbol match (spec 1965), **When** it is scanned, **Then** its CPE is the library's the symbols concluded, which is the one library that lists the record's name.
3. **Given** a record named `libcrypto` (listed by OpenSSL and by LibreSSL), **When** it is scanned, **Then** it carries no CPE, as today.
4. **Given** a component named by a slug that has a row (`pkg:generic/zlib@1.3.2`), **When** it is scanned, **Then** its CPEs are exactly today's.
5. **Given** an ncurses record under another of its names (`ncursesw`) at `X.Y.YYYYMMDD`, **When** it is scanned, **Then** it takes ncurses' split CPE form, the release in version and the date in update.

---

### User Story 2 - The CPE pairs live in the identity corpus with their evidence (Priority: P1)

A maintainer of the identity corpus learns that NVD has a dictionary entry for zstd. Today, adding the row means a waybill release. After this change they add it to the corpus, with its evidence, through the corpus's checks, and every waybill that updates its corpus, or is pinned to that commit, uses it.

**Why this priority**: #1667's purpose. One home per fact, the same review and evidence discipline as the libraries and symbol sets, and new rows without a waybill release.

**Independent Test**: build waybill against a corpus commit holding the CPE data. Every pair it reads equals today's table, row for row and in order. Scans of every committed fixture give byte-identical documents. A corpus commit with one row changed changes exactly that row's CPEs.

**Acceptance Scenarios**:

1. **Given** the pinned corpus commit, **When** waybill reads its CPE data, **Then** it yields the same 84 rows, in the same order, with the same primary pair as today's table.
2. **Given** `waybill corpus update` to a commit that adds a row, **When** a scan runs, **Then** components of that library get the new CPE, and C332 names the commit.
3. **Given** a release of waybill from before this change, **When** it updates to a corpus commit holding CPE data, **Then** it reads `libraries/` and `symbols/` exactly as before.
4. **Given** a `--corpus-source` directory holding CPE data for one slug, **When** a scan runs, **Then** that slug's pairs come from the local source and C332 records the source as overriding.
5. **Given** an operator's `--cpe-map` row for a component, **When** a scan runs, **Then** the operator's pairs win over the corpus's, as today.

---

### Edge Cases

- **A cache entry from an older waybill:** an entry a waybill without CPE data wrote has no CPE directory. It must not be read as a commit that has no CPEs, which would silently drop every curated CPE. As spec 1965 does for an entry without `symbols/`: `--corpus-rev` at it fetches it again online and is refused offline; a `current.json` naming it makes the scan fall back to the embedded snapshot with a WARN naming `waybill corpus update`.
- **A corpus commit older than the CPE data** (`--corpus-rev` at `9aa3669`, for example): refused before anything is read, naming the embedded snapshot's commit (which has CPE data), exit 1, as `--corpus-rev`'s other refusals. `waybill corpus update --rev` to such a commit is refused the same way and leaves `current.json` unchanged. A scan is never run without curated CPEs, and one document never mixes two commits' data.
- **A name listed by two libraries:** no CPE from the name. A component whose own name is a slug with CPE data still gets that slug's CPE.
- **A name equal to one library's slug and another library's name:** the slug wins. The plan checks the corpus has none.
- **Case:** names are matched as today's table matches them (exactly). `OpenSSL@0.0.0` stays without a CPE.
- **Two layers for one slug:** a later layer replaces the earlier one's pairs for that slug whole, as `symbols/` layers do; it does not merge pairs.
- **An empty or malformed CPE file:** refused at load with the file and the reason, like the other corpus directories. A refused embedded snapshot is a build-time test failure, never a scan without CPEs.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The identity corpus MUST hold the curated CPE pairs in a directory of their own, one file per slug, beside `libraries/` and `symbols/`, with its own versioned index. No field is added to `libraries/` or `symbols/`.
- **FR-002**: Each pair MUST carry the evidence today's built-in rows carry: vendor, product, NVD dictionary entry count, the date observed, and the files recording the count and the title query. A pair without evidence is refused in the corpus's own data.
- **FR-003**: waybill MUST decode the CPE data behind the identity corpus's one decode boundary (spec 1962 FR-023), refusing unknown fields, an invalid CPE 2.3 name, a repeated slug, or a vendor and product pair repeated within a row.
- **FR-004**: waybill MUST embed the pinned commit's CPE data in its snapshot, as it embeds `libraries/` and `symbols/`, so an offline scan has every curated CPE.
- **FR-005**: The fetch, the cache, `waybill corpus update`, `--corpus-rev` and `--corpus-source` MUST carry the CPE data as they carry `symbols/`. A `--corpus-source` directory's CPE data is a layer like its other directories and counts in its digest.
- **FR-006**: A `pkg:generic` component's CPE MUST come from the first of: (1) its own name, when the CPE data has that slug; (2) the library that lists its name, when exactly one library lists it. (Amended at implementation, research R2: a third step through joined symbol evidence was dropped, because spec 1965 joins a symbol match only under a name one library lists, so that step could never decide anything step 2 does not.)
- **FR-007**: A name listed by more than one library MUST give no CPE.
- **FR-008**: The version rules MUST be unchanged: the CPE's version is the component's own, ncurses' patch date goes in the update field, OpenJDK drops its build suffix, and the pass that fills CPEs for components added after the CPE pass (the Nix closure's) still skips a version that is not release-shaped. The ncurses and OpenJDK rules key on the slug the lookup found, so a record under another of the library's names (`ncursesw`) takes them too. (Corrected at implementation: the release-shaped rule was never applied by the CPE pass itself.)
- **FR-009**: `--cpe-map` MUST keep its file format, its versionless-package-URL keys and its precedence over the corpus.
- **FR-010**: All 84 rows move, the 67 that are not corpus libraries included. Every pair waybill reads from the pinned commit MUST equal today's `cpe_table.toml`, row for row, in order, before the table is removed. After it is removed, waybill holds no CPE pair of its own.
- **FR-011**: Every document change MUST be one predicted per component before regeneration (the 8 measured components and their documents' C209 counts). Committed goldens MUST NOT change.
- **FR-012**: The secondary CPEs (#1430) and C209 `waybill:cpe-coverage` MUST follow from the same lookup, so the candidates list, the primary CPE and the coverage counts agree.
- **FR-013**: A corpus commit with no CPE data MUST be refused by `--corpus-rev` and by `waybill corpus update`, naming a commit that has it: the embedded snapshot's, which every waybill reading CPE data embeds with its `cpe/` (changed at implementation from "the first commit that has it", which would need a constant maintained by hand).

### Key Entities

- **CPE entry**: a slug, and its ordered vendor and product pairs, each with its evidence. Keyed by slug; it holds no names.
- **Identity catalog**: the layered libraries, symbol sets and now CPE entries from the embedded snapshot, a cached or fetched commit, and local sources. It answers "which library is this name" and "which pairs does this slug have".
- **Lookup key**: the slug a component's CPE is looked up under: its own name, or the one library that lists its name.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: All 84 rows read from the pinned corpus commit equal today's table, pair for pair and in order.
- **SC-002**: The 8 measured components (5 of them records a symbol match joined) carry their library's CPE at their own version, in all three formats.
- **SC-003**: No component that has a CPE today loses it or changes it, across the census, the SDK and the corpus goldens.
- **SC-004**: Committed documents are byte-identical, verified by a masked diff with a control that shows the diff detects a CPE change.
- **SC-005**: A release of waybill from before this change reads a corpus commit holding the CPE data without error.
- **SC-006**: No measurable change in scan time on the SDK (median of 3, within the run-to-run spread).

## Assumptions

- **Names have one home.** Names stay in `libraries/` and `symbols/`. CPE entries are keyed by slug and carry no names; a slug with no library or symbol entry is matched by its slug alone, as spec 1965 does for symbols. None of the 2,333 components without identity data is a naming problem the corpus could solve today.
- **The evidence moves with the data.** Each evidence file a row cites moves into the corpus with the row, together with `scripts/probe-cpe-dictionary.sh`, so the corpus can probe and add rows itself. waybill keeps specs 1375 and 1491 as history.
- **The work splits as #1999's did.** This repository owns the format, the decoder, the lookup and the pin. The corpus repository owns the data: the rows, their evidence, the probe script, its checks, and the 12 missing libraries' rows afterwards. The format is agreed first, then the data merges there, then waybill pins it.
- **No new provenance row.** A curated CPE's source is the corpus commit C332 already records, and an operator's is `--cpe-map`, as today. A reader traces a CPE that did not come from the component's own name through what the document already holds (Principle X): the component's name, which the corpus commit lists under one library, and, for a joined record, spec 1966's identity value naming the same library. The plan adds a row only if a consumer needs per-CPE provenance.
- **Shared names stay without a CPE.** The 8 shared-name records keep no CPE, as today; which fork a record is belongs with identity (spec 1965's guard), not with CPEs.

## Out of Scope

- Rows for the 12 corpus libraries without one (corpus data, once the probe script has moved).
- CPEs for the 2,333 components with no identity data.
- The false OpenSSL CPE from LibreSSL's `openssl.pc` (its own issue).
- libedit's date-shaped Nix version, and the Windows `OpenSSL@0.0.0` record.
- Folding `--cpe-map` into `--corpus-source`.
- The AMDGPU target table, the test-runner frameworks, the bundled-tree aliases and project profiles (later #1667 slices).

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in any new fixture.
- TheRock only through the fixture repository's workflows, never cloned or scanned locally.
- Released waybills keep working against new corpus commits.
- Documents change only as predicted, verified by a masked diff with controls.
- Goldens are regenerated locally per suite; corpus goldens only through `public-corpus.yml` `regen_goldens`, then a final read-only run with the PR.
- Iteration: a build-time test subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Refs #1667"). Mutations only on the decision points, after the PR opens: the lookup order, a shared name giving no CPE, a CPE layer replacing an earlier one, `--cpe-map` still winning, and the release-shaped version rule.
