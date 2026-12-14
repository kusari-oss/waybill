# Feature Specification: A serialised document per cataloger (#1485)

**Feature Branch**: `1957-cataloger-document-dump`
**Created**: 2026-12-14
**Status**: Draft
**Input**: #1485, the format, the dump option and reader-level goldens. #1836 (importing a document) is the next spec and uses this format. Builds on:
- #1483: the `Cataloger` trait and `CatalogOutput`;
- spec 1954: closed values are typed;
- spec 1955: the `waybill:` annotation key list;
- spec 1703: cataloger statuses and C255.

## Context

**A scan's only observable outputs are its final SBOMs,** produced after resolution, de-duplication, reconciliation and emission. Two costs follow:
- **A golden cannot say where a change came from.** Every golden is an end-to-end document in three formats, so a change to a reader and a change to a resolver or emitter look the same in a diff.
- **Triage needs a debugger.** Answering "which cataloger produced this, and what did it say before resolution?" means reading code or writing a one-off probe.

A document per cataloger, written before resolution, fixes both. The same format is what an external cataloger will later write (#1836, #453).

**Measured at `8ff5c2a6`** (re-derived at plan time):
1. **`CatalogOutput`** (`scan_fs/catalog/mod.rs`) holds:
   - entries;
   - resolved components and relationships (no built-in produces them yet);
   - path claims and OS path claims;
   - facts: document facts have a JSON form through their catalog rows, internal facts have none;
   - known gaps.

   It is crate-private, with no serialisation.
2. **An entry (`PackageDbEntry`) has 31 fields,** several used by a single ecosystem (`npm_role`, `co_owned_by`, `shade_relocation`, `detected_go`, `depends_ecosystem`).
3. **Readers record absolute host paths** (for example `path+file:///abs/dir`). They become relative only when entries become components.
4. **Path claims hold absolute paths and inode numbers.** Inode numbers mean nothing off the host.
5. **`waybill catalogers list` lists 46 catalogers.**

## Decisions already made (2026-12-14 design chat)

- **#1485 first, then #1836.** This spec covers the format, the dump option and reader-level goldens. Import, validation, provenance and the plugin key namespaces (decisions A–C) come with #1836.
- **The document is a versioned wire format,** converted from a cataloger's output at the boundary. It is not a serialisation of the internal structures, which stay free to change.
- **Internal facts are left out.** They are process state, as internal annotation keys are at the deserialisation boundary (spec 1955).
- **Only the scan's own cataloger runs are dumped.** Runs on archive members are not.

## Clarifications

### Session 2026-12-14

- Q: How does an entry carry the internal annotation keys readers put on it (spec 1955's internal list)? → A: In a separate, labelled section of the entry, marked as process state, kept out of the annotation map. The dump stays faithful for triage; the annotation map keeps spec 1955's rules; whether an import may use that section is #1836's decision.
- Q: Which catalogers get a document? → A: Every cataloger in the scan's lists, each with its status (ran, degraded, lost, deselected, kept out), so the directory is a complete record and a missing file can only mean a defect.
- Q: At what point is a cataloger's output captured? → A: As the cataloger returned it, before any cross-reader pass (specs 1704, 1717–1721). A pass's effect shows in the SBOM goldens, not in a reader's.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See what each cataloger said, before resolution (Priority: P1)

A developer or operator triaging a scan wants to know which cataloger produced a component, and what it asserted before resolution: the raw dependency names, the path claims, the facts it reported.

**Why this priority:** this is the triage cost #1485 names, and every other story builds on the documents it produces.

**Independent test:** scan a tree with the dump option and read the documents, one per cataloger.

**Acceptance scenarios:**
1. **Given** a tree with a cargo lockfile, a pip `requirements.txt` and a dpkg database, **when** it is scanned with the dump option, **then** the named directory holds one document per cataloger. Each names its cataloger and its status, and the cargo, pip and dpkg documents hold their entries with raw dependency names.
2. **Given** a cataloger that was deselected, lost or kept out by a flag, **then** its document records that status (with C255's reason where there is one) and holds no entries.
3. **Given** any document, **then** every path in it is relative to the scan root with forward slashes, and it contains no absolute host path and no inode number.
4. **Given** the same scan without the dump option, **then** the emitted SBOMs are byte-identical to today's. With the option, the SBOMs are the same as without it.

---

### User Story 2 - A reader change shows in that reader's golden only (Priority: P1)

A maintainer changes one reader and wants the review to show what that reader now says, separately from resolution and emission.

**Why this priority:** this is the localisation cost #1485 names, and the reason for reader-level goldens.

**Independent test:** reader goldens for a first set of readers; changing a reader's output changes its golden and no other reader's.

**Acceptance scenarios:**
1. **Given** reader goldens for a lockfile reader, a manifest reader, an installed-database reader and the binary tier, **when** the suite runs, **then** each golden equals a fresh dump of its fixture.
2. **Given** a change to one reader's output, **then** that reader's golden fails, and the other readers' goldens pass.
3. **Given** two scans of the same tree, **then** their dumps are byte-identical.

---

### User Story 3 - A format external tools can target (Priority: P2)

A future external cataloger (#1836, #453) needs a defined, versioned format to write.

**Why this priority:** it is the reason for a wire format rather than an internal dump. Import itself is #1836.

**Independent test:** a committed schema; every document the dump writes validates against it.

**Acceptance scenarios:**
1. **Given** the committed schema, **then** every document dumped by the reader goldens and by a scan of a mixed tree validates.
2. **Given** a document, **then** it states its schema version and the version of waybill that wrote it.

### Edge Cases

- **A cataloger that ran and found nothing** writes a document with its status and no entries, so "ran, found nothing" and "did not run" stay distinguishable.
- **Internal annotation keys:** readers put some in their entries (spec 1955's internal list). They are carried apart from the entry's annotations, in a section labelled as process state, so the annotation map keeps spec 1955's rules and a dumped document stays faithful for triage (clarified).
- **A path outside the scan root,** such as a package cache: written by the rule the SBOMs already use for such paths, decided at plan by measuring.
- **The output directory already holds files:** a document of the same name is replaced; other files are left alone. A path that exists and is not a directory is refused before the scan runs.
- **An image scan:** paths are relative to the image's root filesystem.
- **A failure writing a document:** the scan fails with a message naming the file. No partial document is left behind.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The document MUST record:
  - its schema version and the waybill version that wrote it;
  - the cataloger's identifier and its status as the scan recorded it (ran, degraded, lost, deselected or kept out), with C255's reason and input where there is one;
  - the cataloger's entries, components and relationships;
  - its path claims, with OS claims and other claims kept apart;
  - its document facts, as their catalog rows;
  - its known gaps, among its C255 records (each with its known-gap reason and file).

  The output is captured as the cataloger returned it, before any cross-reader pass edits it (clarified).
- **FR-002**: Every path MUST be relative to the scan root, written with forward slashes. No document may contain an absolute host path or an inode number. Closed values MUST be written with spec 1954's texts. Annotation keys MUST follow spec 1955's rules.
- **FR-003**: Internal facts MUST NOT appear. Internal annotation keys MUST NOT appear in an entry's annotation map; an entry carries them in a separate section labelled as process state (clarified).
- **FR-004**: The format MUST be defined independently of the internal structures, so they can change without changing it. How single-ecosystem fields are carried is decided at plan.
- **FR-005**: A schema for the document MUST be committed. A test MUST validate every document the reader goldens and a mixed-tree scan produce.
- **FR-006**: `sbom scan` MUST gain an option, marked unstable in its help, that writes one document per cataloger in the scan's lists into a directory the operator names: every cataloger, whether it ran, degraded, was lost, was deselected or was kept out by a flag (clarified). A path that is not a directory is refused before the scan runs.
- **FR-007**: Documents MUST be deterministic: stable ordering, no timestamps, no host-specific values. Two scans of the same tree MUST give byte-identical documents.
- **FR-008**: Reader goldens MUST exist for at least one lockfile reader, one manifest reader, one installed-database reader and the binary tier.
- **FR-009**: Without the option the SBOMs MUST be byte-identical to today's; with it, the same as without it.
- **FR-010**: Zero new Cargo dependencies. Test trees use synthetic `waybill-fixture-*` names.

### Key Entities

- **Cataloger document:** one cataloger's output from one scan, in the wire format. It holds a header (schema version, waybill version, cataloger, status) and the cataloger's entries, components, relationships, path claims, document facts and known gaps.
- **Entry:** one thing a cataloger found, before resolution: its identity, version, the dependency names it declared, its evidence, and its annotations. Internal markers are held apart.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A scan with the option writes one document per cataloger in the scan's lists, and every document validates against the committed schema.
- **SC-002**: No document from the reader goldens or the mixed-tree scan contains an absolute path, an inode number, a timestamp or an internal annotation key in an annotation map. A test checks each one.
- **SC-003**: Two scans of the same tree give byte-identical dumps.
- **SC-004**: Every committed SBOM and corpus golden is byte-identical; the dump option leaves the SBOMs unchanged.
- **SC-005**: Changing one reader's output fails that reader's golden only, checked by mutation.

## Assumptions

- **Whether #1836's import accepts the process-state section** of an entry is decided there.
- **The dump option's name** and its help wording are chosen at plan, under the `sbom scan` option conventions.
- **No stability promise.** The format may change until #453's first external consumer. The schema version records each change.
- **The reader goldens' readers** are chosen at plan.

## Out of Scope

- Importing a document (#1836), validation of untrusted documents, provenance in emitted SBOMs, and the plugin key namespaces (decisions A–C).
- Dumping archive member runs.
- Internal facts.
- Any change to emitted SBOMs.
