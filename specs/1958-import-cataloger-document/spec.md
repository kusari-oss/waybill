# Feature Specification: Import a cataloger document from a file (#1836)

**Feature Branch**: `1958-import-cataloger-document`
**Created**: 2026-12-14
**Status**: Draft
**Input**: #1836: the first external-cataloger input. A subprocess plugin that waybill runs (#453) comes later. Builds on:
- spec 1957 (#1485): the cataloger document format and the dump option;
- spec 1954: closed values are typed;
- spec 1955: the `waybill:` annotation key list, and the boundary that refuses uncatalogued and internal `waybill:` keys;
- spec 1703: cataloger statuses and their records (C255, C256).

## Context

**waybill can only report what its own catalogers can read.** A project with an in-house manifest format, or a build system waybill has no reader for, gets an SBOM that misses those components. The only way in today is `--supplement-cdx` (milestone 119). It merges on exact purl and cannot set a component's tier, scope, evidence kind or annotations.

**A cataloger document is a better way in.** Spec 1957 defined a versioned document holding one cataloger's output. If waybill can read such a document from a file, any program in any language can contribute to a scan by writing one first. waybill itself executes nothing; it reads a file. A plugin that waybill runs (#453) is this plus "waybill starts the program and reads its output".

**Measured at `4a43ff42`** (re-derived at plan time):
1. **The v0 document types derive both serialisation and deserialisation.**
   - Closed values use spec 1954's types, so an unknown tier, evidence kind or binary class already fails to deserialise.
   - Unknown fields are not refused.
   - An entry's annotation map and its process-state map are plain maps, so spec 1955's refusal of uncatalogued and internal `waybill:` keys is not applied to them.
2. **Of the four reader goldens:**
   - three carry `waybill:` annotations (cargo: `component-role`, `produces-binaries`; dpkg: `source-package`; pip: `source-mechanism`, `unresolved-reason`);
   - one carries process state (cargo: `manifest-dir`).

   Under decision C below, a dumped built-in document cannot be imported unchanged; only the binary tier's could. Clarification 2 moves the main-module mark to a typed field, so cargo's `component-role` no longer blocks it, but the other keys still do.
3. **`--supplement-cdx` is the only external component input today.**

## Decisions already made

- **The input is spec 1957's format,** described by `docs/reference/cataloger-document.schema.json`. This spec moves it to v1 (clarification 2). waybill refuses any other schema version, v0 included: the format is unstable and nothing outside waybill reads it yet.
- **waybill executes nothing.** The operator runs whatever produces the document; waybill only reads the file.
- **Core reconciles.** Imported output joins the scan where a built-in cataloger's output does, so de-duplication, reconcilers, scope passes and graph checks all apply to it. A plugin contributes; it does not get the last word.
- **Plugin keys (decided 2026-12-13):**
  - **A:** a plugin's own keys live under its own namespace; a bare key (no namespace) is accepted.
  - **B:** a bare key is emitted under the plugin's prefix.
  - **C:** a plugin may not write `waybill:` keys; they are refused at the boundary.

  Built-in catalogers keep their `waybill:` keys, so no scan without an import changes.
- **No built-in cataloger moves to a plugin in this spec.**
- **One small example plugin, for a contrived project**: a made-up manifest format with synthetic `waybill-fixture-*` names. It ships with a README and a test.
- **Plugins are trusted.** A plugin can do anything the user running waybill can, so waybill does not try to contain a malicious one. Validation is there to catch mistakes: a malformed document, a value waybill does not know, a section it cannot take.
- **Trust is stated plainly, everywhere import or plugins are mentioned.** Sandboxing is out of scope.

## Clarifications

### Session 2026-12-14

- Q: Which sections of a document may an import supply? → A: Entries only, for this spec. `status` must be `ran`. Components, relationships, path claims, document facts, records and process state are refused, naming the section. Relationships, path claims and facts are deferred to a follow-up, not ruled out: each needs its own design.
- Q: Under decision C, how does a plugin mark a component as its project's main module? → A: One typed field on an entry, a role whose only value is `main-module`. waybill writes its own `waybill:component-role` from it after validation, and the same root rules apply. The format becomes v1, and the dump writes this field for built-in main modules too, in place of the annotation.
- Q: Which namespace do a plugin's own keys use? → A: The cataloger id. Keys `<id>:<name>` and bare keys are accepted, and a bare key is emitted as `<id>:<name>`. A key under any other prefix is refused, naming the key. No new field.
- Q: Is "dump, then import" reproducing the scan a tested property? → A: No. It holds only for a narrow hand-picked case (`waybill:` keys and process state are refused, an import cannot reuse a built-in id, internal facts are not dumped). Tests instead check that imported entries go through the same passes as built-in output: merged with a built-in finding of the same purl, given a scope, checked by graph completeness, and chosen as root.
- Q: What language is the example plugin written in? → A: Python, standard library only, with its output committed. One test always imports the committed output; another runs the script where Python is available and checks it reproduces the committed output byte for byte.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Add components waybill cannot read itself (Priority: P1)

An operator has a project whose dependencies live in a format waybill has no reader for. They write, or are given, a program that reads that format and writes a cataloger document. They run it, then scan with the document named, and get one SBOM holding both waybill's findings and theirs.

**Why this priority:** it is the feature. Everything else protects or explains it.

**Independent test:** write a valid document by hand for a tree, scan the tree with it, and find its components in all three formats, reconciled with the built-in findings and attributed to the import.

**Acceptance scenarios:**
1. **Given** a tree waybill reads partly, and a valid document naming two more packages, **when** it is scanned with the document, **then** the SBOM holds the built-in components and the two imported ones in all three formats.
2. **Given** an imported entry with the same package URL as a built-in finding, **when** the tree is scanned, **then** the two are reconciled by the same rules that reconcile two built-in catalogers, and the result records that the import contributed.
3. **Given** an imported entry carrying a key `<id>:<name>` and a bare key `<name2>`, **when** the tree is scanned, **then** the component carries `<id>:<name>` and `<id>:<name2>` with their values in all three formats.
4. **Given** an imported entry with the role `main-module`, and no other main module in the scan, **when** the tree is scanned, **then** that component is the document's root, chosen by the same rules as a built-in main module, and the plugin's other packages hang from it through their declared dependencies.
5. **Given** any scan with an import, **when** it runs, **then** stderr carries one line per imported document naming its path and digest and saying that its contents were not produced by waybill.

---

### User Story 2 - A bad document is refused before anything is written (Priority: P1)

An operator names a document that is malformed, from an unknown format version, or makes claims it may not make. The scan stops at once and says which file and which entry is wrong. No SBOM and no dump is written.

**Why this priority:** a plugin is trusted, but it can have a bug. A mistake in its document should stop the scan with a message that points at it, not produce a wrong SBOM.

**Independent test:** scan with each kind of bad document and check the exit status, the message and that no output file exists.

**Acceptance scenarios:**
1. **Given** a document with an unknown schema version, **when** a scan names it, **then** the scan exits 1 before scanning, naming the file and the version.
2. **Given** a document with an unknown field, a value outside a closed vocabulary, or an invalid package URL, **when** a scan names it, **then** the scan exits 1, naming the file and the entry.
3. **Given** an entry with a `waybill:` annotation key, or a key under a prefix other than its cataloger id, **when** a scan names the document, **then** the scan exits 1, naming the key and the entry.
4. **Given** a path that is absolute or escapes the scan root, **when** a scan names the document, **then** the scan exits 1, naming the path.
5. **Given** a document whose cataloger id is a built-in cataloger's, or two documents with the same id, **when** a scan names them, **then** the scan exits 1, naming the id.
6. **Given** a document larger than the size limit, **when** a scan names it, **then** the scan exits 1 without parsing it.
7. **Given** a document holding a section other than entries (components, relationships, path claims, facts, records or process state), or a status other than `ran`, **when** a scan names it, **then** the scan exits 1, naming the section.

---

### User Story 3 - A reader of the SBOM can tell what was imported (Priority: P2)

Someone reading an SBOM later, without access to the scan, wants to know which components came from waybill's own catalogers and which came from an imported document, and which document that was.

**Why this priority:** without it, an SBOM with an import reads as though waybill vouched for every claim in it.

**Independent test:** scan with an import and read the provenance in each format.

**Acceptance scenarios:**
1. **Given** a scan with an import, **when** any format is read, **then** every component the import contributed names the imported cataloger and the SHA-256 of the document file.
2. **Given** the same scan, **when** any format is read, **then** the document lists every imported document, and the three formats agree.
3. **Given** the same scan with the dump option, **when** the dump directory is read, **then** the imported cataloger has a document with its status, like a built-in one.

---

### User Story 4 - A worked example, and an honest warning (Priority: P2)

Someone who wants to write a plugin reads the example and the docs, and learns both how to write one and what the risk is.

**Why this priority:** the example is how people will start; the warning is what stops someone running a plugin they have not checked.

**Independent test:** import the example's committed output and check the SBOM; run the script and compare its output with the committed copy; check every doc that mentions the import option for the warning.

**Acceptance scenarios:**
1. **Given** the example plugin and its contrived project, **when** the plugin is run and its output imported, **then** the SBOM holds the project's packages with the plugin's namespaced custom key.
2. **Given** any doc that mentions the import option or plugins (the reference page, the command's help, the example's README, the changelog), **when** it is read, **then** it states or links to the warning:
   - the plugin system is not stabilized: the format and the option may change;
   - a plugin is arbitrary code: whatever produced the document ran with the permissions of whoever ran it, and could do anything they can;
   - waybill accepts the document's claims as written, so a malicious document can add, hide or misstate components;
   - run only plugins you trust completely and have verified yourself.
3. **Given** a doc that mentions the import option without the warning or a link to it, **when** the tests run, **then** a test fails.

---

### Edge Cases

- **An empty document** (no entries) is accepted; its cataloger is recorded as having run and found nothing.
- **The same file named twice** is refused, through the duplicate cataloger id.
- **An import together with a deselection** (`--catalogers=-x`): both apply; the import does not bring back the deselected cataloger.
- **`--split`:** imported components are projected into split documents by the same rules as built-in components.
- **An image scan:** document paths are relative to the image's root filesystem, as the dump writes them.
- **Archive members:** an import applies to the scan's own run only. A member scan does not see it.
- **A path written `outside-scan-root:<name>`** (spec 1957's form for a path outside the root): decided at plan.
- **The dump option with an import:** the imported cataloger gets a dumped document too.
- **A file that cannot be read** ends the scan with exit 1, naming the file.
- **Duplicate entries within one document** are reconciled like duplicates from one built-in cataloger.

## Requirements *(mandatory)*

### Functional Requirements

**The option**
- **FR-001**: `sbom scan` MUST accept one or more cataloger document files through one option (its name decided at plan). The option is marked unstable in its help, as `--dump-catalogers` is.
- **FR-002**: Every named file MUST be read and fully validated before the scan starts. An invalid file MUST end the scan with exit 1, a message naming the file and the entry, and no SBOM or dump written.

**Validation**
- **FR-003**: A schema version waybill does not know MUST be refused.
- **FR-004**: A field the format does not define MUST be refused, at every level of the document.
- **FR-005**: Closed values MUST be values of their vocabularies, and package URLs MUST be valid.
- **FR-006**: The cataloger id MUST match the format's identifier pattern, MUST NOT be a built-in cataloger's id, MUST NOT repeat another imported document's, and MUST NOT be `waybill`, `cdx` or `spdx`. The id becomes the plugin's key prefix, and those three name waybill's own namespace and the formats'.
- **FR-007**: Annotation keys MUST follow decisions A–C, with the cataloger id as the plugin's namespace (clarification 3):
  - a key `<id>:<name>` is accepted as written;
  - a bare key (no prefix) is accepted and emitted as `<id>:<name>`;
  - a `waybill:` key is refused, internal keys included (spec 1955);
  - a key under any other prefix is refused.

  A refusal names the key and the entry.
- **FR-008**: Every path MUST be relative to the scan root, MUST NOT be absolute, and MUST NOT escape the root.
- **FR-009**: A document larger than a size limit MUST be refused before it is parsed. The limit is set at plan from the largest dump measured on a real tree.
- **FR-009a**: An entry MAY carry a role whose only value is `main-module`. waybill MUST write its own `waybill:component-role` from it after validation, and imported main modules MUST be treated by the same root, split and graph rules as built-in ones.
- **FR-010**: An import MUST supply entries only, with `status` `ran`. A document holding components, relationships, path claims, document facts, records or process state MUST be refused, naming the section.

**Joining the scan**
- **FR-011**: Imported output MUST join the scan where a built-in cataloger's output does, before any cross-reader pass, so every pass and check applies to it. Tests MUST show it for each of: merging with a built-in finding of the same purl, scope assignment, graph completeness, and root selection (clarification 4).
- **FR-012**: An imported cataloger MUST appear in the scan's cataloger records (statuses, C255, C256, the dump) as a built-in one does.
- **FR-013**: An import MUST apply to the scan's own run only, not to archive members' scans.

**Provenance and trust**
- **FR-014**: Every component an import contributes MUST record the imported cataloger's id and the SHA-256 of the document file, in all three formats.
- **FR-015**: The SBOM MUST list every imported document (cataloger id, SHA-256), in all three formats.
- **FR-016**: Every new annotation MUST have a catalog row and parity extractors, and the three formats MUST agree.
- **FR-017**: Every scan with an import MUST write one line to stderr per imported document, naming its path and SHA-256 and saying that its contents were not produced by waybill.
- **FR-018**: Every doc that mentions the import option or plugins MUST state the warning in User Story 4, or link to a section that does. A test MUST fail when one does not.

**Example and scope**
- **FR-019**: An example plugin for a contrived project MUST ship under `examples/`: a Python script using the standard library only, its contrived project, its output committed, and a README that leads with the warning (clarification 5). One test MUST always import the committed output and check the SBOM. Another MUST run the script where Python is available and check it reproduces the committed output byte for byte; where Python is absent it MUST say so in its output rather than pass silently, and on CI's Linux and macOS runners, which have Python, its absence MUST fail the test.
- **FR-020**: `--supplement-cdx` MUST be unchanged. The docs MUST say when to use which.
- **FR-021**: No built-in cataloger moves to a plugin.
- **FR-022**: Without the option, every SBOM MUST be byte-identical to before.
- **FR-023**: The format MUST move to v1: the schema gains the role field, and the dump MUST write it for a built-in main module in place of the `waybill:component-role` annotation. The reader goldens change only in their schema version and, for cargo's main module, the role moving from an annotation to the field.

### Key Entities

- **Imported document**: a cataloger document read from a file the operator names. Identified by its cataloger id and the SHA-256 of the file.
- **Imported cataloger**: the cataloger an imported document stands for. It has an id unique in the scan, a status and records, like a built-in cataloger, but its output came from outside waybill.
- **Provenance**: what each imported component, and the SBOM as a whole, records about the imported documents.
- **Plugin namespace**: the prefix under which a plugin's own annotation keys live and are emitted: its cataloger id.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every component in the example plugin's document appears in all three formats, each with its provenance. Zero imported components lack provenance in any format.
- **SC-002**: Every refusal case in User Story 2 exits 1, names the file and the offending entry or value, and leaves no output file behind: all cases, none missed.
- **SC-003**: Every committed SBOM baseline is byte-identical without the option.
- **SC-004**: Every doc that mentions the import option carries the warning or links to it, checked by a test that also fails on a deliberately bad control doc.
- **SC-005**: The three formats agree on every new annotation for every import test document.
- **SC-006**: Every mutation of the new validation and provenance logic is caught by a test.
- **SC-007**: No new Cargo dependency.

## Assumptions

- Plugins and the documents they write are trusted: they can do anything the user running waybill can. waybill validates a document to catch mistakes, not to defend against its author.
- The format changes only by the role field (clarification 2); the namespace needs no new field (clarification 3).
- The size limit and any other number describing real documents comes from measurement at plan, not from estimates.
- Python is available on CI's Linux and macOS runners, as the SPDX 3 validator already relies on.

## Out of scope

- waybill running a plugin itself (#453).
- Sandboxing waybill or its plugins.
- Pinning a document by digest, or verifying a signature on one.
- Moving any built-in cataloger to a plugin.
- Changing `--supplement-cdx`.
- Imported relationships, path claims and document facts (a follow-up).
