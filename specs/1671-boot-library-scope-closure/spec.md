# Feature Specification: Scope for GHC boot libraries in closure documents

**Feature Branch**: `1671-boot-library-scope-closure`
**Created**: 2026-11-29
**Status**: Draft
**Input**: Closure documents give GHC boot libraries no CycloneDX scope, including the bootstrap compiler's (#1708). Refs #1696.

## Background

Under `--nix-closure`, no GHC boot library (a component carrying C218
`waybill:boot-library-compiler`) has a CycloneDX `scope`, whichever compiler
shipped it. Measured on the corpus goldens at main `a9a1393` (#1708):

| target | boot libraries | with `scope` | `waybill:sbom-tier` |
|---|---|---|---|
| nix-closure-moat | 25 (ghc-9.10.3) + 11 (ghc-binary-9.8.4) | 0 | `build` on all 36 |
| nix-closure-openai | 26 (ghc-9.6.6) + 14 (ghc-binary-9.2.4) | 0 | `build` on all 40 |

In CycloneDX 1.6 an absent `scope` means `required`. The bootstrap compiler's
`base@4.19.2.0` therefore reads as a required runtime component of the
project, although the bootstrap compiler's libraries are used only to build
the project's compiler. Spec 1655 (#1696) added the boot libraries these
depend on (8 to 12 per target) in the same shape.

These figures were measured at `a9a1393`, before specs 1655 and 1670 landed.
FR-001 re-measures all five closure targets on the current main.

## Clarifications

### Session 2026-11-29

- Q: What scope does a project-compiler boot library get when neither the runtime closure nor the project graph reaches it? → A (superseded below): `excluded`.
- Q: How does a reached project boot library's scope appear? → A: Absent (CycloneDX's default, `required`); it is not written explicitly.
- Correction (measured at plan time, research R2/R3): project-compiler boot libraries are exempt from every scope assignment by milestones 1276/1277 (#1478), and corpus invariant I9 asserts it. GHC links them statically from its own store path, so the runtime closure cannot see them, and `excluded` would be false of them. Q → A: scope only the bootstrap compiler's boot libraries, by compiler role (C218 names a `ghc-binary-*` release); project-compiler boot libraries keep no scope; I9 narrows to the project compiler. The `utf8-string` → bootstrap `base` edge (research R3) is #1751.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Bootstrap boot libraries are not read as runtime (Priority: P1)

A consumer filters a closure document by scope to list what ships with the
project. Today every bootstrap compiler boot library appears as required.
After this feature, a bootstrap compiler's boot libraries carry a scope that
says they are not part of the delivered artifact, in all three formats.

**Why this priority**: it is the reported defect. A required-by-default
`base` from a compiler that never touches the project's output misleads every
scope-based consumer.

**Independent Test**: scan a closure fixture with a project compiler and a
bootstrap compiler. Every boot library whose C218 names the bootstrap compiler
carries the decided scope in CDX, SPDX 2.3 and SPDX 3.

**Acceptance Scenarios**:

1. **Given** a closure with bootstrap compiler `ghc-binary-X`, **When**
   scanned, **Then** every boot library with C218 = `ghc-binary-X` is not in the
   artifact per FR-005, and the three formats agree.
2. **Given** a runtime component has an edge to a bootstrap boot library
   (moat, shellcheck), **Then** that library is still `excluded`: the rule is
   the compiler's role, and the edge is #1751 (research R3).

### User Story 2 - Project boot libraries keep their exemption (Priority: P2)

The project compiler's boot libraries are linked into the artifact statically
from the compiler's store path, so no runtime evidence can see them.
Milestone 1276 exempts them from every non-runtime scope, and that stays.

**Independent Test**: on the same fixture, no project-compiler boot library
carries a scope, and invariant I9 passes for them.

**Acceptance Scenarios**:

1. **Given** a closure fixture with a project and a bootstrap compiler,
   **When** scanned, **Then** every boot library whose C218 names the project
   compiler has no scope in CycloneDX and no non-runtime typing in SPDX.

### User Story 3 - Nothing else moves (Priority: P1)

A consumer relying on boot library identities, versions, C218/C219 and edges
sees them unchanged. Documents without a closure or without a GHC are
byte-identical.

**Independent Test**: diff corpus goldens and fixtures against main,
excluding scope and lifecycle fields.

**Acceptance Scenarios**:

1. **Given** any closure document, **Then** every boot library's purl,
   version, C218, C219 value and edges equal main's.
2. **Given** a non-closure Haskell scan or a closure with no GHC, **Then** the
   document is byte-identical to main.

### Edge Cases

- **One closure, several project compilers**: each boot library follows the
  rule for its own C218 compiler.
- **A library shipped by both the project and the bootstrap compiler at the
  same version**: not observed. Spec 1653 measured that no PURL is shared by
  two compilers (its research R4); C218 carries one compiler per component.
- **A bootstrap boot library a runtime component depends on** (moat,
  shellcheck: `utf8-string` → bootstrap `base`): still `excluded`; its incoming
  dependency edges become build-typed in SPDX, as for every excluded member;
  the edge set itself does not change (FR-009). The edge itself is #1751 (research R3).
- **The compiler derivation `pkg:generic/ghc`**: already scoped by the closure
  tier (excluded on shellcheck and slacklinker). The rule for boot libraries is
  consistent with it, and it is not changed here.

## Requirements *(mandatory)*

### Functional Requirements

**Measurement, before any design (recorded next to the spec, re-runnable):**

- **FR-001**: On current main, over all five closure corpus targets and one
  synthetic closure fixture, record for each boot library: its C218 compiler;
  whether that compiler is the project's or a bootstrap one (C219 keys); its
  CycloneDX scope, SPDX 2.3 relationship / lifecycle typing and SPDX 3 lifecycle
  scope; its `waybill:sbom-tier`; whether it is in the runtime closure (spec
  1423); and whether anything in the project's dependency graph reaches it.
- **FR-002**: Record how the closure tier already scopes other build-only
  components, including the compiler derivation, so the new rule matches what
  exists.
- **FR-003**: Keep the measurement as a committed, re-runnable script with its
  dated output. The script reads emitted documents only; it does not re-parse
  what waybill parses.

**Decision, from the measurement:**

- **FR-004**: Native fields first (Principle V): CycloneDX `scope` and SPDX
  lifecycle and relationship types are used before any new `waybill:*` row. If
  a row is needed, its catalog entry and extractors land together.
- **FR-005**: A bootstrap compiler's boot libraries (C218 names a
  `ghc-binary-*` release) are not in the artifact: CycloneDX `excluded`,
  decided by compiler role, not by graph reachability, because the measured
  graph reaches some of them only through an edge research R3 suspects is
  wrong. The decision is recorded on each as its own C203 value.
