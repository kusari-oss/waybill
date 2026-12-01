# Feature Specification: Dependency edges resolve within the declaring lockfile

**Feature Branch**: `1676-per-lockfile-edges`
**Created**: 2026-12-01
**Status**: Draft
**Input**: #1761.

## Context

A lock entry names its dependencies by bare name: Cargo writes `"waybill-fixture-shared"` whenever its lock holds one version, and npm, yarn, pnpm and bun do the same. When one scan reads two lockfiles of one ecosystem that pin different versions of a shared name, those names are resolved through a scan-wide `(ecosystem, name)` index, where whichever entry was inserted last wins. A dependent's edge then lands on the other lockfile's version.

The version the dependent's own lockfile pins loses its incoming edge, and the document labels it `dead-lockfile-entry`, which asserts that nothing in its lockfile uses it. #1761 reproduces two shapes on main at `325fcec2`:

- **Cargo, dependent in one lockfile only.** `waybill-fixture-app`'s root `Cargo.lock` resolves `waybill-fixture-shared` to 1.0.0, and its edge goes to 2.0.0 from `tools/helper/Cargo.lock`. 1.0.0 becomes `dead-lockfile-entry`.
- **npm, dependent in both.** `waybill-fixture-mid@1.0.0` appears in `web/yarn.lock` (shared at 1.0.1) and `docs/package-lock.json` (shared at 1.0.2). The two entries merge into one component, as they should, but it keeps one lockfile's edges and one source file. 1.0.1 ends up attached to the root, or orphaned in other arrangements.

This is the same defect class #910 fixed for Pants resolves. There, a scope-qualified index is consulted before the flat one, because a bare name is ambiguous across resolves. Here the scope is the lockfile that declared the name.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The extent is measured (Priority: P1)

A maintainer gets a committed record of three things before any code changes:
- which readers emit bare-name dependencies, and how each is resolved today;
- how many public corpus targets the defect touches;
- which edges and orphan reasons would change.

**Why this priority**: the fix changes edge resolution for several ecosystems at once, and every golden it moves must be explained in advance.

**Independent Test**: re-running the committed probe on the recorded inputs reproduces the recorded counts.

**Acceptance Scenarios**:

1. **Given** the readers on main, **When** they are surveyed, **Then** the record lists every reader whose lock entries name dependencies without a version, the ecosystem it emits, and whether those names are resolved per lockfile or scan-wide today, citing the code line. The survey works from the readers themselves, not from a list.
2. **Given** the public corpus, **When** the probe runs, **Then** it lists every target with two or more lockfiles of one ecosystem that pin different versions of a shared name. For each such target it counts the edges that today resolve to a version the declaring lockfile does not pin.
3. **Given** the same targets, **Then** the record counts the components whose `dead-lockfile-entry` reason (or attachment to the root) would change.

### User Story 2 - An edge goes to the version its own lockfile pins (Priority: P1)

A scanner user with a monorepo of several lockfiles gets edges that point at the versions each dependent's own lockfile resolves. "Which package pulls in X@v" then has the right answer, and so does reachability for a vulnerable version.

**Why this priority**: this is the defect.

**Independent Test**: #1761's cargo fixture: `waybill-fixture-app → waybill-fixture-shared@1.0.0`, with 2.0.0 reached from `waybill-fixture-helper` and neither orphaned, in all three formats with the parity check.

**Acceptance Scenarios**:

1. **Given** two lockfiles pinning different versions of a shared dependency, and a dependent in only one of them, **When** scanned, **Then** the dependent's edge goes to its own lockfile's version, and that version is not `dead-lockfile-entry`.
2. **Given** a dependency name the declaring lockfile does not hold, **When** scanned, **Then** the edge resolves as it does today (scan-wide), so cross-lockfile references that resolve today still resolve.
3. **Given** a single lockfile, or several lockfiles that agree on every shared name, **Then** the output is byte-identical to main.

### User Story 3 - A component two lockfiles share keeps both lockfiles' edges (Priority: P2)

When the same package at the same version appears in two lockfiles, it is one component that carries the union of its dependencies as each lockfile resolves them, and lists every lockfile in `waybill:source-files`.

**Why this priority**: this is #1761's second shape. Without it, US2 alone still drops one lockfile's edges at the merge.

