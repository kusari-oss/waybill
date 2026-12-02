# Feature Specification: A bootstrap GHC's boot libraries as build-only components

**Feature Branch**: `1679-bootstrap-boot-set`
**Created**: 2026-12-02
**Status**: Draft
**Input**: #1759. Related: spec 1671 (bootstrap boot libraries by compiler role), spec 1674 (the project compiler's whole set), spec 1655 (reachable boot libraries), spec 1653 (boot-library edges), milestone 966 (the boot-library table), spec 1423 (runtime closure).

## Context

A Nix closure that builds GHC from source holds two compilers, both named in C219:
- the project's compiler, for example `ghc-9.10.3`;
- the bootstrap `ghc-binary-*` that built it.

What happens to a compiler's boot libraries depends on which compiler it is:
- **Project compiler:** spec 1674 adds its whole boot set when its output ships.
- **Bootstrap compiler:** spec 1671 marks its boot libraries that are already components as not in the artifact, by compiler role:
  - CycloneDX: `excluded`.
  - SPDX 2.3: `BUILD_TOOL_OF`, plus incoming `BUILD_DEPENDENCY_OF`.
  - SPDX 3: `usesTool` with `scope: build`.
  - C203: `bootstrap-compiler`.

  This spec calls a component carrying these four marks **build-only**. Invariants I12 and I16 call the same marks the non-runtime marker.

  The bootstrap compiler's other boot libraries are not components at all. Spec 1655 adds only those that a present boot library reaches.

So a bootstrap compiler's `Cabal` is absent from the inventory:
- `Cabal@3.10.3.0` of `ghc-binary-9.8.4` on nix-closure-moat, -shellcheck and -slacklinker;
- `Cabal@3.6.3.0` of `ghc-binary-9.2.4` on nix-closure-openai.