- **FR-006**: Project-compiler boot libraries keep milestone 1276's
  exemption: no scope is assigned, and invariant I9 continues to assert that
  for them. I9's population narrows to exclude bootstrap boot libraries.
- **FR-007**: SPDX 2.3 and SPDX 3 follow the CycloneDX decision so all three
  formats agree under the parity check.
- **FR-008**: The pass only assigns to bootstrap boot libraries that carry no
  scope; it never removes or overrides one.

**Boundaries:**

- **FR-009**: No boot library's purl, version, C218/C219 value or edges
  change. Whether each compiler's whole boot-library set should be components
  is #1709 and out of scope.
- **FR-010**: Non-closure documents and closure documents with no GHC are
  byte-identical to main.
- **FR-011**: Zero new Cargo dependencies; no scan-time network access.

### Key Entities

- **Boot library**: a component carrying C218; attributes are its compiler,
  that compiler's role (project or bootstrap), scope, tier, runtime-closure
  membership and graph reachability.
- **Compiler role**: project or bootstrap, read from C219's compilers and the
  closure's compiler set.
- **Measurement record**: the dated, re-runnable per-library table behind the
  decision.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On every closure corpus golden, 0 bootstrap boot libraries read
  as required (absent scope).
- **SC-002**: On every closure corpus golden, 0 project-compiler boot
  libraries carry a scope, and I9 passes.
- **SC-003**: The three formats agree on every boot library's scope under the
  parity check, on the fixture and on all five closure goldens.
- **SC-004**: 0 boot library purls, versions, C218/C219 values or edges
  change across all closure goldens.
- **SC-005**: Non-closure goldens are byte-identical, and closure goldens
  change only in scope and lifecycle fields explained by the measurement.
- **SC-006**: A mutation that leaves bootstrap boot libraries unscoped makes at
  least one test fail; reverting it makes them pass.

## Assumptions

- The five closure corpus targets (moat, openai, shellcheck, slack-web,
  slacklinker) are the corpus population.
- "Runtime closure" means spec 1423's runtime scope as already computed.
- Corpus goldens are regenerated only through the `public-corpus.yml`
  dispatch, excluding the #1738 element in `hpack-hs-temporal-sdk/spdx-3.json`.
- #1707 (compiler advisory identity) and #1709 (whole boot-library sets) are
  separate.
