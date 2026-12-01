# Feature Specification: CycloneDX compositions cover every ecosystem and agree with graph completeness

**Feature Branch**: `1677-cdx-compositions`
**Created**: 2026-12-01
**Status**: Draft
**Input**: #1765, #1766. Related: #871 (closed, milestone 866), #1339.

## Clarifications

### Session 2026-12-01

- Q: SPDX 3 dependency-claims share CycloneDX's covered-ecosystem list (m1069). Should they follow the extended coverage, or should the list be split so SPDX 3 is unchanged? → A: SPDX 3 follows; one decision serves both formats (FR-010).
- Q (implementation checkpoint, T006): the closure read-gap codes (`closure-declarations-unconsulted`, `closure-contents-unread`) name no ecosystem. Should they affect per-ecosystem `assemblies`? → A: yes, all of them: either code makes every ecosystem in that document not `complete`, because an unread member's ecosystem is unknown (same reasoning as milestone 1278's root claim). Recorded in research R3.
- Q (T006): should the closure read-gap codes also withhold the per-ecosystem `dependencies` claim (and SPDX 3 dependency-claims)? → A: yes. In a document carrying either code, no ecosystem's `dependencies` is `complete`. This extends milestone 1278, which withheld only the root claim (FR-006).
- Q (T006): keep the default evidence rule for ecosystems outside today's nine (a non-project `source`/`deployed`/`build` component)? → A: yes.
- Amended at planning (research R5): the SPDX 2.3/3 E1 `compositions` annotation carries the same `complete_ecosystems` list and follows it, for the same reason (FR-008).

## Context

CycloneDX `compositions` is where a document states how complete its inventory (`assemblies`) and its dependency graph (`dependencies`) are. It is the native field, the one standards-aware consumers read instead of `waybill:*` annotations (Principle V).

Two defects, both reproduced on main at `325fcec2`:

- **#1765: hackage is never covered.** Composition records are produced only for a fixed list of ecosystems: deb, apk, pypi, npm, golang, cargo, gem, maven and rpm. Hackage is not on it, so in a hpack project with a nixpkgs-resolved closure, 0 of 66 non-root hackage components appear in any composition. Every other ecosystem outside the list (composer, dart, cocoapods, hex, nuget, swift, conan, ...) is in the same position.
- **#1766: `assemblies: complete` over unresolved declarations.** An ecosystem is put on that list as soon as any of its entries is source-tier, and a first-party main module is source-tier. A `pyproject.toml` with two dependencies and no lockfile therefore gets `assemblies: complete` for pypi. Its two dependencies are design-tier `@unresolved` declarations, and the same document says `waybill:graph-completeness-reason = transitive-edges-unresolvable: pypi`.

