# Feature Specification: Every `waybill:` annotation key is catalogued, and unknown ones are refused (#1835 item 2)

**Feature Branch**: `1955-annotation-key-audit`
**Created**: 2026-12-13
**Status**: Draft
**Input**: #1835 item 2, the audit of annotation keys. Builds on:
- spec 1954 (#1983): a component's eight closed values are typed, and deserialising a component refuses an unknown value. The annotation map stayed open, except for `waybill:source-mechanism`'s value.
- spec 1723 (#1981): the catalog's `Scope` column, and the audit of document-scope keys declared by `DocumentFact`.
- the design chat of 2026-12-13 (decisions A–C below).

## Context

A component carries an open map of annotations. Waybill's own keys in it are named `waybill:…`; every format writes them, as CycloneDX properties and SPDX annotations. The catalog (`docs/reference/sbom-format-mapping.md`) is meant to describe every key a document can carry, and a plugin author or consumer reads it as the contract. Nothing checks that it does, and nothing stops a key nobody defined from arriving in a component waybill did not build.

**Measured at `115bb177`** (re-derived at plan time):

1. **Production code uses 336 distinct `waybill:` key literals.** That counts `waybill-cli/src` outside test modules and the parity extractors, plus `waybill-common`. The catalog has 252 `waybill:` keys, 168 of them with component scope.
2. **91 production literals have no catalog row.**
   - **About 20 are internal:** markers that passes read, which are filtered out before emission (`generate/root_selector.rs::is_internal_emission_key`; also `is_field_owned_annotation_key`).
   - **66 appear in reader or resolver code.** Some of these may reach documents uncatalogued, for example `waybill:copyright`, `waybill:description` and `waybill:declared-version`.
   - **11 appear only in the emitters.** Some are internal markers; others are document-level keys the emitters build themselves, such as the trace-integrity counters and service endpoints, which spec 1723's declarations do not cover.
3. **One key is built dynamically:** `waybill:enrichment-patch[N]` (`sbom/mutator.rs`).
4. **Today, any key passes deserialisation,** and any key in a component's map is emitted as-is, apart from the internal and field-owned ones.

## Decisions already made (design chat, 2026-12-13)

- **A:** `waybill:` is waybill's namespace. A plugin's own keys live under its own namespace, and bare keys (for example `acme_corp_owner`) stay accepted.
- **B:** a plugin's keys are emitted under its prefix, for new plugins only. Built-in readers keep their `waybill:` keys, so today's documents do not change. A migration guide is needed when a built-in reader moves out; ROCm/TheRock is the likely first plugin.
- **C:** a plugin may not write `waybill:` keys.
- **Where they are implemented:** A, B and C are built with the plugin boundary (#453, #1836), not here. This spec does the audit, and refuses unknown `waybill:` keys at deserialisation (decided).

## Clarifications

### Session 2026-12-13

- Q: How is it enforced that every `waybill:` key the code writes is on the list? → A: Both checks. A source scan: every `waybill:` key literal in production code is catalogued or on the internal list. And a check over every committed document: each `waybill:` key it carries is catalogued, which catches keys the scan misses (built through a constant defined elsewhere, or with `format!`). No typed key constants.
- Q: Should the internal keys (markers passes read and emission withholds, such as `waybill:is-workspace-root`) pass deserialisation? → A: No. Only catalogued component keys pass. An internal key in a serialised component is refused, naming it: internal keys are process state and must not cross a boundary, where one could steer root selection. How waybill's own per-cataloger document (#1485) carries internal state is designed with that document.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The catalog describes every key waybill emits (Priority: P1)

A consumer or plugin author reading the catalog finds a row for every `waybill:` key a document can carry, with its scope and where each format writes it.

**Why this priority**: the catalog is the contract #1485 and #1836 will validate against. A key with no row is undocumented output today, and an unverifiable one once imported documents are checked.

**Independent Test**:
- each of the 91 uncatalogued keys is classified as internal, component or document;
- every emitted one has a catalog row;
- a test fails when production code writes a `waybill:` key that has neither a catalog row nor an entry in the internal list.

**Acceptance Scenarios**:

1. **Given** the catalog and the code, **When** the audit runs, **Then** every `waybill:` key production code writes is catalogued or listed as internal.
2. **Given** a new key written by a reader without a catalog row, **When** the audit runs, **Then** it fails, naming the key and where it is written.
3. **Given** a key on the internal list, **When** any scan is emitted, **Then** the key appears in no document.

---

### User Story 2 - An unknown `waybill:` key is refused at the boundary (Priority: P1)

A component that enters waybill through its serialised form is refused when its annotation map holds a `waybill:` key that is not a catalogued component key: an unknown key, or an internal one (clarified). The error names the key. Keys outside `waybill:` pass unchanged.

**Why this priority**: it closes waybill's namespace before plugins exist (decision C needs it), in the same way spec 1954 closed the values.

**Independent Test**: deserialise components:
- one with an unknown `waybill:` key is refused, in a release build too;
- one with every catalogued component key passes and round-trips;
- one with `acme_corp_owner` passes.

**Acceptance Scenarios**:

1. **Given** a serialised component with `waybill:waybill-fixture-unknown`, **When** it is deserialised, **Then** it is refused, and the error names the key.
2. **Given** a serialised component with only catalogued component keys, **When** it is deserialised, **Then** it is accepted and round-trips unchanged.
3. **Given** a serialised component with an internal key (`waybill:is-workspace-root`), **When** it is deserialised, **Then** it is refused, and the error names the key.
4. **Given** a serialised component with `"acme_corp_owner": "Bill"`, **When** it is deserialised, **Then** it is accepted, as in spec 1954.

---

### User Story 3 - One list of component keys (Priority: P2)

A maintainer finds every `waybill:` component annotation key in one list, each marked catalogued or internal. The list replaces the internal-key filter's own list, so emission and the boundary agree on what is internal.

**Why this priority**: today the internal keys are a list in the emitter's filter, and the catalogued ones exist only in the documentation. One list makes the boundary, the emitters and the audit read the same thing.

**Independent Test**: a test checks the list against the catalog's component-scope rows in both directions, and that every internal key is withheld from emission.

**Acceptance Scenarios**:

1. **Given** a catalog component row with no list entry, or a catalogued list entry with no row, **When** the test runs, **Then** it fails, naming the key.

### Edge Cases

- **The dynamic key `waybill:enrichment-patch[N]`:** a pattern on the list if it is a component annotation; out of this spec's scope if it is document-level (decided at plan).
- **Keys only read, never written** (a pass checks for another reader's key): their writer is what the audit holds to the list.
- **Document-level keys the emitters build themselves** (found among the 11): they get catalog rows with document scope. They are not on the component list, because the component boundary never sees them.
- **A key written only in tests:** not part of the audit.
- **Spec 1954's annotation-map check** (the source mechanism's value) stays; the new check adds the key check to the same place.
- **An internal key in a serialised component** is refused (clarified). Internal keys are process state, never exchanged. A document-scope key in a component's map is refused too, since it is not a component key.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every `waybill:` key literal in production code is catalogued (at any scope) or a listed internal key. The ones written into a component's annotation map are the component list's (FR-002). Two tests enforce it (clarified):
  - **a source scan:** every `waybill:` key literal in production code is catalogued (any scope) or listed internal; it fails naming the key and the file;
  - **a check over every committed document waybill wrote** (the format goldens and the baselines under `tests/fixtures`; input documents are excluded by a named list): every `waybill:` key a document carries is catalogued, at the scope where it appears.
- **FR-002**: The list of component annotation keys lives where component deserialisation is defined, with each key marked catalogued or internal. The emitters' internal-key filter reads it instead of keeping its own list.
- **FR-003**: The list's catalogued keys equal the catalog's component-scope `waybill:` rows. A test fails in either direction.
- **FR-004**: Every uncatalogued `waybill:` key that reaches a document gets a catalog row with its scope and its location in each format. Catalog edits are documentation; no document changes.
- **FR-005**: Deserialising a component refuses an annotation key in the `waybill:` namespace that is not a catalogued component key, in every build profile, naming the key. That includes internal keys (clarified). Keys outside `waybill:` pass unchanged (spec 1954 FR-011).
- **FR-006**: No key is renamed or removed from any document. Built-in readers keep their keys.
- **FR-007**: Zero new Cargo dependencies. Test trees use synthetic `waybill-fixture-*` names.

### Key Entities

- **The component key list:** each `waybill:` component annotation key and its kind (catalogued, or internal).
- **A catalog row:** a key's documentation, with its scope (spec 1723) and its location in each format.
- **The audit:** the check that every key production code writes is on the list.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Each of the 91 uncatalogued keys measured in the Context is classified (internal, component or document), and every emitted one has a catalog row. The classification is recorded.
- **SC-002**: Both checks fail on a key written without a list entry. The source scan fails on an uncatalogued literal, and the document check on an uncatalogued key in a committed document. Each is shown by a control.
- **SC-003**: In a release build, a component with an unknown or internal `waybill:` key is refused, and one with only catalogued component keys round-trips unchanged.
- **SC-004**: Every committed baseline, the format goldens and the corpus goldens are byte-identical, apart from changes predicted per file (none expected).
- **SC-005**: Mutations of the new logic each fail at least one test: the refusal, the list-against-catalog check, the audit, and the internal filter reading the list. Any survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.

## Assumptions

- **Refusal is decided** (design chat). Nothing in the tree deserialises components today (spec 1954), so refusal breaks no existing input.
- **How readers stay on the list:** settled at clarify. A source scan plus a check over every committed document; no typed key constants.
- **Decisions A–C beyond the refusal** wait for the plugin boundary (#453, #1836), together with the migration guide.
- **Out of scope:**
  - `source_type`, `npm_role` and `co_owned_by` (free text);
  - relationship-scope keys;
  - document-scope keys beyond giving the emitted ones a catalog row.
- **Testing practice:**
  - the targeted test subset per step, and the full suite per batch;
  - the gate before the PR;
  - the corpus on the branch head, dispatched with `-f branch=`;
  - mutations only on new logic.