OSV publishes HSEC-2026-0006 ("Cabal deletes project source files during configure"; Cabal >=2.2, <3.18.1.0) against both versions (#1759, measured 2026-11-30). A scanner that reads build-only components cannot match an advisory against a component that does not exist.

### Measured on main (`f15877ad`, 2026-12-02)

Probe: `measurements/boot_sets.py`, run as `python3 -I -B`. Output: `measurements/boot-sets.txt`, which records the input sha256s. The table has 1,407 rows (sha256 `de1b9260…`). Every closure golden is on `x86_64-linux`, and each names exactly one bootstrap compiler, which is in the table.

| target | bootstrap compiler | table rows (`all` + linux) | components today | absent | absent but purl held by another component | would be added |
|---|---|---|---|---|---|---|
| nix-closure-moat | ghc-binary-9.8.4 | 37 | 13 | 24 | 14 | 10 |
| nix-closure-openai | ghc-binary-9.2.4 | 35 | 17 | 18 | 5 | 13 |
| nix-closure-shellcheck | ghc-binary-9.8.4 | 37 | 14 | 23 | 10 | 13 |
| nix-closure-slack-web | ghc-binary-9.8.4 | 37 | 17 | 20 | 14 | 6 |
| nix-closure-slacklinker | ghc-binary-9.8.4 | 37 | 13 | 24 | 10 | 14 |
| **total** | | | **74** | **109** | **53** | **56** |

- **Components today:** all 74 present bootstrap boot libraries are `excluded` with C203 `bootstrap-compiler`. This matches spec 1671's own count.
- **Absent, but purl held elsewhere:** in all 53 cases, the holder is a runtime boot library of the project compiler at the identical purl. For example, `mtl@2.3.1`, `stm@2.5.3.1` and `time@1.12.2` ship unchanged in both 9.8.4 and 9.10.3.
- **Would be added:** the absent libraries whose purl no component holds. Every `Cabal` named above is among them. On slack-web, `Cabal@3.10.3.0` is already a component (`excluded`).

Not yet measured, and a research task for the plan:
- (b) where the bootstrap compiler sits in each closure: build inputs only and never in the runtime closure (spec 1423), and which derivations take it as an input (only the project GHC, or also others such as hadrian or a `Setup.hs`);
- (c) whether the bootstrap compiler's `Cabal` library runs at configure time of anything in the closure, or is only part of the bootstrap GHC.

The behaviour below does not depend on (c): either way these components are build-only. What (c) changes is only how the documentation describes the advisory's relevance. Until measured, that description is labelled inference.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A bootstrap compiler's boot set is in the inventory, build-only (Priority: P1)

A security engineer scans a Nix-built Haskell project with `--nix-closure`. The closure builds GHC from source with a `ghc-binary-*` bootstrap compiler. The document lists every boot library of that bootstrap compiler, each marked build-only. A scanner that reads build-only components can therefore match an advisory such as HSEC-2026-0006 against the bootstrap `Cabal`, and a scanner that ignores build-only components sees no new findings.

**Why this priority**: it closes #1759, and it makes the closure document's build-time inventory complete for the compiler that built the project's compiler.

**Independent Test**: scan a synthetic closure with a project GHC and a bootstrap GHC. Every in-table boot library of the bootstrap release appears exactly once, at the table's version, marked build-only in all three formats.

**Acceptance Scenarios**:

1. **Given** a closure whose C219 names `ghc-binary-9.8.4` (in the table) and none of whose components is that release's `Cabal`, **When** it is scanned with `--nix-closure`, **Then** `pkg:hackage/Cabal@3.10.3.0` is a component with C218 `ghc-binary-9.8.4`, CycloneDX scope `excluded`, SPDX 2.3 `BUILD_TOOL_OF`, SPDX 3 `usesTool`/`scope: build`, and C203 `bootstrap-compiler`.
2. **Given** the same closure, where `mtl@2.3.1` is a runtime boot library of the project compiler and also a boot library of the bootstrap release, **When** scanned, **Then** there is one `mtl@2.3.1` component, and it is unchanged: same scope, C218, C203 and edges.
3. **Given** a bootstrap boot library that is already a component (spec 1671), **When** scanned, **Then** it is unchanged.

---

### User Story 2 - Nothing else moves (Priority: P2)

A maintainer regenerates the corpus goldens. The only changes are the added components and what follows from adding them (counts and composition membership). No existing component changes version, scope, tier, C203 or edges, and no document without a bootstrap compiler changes.

**Why this priority**: the closure documents are the competitive surface for this release, so an unexplained change there is a regression.

**Independent Test**: regenerate goldens. Diff them against predictions derived from the measurement table above. Every changed field is explained, and documents not named in the table are byte-identical.

**Acceptance Scenarios**:

1. **Given** a scan without `--nix-closure`, **When** scanned, **Then** the output is byte-identical to before.
2. **Given** a closure whose C219 names no bootstrap compiler, **When** scanned, **Then** the output is byte-identical to before.
3. **Given** a closure whose bootstrap release is absent from the table (C219 `absent-from-table`), **When** scanned, **Then** no component is added for it.

### Edge Cases

- **A purl another component already holds.** This covers the project compiler's runtime boot library, a nixpkgs-built package, or another bootstrap compiler. Nothing is added and that component is unchanged. A runtime component is never re-scoped by this feature.
- **Several bootstrap compilers in one closure.** Each set is added. A library two bootstrap releases ship at one version is one component.
- **Platform rows.** Only rows for `all` and the closure system's family are used. Windows-only rows (`Win32`) are never added on Linux or Darwin.
- **Graph completeness.** An added component is either reachable through the build-only relationships it is given, or carries an orphan reason (spec 1218). The number of unexplained orphans does not rise.
- **Two releases of one library.** A table row whose library the bootstrap compiler ships at a version different from a present component of the same name is a different purl, so it is added.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Under `--nix-closure`, for every bootstrap compiler (`ghc-binary-*`) that C219 names and that milestone 966's table holds, every boot library in that release's rows for the closure's system (`all` plus the system's family) MUST become a component, unless a component already holds its purl. The added component is versioned from the table and carries C218 = the bootstrap compiler's label: the identity a present bootstrap boot library has today.
- **FR-002**: Each added component MUST be marked build-only by compiler role, exactly as spec 1671 marks a present one:
  - CycloneDX `excluded`;
  - SPDX 2.3 `BUILD_TOOL_OF` plus incoming `BUILD_DEPENDENCY_OF`;
  - SPDX 3 `usesTool` with `scope: build`;
  - C203 `bootstrap-compiler`;
  - the same tier as a present bootstrap boot library.
