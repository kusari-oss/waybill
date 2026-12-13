# Feature Specification: Document facts reach the emitters through the channel (#1834, emitter side, part 1)

**Feature Branch**: `1722-document-facts-to-emitters`
**Created**: 2026-12-13
**Status**: Draft
**Input**: #1834, the emitter side, part 1. Builds on:
- spec 1690 (#1845): the document-fact channel, `FactDecl<T>` with an id, a combining rule and a serialised form;
- spec 1693: internal facts (no serialised form) as inputs between catalogers;
- spec 1683: the archive merge (`scan_fs/archive/merge.rs`), its per-field rules and `summaries_not_merged`;
- spec 1530: the reader root anchors (git submodules), installed as thread-local state.

## Context

A reader can return a typed document-scope fact (spec 1690), but the channel stops at `read_all`. There each fact is copied into the named field of `ScanDiagnostics` that carried it before the channel existed. From there it travels through `ScanResult` and `ScanArtifacts` as a per-fact field, and each emitter writes it with hand-written code for each row. So a reader that adds a document-scope row still adds a field to each of the three structs, a rule to the archive merge, and code to each emitter.

**Measured at `ef567b5b`** (re-derived at plan time):

1. **The carriers.**
   - Field counts: `ScanDiagnostics` 23, `ScanResult` 36, `ScanArtifacts` 81.
   - 14 diagnostics fields reach `ScanArtifacts` under the same name:
     - **Straight from a document fact (4):** git submodule coverage (C222), and the Gradle, Haskell and Pants summaries.
     - **Computed in `read_all` from an internal fact (7):** Helm's extraction mode, three Go signals (transitive coverage, cache warming, workspace mode), and three CMake coverages (fetch, build tree, find).
     - **Written elsewhere (3):** one by an entry pass (`go_mod_why`), and two outside the readers (the os-release missing fields, the Go toolchains).
   - A fifth document fact, CMake's declared downloads (C229), reaches the emitters under another name.
2. **The declared facts.** 25 in all; 6 are document facts (a serialised form):
   - cargo divergences, which feed the scan command's collision check and have no row of their own;
   - CMake declared downloads (C229) and git submodule coverage (C222);
   - the Gradle summary, the Haskell parse summary (C162, C200 and more), and the Pants resolve parts (`KeepAll`, combined by the Pants summary's own merge).

   The other 19 are internal: inputs to passes, with no serialised form.
3. **A fact is not its rows.** The Haskell summary's serialised form is one JSON object (what #1485's serialised document would hold). The emitters write several rows from it. *(Corrected at plan, research R2:* a row's value is a JSON value, not always a string. The Pants row is a JSON object in SPDX 2.3 and 3, and its compact string in CycloneDX; every other moved row is a string in all three.)
4. **Row order is code order, and it differs by format.** CycloneDX metadata properties and SPDX 2.3 and 3 document annotations are each written in the order their emitter's code runs, and nothing sorts them afterwards. `cpe-coverage` is the 3rd CycloneDX property and the 8th SPDX 2.3 annotation on the same scan. Each emitter writes each row in its own block, at a fixed position.
5. **Two combining contexts disagree.**
   - **Within a scan,** a fact's declared rule combines its producers (`KeepFirst`, `Combine`, `KeepAll`).
   - **Across archive members,** the archive merge applies its own rule for each field:
     - **sum counts:** the git submodule and CMake coverages, and the declared downloads;
     - **parent only:** the member's value is dropped and counted in `summaries_not_merged`, which the archives INFO line reports (Gradle, Haskell, Pants, Helm, the Go signals, `go_mod_why`, and more). *(Corrected at plan: it is not in the document.)*
     - **union:** the root anchors and inventory evidence.

   C222 and C229 declare `KeepFirst` but are summed across archive members.
6. **Thread-locals.** Five feed emission. Four carry operator input: the supplement's provenance, services and root anchors, and `--exclude-path`'s annotation. One carries a reader fact: the reader root anchors (spec 1530). *(Corrected at plan, research R9:* `pass:reader-root-anchors` computes them from the readers' output, and four sites read them, not one: graph completeness and the dependency anchoring of each format.)

## Clarifications

### Session 2026-12-13

- Q: Where are each fact's rows written in each format (FR-003)? → A: Each emitter calls each fact's row declaration at the rows' current positions, so documents are byte-identical by construction and a new fact adds one call per format. No generic emission place in this part: it belongs with #453 or #1485, the first time a fact whose code waybill does not know needs rows.
- Q: Which reader-origin rows move in this part (FR-006)? → A: The six document facts only: C222, C229, the Gradle, Haskell and Pants summaries, and cargo divergences. Together they cover every combining case (summed counts, parent only, `KeepAll`, a pass's edit, a fact with no row). The ten fields that are not document facts move in a later part, once each is a declared fact of what produces it.
- Q: Does a fact declare one combining rule, or two (FR-004)? → A: Two. The existing within-scan rule is unchanged. A new across-archive-members rule (sum counts; parent only, counted in `summaries_not_merged`; union) is declared as the merge behaves today. Measured, three of the six facts differ between the contexts (C222, C229, Pants), so one rule would change archive output.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A document fact travels to the emitters on its own (Priority: P1)

A maintainer adds a document-scope row from a reader by declaring a fact and how it becomes rows, and calling that declaration once in each format's emitter where the rows belong. They add no field to `ScanDiagnostics`, `ScanResult` or `ScanArtifacts`.

**Why this priority**: it is #1834's "done when", and the groundwork for #1485 (a serialised per-cataloger document) and #453 (plugins).

**Independent Test**: the document facts this part moves no longer have fields on the three structs. The fact set carries any declared fact by its type, and each moved fact reaches the emitters with the value `read_all` inserted. Every committed baseline, the format goldens and the corpus goldens are byte-identical.

**Acceptance Scenarios**:

1. **Given** any scan, **When** it runs on this branch, **Then** its documents match the base commit's, apart from changes predicted per file before the code changes.
2. **Given** a fact declared only in a test, **When** it is inserted into a fact set, **Then** it is read back by its declaration, combined across archive members by its rule, and the three structs are unchanged. (A new reader's fact still takes one line in `read_all`, research R4.)
3. **Given** a fact that was not produced, **When** the scan is emitted, **Then** none of its rows appear, as today.

---

### User Story 2 - Archive members combine by declared rules (Priority: P1)

An operator scanning a tree that holds archives (spec 1683) gets the same combined rows as today. A fact's rule for combining the parent's scan with an archive member's is declared with the fact, not written into the merge per field.

**Why this priority**: the archive merge holds one hand-written rule per field today. Without declared rules, a new fact still needs a merge edit. US1's moves already make the merge use the declared rules; this story verifies them on archives.

**Independent Test**: scans of trees holding archives whose members produce each moved fact. The combined rows and `summaries_not_merged` are identical to the base.

**Acceptance Scenarios**:

1. **Given** a member whose C222 or C229 counts sum with the parent's, **When** the merge runs, **Then** the summed row is the base's.
2. **Given** a member whose value is kept from the parent only, **When** the merge runs, **Then** the member's value is dropped and `summaries_not_merged` counts it, as today.
3. **Given** member counts that cannot be summed (different shapes), **When** the merge runs, **Then** the parent's value is kept and counted, as today.

---

### User Story 3 - The reader root anchors need no thread-local (Priority: P2)

Graph completeness and the three formats' dependency anchoring read the reader root anchors (spec 1530) from the scan's facts, rather than from thread-local state installed by a pass and held until the scan ends.

**Why this priority**: it is the one thread-local that carries a reader fact. The supplement's and `--exclude-path`'s carry operator input, which is out of scope.

**Independent Test**: scans with git submodules (the spec 1530 fixtures) give identical graph-completeness output, and a search finds no reader-root-anchor thread-local.

**Acceptance Scenarios**:

1. **Given** a tree with top-level git submodules, **When** it is scanned, **Then** graph completeness anchors them to the chosen root as today.
2. **Given** a supplement with root anchors and a tree with git submodules, **When** both are active, **Then** each is anchored as today: the supplement's through its own cell, the reader's through the facts.

---

### Edge Cases

- **A fact with several rows,** some conditional (the Haskell summary writes C200 only when a `package.yaml` was seen): its rows, and which are present, are unchanged.
- **A `KeepAll` fact** (the Pants resolve parts): its parts are combined exactly as today before they become rows.
- **`--split` documents:** each split document carries the rows it carries today (`ScanArtifacts::narrow`).
- **A fact a pass reads or edits after `read_all`:**
  - cargo divergences, which only the scan command's collision check reads;
  - the Haskell summary, whose root member directories `pass:project-discovery` reads, and whose C200 it amends with the manifests it dropped.

  The pass sees the same value, and its edit reaches the rows.
- **An archive member with a fact the parent lacks:** the member's value is taken where today's rule takes it (sum counts), and dropped and counted where today's rule drops it.
- **Log lines** keep their text, payload, condition and target.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The scan's document facts MUST travel as one fact set, one field on `ScanResult` and one on `ScanArtifacts`. The facts this part moves (FR-006) MUST lose their per-fact fields on `ScanDiagnostics`, `ScanResult` and `ScanArtifacts`. A pass or command step that reads or edits one MUST do so through the fact set, and an edit MUST reach the rows.
- **FR-002**: Each document fact MUST declare how it becomes rows: zero or more rows, each a row key and a JSON value, one declaration for all three formats. SPDX 2.3 and 3 write the value as it is; CycloneDX writes a string value as it is and any other value in compact form (research R2). This MUST be separate from its serialised form, which stays as it is (#1485's).
- **FR-003**: Each emitter MUST write a fact's rows by calling the fact's row declaration (FR-002) at the position those rows have today in that format. If a fact's rows are not contiguous in some format, there is one call per contiguous group. So documents are byte-identical by construction, and a new fact adds one call per format. There is no generic emission place (clarification 2026-12-13).
- **FR-004**: Each document fact MUST declare two combining rules (clarification 2026-12-13):
  - **within a scan,** for several producers: the existing rule (`KeepFirst`, `Combine`, `KeepAll`), unchanged;
  - **across archive members,** for the parent's scan and a member's: sum counts (keeping the parent's value and counting it when the shapes differ), parent only (the member's value dropped and counted in `summaries_not_merged`), or union. Each is declared as the merge behaves for that fact today.

  The archive merge MUST combine the fact set by the second rule, and MUST hold no per-fact rule for a moved fact.
- **FR-005**: The reader root anchors MUST reach their four readers (graph completeness, and each format's dependency anchoring) without a thread-local, and their thread-local MUST go. The supplement's and `--exclude-path`'s stay.
- **FR-006**: This part MUST move the six document facts, and only them:
  - the five with rows: C222, C229, and the Gradle, Haskell and Pants summaries;
  - cargo divergences, which has no row.

  The ten fields that are not document facts (Context item 1) keep their per-field path. They move in a later part, once each is a declared fact of the cataloger or pass that produces it (clarification 2026-12-13).
- **FR-007**: Every document change MUST be predicted per file before the code changes. None is expected (FR-003).
- **FR-008**: `summaries_not_merged` MUST be unchanged on every archive scan.
- **FR-009**: Baselines MUST be saved at the base commit, before any code change, for what committed suites do not pin byte for byte: archive members carrying each moved fact, and `--split` documents carrying them. Synthetic `waybill-fixture-*` trees only.
- **FR-010**: Order and testing as specs 1719–1721: no adjacent-swap sweep, mutations on targeted subsets, each new test case scanning once.
- **FR-011**: Zero new Cargo dependencies.

### Key Entities

- **Document fact**: a typed value a cataloger (or later, a pass) produces about the whole document. It has an id, a rule for combining producers within a scan, a serialised form, and (new) its rows and its rule for combining across archive members.
- **Row**: a key and a JSON value, written as a document-scope property (CycloneDX) or annotation (SPDX 2.3 and 3).
- **Fact set**: the scan's produced document facts, carried from `read_all` to the emitters in place of per-fact fields.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: For every fact this part moves, the three structs carry no field of their own. The before and after field counts are recorded.
- **SC-002**: Every committed baseline, the format goldens and the corpus goldens are byte-identical, apart from changes predicted per file (none expected).
- **SC-003**: Archive scans whose members carry each moved fact give the base's combined rows and `summaries_not_merged`.
- **SC-004**: The fact set carries a test-only document fact by its type and combines it by its declared rule. Each of the six moved facts is inserted by `read_all` exactly when today's field would be set, and its row declaration gives the text all three formats write today. *(Amended at analyze: research R4 has `read_all` take each fact by name, so no test-only fact can pass through it without production code.)*
- **SC-005**: The search finds no reader-root-anchor thread-local, and the spec 1530 fixtures' graph completeness is unchanged.
- **SC-006**: Each moved fact's emission, merge rule and pass reading, each made a no-op or swapped one at a time, fails at least one test in a targeted subset. Any survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.

## Assumptions

- The inventory is re-derived at plan time; this spec's counts are a starting point.
- **Changed while writing:** the input said eight fields are not channel facts; there are ten (Context item 1). Helm's mode is a channel fact, an internal one with no serialised form.
- One declaration of a fact's rows serves all three formats: each format writes the same JSON value, CycloneDX as its string form (research R2).
- The serialised form (`to_json`) is unchanged; #1485 decides what its document holds.
- Out of scope:
  - the ten reader-origin fields that are not document facts yet (FR-006);
  - facts computed by passes that are not catalogers (graph completeness, compositions);
  - the operator-input thread-locals (the supplement's, `--exclude-path`'s);
  - #1485's per-cataloger document;
  - #1835.
