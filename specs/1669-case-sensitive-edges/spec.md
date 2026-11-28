# Feature Specification: Dependency edges keep names that differ only in case

**Feature Branch**: `1669-case-sensitive-edges`
**Created**: 2026-11-28
**Status**: Draft
**Input**: #1686 (refs #943). Main-module edges keep one of two Hackage names that differ only in case.

## Background

A stanza declares `build-depends: QuickCheck >=2, quickcheck <3, Text, text`. The scan emits all four components (`pkg:hackage/QuickCheck`, `pkg:hackage/quickcheck`, `pkg:hackage/Text`, `pkg:hackage/text`), but the main module's edges keep one name from each pair:
- `.cabal` reader: `[quickcheck, text]`;
- hpack reader, the same names in `package.yaml`: `[Text, quickcheck]`.

Hackage names are case-sensitive (#943), so two declared dependencies have no edge, and the two readers drop different ones.

**Cause (observed in code, to be confirmed by measurement):** the step that turns a declared dependency name into a component for an edge looks the name up in an index. The index key folds case for every ecosystem except pypi (which uses PEP 503 normalisation). Two names that differ only in case get the same key, and whichever is indexed last wins.

## Clarifications

### Session 2026-11-28

- Q: Does this PR fix every case-sensitive ecosystem the measurement finds, or only Hackage? → A: Every ecosystem the research records as case-sensitive and able to declare a case-differing pair.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Every declared Hackage dependency has its edge (Priority: P1)

An operator scans a Haskell package that declares two dependencies whose names differ only in case. The operator expects an edge from the main module to each, so the graph matches what was declared.

**Why this priority**: a missing edge hides a real dependency from graph consumers, and the two readers disagree about which one is hidden.

**Independent Test**: scan the #1686 fixture through the `.cabal` reader and through the hpack reader, and check that each gives 4 components and 4 main-module edges, the same for both readers and across CycloneDX, SPDX 2.3 and SPDX 3.

**Acceptance Scenarios**:

1. **Given** a `.cabal` stanza declaring `QuickCheck`, `quickcheck`, `Text` and `text`, **When** scanned, **Then** the main module has an edge to each of the four components.
2. **Given** the same four names in `package.yaml`, **When** scanned, **Then** the edges equal those of scenario 1.
3. **Given** a declaration in one case only (negative control), **When** scanned, **Then** its edge is unchanged from `main`.
4. **Given** a declared name that matches a component only when case is folded (`quickcheck` declared, only `QuickCheck` present), **When** scanned, **Then** it resolves as it does on `main`. Whether such a fallback exists on `main` is measured first; the result is recorded and kept.

### User Story 2 - Each ecosystem keys edges by its own name rules (Priority: P2)

A maintainer wants the same defect fixed wherever it can occur, and nothing changed where an ecosystem's registry really ignores case.

**Independent Test**: a per-ecosystem table, each row citing a recorded source for whether names are case-sensitive, and for each case-sensitive ecosystem where a case-differing pair can be declared, a fixture showing both edges.

**Acceptance Scenarios**:

1. **Given** an ecosystem recorded as case-sensitive, **When** a case-differing pair is declared, **Then** both edges are emitted.
2. **Given** an ecosystem recorded as case-insensitive, or pypi, **When** scanned, **Then** resolution is unchanged from `main`.

### User Story 3 - The corpus changes only where measurement explains it (Priority: P3)

**Independent Test**: before and after, over the corpus goldens, record every pair of components in one target whose PURL names differ only in case, and the edges to each. Explain every difference in `measurements/branch.md`.

### Edge Cases

- Both case forms present and both declared: each declaration resolves to its exact-case component.
- Both forms present, only one declared: the declared one gets the edge; the other's edges are unchanged.
- Only a differently-cased component present: today's behaviour is kept (User Story 1, scenario 4).
- Names whose case folding is not ASCII-only: folded exactly as today wherever folding still applies.
- Versioned index keys (name plus version, as some readers use): the name part follows the same rule.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Measurement MUST precede code. On `main`, measure: the #1686 fixture through both readers in all three formats; a case-differing fixture for every other ecosystem that uses the case-folding fallback and can declare such a pair; whether the fold-only match of User Story 1 scenario 4 exists; and the corpus population in User Story 3. Repeat on the branch and explain every difference.
- **FR-002**: For each ecosystem that currently uses the case-folding fallback, the spec's research MUST record whether its names are case-sensitive, with a source (registry documentation, specification, or a recorded observation). No ecosystem's rule may be decided by assumption.
- **FR-003**: For every ecosystem recorded as case-sensitive that can declare a case-differing pair (all of them are in scope for this PR, not only Hackage), edge resolution MUST distinguish names that differ only in case, so each declared name resolves to the component with that exact name when one exists.
- **FR-004**: Case MUST be folded only where the ecosystem's own matching rules fold it, matching how #943 handled minting.
- **FR-005**: pypi's PEP 503 normalisation MUST be unchanged, and every ecosystem recorded as case-insensitive MUST resolve exactly as on `main`.
- **FR-006**: A declared name that today resolves only through case folding MUST keep resolving to the same component.
- **FR-007**: The `.cabal` and hpack readers MUST produce the same edges for the same declarations.
- **FR-008**: Results MUST be parity-equal across CycloneDX, SPDX 2.3 and SPDX 3.
- **FR-009**: Zero new Cargo dependencies.

### Key Entities

- **Declared dependency name**: the name as written in a manifest.
- **Resolution key**: the form a name is compared in when resolving an edge; ecosystem-specific.
- **Ecosystem name rule**: case-sensitive, case-insensitive, or PEP 503, with its recorded source.

## Success Criteria *(mandatory)*

- **SC-001**: The #1686 fixture yields 4 components and 4 main-module edges through each reader, identical between readers and across the three formats. On `main` it yields 2 edges.
- **SC-002**: The single-case negative control is identical to `main`.
- **SC-003**: Every ecosystem row in the research table cites a source; every case-sensitive ecosystem that can declare a pair has a fixture with both edges.
- **SC-004**: Each mutation of the per-ecosystem keying (fold case for Hackage again; stop folding for a case-insensitive ecosystem; drop the fold-only fallback) is killed by at least one test, and an unmutated control passes.
- **SC-005**: Corpus goldens change only on lines the measurement attributes to this rule.
- **SC-006**: One pre-PR gate passes and one PR is opened.

## Assumptions

- The defect is in shared name-to-component resolution, not in either Haskell reader; the readers already emit all four components.
- The corpus may contain no case-differing pair (the hpack targets don't, per #1686). Then the fixtures are the evidence and goldens are unchanged (to be measured).
- Component minting (#943) is already case-correct and is not changed here.