The `dependencies` half was fixed by milestone 866 (#871): it is all-or-nothing per ecosystem, decided once (`dependency_claims`, milestone 1069) so that SPDX 3's dependency-claims read the same answer. `assemblies` was not touched, and the ecosystem list both halves start from was not either.

#1339 is the same shape for dependency-claims (a `complete` claim on a component whose manifest was reported partial). It is not in scope here, except that the shared rule must not make it worse.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The disagreement is measured (Priority: P1)

Before any code changes, a maintainer gets a committed record of:
- how compositions are built today: which ecosystems are covered and where that list comes from, which signal sets each aggregate, and how that compares with the SPDX 3 completeness path and with `waybill:graph-completeness-reason`. Every case in which they can disagree is listed;
- per corpus golden and per ecosystem: the aggregates emitted, the components each one covers against the ecosystem's component count, and the document's graph-completeness reason.

**Why this priority**: every golden this changes must be explained in advance, and the cases where the fields disagree must be enumerated from the code, not from the two issues.

**Independent Test**: re-running the committed probe on the recorded inputs reproduces the recorded counts.

**Acceptance Scenarios**:

1. **Given** main, **When** the code is surveyed, **Then** the record names every place the covered-ecosystem list and each aggregate are decided, citing the line. It also lists each graph-completeness reason code with whether it implies that the ecosystem's inventory may be missing members, or only that its edges may be.
2. **Given** every public corpus golden, **When** the probe runs, **Then** it reports, per document: the components in no composition (the root excepted); the ecosystems marked `assemblies: complete` that the document's graph-completeness reason names; and, per ecosystem, the aggregates and covered/total counts.

### User Story 2 - Every ecosystem is covered (Priority: P1)

A consumer reading `compositions` finds every component of the document, except the root, in some composition, with an aggregate that says what is known about it. Hackage components in a Haskell project are covered the same way npm or cargo components are.

**Why this priority**: this is #1765. Silence for one ecosystem, in a document that speaks for the others, reads as a gap in the scan.

**Independent Test**: a hpack-only Haskell fixture and a hpack fixture with a resolved closure each have every non-root hackage component in a composition, in all three CycloneDX runs of the test, and the document passes CycloneDX schema validation.

**Acceptance Scenarios**:

1. **Given** a document with components of any ecosystem, **When** emitted, **Then** every non-root component is listed in at least one composition's `assemblies`, and in either a `complete` composition's `dependencies` or the `unknown` record's.
2. **Given** an ecosystem that is on today's covered list and whose output the record does not list as changing, **Then** its composition records are unchanged.

### User Story 3 - `assemblies` never claims more than the document knows (Priority: P1)

A consumer is never told that an ecosystem's inventory is complete when the same document says that ecosystem's dependencies could not be resolved.

**Why this priority**: this is #1766. Of two fields in one document, the native one gives the stronger answer, and it is the wrong one.

**Independent Test**: the pyproject-without-lockfile fixture has no `assemblies: complete` record for pypi. Its pypi components sit under `incomplete` or `unknown`, and a corpus invariant finds no document in which an ecosystem is `assemblies: complete` while the document's reason names it.

**Acceptance Scenarios**:

1. **Given** an ecosystem with at least one design-tier component whose transitive dependencies were not resolved, and at least one resolved component other than a first-party main module, **When** emitted, **Then** its `assemblies` aggregate is `incomplete`.
2. **Given** the same, where no component of the ecosystem other than first-party main modules is resolved, **Then** its `assemblies` aggregate is `unknown`.
3. **Given** an ecosystem that the graph-completeness reason names under a code the record classifies as inventory-affecting, **Then** its `assemblies` aggregate is not `complete`.
4. **Given** an ecosystem whose components all come from a lockfile, an installed-package database or a build closure, and which no reason code names, **Then** its `assemblies` aggregate is `complete`.

### Edge Cases

- **First-party main modules only, no declared dependencies.** The ecosystem's inventory is known and empty beyond the project, so it is `complete`.
- **Mixed: a lockfile plus a leftover design-tier declaration.** For example, a lockfile together with a `pyproject` range it does not pin. The ecosystem is `incomplete`, because one declaration was not resolved.
- **An ecosystem degraded for edges only.** A reason code the record classifies as edge-only changes `dependencies` (as milestone 866 does today), not `assemblies`.
- **`pkg:generic` and file-tier components.** `pkg:generic` packages are an ecosystem like any other. File-tier components (`waybill:component-tier = file`, unattributed files) are their own group, `unknown` in both `assemblies` and `dependencies`, because waybill makes no claim that the file inventory is exhaustive (research R2).
- **The root.** It stays in the trailing target record and its m1069 root claim, unchanged.
- **Split documents** (`--split`). Each document's compositions are computed from that document's own components and reasons.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The probe MUST be committed beside the spec, run as `python3 -I -B`, and record the run date and the sha256 of every input. It MUST read committed goldens and label what it reads as waybill output.
- **FR-002**: Every count in the spec, plan or record MUST come from the probe or the code survey (US1).
- **FR-003**: Every ecosystem with at least one non-root component MUST get composition records. No non-root component may be absent from every composition's `assemblies`.
- **FR-004**: `assemblies` MUST be decided by one rule, applied to every ecosystem:
  - `complete` when both hold:
    - no reason code the record classifies as inventory-affecting names the ecosystem. That includes `transitive-edges-unresolvable` through a design-tier declaration whose transitive dependencies went unresolved. The closure read-gap codes name no ecosystem and count as naming every one;
    - either the ecosystem has no components besides the root and first-party main modules, or it has **inventory evidence**: an entry that enumerates the whole ecosystem, by that ecosystem's rule (research R3), where a first-party main module never counts;
  - otherwise `incomplete` when at least one component other than a first-party main module is resolved;
  - otherwise `unknown`.

  If the US1 probe finds a versionless component that is not design-tier, how this rule treats it is decided and recorded before implementation. If it finds none, the rule needs no separate case.
- **FR-005**: FR-004's rule MUST read the signal that feeds `waybill:graph-completeness-reason` (the reason codes), not a second computation of it, so that the two cannot diverge by construction.
- **FR-006**: `dependencies` MUST keep milestone 866's rule: all-or-nothing per ecosystem, decided once and shared with SPDX 3's dependency-claims. A component outside a `complete` dependencies claim goes in the `unknown` record. In addition (decided at T006), a document carrying a closure read-gap code makes no ecosystem's `dependencies` `complete`.
- **FR-007**: A corpus invariant MUST assert, for every golden, that no ecosystem is `assemblies: complete` while the document's graph-completeness reason names it under an inventory-affecting code, and that no non-root component is in no composition.
- **FR-008**: No component, version, PURL, edge or annotation may change, with two exceptions. CycloneDX `compositions` changes, and so does its SPDX carrier, the E1 `compositions` annotation in SPDX 2.3 and SPDX 3, whose `complete_ecosystems` lists the ecosystems whose `assemblies` is `complete` (research R5). SPDX 3 dependency-claims change per FR-010.
- **FR-009**: The documents MUST pass CycloneDX schema validation.
- **FR-010**: SPDX 3's dependency-claims MUST follow the extended coverage. They are decided from the same covered-ecosystem list and the same `dependency_claims` decision as CycloneDX's `dependencies` (milestone 1069, spec 1654), so the two formats keep one answer. SPDX 3 output changes only in dependency-claims for newly covered ecosystems, and only where the US1 record predicts. Nothing else in SPDX 2.3 or SPDX 3 changes beyond FR-008's E1 annotation.
- **FR-011**: The shared rule MUST be mutation-tested. Each of these must fail a test: marking an ecosystem with an unresolved design-tier component `complete`; dropping an ecosystem from coverage; ignoring an inventory-affecting reason code.
- **FR-012**: Zero new Cargo dependencies.

### Key Entities

- **Ecosystem coverage**: for one ecosystem in one document, the `assemblies` aggregate (FR-004), the `dependencies` claim (FR-006), and the components each covers.
- **Inventory-affecting reason**: a graph-completeness reason code that implies an ecosystem may be missing members, not only edges. The classification is recorded in US1.
- **Outcome record**: `measurements/` in this spec directory, holding the probe, the code survey, the per-golden table and their sha256s.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the hpack fixture with a resolved closure, every non-root hackage component is in a composition. On main, none of them is (0 of 66 in #1765's reproduction).
- **SC-002**: On the pyproject-without-lockfile fixture, pypi is not `assemblies: complete`. On main it is.
- **SC-003**: Across every corpus golden, 0 non-root components are in no composition, and 0 ecosystems are `assemblies: complete` while an inventory-affecting reason names them. Both are checked by the FR-007 invariant.
- **SC-004**: Corpus goldens change only in CycloneDX `compositions`, the SPDX E1 `compositions` annotation (FR-008) and SPDX 3 dependency-claims (FR-010), and only on the documents and ecosystems the US1 record predicts. They are regenerated through the `public-corpus.yml` dispatch.
- **SC-005**: Re-running the committed probe reproduces every count in the record.

## Assumptions

- "Resolved" means the component's version came from a lockfile, an installed-package database, a build closure or a binary, not from a declaration. "Design-tier" and "versionless" mean what the `sbom-tier` and `waybill:unresolved-reason` annotations already say.
- A first-party main module is not evidence that the ecosystem's inventory is complete. Today it is, through the "any source-tier entry" rule, and that is #1766.
- Withdrawing `complete` claims lowers quality-score credits that were earned by the overclaim (#871's "known cost"). The record states which documents lose a `complete` claim. The cost is accepted, not optimised for.
- #1339 (a component's dependency-claim against a partial hpack read) is not fixed here. If the record shows that FR-004's rule would also settle it, that is noted for #1339 rather than folded in.
- Fixtures use synthetic `waybill-fixture-*` names: a hpack-only project, hpack plus a resolved closure (the closure stubbed as in the existing closure tests), and a `pyproject.toml` with no lockfile.
- One gate, one PR.
