# Feature Specification: A component's closed values are typed (#1835 item 1)

**Feature Branch**: `1954-component-value-types`
**Created**: 2026-12-13
**Status**: Draft
**Input**: #1835 item 1, enums for the open strings a component carries. The annotation-key audit (#1835 item 2) is a separate spec. Builds on:
- spec 1723 (#1981): the catalog's `Scope` column, and tests that check the catalog against the parity extractors;
- milestone 004: `waybill:evidence-kind`, `waybill:binary-class`, `waybill:linkage-kind`, `waybill:binary-packed` and their CycloneDX checks;
- milestone 155 and spec 1535: `waybill:source-mechanism` (C55).

## Context

A component's provenance values are strings: how it was found, its SBOM tier, its binary's class, linkage and packing, and which reader rule produced it. Each has a fixed vocabulary, but nothing enforces one in a release build. #453 (external catalogers), #1485 (the per-cataloger document) and #1836 (importing it) will bring components waybill did not construct. An unknown value would then pass silently into a document.

**Measured at `7481bc27`** (re-derived at plan time):

1. **The eight values, and where they are checked.** *(Six as first written; `confidence` and `buildinfo_status` added at clarify.)*
   - **Seven are fields on both component types** (`ResolvedComponent` in `waybill-common`, and the readers' `PackageDbEntry`), each an `Option<String>`: `evidence_kind`, `sbom_tier`, `binary_class`, `linkage_kind`, `binary_packed`, `confidence`, `buildinfo_status`.
   - **The eighth is an annotation:** the source mechanism, `waybill:source-mechanism` (C55), set as a string in `extra_annotations`. 121 lines in 41 files mention its key, and no type holds its values.
   - **Debug-only checks:** the CycloneDX builder checks four of the fields with `debug_assert!` (evidence kind, binary class, linkage kind, packing), and checks `confidence` too. *(Corrects the input, which said only the evidence kind is checked.)* A release build accepts any value, and SPDX emission checks none.
2. **The vocabularies in use.**
   - **Evidence kind:** the builder accepts 39 values, the 8 binary kinds in `BINARY_EVIDENCE_KINDS` and 31 package-database kinds listed by hand.
     - 30 distinct literals are set directly. About 8 more sites set the value from constants or variables (library identity, Helm, Haskell, Composer, CocoaPods).
     - One accepted value is produced nowhere: `rpmdb-bdb`, whose reader was removed in spec 1697.
   - **SBOM tier:** `analyzed`, `build`, `declared`, `deployed`, `design`, `image`, `source`. About 20 sites set it from variables. Two of the values, `declared` and `image`, map to no lifecycle phase. *(Corrected at plan, research R8: #1835 named `build` and `image`, but `build` maps to the `build` phase.)*
   - **Binary class:** `elf`, `macho`, `pe`, `llvm-bitcode`, `clang-offload-bundle`, `archive`, `ar`.
   - **Linkage kind:** `dynamic`, `static`, `mixed`.
   - **Packing:** `upx`, `none`.
   - **Confidence:** `heuristic`, `high`.
   - **`buildinfo_status`:** `missing`, `unsupported`.
   - **Source mechanism:** the values C55 lists, counted at plan.
3. **The catalog's value lists disagree with the code.**
   - **C4 (evidence kind)** lists 13 members, 5 of which the builder does not accept: `deb-status-file`, `rpm-status-file`, `apk-status-file`, `dpkg-info-fallback`, `pacman-desc`. It omits most of the 39 the builder accepts.
   - **C5 (tier), C12 (linkage) and C15 (packing)** list no values.
   - **C10 (binary class)** lists all seven.
4. **The boundary exists but is unused.** `ResolvedComponent` derives deserialisation, and nothing in the tree deserialises a component today. A plugin's components or an imported cataloger document would cross it.
5. **More string fields on the component look like closed vocabularies,** and #1835 names none of them. *(Settled at clarify:* `confidence` and `buildinfo_status` join; `source_type`, `npm_role` and `co_owned_by` stay out.)
   - `confidence`: `heuristic`, `high`; checked in debug builds.
   - `buildinfo_status`: `missing`, `unsupported`.
   - `source_type`: 28 or more per-reader values, plus 11 sites that set it from variables.
   - `npm_role`: `internal`.
   - `co_owned_by`: `rpm`, guessed from the file path.

## Clarifications

### Session 2026-12-13

- Q: What happens to a value outside a vocabulary when a component crosses the boundary (for example, a plugin's own evidence kind)? → A: It is refused, naming the field and the value. This applies only to the *values* of waybill's own closed fields. Custom data is not refused: a plugin's own keys in the component's annotation map (for example `"acme_corp_owner": "Bill"`) deserialise and are emitted as today (FR-011). What a plugin may put in that map, and whether waybill emits it, belongs to the annotation-key audit (#1835 item 2), which must not refuse such keys.
- Q: Which of the component's other string fields join this spec? → A: `confidence` (`heuristic`, `high`; C16) and `buildinfo_status` (`missing`, `unsupported`; C13), making eight values. `source_type` (a large per-reader vocabulary), `npm_role` and `co_owned_by` stay out.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An unknown value is refused at the boundary (Priority: P1)

A component that enters waybill from outside the code, through its serialised form, is refused when any of the eight values lies outside its vocabulary. The error names the value's catalog key (for example `waybill:evidence-kind`) and the value. Inside waybill, a value outside the vocabulary cannot be written at all.

**Why this priority**: it is #1835's "done when": an unknown kind, tier or mechanism is rejected at a boundary a plugin's output would cross, in release builds. Without it, #453, #1485 and #1836 would each need their own validation.

**Independent Test**: deserialise a component carrying each known value (it succeeds and round-trips to the same text), and one carrying an unknown value in each of the eight (each fails, naming the value's catalog key), in a release build.

**Acceptance Scenarios**:

1. **Given** a serialised component whose evidence kind is not in the vocabulary, **When** it is deserialised in a release build, **Then** deserialisation fails, and the error names `waybill:evidence-kind` and the value.
2. **Given** a serialised component with known values, **When** it is deserialised and serialised again, **Then** the text is unchanged.
3. **Given** a component with no value for a field, **When** it is serialised, **Then** the field is absent, as today.
4. **Given** a serialised component whose `waybill:source-mechanism` annotation is not in C55's vocabulary, **When** it is read at the boundary, **Then** it is refused, naming the annotation and the value.

---

### User Story 2 - Documents do not change (Priority: P1)

An operator's documents are the same as before: every value is written with the same text, in the same place, in all three formats.

**Why this priority**: the change is to types, not output. Any document change would be a regression.

**Independent Test**: every committed baseline, the format goldens and the corpus goldens are byte-identical.

**Acceptance Scenarios**:

1. **Given** any scan, **When** it runs on this branch, **Then** its documents match the base commit's, apart from changes predicted per file before the code changes (none expected).

---

### User Story 3 - The catalog states each vocabulary, and a test keeps it true (Priority: P2)

A reader of the catalog, or a plugin author, finds each of the eight vocabularies in its catalog row, and the list is the one the code enforces.

**Why this priority**: the catalog is the contract a plugin author would write against. C4 is stale and three rows list nothing.

**Independent Test**: a test compares each type's values with its catalog row's list. It fails when a value is in one but not the other.

**Acceptance Scenarios**:

1. **Given** the catalog and the types, **When** the test runs, **Then** C4, C5, C10, C12, C13, C15, C16 and C55 each list exactly their type's values.
2. **Given** a value added to a type alone, or a row's list edited alone, **When** the test runs, **Then** it fails, naming the row and the value.

---

### User Story 4 - Code that branches on a value is checked by the compiler (Priority: P3)

A maintainer adding a value is told by the compiler every place that branches on that field, instead of a string comparison silently not matching.

**Why this priority**: it keeps a new value from being half-handled, but nothing user-visible changes.

**Independent Test**: no code compares one of the eight values as a string outside the type's own conversion to and from text. The counts before and after are recorded.

**Acceptance Scenarios**:

1. **Given** a pass that decides by tier, evidence kind or binary class, **When** a variant is added, **Then** the build fails until the pass handles it (or the pass states a default on purpose).

### Edge Cases

- **A value accepted but never produced** (`rpmdb-bdb`): whether the type keeps it is decided at plan. Either way no document changes, because nothing produces it.
- **A value set from a variable** (Helm, Haskell, Composer, CocoaPods): the variable becomes the type, or is converted once where it is produced. A conversion that can fail is an error at that point, not a silent default.
- **Tests that build invalid values on purpose** (a test sets the tier to `nonsense-tier`): they change to exercise the refusal instead, or are removed if the type makes them impossible.
- **`declared` and `image` tiers:** kept as values, with no lifecycle phase, as today.
- **An annotation map that holds `waybill:source-mechanism`:** the annotation stays a string on the wire. Its value is typed where readers set it and where passes read it.
- **A plugin's own keys** in the annotation map (`"acme_corp_owner": "Bill"`) are accepted and emitted as today (FR-011). A custom field outside the map, at the component's top level, is ignored on deserialisation, as today; plugins carry their own data in the map.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Each of the eight values has a type whose values are exactly its vocabulary: `evidence_kind`, `sbom_tier`, `binary_class`, `linkage_kind`, `binary_packed`, `confidence`, `buildinfo_status` and the source mechanism. A value outside it cannot be constructed in code.
- **FR-002**: Each value serialises to exactly the text it has today, in every format. Documents are byte-identical.
- **FR-003**: Deserialising a component with a value outside a vocabulary fails in every build profile, with an error naming the value's catalog key (for example `waybill:evidence-kind`, or `waybill:source-mechanism` for the annotation) and the value. *(Amended at analyze: a value's type knows its catalog key, not the struct field holding it.)* An absent value stays absent.
- **FR-004**: The source mechanism is typed where readers set it and where passes branch on it. A pass that only copies the value elsewhere (`waybill:also-detected-via`) may copy the string as is. On the wire it stays the C55 annotation, unchanged.
- **FR-005**: Code that branches on one of the eight values matches on the type. No string comparison of these values remains outside the type's own conversions.
- **FR-006**: The builder's debug-only checks of these values are replaced by the type. `BINARY_EVIDENCE_KINDS` becomes part of it, or is removed. A drift test that still checks something stays.
- **FR-007**: Catalog rows C4, C5, C10, C12, C13, C15, C16 and C55 each list their type's values exactly, and a test fails when a row and its type differ. Catalog edits are documentation; no document changes.
- **FR-008**: A value outside the vocabulary is refused, not accepted under another name such as `other:<name>` (clarified). A later spec may add a namespaced form if a real plugin needs one.
- **FR-009**: No value is renamed, added or dropped from any document. The `declared` and `image` tiers keep having no lifecycle phase.
- **FR-010**: Zero new Cargo dependencies. Test trees use synthetic `waybill-fixture-*` names.
- **FR-011**: Custom data is not refused (clarified). A component whose annotation map holds keys waybill does not define (for example `"acme_corp_owner": "Bill"`) deserialises, and those keys are emitted exactly as today. Only the eight values are checked; the source mechanism's check applies to the value of `waybill:source-mechanism` alone.

### Key Entities

- **A vocabulary type:** one per value. It holds the set of allowed values and converts each to and from its text.
- **The component (both forms):** the readers' entry and the resolved component. Each holds the seven typed fields.
- **The catalog row:** C4, C5, C10, C12, C13, C15, C16, C55. Each lists its vocabulary.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: None of the seven fields is free text on either component form, and no reader or pass sets any of the eight as free text. The source mechanism stays a string inside the annotation map on the wire (FR-004), written only through its typed setter. The counts before and after are recorded.
- **SC-002**: Every committed baseline, the format goldens and the corpus goldens are byte-identical, apart from changes predicted per file (none expected).
- **SC-003**: In a release build, a component with an unknown value in any one of the eight is refused, and a component with known values round-trips to identical text. One test case per value.
- **SC-004**: Each of the eight catalog rows lists exactly its type's values. The check fails when a value is added to a type alone, or removed from a row alone.
- **SC-005**: Mutations of the new logic each fail at least one test: the refusal, each match that replaced a string comparison, and the catalog check. Any survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.

## Assumptions

- **Unknown values are refused; custom keys are not** (FR-008, FR-011, clarified).
- **Nothing deserialises a component today,** so refusing unknown values breaks no existing input. There is no older serialised form to stay compatible with.
- **`source_type`, `npm_role` and `co_owned_by`** are out of scope (clarified); `source_type` needs its own inventory.
- **The annotation-key audit** (#1835 item 2) is a separate spec.
- **Testing practice:**
  - the targeted test subset after each field's change, and the full suite once per batch;
  - the gate before the PR;
  - the corpus on the branch head, dispatched with its branch input;
  - mutations only on new logic.
