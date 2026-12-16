# Feature Specification: Fingerprint identities and versions in the output (#1999, slice 3 of 3)

**Feature Branch**: `1966-fingerprint-identity-output`
**Created**: 2026-12-16
**Status**: Draft
**Input**: #1999, slice 3. Write what the symbol-set engine concludes: a native CycloneDX identity per symbol identification, `waybill:version-range` from the identity corpus's `versions`, and `waybill:identity-candidates` where evidence names several libraries as alternatives. Spec 1963 (#1832) decided the model and the output shapes (`specs/1963-fingerprint-record-model/design.md` sections 5 and 6); slice 1 put the data in the identity corpus; slice 2 (spec 1965, #2003, merge `0184a216`) made waybill read `symbols/` and match it with one engine. This slice closes #1999.

## Clarifications

### Session 2026-12-16

- Q: Build `waybill:identity-candidates` now, or measure first? → A: Measure first (census, SDK, corpus goldens). If no real file is ambiguous, keep the shape in the design and do not build the row; a measured case becomes the fixture and brings the row in.
- Q: C283 in CycloneDX once the method's value carries the counts? → A: Remove the property from CycloneDX and keep it in SPDX, as spec 1962 did for C333; the CHANGELOG records the wire change.
- Q: A build older than OpenSSL's first series? → A: Leave the first series open below (`vers:generic/<3.0.0`), true for every build the data cannot tell apart, 1.0.2 and 1.1.0 included.

## Context

**What a symbol identification says today** (spec 1965). A library found by the symbols a file defines becomes a component `pkg:generic/<slug>` with `waybill:evidence-kind` = `symbol-fingerprint` and `waybill:fingerprint-symbols-matched` (C283) = `<matched>/<total>`, the best set's counts. CycloneDX's `evidence.identity[0]` says `binary-analysis` at 0.85, the confidence every package-database entry gets, with no `concludedValue` and no method `value`. So a reader learns that a binary was analysed, not what the analysis concluded or on what evidence.
- **Joined into a record** (spec 1685): the installed-library record keeps its package URL and gains C283 and a `binary-analysis` method beside `manifest-analysis`. The library the symbols named appears nowhere in the document.
- **A shared record name** (spec 1965): a record whose name two libraries list (`libssl`: OpenSSL and LibreSSL) joins neither, because the joined component would no longer say which fork it is.

