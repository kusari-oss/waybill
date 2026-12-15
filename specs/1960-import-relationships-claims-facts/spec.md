# Feature Specification: Imports and plugins supply relationships, path claims and document facts (#1990)

**Feature Branch**: `1960-import-relationships-claims-facts`
**Created**: 2026-12-14
**Status**: Draft
**Input**: #1990. Follows #1836 (spec 1958, `--import-catalogers`) and #453's first slice (spec 1959, `--plugin`), which accept entries only. Designed against CBOM (#1810), which comes next and adds native cryptographic-asset components.

## Context

**An imported document or a plugin can say what it found, but not how those things relate, which files it owns, or anything about the scan as a whole.** Spec 1958 refuses a document with non-empty relationships, path claims or document facts, deferred rather than ruled out, because each needed its own design. Built-in catalogers can return all three.

**CBOM (#1810) is the first user that needs them.** A Cryptographic Bill of Materials inventories the cryptography software uses or ships. #1810 plans it as plugins, now that plugins exist. A CBOM plugin needs to:
- say "this library provides this algorithm": CycloneDX's `provides` relationship, which waybill cannot express;
- claim the certificate and key files it reported, so they are not listed again as loose files (measured at implement: waybill lists no certificate or key file itself, so the plugin's entry is a certificate's only listing; a claim matters for the binaries and archives waybill's readers of claims report);
- state document-level facts, such as how complete its crypto inventory is.

This spec makes the document able to carry all of that. It stays general: native CycloneDX cryptographic-asset components are #1810's.

**Measured at `b6bd935c`** (re-derived at plan time):
1. **Nothing consumes a cataloger's relationships yet.** The scan does not consume resolved components, relationships or facts a cataloger returns. A debug assertion (spec 1689) checks they are empty. Relationships need that consumption first.
2. **No `provides` type.** Relationship types are five dependency types (depends-on, dev, build, test, optional). Nothing models `provides`.
3. **Claiming imports must move earlier.** Imported catalogers run after every built-in cataloger, the last of which (the binary tier) reads claims. The existing ordering check rejects a claims reader that has a claiming cataloger listed after it (spec 1696). An import that claims must therefore run before every claims reader.
4. **Facts have no plugin path.** Document facts are static declarations with catalog rows under `waybill:` keys. A plugin's own document-scope keys (`<cataloger>:<key>`) have no way into the emitted document.
5. **Algorithms have no package URL.** An entry requires a package URL, and a crypto asset such as an algorithm has none. That is #1810's to settle; this spec's CBOM-shaped fixture must not invent a convention for it.

## Decisions already made (2026-12-14)

- **#1990 stays general, but is designed and tested against a CBOM-shaped plugin document.** These are #1810's:
  - native CycloneDX cryptographic-asset components (`cryptoProperties`);
  - their SPDX equivalents;
  - never emitting secrets;
  - what a claim establishes;
  - the coverage of a crypto inventory;
  - the identity of an algorithm.
- **A new relationship type, `provides`,** alongside the dependency types: CycloneDX's native `dependencies[].provides`, which CBOM uses for "this library provides this algorithm". SPDX 2.3 and SPDX 3 equivalents are audited at plan, with a `waybill:` annotation only where none exists (Principle V).
- **An import may make ordinary path claims** ("this cataloger owns this file, so others do not report it again"), for example a CBOM plugin claiming a certificate file so the file tier does not list it again. It may not make OS-package-database claims.
- **Plugins stay trusted.** Checks catch mistakes, with messages that point at them. Every doc that mentions the new sections keeps the trust warning (spec 1958's docs test).
- **No built-in cataloger moves to a plugin.**

## Clarifications

### Session 2026-12-14

- Q: What happens to an imported relationship whose end names a package URL that isn't in the scan? → A: It is dropped with a record. The edge is left out, a WARN line names it, and the SBOM records the dropped edges at document scope (by cataloger, from, to and type), as C159 records declared names that resolved to nothing.
- Q: Does a `provides` edge count when graph completeness decides what's reachable? → A: For reachability only. Graph completeness and orphan classification follow `provides`, so a provided component is reached through its provider; scope propagation and the other dependency passes do not, so it never picks up dependency scope.
- Q: Where do imports run, now that an import that claims must run before every reader of claims? → A: All imports run first, so every reader of claims sees their claims, but their entries join after the built-in catalogers' entries, as in spec 1958, so built-in findings keep winning de-duplication ties. Running order and entry order differ for imports.
- Q: How do a plugin's document facts appear in the SBOM? → A: One document-scope row per key, as the plugin wrote it (`<cataloger>:<key>`), in all three formats, beside waybill's own document properties, matching how plugin component keys already appear. No catalog row; the prefix names the cataloger and C326 its document.
- Q (from analysis): Measured, only the binary tier skips a claimed file: Maven reports a claimed jar tagged `waybill:co-owned-by` with a guessed `rpm`/`package-db`, the Go-binary reader still reads a claimed binary, and the licence-file reader looks only at OS claims. What should an imported claim do to those three? → A: Skip the file. None of the four readers of claims reports a file an import claims. Imported claims are kept as a set of their own, so OS claims and the `.ipk` reader's ordinary claims behave exactly as before.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A plugin says how its components relate (Priority: P1)

A plugin reports a library and what it provides, or components and their dependencies. It writes relationships between package URLs. The SBOM carries them, in every format, alongside the edges waybill found itself.

**Why this priority:** relationships are what turn a list into a graph, and `provides` is what CBOM needs most.

**Independent test:** import a document with a dependency edge and a `provides` edge, and find both in all three formats.

**Acceptance scenarios:**
1. **Given** a document with a depends-on relationship between two of its entries, **when** it is imported, **then** the edge appears in all three formats as a built-in edge would, and graph completeness sees it.
2. **Given** a document with a `provides` relationship from a library entry to another entry, **when** it is imported, **then** CycloneDX writes it in the library's `provides` list, and SPDX 2.3 and SPDX 3 write it as the plan's audit decides. The provided entry, reached only through `provides`, is not an orphan, and it does not take the library's dependency scope.
3. **Given** an imported relationship, **when** any format is read, **then** the edge can be traced to the document that supplied it.
4. **Given** a relationship whose end names a package URL not in the scan, **when** it is imported, **then** the edge is left out, a WARN line names it, the SBOM records it among the dropped edges in all three formats, and the scan otherwise completes.

---

### User Story 2 - A plugin claims the files it reported (Priority: P1)

A plugin that owns a file claims it, so waybill's readers of claims (the binary tier above all) do not report it a second time.

**Measured at plan (research R5):** the file tier is not a reader of claims. It skips a file that a component's location covers, so a plugin's *entry* for a file, such as a certificate, already keeps the file tier from listing it. A claim matters for files the claims readers would report, such as a crypto library's shared object, which the binary tier would otherwise list as a file component of its own.

**Why this priority:** without claims, a binary a plugin reports shows up twice.

**Independent test:** scan a tree with a shared library, with and without a plugin that claims it, and compare the binary tier's components.

**Acceptance scenarios:**
1. **Given** a tree with `lib/libwaybill-fixture-crypto.so.3` and a plugin that claims it, **when** it is scanned, **then** the binary tier does not list that file.
2. **Given** the same tree without the plugin, **when** it is scanned, **then** the binary tier lists it (control). And a file the file tier lists (an executable script) is not listed by it once a document reports it as an entry, while without the document it is (control). Measured at implement: the file tier lists executables, shared libraries, archives, lone manifests and executable scripts, and no certificate, PEM or DER.
3. **Given** a document that makes an OS-package-database claim, **when** it is imported, **then** it is refused, naming the claim.
4. **Given** a claimed path that is absolute, escapes the root, or is empty, **when** it is imported, **then** it is refused, naming the item (`claims.other[i]`) and the path.
5. **Given** a jar, a Go binary and a licence file that an import claims, **when** the tree is scanned, **then** Maven, the Go-binary reader and the licence-file reader do not report them, and no `waybill:co-owned-by` names an OS package manager for them (clarification 5).

---

### User Story 3 - A plugin records facts about the scan (Priority: P2)

A plugin states something about the scan as a whole, such as how complete its inventory is, under its own namespace.

**Why this priority:** CBOM's coverage statement and similar notes have no other place.

**Independent test:** import a document with a fact `<cataloger>:<key>` and find it at document scope in all three formats.

**Acceptance scenarios:**
1. **Given** a document with a fact under its cataloger's namespace, **when** it is imported, **then** the fact appears as its own document-scope row, `<cataloger>:<key>`, in all three formats.
2. **Given** a fact with a `waybill:` key or another plugin's prefix, **when** it is imported, **then** it is refused, naming the key.

---

### User Story 4 - A CBOM-shaped plugin, end to end (Priority: P2)

Someone starting #1810 wants proof that a CBOM plugin can express what it needs, before native crypto components exist.

**Why this priority:** it is the design's test against its first real user.

**Independent test:** run a CBOM-shaped fixture as a plugin and as a file, and check every shape it uses in all three formats.

**Acceptance scenarios:**
1. **Given** a fixture with:
   - a crypto library entry;
   - a certificate file entry;
   - a claimed shared library;
   - a `provides` edge;
   - a namespaced coverage fact;

   **when** it is run as a plugin and, separately, imported as a file, **then** both scans carry all of it in all three formats, the binary tier does not list the claimed library, and the certificate is listed once, as the plugin's entry (waybill lists none itself).
2. **Given** the fixture, **when** it is read, **then** it uses synthetic `waybill-fixture-*` names and gives no algorithm a package URL.

---

### Edge Cases

- **A relationship between two entries of different imports:** allowed when both ends are in the scan; each edge names the document that supplied it.
- **A relationship from an imported entry to a built-in component:** allowed; this is how a plugin attaches to what waybill found. Only components that exist when relationships join can be named: those from package readers, the binary tier and imports. Components added later in the scan (the file tier, opened archive members, the Nix closure, `--supplement-cdx`) cannot, and an edge to one is dropped and recorded like any other dangling edge (research R1).
- **The same edge supplied twice** (two documents, or a document and a built-in reader): kept once in the graph, and listed in C327 once under each cataloger that supplied it (research R8).
- **A claim of a path a built-in reader also claims:** both claims stand; no reader of claims reports the file.
- **An imported entry with the same package URL as a built-in finding:** merged as in spec 1958, the built-in finding first (clarification 3).
- **A claim of a path that does not exist:** it matches nothing, so it is accepted, with a WARN naming it (research R5).
- **`--dump-catalogers`:** the dumped document of an import or plugin holds its relationships, claims and facts.
- **Archive members:** an import still applies to the scan's own run only.
- **Unknown relationship type** in a document: refused, naming it and `relationships[i]`.
- **A fact key repeated in one document** (including `x` beside `<cataloger>:x`): refused, naming `facts[i]`.
- **`--split`:** a provided component goes to its provider's document. C327, C328 and plugin facts are copied whole into every split document, as other document facts are.

## Requirements *(mandatory)*

### Functional Requirements

**Relationships**
- **FR-001**: The scan MUST consume relationships a cataloger returns, joining them to its graph before the cross-reader passes, so every graph pass and check applies.
- **FR-002**: An imported document or plugin MAY supply relationships between package URLs, of the dependency types or `provides`.
- **FR-003**: The relationship types MUST gain `provides`. CycloneDX MUST write it natively (`dependencies[].provides`). SPDX 2.3 and SPDX 3 MUST write it as the plan's audit decides, a `waybill:` annotation only where no native form exists. It MUST NOT be treated as a dependency edge by the dependency passes.
- **FR-004**: Each imported relationship MUST be traceable to the document that supplied it, in all three formats (the form decided at plan).
- **FR-005**: A relationship naming a package URL not in the scan MUST be left out, named in a WARN line, and recorded at document scope in all three formats with its cataloger, ends and type (clarification 1). The scan completes. A catalog row and parity extractors carry the record.
- **FR-006**: Graph completeness and orphan classification MUST follow `provides` edges when deciding reachability. Scope propagation, dependency typing and every other dependency pass MUST NOT follow them (clarification 2).

**Path claims**
- **FR-007**: An imported document or plugin MAY claim paths (ordinary claims), relative to the scan root, with the path rules of spec 1958. No reader of claims (the binary tier, Maven, the Go-binary reader, the licence-file reader) MAY report a file an import claims (clarification 5). OS claims and the `.ipk` reader's claims MUST behave as before.
- **FR-008**: An OS-package-database claim from an import MUST be refused.
- **FR-009**: Every import MUST run before every built-in cataloger, so every reader of claims sees an import's claims. Imported entries MUST still join after the built-in catalogers' entries, so the entry order, and every de-duplication tie, is as in spec 1958 (clarification 3). Without imports the order is unchanged.

**Document facts**
- **FR-010**: An imported document or plugin MAY supply document facts under its cataloger's namespace. Each MUST appear as its own document-scope row, keyed `<cataloger>:<key>` as written, in all three formats, beside waybill's document properties (clarification 4). A bare key is emitted under the cataloger's prefix, as for component keys.
- **FR-011**: A fact with a `waybill:` key or another prefix MUST be refused.

**Validation and format**
- **FR-012**: Every refusal MUST name the file or plugin and the item (the relationship, claim or fact), extending spec 1958's checks. The size limit is unchanged.
- **FR-013**: Whether the document format changes version is decided at plan. If it does, the dump writes the new version and old versions are refused, as spec 1958 did for v0.

**CBOM shape, docs, scope**
- **FR-014**: A CBOM-shaped fixture MUST be tested as a plugin and as a file (User Story 4).
- **FR-015**: Every doc that mentions the new sections MUST keep or link the trust warning; spec 1958's docs test covers them.
- **FR-016**: No built-in cataloger moves to a plugin. Native cryptographic-asset components are not added.
- **FR-017**: Without the new sections, every SBOM MUST be byte-identical to before.

### Key Entities

- **Imported relationship**: an edge an import or plugin supplied, with its type and its source document.
- **`provides` relationship**: an edge saying one component provides another (CBOM: a library provides an algorithm). Not a dependency.
- **Imported claim**: a path an import or plugin owns, so other catalogers do not report it again.
- **Plugin fact**: a document-scope key and value under the supplying cataloger's namespace.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every imported relationship, claim effect and fact in the CBOM-shaped fixture appears in all three formats, and the three formats agree.
- **SC-002**: A claimed shared library is listed zero times by the binary tier, against once without the claim.
- **SC-003**: Every refusal case names its source and item: all cases, none missed.
- **SC-004**: Every committed SBOM baseline is byte-identical without the new sections.
- **SC-005**: Every mutation of the new logic is caught by a test.
- **SC-006**: No new Cargo dependency.

## Assumptions

- Plugins are trusted; validation catches mistakes.
- The `provides` relationship's SPDX forms come from an audit of SPDX 2.3's and SPDX 3's relationship types at plan.
- A built-in cataloger returning relationships becomes possible as a side effect (FR-001), but none is changed to do so here.

## Out of scope

- Native cryptographic-asset components and every question #1810 lists.
- OS-package-database claims from imports.
- Imported resolved components (the document's `components` section stays refused).
- Moving any built-in cataloger to a plugin.