- **FR-003**: A boot library whose purl a component already holds MUST add nothing, and that component MUST be unchanged, whatever its compiler, scope or source (measured: 53 such cases on the corpus, all held by the project compiler's runtime boot libraries).
- **FR-004**: No component that is not marked build-only MUST gain a dependency on an added component. An added component's own dependencies resolve as a present bootstrap boot library's do (spec 1655 R1: one version is one component, so a dependency on a version the project compiler also ships points at that component). *(Amended in planning, research R6: the earlier "in either direction" contradicted spec 1655's existing outward edges, which this feature does not change.)* The document root is the one exception. When spec 1537's graph-top fallback is open (the root has no outgoing scan relationship), the root gains an edge to each added component nothing else targets, as it does for every such component, and that edge is build-typed in both SPDX formats. *(Amended at T014: nix-closure-shellcheck, `measurements/after.md`.)*
- **FR-005**: A bootstrap release absent from the table MUST add nothing. C219 already reports it as `absent-from-table`, and no release MUST be guessed.
- **FR-006**: Output MUST be unchanged:
  - without `--nix-closure`;
  - on a closure whose C219 names no bootstrap compiler;
  - for the project compiler's own boot set (spec 1674).
- **FR-007**: Every added component MUST be accounted for by graph completeness. It is reachable, or it carries an orphan reason. The count of orphans without a reason MUST NOT rise on any golden.
- **FR-008**: Invariants I12 (bootstrap boot libraries carry a non-runtime marker in every format) and I13 MUST hold over the added components on every corpus golden.
- **FR-009**: Before the plan is final, the probe MUST also record (b) and (c) above. Anything not observed MUST be labelled inference. The probe is committed beside this spec and run as `python3 -I -B`, recording the date and input sha256s.
- **FR-010**: Zero new Cargo dependencies.

### Key Entities

- **Bootstrap compiler**: a `ghc-binary-*` release named in C219 that built the project's compiler. It is not part of the shipped artifact.
- **Boot set**: the libraries milestone 966's table lists for a release on a system family, each at a version.
- **Added boot library**: a component created by FR-001, distinguishable from spec 1671's present ones only by having been absent before.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the five closure goldens, exactly the 56 components predicted by the measurement table are added (10, 13, 13, 6 and 14), and no others.
- **SC-002**: A `Cabal` component of the bootstrap release exists on all five closure goldens, marked build-only in all three formats:
  - `Cabal@3.10.3.0` on moat, shellcheck, slack-web (already present) and slacklinker;
  - `Cabal@3.6.3.0` on openai.
- **SC-003**: No component present before changes version, scope, tier, C203, C218 or edges on any golden. Every golden without a bootstrap compiler is byte-identical.
- **SC-004**: Every changed field on the regenerated goldens is matched by a prediction made before the regeneration: 0 mismatches and 0 misses.
- **SC-005**: Invariants I12 and I13 pass on all corpus goldens after regeneration, and the number of orphans without a reason does not rise.

## Assumptions

- **A1.** Milestone 966's table is the authority on what a release ships (FR-005). Nothing is read from the bootstrap compiler's store path at scan time.
- **A2.** A component at the same purl is the same identity whichever compiler built it. FR-003 keeps the existing component, so a runtime component is never demoted.
- **A3.** Boot-library dependency edges for added components are drawn by spec 1653's existing step from its committed table, as for every boot library (research R5, R6).
- **A4.** Waybill does no vulnerability matching. HSEC-2026-0006 motivates the inventory change but is not encoded anywhere.