**Measured** (spec 1963, slice 1, spec 1965's census; re-derived at plan time):
- **Versions in the corpus** (pin `9aa3669`): only OpenSSL's `libcrypto` has `versions`, ten release series from 1.1 to 4.1. Each lists the symbols it added and removed against the previous one, and names its last release and that release's symbol ledger. The corpus states the rule: a series is consistent with a file when the file defines no symbol the series lacks (among symbols any series knows) and at least one symbol the series added. Spec 1965 reads and checks this data, and uses none of it.
- **The rule works on releases:** it placed all 18 OpenSSL builds of known version (1.1.1n to 4.1.1; ELF, Mach-O, PE) in their own series. Ranges built from the ledgers' "introduced in" labels failed one (3.1.8 placed at `>=3.2.0`), because OpenSSL relabels symbols between branches (design section 5).
- **Older builds:** OpenSSL 1.0.2 and 1.1.0 builds fall in series 1.1 by the rule, since no ledger is older than 1.1 (corpus #9).
- **zlib:** its symbols name no series (several releases define the same symbols), so it has no `versions`.
- **Where a range would be written:** design section 5 writes a range only when no banner gives the version. Every OpenSSL library build the census read carries its banner. In spec 1965's census at `807fe27`, one OpenSSL identification by the `libcrypto` set has no version: the static control program `waybill-fixture-static-sha256`, which links only SHA-256 and defines 356 of the set's 534 symbols. The other versionless fork identifications are `libssl` files and BoringSSL, which `versions` does not cover.
- **Alternatives:** with every library's sets disjoint (spec 1965 refuses an overlap), a file reaching several libraries' sets contains each, and each is its own component. Alternatives arise only when one piece of evidence fits several libraries; spec 1963's census found none (design section 2).
- **Output shapes:** design section 6 gives the narrowed and the ambiguous shapes in CycloneDX 1.6 and 1.7, SPDX 2.3 and SPDX 3.0.1, each validated with negative controls (`specs/1963-fingerprint-record-model/measurements/shapes/`).

## Decisions already made

From spec 1963's design (section 6) and its clarification session (Mike):
- **Narrowed identity** (one library concluded): CycloneDX `evidence.identity[]` concludes the library's package URL (`concludedValue`) at confidence 0.8, through a `binary-analysis` method at 0.8 whose `value` states the observed evidence, for example "defines 534 of the 534 symbols of OpenSSL's libcrypto set" (#1442: a method states what was observed). SPDX carries the identity as it does today: name, package URL, evidence kind.
- **Confidence by evidence kind:** 0.8 for own-symbol evidence at the set's `min_share`, deliberate and ordinal, as milestone 1366's 0.8; 0.85 for a banner, as today. Several candidates each keep their own evidence's confidence.
- **Version range:** with no version from a banner or a record and a decisive `versions`, the component carries no version and a `waybill:version-range` row, `{"range": "vers:generic/…", "evidence": …}`, in every format (the design's `>=3.6.0|<3.7.0` was an illustration; the bounds are research R4's). The `vers` syntax is the range form.
- **Ambiguous identity** (alternatives): the file component keeps its file-level identity; CycloneDX gets one `evidence.identity[]` entry per candidate; SPDX 2.3 and 3.0.1 get `waybill:identity-candidates` `[{"purl", "confidence", "evidence"}]`. No format has a field for a possible identity in SPDX (design section 6, Principle V audit).
- **Rows:** C334 `waybill:identity-candidates` (SPDX only; CycloneDX native) and C335 `waybill:version-range` (every format; no format has a field for it). CycloneDX 1.7's `versionRange` is for an external component's accepted range and is not used.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A reader can see what the symbols concluded, and why (Priority: P1)

A security engineer reads a CycloneDX document for a container image and finds `pkg:generic/openssl` on a binary. Today the document says only that a binary was analysed, at the same confidence as a package database entry. After this change, the component's identity evidence names the library concluded, at a confidence that marks it as symbol evidence, and states what was observed: how many of which set's symbols the file defines.

**Why this priority**: an identification the reader cannot check is an assertion. The method's evidence is what lets a reader weigh it, and the lower confidence is what distinguishes it from a package record.

**Independent Test**: scan synthetic binaries that define each kind of library's set (one library, two libraries in one file, a library joined into an installed-library record, a library whose banner is also present). Each symbol identification carries, in CycloneDX, the concluded package URL, confidence 0.8, and the observed counts.

**Acceptance Scenarios**:

1. **Given** a file defining all of OpenSSL's `libcrypto` set and no banner, **When** it is scanned, **Then** the `pkg:generic/openssl` component's CycloneDX identity concludes `pkg:generic/openssl` at 0.8, through a `binary-analysis` method whose value names the set and its counts.
2. **Given** a file whose banner names `curl 8.x` and which defines curl's set, **When** it is scanned, **Then** the one versioned component keeps its one `binary-analysis` method at the banner's 0.85, and that method's value states the symbol counts (amended at plan, research R5: one method per technique, spec 1646).
3. **Given** a library joined into an installed-library record (`sqlite3.pc` listing a file that defines sqlite's set), **When** it is scanned, **Then** the record's component also states, in CycloneDX, that the symbols concluded `pkg:generic/sqlite`.
4. **Given** a file defining two libraries' sets, **When** it is scanned, **Then** each of the two components carries its own conclusion and counts.

---

### User Story 2 - An OpenSSL found only by its symbols gets a version range (Priority: P1)

A vulnerability analyst sees `pkg:generic/openssl` with no version on a statically linked program. Without a version, no advisory can be matched to it. After this change, when the program's symbols place it in one or more OpenSSL release series, the component carries a version range, with the evidence for it, so the analyst can match advisories by range.

**Why this priority**: a library with no version is the case version-matching tools cannot act on, and the corpus already holds the data to narrow it.

**Independent Test**: synthetic binaries built from each measured OpenSSL release's symbols, with no banner, each get a range containing their true version; the same binaries with a banner get the banner's version and no range.

**Acceptance Scenarios**:

1. **Given** a file defining an OpenSSL 3.6 build's `libcrypto` symbols and no banner, **When** it is scanned, **Then** the component has no version and `waybill:version-range` = `vers:generic/>=3.6.0|<4.0.0` with its evidence, in every format (bounds per research R4: the next series in the data is 4.0).
2. **Given** the same file with an `OpenSSL 3.6.5` banner, **When** it is scanned, **Then** the component is `pkg:generic/openssl@3.6.5` and has no range.
3. **Given** a static program defining only part of `libcrypto` (as the census's `waybill-fixture-static-sha256`), **When** it is scanned, **Then** its range covers every series the rule finds consistent with it, and contains its true version.
4. **Given** a file whose symbols no series is consistent with, **When** it is scanned, **Then** no range is written, and the scan's census line counts it.

---

### User Story 3 - Alternatives are written as alternatives (Priority: P3)

When one piece of evidence fits several libraries, a reader should see the candidates and that none was concluded, rather than one library asserted.

**Why this priority**: the model makes this case rare (no measured file needs it), so it matters less than stories 1 and 2. It is built only if the plan's measurement finds a real ambiguous file (Clarifications); otherwise the shape stays in the design and this story is deferred until a case exists.

**Independent Test**: the measurement first: every census, SDK and corpus-golden file where one piece of evidence fits several libraries. If one exists, a fixture built from it: the file component keeps its file identity and lists the candidates.

**Acceptance Scenarios**:

1. **Given** a file whose only evidence fits two libraries equally, **When** it is scanned, **Then** the file component keeps its file-level identity, CycloneDX carries one identity entry per candidate, and SPDX carries `waybill:identity-candidates` listing both.

---

### Edge Cases

- **A banner and a set name different libraries on one file:** today each becomes its own component. The measurement says how often it happens; it is not an alternative (two pieces of evidence, two libraries).
- **A library with sets but no `versions`** (every library but OpenSSL, and OpenSSL's `libssl`): no range is ever written.
- **A joined record with a version:** the record's version stands; no range.
- **A local source overriding OpenSSL's symbols file** without `versions`: no range for its identifications (the data in use has none).
- **A build newer than the last series** (a future 4.2) is consistent with 4.1 by the rule, so the last series is open above (`>=4.1.0`).
- **Several consistent series that are not contiguous:** the range covers the lowest to the highest consistent series and is reported as such; the census line counts it.
- **A build older than the first series:** OpenSSL 1.0.2 and 1.1.0 builds fall in series 1.1, so a range bounded below at 1.1.0 would be false for them. The first series is open below: a file whose lowest consistent series is the first gets a range with no lower bound (`vers:generic/<3.0.0` when 1.1 is its only consistent series).
- **A file that is both narrowed by symbols and in a shared-name record** (`libssl`): the record joins neither, as in spec 1965, and the separate fork component carries the conclusion.

## Requirements *(mandatory)*

### Functional Requirements

**Identity**
- **FR-001**: Every component a symbol identification produced or joined MUST carry, in CycloneDX, an identity entry concluding the component's package URL, whose `binary-analysis` method's value states the observed evidence: the library's package URL (`pkg:generic/<slug>`), the set's library file, and how many of the set's symbols the file defines. Where symbols are the component's only binary evidence, the method and the entry are at 0.8 (amended at plan, research R5).
- **FR-002**: Confidence MUST be fixed by evidence kind: 0.8 for own-symbol evidence, 0.85 for a banner, and unchanged for every other kind. A component identified by several kinds keeps one method per technique, at the confidence of its strongest evidence: a banner and symbols share `binary-analysis`, at the banner's 0.85 (FR-003).
- **FR-003**: A component that a banner or an installed-library record also identifies MUST keep that evidence unchanged. With a record, the `binary-analysis` method (0.8) sits beside `manifest-analysis`; with a banner, the one `binary-analysis` method keeps the banner's 0.85 and gains the symbols' value (one method per technique, spec 1646).
- **FR-004**: SPDX 2.3 and 3.0.1 MUST carry a symbol identification as today (name, package URL, evidence kind, C283), with no new field, except as FR-009 and FR-011 say; their evidence annotation (D1) carries the same confidence as CycloneDX (0.8 for symbols only).
- **FR-005**: CycloneDX MUST NOT carry `waybill:fingerprint-symbols-matched` (C283) as a property: the identity method's value carries the counts natively (Principle V, as spec 1962's C333). C283's catalog row names the native field, its CycloneDX extractor reads the counts from it, and the CHANGELOG records the wire change.

**Versions**
- **FR-006**: For a component identified by a set whose library has `versions` for that set's file, and with no version from any other evidence, waybill MUST compute the series consistent with the file by the corpus's rule and write `waybill:version-range` (C335) covering exactly those series, from the lowest to the highest, in `vers:generic` syntax; the component carries no version. Bounds (research R4): the lowest consistent series' `X.Y.0` from below, and the next series in the data from above. The first series is open below (Clarifications), and by the same principle the last is open above. A range with neither bound is not written.
- **FR-007**: A version from a banner or an installed-library record MUST take precedence: no range is written on a component that has a version.
- **FR-008**: The range's evidence MUST state what placed the file, for example which series' added symbols it defines and that it defines none a series lacks.
- **FR-009**: `waybill:version-range` MUST appear in CycloneDX (property), SPDX 2.3 and SPDX 3.0.1 (annotation), with the same value in each.
- **FR-010**: When no series is consistent with the file, waybill MUST write no range.

**Alternatives**
- **FR-011**: The plan MUST measure every census, SDK and corpus-golden file where one piece of evidence fits several libraries. Only if one exists: the file component keeps its file-level identity, CycloneDX carries one identity entry per candidate (each with its evidence's confidence and value), and SPDX carries `waybill:identity-candidates` (C334), `[{"purl", "confidence", "evidence"}]`, with that file as the fixture. Otherwise C334 is not built and the design keeps the shape (Clarifications).

**Records and checks**
- **FR-012**: The binary tier's existing INFO line (`binary tier symbol sets`) MUST gain the ranges written and the ranges declined (no consistent series, or a range that would state nothing). Its `matched` already counts the identities stated.
- **FR-013**: Catalog row C335 (and C334 if FR-011 builds it) MUST be added to the format mapping with its Principle V clause and parity extractors in all three formats; C283's row MUST name CycloneDX's native field. The CHANGELOG MUST record the wire changes: the confidence of symbol identifications (0.85 to 0.8), the CycloneDX identity's new conclusion and value, and C283 leaving CycloneDX's properties.
- **FR-014**: Documents with the new shapes MUST validate against the CycloneDX 1.6 and 1.7 schemas and `spdx3-validate` 0.0.5.
- **FR-015**: The shared-name rule of spec 1965 MUST stay: a record whose name two libraries list joins neither.
- **FR-016**: No new Cargo dependency.

### Key Entities

- **Identity conclusion**: what a piece of evidence concludes a component is (a package URL), with a confidence fixed by the kind of evidence and a statement of what was observed.
- **Release series**: a named OpenSSL series (for example 3.6) with the symbols it added and removed against the previous series; data in the identity corpus, consumed here for the first time.
- **Version range**: the series consistent with a file, written as a `vers:generic` range with the evidence that placed it.
- **Candidates**: the libraries one piece of evidence fits when it fits several, written without a conclusion.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the census roots (fixture repository `census-1963`), the TheRock SDK and the test fixtures, 100% of symbol identifications carry, in CycloneDX, their concluded library and observed counts; 0 carry the old evidence-free `binary-analysis` entry alone.
- **SC-002**: For every observed OpenSSL file of known version that reaches the `libcrypto` set (research R3: 18 at `9aa3669`, including 1.1.0l and the two static controls; the 1.0.2 libraries reach 46 of 534 and are not identified), with any banner removed, the range written contains the true version (1.1.0l through the open lower bound), or no range is written; never a range that excludes it.
- **SC-003**: No component that carries a version also carries a range.
- **SC-004**: Committed documents change only as predicted before regenerating (no committed document holds a symbol identification, so the prediction is that none changes), verified by a masked diff with controls.
- **SC-005**: Every document written with the new shapes validates against CycloneDX 1.6 and 1.7 and `spdx3-validate` 0.0.5; one deliberately broken document per validator is rejected.
- **SC-006**: The range (and the candidates, if built) is the same value in every format it appears in (parity extractors), and C283's counts read from CycloneDX's native field equal SPDX's annotation.

## Assumptions

- **The shared-name guard stays** (FR-015). A joined `pkg:generic/libssl@3.5.10` could carry `concludedValue: pkg:generic/openssl` in CycloneDX, but SPDX has no such field; the separate `pkg:generic/openssl` component states the fork in every format and is what consumers match on.
- **The range is worth shipping.** It fires on at least one measured file (the census's static control), and the corpus can add `versions` for more libraries later.
- **CPEs on joined records** (a record keeps its own name, so `pkg:generic/sqlite3@3.54.1` gets no sqlite CPE, as on main) are out of scope and filed separately, unless the identity conclusion makes the fix trivial.
- **The method's value is English text with counts**, deterministic for a given file and data.
- **CycloneDX 1.7** gets the same shapes as 1.6.

## Out of Scope

- discriminators and family entries (design section 2; no measured case);
- `versions` for libraries other than OpenSSL (zlib is not decisive);
- removing the flags and commands spec 1965 deprecated (the release after next);
- AWS-LC;
- the corpus repository's own housekeeping.

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in any new fixture.
- TheRock only through the fixture repository's workflows, never cloned or scanned locally.
- Catalog rows with extractors in all three formats; Principle V decides where each value lives.
- Documents change only as predicted, verified by a masked diff with controls.
- Goldens regenerated locally per suite; corpus goldens only through `public-corpus.yml` `regen_goldens`, then a final read-only run with the PR, which uses "Closes #1999".
- Iteration: build-time subset per step, the gate as the only full suite. Mutations only on the decision points, after the PR opens: the confidence by evidence kind, both halves of the series rule, the first series' lower bound, a version taking precedence over a range, the method value's counts, and C283's placement.
