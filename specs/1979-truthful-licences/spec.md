# Feature Specification: A component's licence is what its own data says, read once and written once (#2044, #2043, #2056, #2046)

**Feature Branch**: `1979-truthful-licences`
**Created**: 2026-12-18
**Status**: Draft
**Input**: User description: four readers lose a licence the input states, or state one the input never said (#2044, #2043, #2056, #2046); measured on main `370828c7` with synthetic fixtures in the issues' shapes.

## Measured starting point (main `370828c7`, 2026-12-18)

Each case was rerun on current `main` before this spec was written. Re-derive at plan time.

| Issue | Input | Today |
|---|---|---|
| #2044 | npm lockfile `"license": "(MPL-2.0 OR Apache-2.0)"` for `dompurify@3.2.4`; deps.dev spells it `Apache-2.0 OR MPL-2.0` | Online: two CycloneDX `license.name` entries; SPDX 2.3 `(MPL-2.0 OR Apache-2.0) AND (Apache-2.0 OR MPL-2.0)`. Offline: one CycloneDX `expression`, `(MPL-2.0 OR Apache-2.0)`. |
| #2043 | `composer.lock` packages with `"license": ["MIT"]` and `["MIT", "Apache-2.0"]` | No licence in any format, online or offline. |
| #2056 | Go module with a plain Apache-2.0 `LICENSE` (no SPDX header), and a nested module with its own | No licence for either. Spec 1977's exact-text step names the same file `Apache-2.0` when it is a repository's root licence. |
| #2046 | `vcpkg.json` naming an overlay port that gives `version-semver: 1.2.3`, `license: MIT` and a host dependency | The provided dependency has no version or licence; the port's host dependency is emitted as the project's; graph completeness `complete`. |

Real trees named in the issues:
- **#2044:** 84 components with a doubled `OR` licence in 13 repositories (`0269ec12`).
- **#2043:** a Laravel application with 114 locked packages, none licensed (`a5235dbc`).
- **#2056:** newrelic/go-agent, 52 own modules unlicensed; kubernetes, 33 staging modules (`073ff2c1f`).
- **#2046:** rustdesk, six overlay-port dependencies, none versioned or licensed.

## Clarifications

### Session 2026-12-18 (specify)

- Q: When the package's own lockfile and deps.dev give licences that differ in meaning, what does the SBOM say? → A: The package's own licence is the declared licence. The lookup's differing value is recorded separately on the component, never merged into it (FR-003, FR-003a).
- Q: A Go module's own licence file is the exact text of a known licence. How is that recorded? → A: As the module's declared licence, by its SPDX identifier, as spec 1977 records a repository's root licence (FR-009).
- Q: Fold in #2019, a deps.dev licence test that reads a disk cache other tests write? → A: Yes (FR-018).

The input's other questions have informed defaults, recorded under Assumptions for `/speckit-clarify` to revisit.

### Session 2026-12-18 (clarify)

- Q: Where does the "own data wins" rule apply? → A: Every ecosystem, and both enrichment sources (deps.dev and ClearlyDefined). deps.dev's licence merge is shared by every ecosystem, so the doubled `AND` is not npm's alone (FR-001, FR-003).
- Q: The package's own licence is not an SPDX expression (`SEE LICENSE IN LICENSE.md`, `BSD`), but the lookup's is. What is declared? → A: Own data wins only when it parses as an SPDX expression. Otherwise the lookup's expression is declared, and the package's own text is recorded in the same record, the other way round (FR-003, FR-003a).
- Q: How does an overlay port's `port-version` appear? → A: The version is the upstream version (`1.2.3`). A non-zero `port-version` is recorded separately on the component, so CPE and OSV matching see the upstream version (FR-012, FR-012a).
- Q: A Go module has several licence files. Which gives its licence? → A: A file named exactly `LICENSE`, `LICENCE` or `COPYING` (any extension) is the module's licence, whatever suffixed files sit beside it (`LICENSE-3rdparty.csv`). Several such, or only suffixed ones (`LICENSE-APACHE` and `LICENSE-MIT`), give none (FR-008, FR-010).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A choice of licences stays a choice (Priority: P1)

A compliance reviewer reads a dual-licensed npm package's licence from the SBOM. The package offers `MPL-2.0 OR Apache-2.0`. The document must say exactly that, once, whether or not the scan looked the package up online.

**Why this priority**: today the SPDX document states an obligation the package never imposed (both licences, joined with `AND`). That is a false legal statement, not a missing one.

**Independent Test**: scan the #2044 fixture online with an empty cache and offline; compare each format's licence for `dompurify`.

**Acceptance Scenarios**:

1. **Given** a lockfile licence `(MPL-2.0 OR Apache-2.0)` and a deps.dev licence `Apache-2.0 OR MPL-2.0`, **When** scanned online, **Then** CycloneDX carries one licence expression and SPDX one expression with no `AND`, the same as offline.
2. **Given** the same lockfile, **When** scanned offline and online, **Then** the licence fields are identical in all three formats.
3. **Given** a lockfile licence `MIT` and a deps.dev licence `Apache-2.0`, **When** scanned online, **Then** the declared licence is `MIT` alone, and the component records that the lookup said `Apache-2.0`.
4. **Given** a package in another ecosystem (PyPI, Maven, cargo) whose own licence and a lookup's differ in spelling only, **When** scanned online, **Then** it carries one licence, as in scenario 1.

---

### User Story 2 - A locked composer package carries its licence (Priority: P1)

A reviewer scanning a PHP application expects each locked package to carry the licence `composer.lock` records for it, as the project's own licence already is.

**Why this priority**: every package in every scanned PHP application has no licence today, though the lockfile states one for each (114 of 114 measured).

**Independent Test**: scan the #2043 fixture offline; each locked package carries the licence its lock entry states.

**Acceptance Scenarios**:

1. **Given** a lock entry `"license": ["MIT"]`, **When** scanned, **Then** the component's declared licence is `MIT` in all three formats.
2. **Given** `"license": ["MIT", "Apache-2.0"]`, **When** scanned, **Then** it is `MIT OR Apache-2.0` (a Composer array is a choice, #954).
3. **Given** a lock entry with no `license`, **When** scanned, **Then** the component has no licence, as today.

---

### User Story 3 - A Go module's own licence file gives it a licence (Priority: P2)

A reviewer scanning a Go repository expects each of the repository's own modules to carry the licence in its own licence file, as installed trees and a repository's root licence already do.

**Why this priority**: most Go licence files are plain text, so most of a repository's own modules are unlicensed today (52 in one measured repository, 33 in another). The tools to read the file exist and are measured.

**Independent Test**: scan the #2056 fixture offline; both modules carry a licence from their own files.

**Acceptance Scenarios**:

1. **Given** a module whose `LICENSE` is a known licence's exact text, **When** scanned, **Then** the module carries that licence's identifier (as FR-009 settles).
2. **Given** a module whose licence file is text no known licence matches, **When** scanned, **Then** it carries a `LicenseRef-<hash>` with the file's text.
3. **Given** a licence file with an `SPDX-License-Identifier:` header, **When** scanned, **Then** the result is unchanged from today.
4. **Given** a nested module with no licence file of its own, **When** scanned, **Then** it carries no licence.

---

### User Story 4 - An overlay port's version and licence reach the dependency it provides (Priority: P2)

A reviewer scanning a C++ project that uses vcpkg overlay ports expects each dependency an overlay port provides to carry the version and licence the port's manifest states, and the port's own build dependencies not to be listed as the project's.

**Why this priority**: the project names a port it controls; its version and licence are in the tree, and the document ignores them. The port's host dependency is also misattributed.

**Independent Test**: scan the #2046 fixture offline.

**Acceptance Scenarios**:

1. **Given** an overlay port giving `version-semver: 1.2.3` and `license: MIT`, **When** scanned, **Then** the provided dependency is at version `1.2.3` with declared licence `MIT`.
2. **Given** the port's host dependency `vcpkg-cmake`, **When** scanned, **Then** it is a build-time dependency of the port, not a direct dependency of the project.
3. **Given** an overlay directory named `ports`, **When** scanned, **Then** the port is read like any other overlay port.
4. **Given** overlay ports named in `vcpkg-configuration.json` beside the manifest, **When** scanned, **Then** they are read as if inline.

### Edge Cases

- **Not an SPDX expression:** the lockfile's licence does not parse (`SEE LICENSE IN LICENSE.md`, a URL). If the lookup's does, the lookup's is declared and the lockfile's text is recorded (FR-003). If neither parses, the two are compared as text and the package's own value is kept.
- **Nested operators:** `(MIT AND BSD-3-Clause) OR Apache-2.0` and `Apache-2.0 OR (BSD-3-Clause AND MIT)` are one expression. `MIT AND Apache-2.0` and `MIT OR Apache-2.0` are not.
- **Exceptions:** `GPL-2.0-only WITH Classpath-exception-2.0` is one operand, and is not equal to `GPL-2.0-only`.
- **The lookup gives no licence:** deps.dev gives none or `NOASSERTION`; the package's own licence stands alone.
- **Only the lookup gives a licence:** it is used, as today.
- **Composer:** `proprietary`, or a non-SPDX string, is handled as the project's own `composer.json` licence is today. An empty array is no licence.
- **Go, several licence files** in one module:
  - `LICENSE` beside `LICENSE-3rdparty.csv`: the plain-named `LICENSE` is the module's licence (FR-008).
  - `LICENSE-APACHE` beside `LICENSE-MIT`: no plain-named file, so none. The files don't say whether the licences combine with `OR` or `AND`.
  - `LICENSE` beside `LICENSE.md`: two plain-named files, so none.
- **Go, recognised names:** a plain-named licence file is one whose name, without one extension and ignoring case, is `LICENSE`, `LICENCE` or `COPYING`, in the module's own directory. `NOTICE` and suffixed names (`LICENSE-*`) are not licence files here, as in spec 1977's repository-root rule.
- **Go, vendored modules** (under `vendor/`) are dependencies, not the repository's own modules, and are not affected.
- **vcpkg, missing port:** an overlay path that does not exist, or a port directory without a `vcpkg.json`, changes nothing for that dependency.
- **vcpkg, paths outside the root:** an overlay path outside the scan root is not read.
- **vcpkg, one directory or many:** an overlay entry pointing at a single port directory is read as that port; one pointing at a directory of ports, as each.
- **vcpkg, `port-version` 0 or absent:** nothing is recorded (FR-012a).
- **vcpkg, `overlay-triplets`:** ignored.

## Requirements *(mandatory)*

### Functional Requirements

**A licence named once (#2044)**
- **FR-001**: Two licence expressions for one component MUST be recorded once when they are equal in meaning: the same operators over the same operands, ignoring brackets and the order of operands joined by one operator. This applies in every ecosystem.
- **FR-002**: When two sources agree (FR-001), the spelling kept MUST be the package's own data (the lockfile or manifest) as written.
- **FR-003**: When the package's own data and an enrichment source (deps.dev or ClearlyDefined) give licences that differ in meaning, the package's own licence MUST be the declared licence when it parses as an SPDX expression. When it does not, and the enrichment's does, the enrichment's expression MUST be declared instead. When neither parses, the package's own text is kept. The other value MUST NOT be merged into the declared licence. This applies in every ecosystem. ClearlyDefined writes concluded licences only (A8, a native field), never the declared licence, so it already meets this rule; FR-001 applies to its concluded list.
- **FR-003a**: The value not declared (FR-003) MUST be recorded on the component, naming its source (the package's own data, or the enrichment source) and the value. This is a component-level record in all three formats, absent when the sources agree or only one gives a licence. It MUST have a row in the format mapping, with extractors for all three formats. *Native-field audit (Principle V):* no format has a field for another source's differing licence. CycloneDX `licenses[].acknowledgement` is only `declared` or `concluded`, and `evidence.licenses` means licences found in the component itself. SPDX 2.3 `licenseDeclared`, `licenseConcluded` and `licenseInfoFromFiles`, and SPDX 3 `hasDeclaredLicense` and `hasConcludedLicense`, each mean something else (research R3).
- **FR-003b**: A declared licence taken from a lookup MUST carry its provenance (Principle XII): C294 `waybill:license-source` = `deps-dev`. This applies to a fill (the package states none) and to a replacement (FR-003). When the package's own licence is declared, C294 is unchanged.
- **FR-004**: A component's declared licence that is one expression MUST be emitted as a single expression: CycloneDX `expression`, and that expression in SPDX. It MUST NOT be split into several `license.name` entries, or joined with `AND` to a copy of itself.
- **FR-005**: The same input MUST give the same licence fields online and offline, except where the package's own data has no licence and only the lookup supplies one, or where the package's own licence does not parse and the lookup's does (FR-003).

**Composer lock licences (#2043)**
- **FR-006**: A `composer.lock` package's `license` MUST be its declared licence. A string is taken as is; an array is a disjunction of its elements (the rule the project's own `composer.json` already follows, #954, #1431), and a one-element array is that element.
- **FR-007**: A value that is not an SPDX identifier MUST be handled as the project's own `composer.json` licence is today.

**Go module licence files (#2056)**
- **FR-008**: A Go module of the scanned repository (main or nested, each with its own `go.mod`) whose directory holds exactly one plain-named licence file (see Edge Cases) MUST have that file classified as installed trees classify one. The order is: an SPDX header; a Debian copyright file; the exact text of a known licence; otherwise a `LicenseRef-<hash>` carrying the file's text.
- **FR-009**: A licence identified by its exact text MUST be the module's declared licence, by its SPDX identifier, as spec 1977 records a repository's root licence.
- **FR-010**: A module with no plain-named licence file of its own, or with several, MUST carry no licence from this rule. Suffixed licence files beside it don't change the result. An existing SPDX-header result MUST NOT change.

**vcpkg overlay ports (#2046)**
- **FR-011**: The reader MUST read `overlay-ports` from a manifest's inline `vcpkg-configuration`, and from a `vcpkg-configuration.json` beside it. Paths resolve from the manifest's directory, and only within the scan root.
- **FR-012**: A root dependency an overlay port provides MUST take its version from the port's manifest (`version`, `version-semver`, `version-date` or `version-string`), as the upstream version alone. Its licence is the port's `license`, declared.
- **FR-012a**: A non-zero `port-version` MUST NOT be part of the version, package URL or CPE. It MUST be recorded on the component in all three formats, with a row in the format mapping and extractors for each format. With `port-version` 0 or absent, nothing is recorded. *Native-field audit (Principle V):* CycloneDX and SPDX carry one version string and no field for a packaging revision, and the purl's version is the upstream version by clarify Q3 (research R7).
- **FR-013**: An overlay port's own dependencies MUST be dependencies of the port, with `host: true` ones at build scope, and MUST NOT be listed as the project's direct dependencies.
- **FR-014**: An overlay port's manifest MUST NOT be read as a project manifest. An overlay directory named `ports` MUST be read like any other.

**Records and constraints**
- **FR-015**: Every licence this spec adds MUST appear in all three formats, and each format's document MUST validate (CycloneDX schema, `spdx3-validate`).
- **FR-016**: Committed documents and corpus goldens MUST change only as predicted, verified by a masked diff with controls. The prediction is made from inputs (lockfiles, licence files and manifests in the corpus caches and fixtures), not only from outputs. The nightly quality corpus's bands MUST be predicted, and any that move re-authored with the measurement in the same change.
- **FR-017**: The scan MUST still write nothing into the tree it scans, and the change MUST add no new dependency.
- **FR-018**: No test of the deps.dev licence path MUST depend on a cache another test writes (#2019). Each test MUST use its own cache, or none.

### Key Entities

- **Licence expression**: a parsed SPDX expression: operands (licence identifiers, `LicenseRef`s, each with an optional exception) joined by `AND`/`OR`. It has a written spelling and a meaning; two spellings can share a meaning.
- **Licence disagreement record**: on a component, the licence value not declared when the package's own data and an enrichment source differ in meaning (FR-003a), naming its source.
- **Licence source**: where a component's licence comes from. Either the package's own data (lockfile, manifest, the module's licence file) or an enrichment lookup (deps.dev). The two are compared by meaning.
- **Licence file classification**: the outcome of reading one licence file. It is an SPDX header, a Debian copyright file, a known licence's exact text, or text that becomes a `LicenseRef` carrying it.
- **Overlay port**: a vcpkg port directory the project names in `overlay-ports`. Its manifest gives the provided dependency's name, upstream version, `port-version` and licence, and the port's own dependencies.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the four issue fixtures, in all three formats:
  - `dompurify` carries exactly one licence expression, `(MPL-2.0 OR Apache-2.0)`, online and offline, never joined with `AND`;
  - the two composer packages carry `MIT` and `MIT OR Apache-2.0`;
  - both Go modules carry a licence from their own files;
  - the overlay-port dependency is at `1.2.3` with `MIT`, and `vcpkg-cmake` is not a direct dependency of the project.
- **SC-002**: On the real trees measured at plan, every component counted as affected before is fixed after:
  - components with a licence doubled by a lookup, in any ecosystem → 0;
  - locked composer packages whose lock entry has a licence → all carry it;
  - the repositories' own Go modules with one plain-named licence file → all carry a licence;
  - overlay-port dependencies → all versioned, and licensed where the port states one.
- **SC-003**: Run over every pair of distinct licence expressions on one component in the committed corpus goldens, the comparison of FR-001 merges no two expressions that differ in meaning.
- **SC-004**: Every committed document and corpus golden is byte-identical unless predicted otherwise, checked with a masked diff and controls. All 18 quality-corpus targets are inside their bands on the branch.
- **SC-005**: The changed licence output and the disagreement record validate in all three formats.

## Assumptions

Defaults chosen where the input asked; `/speckit-clarify` may revisit any of them.

- **Equality** (FR-001) is structural after parsing: operands compared as written, case-insensitive keywords, brackets and the order of a single operator's operands ignored. No licence-list lookups, such as deprecated identifiers or aliases, make two different identifiers equal.
- **Spelling kept when sources agree** (FR-002): the package's own data, as written, not a canonical form. That keeps the offline document's spelling and changes no committed document for this reason alone.
- **Composer:** the lock entry's licence is declared. The rule for arrays and non-SPDX values is the one #954 and #1431 set for `composer.json`.
- **Go:**
  - Licence file names follow spec 1977's root rule (`LICENSE*`, `LICENCE*`, `COPYING*`), narrowed to plain names (FR-008); `NOTICE` is not one. (Corrected at clarify: this said the licence-file cataloger's list, which includes `NOTICE*` and `copyright` and contradicted the edge case.)
  - A nested module with no licence file takes none from a parent directory. One case of inheritance was seen (grafana `apps/live`), and that rule is out of scope here.
- **vcpkg:**
  - The version field order is `version`, `version-semver`, `version-date`, `version-string`; a manifest gives one.
  - A port's host dependencies are build-scope edges from the port.
  - A root dependency still without a version does not change graph completeness: completeness is about edges, which are complete.
- **Lookups:** online behaviour uses the existing deps.dev client; no new lookup is added.

## Out of Scope

- How one licence is represented in each format (#1700, #1788). That is the next licence batch.
- Components' description field (#2057).
- The SPDX licence list version (#1929).
- BSI distribution licences (#1923).
- Installed-tree licence directories that match no package (#1938).
- A nested Go module inheriting a parent directory's licence file.
- Identifying licence text other than by exact match.
