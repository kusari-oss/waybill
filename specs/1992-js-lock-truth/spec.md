# Feature Specification: A JavaScript project's document says what its manifests and lockfiles say, in every read order: an exact version declared without a lockfile is the component's version, a project without a lockfile contributes the same components and the same completeness claim whatever order the scan reads projects in, and a dependent points at the version its lock entry names (#2111, #1874, #1773, #1875)

**Feature Branch**: `1992-js-lock-truth`
**Created**: 2026-12-22
**Status**: Draft
**Input**: User description: the npm, yarn (v1 and Berry) and pnpm readers.
- **No lockfile:** a `package.json` with no lockfile beside it.
- **Two versions of one name:** in one `yarn.lock` or `pnpm-lock.yaml`.
- **A file component for a project's `package.json`** (#1875), decided in clarify.

Out of scope:
- the subject's reach (spec 1972 FR-008; #1782, closed as by design);
- `package-lock.json` v1 (#1848, fixed by #1872);
- yarn Berry `workspace:` entries (#1335, fixed by #2063).

## Measured starting point (main `a24256a45`, 2026-12-22)

Run on main before this spec was written. The probe is `measurements/js-probe.sh` over `measurements/trees/`, and its output is in `measurements/specify-time.md`. Each tree is scanned `--offline` with a fresh `HOME`. The trees are synthetic (`waybill-fixture-*`), written from the reproductions on #2111, #1874 and #1773. Re-derive at plan time.

| Tree | What it holds | C104 | What the document says |
|---|---|---|---|
| `exact` | one `package.json`, no lockfile: `1.4.0`, `=2.0.1`, `^3.0.0`, `latest`, `4.x` | partial | **every dependency is versionless,** including `1.4.0` and `=2.0.1`; all design tier, with C151 |
| `exact-pip` (control) | `requirements.txt`: `==1.4.0`, `>=3.0` | partial | `pkg:pypi/waybill-fixture-exact@1.4.0`; the range versionless. pip keeps an exact pin and npm does not |
| `order-a` | `a-legacy/` (`package.json` only; declares `waybill-fixture-old ^1.0.0`) and `b-web/` (package-lock v3) | partial | `waybill-fixture-old` is present (design tier), and `legacy -> old` |
| `order-b` | the same, renamed so the lockfile-less project is read second | **complete** | **no `waybill-fixture-old`.** Legacy carries `waybill:unresolved-declared-dep`, and npm's composition claims `complete`. Also a file component for `b-legacy/package.json` (#1875) |
| `workspace` (control) | a root with `workspaces: ["packages/*"]` and package-lock v3; a member with no lockfile | complete | the member resolves through the root's lock (`member -> dep@2.1.0`). Also a file component for the member's `package.json` (#1875) |
| `two-yarn1` | yarn v1: `a@1.0.0` depends on `shared "1.0.0"`; the lock holds `shared@1.0.0` and `shared@^2.0.0` (2.0.0) | partial | **`a -> shared@2.0.0`,** though its entry says 1.0.0; `shared@1.0.0` is marked `dead-lockfile-entry` |
| `two-berry` | the same in Berry format (`shared: "npm:1.0.0"`) | partial | **`a -> shared@2.0.0`** |
| `two-pnpm` | pnpm v9: the importer has `shared` 1.0.0; the snapshot `a@1.0.0` has `shared: 2.0.0` | partial | `a -> shared@2.0.0` (right); **the root `-> shared@2.0.0`,** though its importer says 1.0.0 |
| `two-pnpm-swap` | the importer 2.0.0, the snapshot 1.0.0 | complete | right on both edges |
| `two-npm` (control) | package-lock v3, nested `a/node_modules/shared` 1.0.0, top-level `shared` 2.0.0 | complete | right on both edges |
| `member-pnpm` (added at analyze) | pnpm workspace: the root importer has `shared` 2.0.0, the `packages/member` importer 1.0.0 | partial | **the member `-> shared@2.0.0`,** though its importer says 1.0.0 |
| `member-npm` (added at analyze) | package-lock v3 workspace: top-level `shared` 2.0.0, `packages/member/node_modules/shared` 1.0.0 | complete | the member `-> shared@1.0.0` (right); **the root `-> shared@1.0.0` and `-> shared@2.0.0`,** though it declares only 2.0.0 |

What the measurements and the code say:
- **#2111:** npm's no-lockfile path builds every declaration without a version, though other readers keep an exact pin (`exact-pip`).
- **#1874:** a lockfile-less project resolves its declarations against another project's lockfile only when another project with a lockfile was read before it, even an unrelated sibling. A declaration the lockfile does not hold is then dropped, and the completeness claim stays `complete`. That claim is false.
- **#1773:**
  - yarn v1 and Berry keep only the name of each dependency of a lock entry;
  - the root's dependencies carry a version only from `package-lock.json`;
  - a bare name then resolves to one version of that name, whichever the lock lists last.

  So npm's own lock is right and yarn's and pnpm's are not.

## Clarifications

### Session 2026-12-22

- Q: When may a project without a lockfile resolve through another project's lockfile? → A: Only as a declared workspace member of it (an enclosing project's `workspaces` pattern matches its directory); otherwise it contributes its own declarations as design-tier components, in every read order (A2).
- Q: What does npm's completeness claim say when a declared dependency resolves to nothing? → A: `partial`, with a C104 reason naming the unresolved declared dependencies, and npm's CycloneDX composition `incomplete` to match (FR-004).
- Q: Should an exact npm version declared without a lockfile become the component's version? → A: Yes: `1.4.0`, `=1.4.0` and `v1.4.0`, prereleases and build metadata included, at the design tier with the requirement recorded; ranges, tags and wildcards stay versionless (A1).
- Q: Is #1875 (a lockfile-less `package.json` also reported as a file component) in scope? → A: Yes: a `package.json` that a reader has taken as a project is not also a file component. It appears in `order-b` only, so US2's equal documents need it; closes #1875 (A4, FR-009).

### Session 2026-12-22 (implement time)

- Q: A workspace member declares a sibling member (pnpm-vue-core: 33 such names, recorded as unresolved by C115 with no edge, though both siblings are in the document). Resolve it, exclude it from FR-004's count, or count it? → A: Resolve it: it becomes an edge to the sibling member's main module, and only names nothing resolves count for FR-004 (FR-011).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A project's declared exact version is in the document (Priority: P1)

An operator scans a JavaScript project that pins `"waybill-fixture-exact": "1.4.0"` and has no lockfile. The document lists the package with no version, so nobody can tell from it which release the project asked for.

**Why this priority**: A pinned version is the only version the project states. Without it a vulnerability match has nothing to match, though the same pin in a Python `requirements.txt` gives a versioned component.

**Independent Test**: The probe's `exact` tree.

**Acceptance Scenarios**:

1. **Given** a `package.json` with no lockfile declaring `1.4.0`, `=2.0.1` or `v2.0.1`, **When** it is scanned, **Then** each component has that version, at the design tier, with its declared requirement still recorded (A1).
2. **Given** a range, a tag or a wildcard (`^3.0.0`, `latest`, `4.x`), **Then** the component stays versionless, as today.

---

### User Story 2 - A project without a lockfile gives the same document in every read order (Priority: P1)

An operator scans a repository with two JavaScript projects, one with a lockfile and one without. Renaming a directory changes the document: in one order a dependency disappears and npm's dependency list is claimed complete.

**Why this priority**: A document that changes with directory names is not a description of the project. A claim of completeness that hides a dropped dependency is a false statement.

**Independent Test**: The probe's `order-a` and `order-b` trees give equal documents, apart from their own directory names.

**Acceptance Scenarios**:

1. **Given** a lockfile-less project beside an unrelated project with a lockfile, **When** scanned in either order, **Then** its declarations are design-tier components in both orders (A2).
2. **Given** a declared workspace member with no lockfile, under a root whose lockfile covers it (`workspace`), **Then** it resolves through the root's lockfile, as today, in every order.
3. **Given** a declaration that resolves to no component, **Then** npm's claim is not `complete` (FR-004).
4. **Given** a lockfile-less project's `package.json`, **Then** it is the project's component and not also a file component, in every read order (FR-009).

---

### User Story 3 - A dependent points at the version its lock entry names (Priority: P1)

An operator scans a yarn or pnpm project whose lock holds two versions of one package, because two dependents need different ones. In the document, both dependents point at the same version, and the other version is called a dead lockfile entry.

**Why this priority**: The dependency graph is the point of the document. An edge to the wrong version is a false statement, and the version a vulnerable dependent actually uses is the one that goes missing.

**Independent Test**: The probe's `two-yarn1`, `two-berry` and `two-pnpm` trees.

**Acceptance Scenarios**:

1. **Given** a yarn v1 or Berry lock where `a@1.0.0` depends on `shared` at `1.0.0` and the lock also holds `shared` at 2.0.0, **When** scanned, **Then** `a -> shared@1.0.0`, and `shared@1.0.0` is not called a dead entry (A3).
2. **Given** a pnpm lock whose importer gives the root `shared` at 1.0.0, **Then** the root `-> shared@1.0.0`.
3. **Given** a dependency the lock has a single version of, **Then** the edge is as today.
4. **Given** npm's `package-lock.json`, **Then** the edges are as today (`two-npm`).
5. **Given** a workspace member and its root that need different versions of one name (`member-pnpm`, `member-npm`), **Then** each points at the version its own lock record names, and neither gains an edge to the other's version (FR-010).

---

### Edge Cases

- **A range that no lock entry's key matches exactly** (a yarn v1 key `shared@^1.0.0, shared@^1.2.0`): resolved through the key list, not the first key.
- **A Berry `npm:` alias, or a `patch:`/`portal:` protocol:** resolved by the lock entry's own resolution; anything else falls back as today (A3).
- **An exact version with build metadata or a prerelease** (`1.4.0-beta.1`, `1.4.0+build`): an exact version, kept as declared.
- **`npm:`-aliased declarations in `package.json`** (`"x": "npm:y@1.0.0"`): out of scope; as today.
- **A lockfile-less project nested inside a project with a lockfile, but not a declared workspace member:** its own declarations (A2).
- **Two lockfile-less projects:** no lockfile anywhere, so each contributes its declarations, as today.

## Requirements *(mandatory)*

### Functional Requirements

**Exact versions (US1)**
- **FR-001**: A dependency that a `package.json` with no lockfile declares at an exact version (`1.4.0`, `=1.4.0`, `v1.4.0`) MUST be a component with that version (A1), at the design tier, with its declared requirement recorded. Ranges, tags and wildcards MUST stay versionless.

**Read order (US2)**
- **FR-002**: What a project without a lockfile contributes MUST NOT depend on the order the scan reads projects in.
- **FR-003**: A project without a lockfile MUST resolve its declarations through another project's lockfile only when it is a declared workspace member of that project (A2). Otherwise it MUST contribute its declarations itself.
- **FR-004**: A declared dependency that resolves to no component MUST NOT leave the npm ecosystem's completeness claim `complete`. C104 MUST be `partial`, with a C105 reason counting them (C115 names them on each declaring component), and npm's CycloneDX composition `incomplete` (clarify Q2).

**Two versions of one name (US3)**
- **FR-005**: An edge from a yarn v1 or Berry lock entry to a dependency MUST point at the version the lock resolves that entry's declared range or version to (A3).
- **FR-006**: An edge from a pnpm importer, the root or a workspace member, to a dependency MUST point at the version that importer records.
- **FR-007**: Where no lock entry matches, the edge MUST resolve by the bare name as today.
- **FR-011**: A workspace member's declaration of a name that another project of the same workspace carries (a sibling member or the root, as each package manager links it: pnpm `link:`, Berry `workspace:`, package-lock `link: true`, yarn v1 `workspaces`) MUST resolve to that project's main module, and MUST NOT be recorded as unresolved (clarify, implement time).
- **FR-010**: A workspace member's edge to a name its root's lock holds at two or more versions MUST point at the version the lock gives that member: its pnpm importer, its `package-lock.json` walk-up from `packages/<member>`, or its `yarn.lock` descriptor for the member's declared range. The root MUST NOT gain an edge to a version only a member's install path holds (`member-npm`).

**Scope and predictions**
- **FR-008**: Every committed document, corpus golden, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's, and verified by a whole-document comparison in every format.

**A project's `package.json` (#1875)**
- **FR-009**: A `package.json` that the npm reader takes as a project MUST NOT also be a file-tier component, whether or not it has a lockfile beside it (A4).

### Key Entities

- **A declared exact version:** a `package.json` dependency value that names one version and no range.
- **A declared workspace member:** a project that an enclosing project with a lockfile declares as a workspace: in the lockfile's own record (a `package-lock.json` `packages` key, a `pnpm-lock.yaml` importer, a yarn Berry `@workspace:` entry) or by a `workspaces` pattern of its `package.json` (research R2).
- **A lock entry's dependency specifier:** the range or version a yarn or pnpm lock entry gives for each of its dependencies, which the lock resolves to one of its entries.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The probe's `exact` tree gives versions for `1.4.0` and `=2.0.1`, and none for `^3.0.0`, `latest` and `4.x`.
- **SC-002**: `order-a` and `order-b` give equal masked documents in all three formats, apart from their directory names. Neither claims npm `complete` while a declaration resolves to nothing, and neither holds a file component for a project's `package.json` (nor does `workspace`).
- **SC-003**: `two-yarn1`, `two-berry` and `two-pnpm` give `a -> shared@1.0.0` (yarn) and the root `-> shared@1.0.0` (pnpm), and no `dead-lockfile-entry` on `shared@1.0.0`. `member-pnpm` gives the member `-> shared@1.0.0`; `member-npm` gives the root edges to `shared@2.0.0` only.
- **SC-004**: The controls are unchanged as whole documents: `exact-pip`, `two-npm` and `two-pnpm-swap`; and `workspace` apart from its `package.json` file component (FR-009) and the root's edge to `dep@2.1.0`, which on main came from the member's declarations being merged into the root (research R6, found at implement time; the root declares nothing).
- **SC-005**: Every changed committed document, corpus golden, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else.

## Assumptions

Defaults for the input's questions. A1, A2 and A4 were decided in clarify (2026-12-22), with FR-004's claim; A3 stays the default.

- **A1 (exact versions; confirmed in clarify):** an exact npm version (`1.4.0`, with an optional `=` or `v` prefix, a prerelease or build metadata) becomes the component's version, as pip's `==` pin does. The component stays at the design tier, and its requirement is recorded as today.
- **A2 (lockfile-less projects; confirmed in clarify):** such a project resolves through another project's lockfile only as a declared workspace member of it, following the lockfile's own workspace record or the root's `workspaces` field (research R2). That is what npm, yarn and pnpm do for workspaces. Otherwise it contributes its own declarations, in every read order.
- **A3 (two versions of one name):** a lock entry's dependency resolves by its name and its specifier (yarn v1 `"1.0.0"`, Berry `npm:1.0.0`), as the package manager does. A pnpm root's dependency resolves by the importer's `version`. The bare name is a fallback where nothing matches.
- **A4 (#1875; decided in clarify):** in scope. A `package.json` the npm reader takes as a project is not also a file component. It appears in only one read order today, so FR-002's equal documents need it.
- **A5 (issues):** closes #2111, #1874, #1773 and #1875.

## Out of Scope

- **The subject's reach** (spec 1972 FR-008).
- **`package-lock.json` v1** and yarn Berry `workspace:` entries, already fixed.
- **`npm:`-aliased declarations** in `package.json`.
- **Bun's lockfile.**

## Constraints

- **Zero new Cargo dependencies.**
- **Fixtures:** synthetic `waybill-fixture-*` names in new fixtures.
- **What changes:** documents change only as predicted, verified by a whole-document masked diff, with controls, in every format.
- **Corpus goldens** change only through `public-corpus.yml` `regen_goldens` (dispatched with `-f branch`), followed by a final read-only run with the PR.
- **Dispatch `quality-corpus.yml` and `bench.yml`** on the branch before opening the PR.
- **Iteration:**
  - **per step:** a build-time subset plus clippy;
  - **per user story:** one full test-suite run;
  - **before the PR:** the local corpus diff and every quality-corpus target, base against head;
  - **at the end:** the gate, once.
- **Mutations** after the PR opens, on the decision points only:
  - the exact-version rule;
  - the workspace-membership test;
  - the completeness claim when a declaration resolves to nothing;
  - range-aware resolution and its fallback.