**Independent Test**: #1761's npm fixture: `waybill-fixture-mid@1.0.0` depends on both `waybill-fixture-shared@1.0.1` and `@1.0.2`, its source files list `web/yarn.lock` and `docs/package-lock.json`, and neither shared version hangs off the root.

**Acceptance Scenarios**:

1. **Given** one `(name, version)` in two lockfiles whose dependencies resolve differently, **When** scanned, **Then** the merged component has an edge to each lockfile's resolution and lists both lockfiles.
2. **Given** the same, where both lockfiles resolve the dependency identically, **Then** there is one edge, not two.

### Edge Cases

- **A lockfile pinning two versions of one name.** Cargo writes `"name version"` when its lock holds more than one version (m087). That form already carries the version and must keep resolving exactly as today.
- **Pants resolves (#910).** A resolve-scoped entry keeps its resolve scope. Lockfile scope must not override or weaken it.
- **Case rules (spec 1669).** An exact, case-sensitive match within the lockfile comes first, then a folded one, in the order spec 1669 set for the scan-wide indexes.
- **The root or main module.** Edges from a main module to its direct dependencies resolve within the lockfile that governs it, where one is known. A main module with no lockfile resolves as today.
- **One lockfile per directory but several ecosystems in it.** The scope is per lockfile and per ecosystem, never per directory alone.
- **Lockfiles under an excluded path** (`--exclude-path`) contribute nothing, as today.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The probe MUST be committed beside the spec, run as `python3 -I -B`, and record the run date and the sha256 of every input. It MUST read lockfiles and committed goldens, labelling anything read from waybill output as such.
- **FR-002**: Every count in the spec, plan or record MUST come from the probe or the reader survey (US1).
- **FR-003**: A dependency name in a lock entry MUST resolve first against the entries of the lockfile that declared it, applying spec 1669's case rule for the ecosystem. If no entry of that lockfile matches, it MUST resolve as it does today.
- **FR-004**: When entries from several lockfiles merge into one component, the component MUST carry the union of their resolved edges, with no duplicates, and list every contributing lockfile in `waybill:source-files`.
- **FR-005**: No PURL or version may change. No edge that today resolves within a single lockfile may change.
- **FR-006**: Pants resolve scoping (#910) MUST be unchanged and MUST take precedence where both apply.
- **FR-007**: Orphan reasons (`dead-lockfile-entry`, root attachment) may change only on components the US1 record lists.
- **FR-008**: The three formats MUST agree. Every fixture this spec adds MUST pass the parity check.
- **FR-009**: The per-lockfile lookup MUST be mutation-tested. Resolving scan-wide again, or dropping the merged component's second lockfile's edges, must each fail a test.
- **FR-010**: Zero new Cargo dependencies.

### Key Entities

- **Lock scope**: the lockfile an entry came from, plus its ecosystem. It is the unit within which a bare dependency name is unambiguous.
- **Lock entry**: one package as one lockfile records it, with its dependency names.
- **Outcome record**: `measurements/` in this spec directory, holding the probe, the reader survey, the per-target counts and their sha256s.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On #1761's cargo fixture, the dependent's edge points at its own lockfile's version. On main it points at the other lockfile's.
- **SC-002**: On #1761's npm fixture, the shared component has edges to both lockfiles' resolutions and lists both lockfiles. On main it has one of each.
- **SC-003**: On fixtures with a single lockfile, or with lockfiles that agree, the edge set equals main's, asserted in-test as an exact set. Byte-identity of whole documents is verified on the corpus by SC-004: every target the US1 record does not list is unchanged.
- **SC-004**: Corpus goldens change only on the targets the US1 record lists, and only in the edges and orphan reasons it predicts. They are regenerated through the `public-corpus.yml` dispatch.
- **SC-005**: Re-running the committed probe reproduces every count in the record.

## Assumptions

- "Lockfile" means any file a reader treats as a resolved lock: `Cargo.lock`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `bun.lock`, and the pip, gem, composer and Go equivalents the survey finds. The survey (US1-1) decides the final list.
- An entry's lockfile is the one it already records as its source file; no reader needs a new kind of evidence.
- The public corpus targets and pins are those on main at the time of measurement.
- Fixtures use synthetic `waybill-fixture-*` names.
- One gate, one PR.
