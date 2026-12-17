# Feature Specification: Which project a file belongs to (#2026, #2027, #2028 in part)

**Feature Branch**: `1973-file-owner-project`
**Created**: 2026-12-17
**Status**: Draft
**Input**: #2026, #2027, #2028 (its requirements half), and a defect found while checking the batch. Two places decide which project owns a file found at a path, and they disagree with each other and with the readers:
- **`flake.lock`:** the flake reader's own owner search;
- **pip requirements files:** spec 1537's owner index.

The defects:
- **#2026:** a flake beside a cargo crate or a Go module is not attached to it.
- **#2027:** a flake input's edges name their targets by bare name, so in a scan pinning several revisions of one repository an edge lands on the wrong revision.
- **#2028, requirements half:** packages from a `dev-requirements.txt` are emitted and connected to nothing.
- **New:** a requirements file at the root of a cargo virtual workspace is attached to one arbitrary member crate.

## Clarifications

### Session 2026-12-17 (specify)

- Q: Where do the inputs of a `flake.lock` go when no project is in its directory or any directory above it? → A: To the document's subject, as a requirements file with no project goes (spec 1537): the flake pins the repository's development environment, which is the repository's build tooling. One rule for every file found at a path. The flake reader's "one project below the flake" case is dropped; no committed document or corpus golden uses it.
- Q (tasks): the flake reader deliberately never lets a project in a directory above a flake own it (#961: "a project above the flake never owns it"); the one rule walks up, as for requirements files. Which? → A: Walk up. A project owns a flake nested in its tree with no project of its own (for example `a/nix/flake.lock`), the most specific owner; a flake still never reaches across to a sibling directory. Measured then: no committed document, corpus golden or caliptra-sw flake has a project above it. Corrected at implementation: one committed document does (`ctl-golden`, a CMake project above `nix/flake.lock`; the check missed CMake projects).
- Q: Who owns a file at the root of a cargo virtual workspace (no root package)? → A: Nothing represents a virtual workspace, so the file is handled as if no project were there: the nearest project above it, else the document's subject. A workspace whose root is itself a package keeps that crate as the owner.

## Context

**Measured** (2026-12-17, main `0269ec120`; to be re-derived at plan time).

**#2027: wrong-revision edges, caliptra-sw** (`caliptra-1.x` at `8a529ebc`, the checkout specs 1971 and 1972 measured):
- **Edges:** four `flake.lock` files (root, `ci-tools/fpga-boss`, `ci-tools/github-runner`, `ci-tools/host-runner`). Comparing each lock's own node graph (follows resolved) with the emitted CycloneDX `dependencies`: 17 node-to-input edges, of which 11 land on the right revision, 6 on the wrong one, none missing.
- **Where the wrong ones land:** on another lock's revision, `nixpkgs@6201e20` (the root lock's root input) or `rust-overlay@ad8ebb5`. For example, the root lock's `mjolnir` takes `nixpkgs@380be19`, and its edge goes to `nixpkgs@6201e20`.
- **Cause:** the reader names an input's targets by their bare name (`nixpkgs`). The scan resolves a bare name to whichever component of that name it indexed last, and a `flake.lock` is not one of the lockfiles whose names resolve within the file first.
- **Since spec 1972,** orphan labels do not depend on these edges: the reader marks each node its lock references. The graph is still wrong.

**#2026: who can own a flake.**
- **The rule today:** only projects of readers that mark their main module by source type (Haskell, Scala, Dart, Elixir, Erlang, PHP, CocoaPods) can own a flake. Cargo and Go mark theirs by role only, so neither can.
- **Where an owner is looked for:** in the flake's own directory (every project there owns it), else the one nearest project below it, if exactly one.
- **Measured over committed documents and corpus goldens:** 31 hold flake components, with 34 project-to-input edges. Every one is a project in the flake's own directory. None uses the "project below" case.
- **Why a project's source path is not its directory:** all 62 caliptra-sw workspace crates record the root `Cargo.lock` as their source, so a rule reading source paths would make every one of them an owner of the root flake. A crate's own directory is recorded separately (spec 1695), and root selection already reads it.
- **caliptra-sw's four flakes:**
  - `fpga-boss`: a crate beside its flake;
  - `github-runner`: a Go module beside its flake;
  - the root: a cargo virtual workspace, which no component represents;
  - `host-runner`: no project.

**#2028, requirements half** (census-1963 run 50082465458):
- **What's left unconnected:** 15 `pkg:pypi` components from `google-cloud-sdk/platform/gsutil/third_party/urllib3/dev-requirements.txt` in `/usr/lib` are unreachable with no reason. The vendored `urllib3` main module depends on its `docs/requirements.txt` packages but not on these.
- **Cause:** the pip reader reads `requirements*.txt`, `<scope>-requirements*.txt` and requirements files in listed directories (spec 1613). The owner index, whose own comment calls its test "the pip reader's own file test", accepts only `requirements*.txt`.
- **The other half of #2028 is out of scope.** `pkg:maven/junit/junit@4.13.1` in the Cellar has a different cause: two aws-sam templates (Gradle and Maven) declare one coordinate, `helloworld:HelloWorld:1.0`, and merge into one main module.

**The cargo virtual-workspace root.** Probe (`target/debug/waybill` at `0269ec120`): a virtual workspace (`crate-a`, `crate-b`) with `requirements.txt` and `dev-requirements.txt` at its root.
- **`requirements.txt`:** `crate-a`, the lowest package URL, depends on its package. Every member crate records the root `Cargo.lock`, so the owner index places all of them at the root directory.
- **`dev-requirements.txt`:** its package has no edge and no reason.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A flake belongs to the project beside it (Priority: P1)

A team scans a repository whose Rust tool or Go service carries its own `flake.lock` for its development environment. The flake's pinned inputs are build dependencies of that project.

**Why this priority**: today only some ecosystems' projects can own a flake. On caliptra-sw no flake is attached to its project, and every flake input is an orphan.

**Independent Test**: scan a tree holding a cargo crate and a Go module, each beside its own `flake.lock`. Each project depends on its flake's root inputs, with build scope.

**Acceptance Scenarios**:

1. **Given** a cargo crate in `tools/a/` with `tools/a/flake.lock`, **When** the tree is scanned, **Then** the crate depends on each of the flake's root inputs.
2. **Given** a Go module in `svc/` with `svc/flake.lock`, **When** the tree is scanned, **Then** the module depends on each of the flake's root inputs.
3. **Given** a cargo workspace whose member crates record a shared root `Cargo.lock`, and a `flake.lock` in one member's directory, **When** the tree is scanned, **Then** only that member owns the flake.
4. **Given** a Haskell project beside its `flake.lock` (today's case), **When** the tree is scanned, **Then** the project still depends on the flake's root inputs.

---

### User Story 2 - A flake's edges land on the revision its lock pins (Priority: P1)

A team reads the dependency graph of a repository with several `flake.lock` files, each pinning its own revisions of shared inputs such as `nixpkgs`. Every edge between flake inputs goes to the revision that lock pins.

**Why this priority**: today 6 of caliptra-sw's 17 such edges name another lock's revision. A reader of the graph would attribute the wrong `nixpkgs` to a tool.

**Independent Test**: scan a tree with two `flake.lock` files that pin different revisions of one input. Each lock's edges reach its own revision.

**Acceptance Scenarios**:

1. **Given** two locks pinning different `nixpkgs` revisions, each used by another input, **When** the tree is scanned, **Then** each input's edge reaches its own lock's revision.
2. **Given** one lock that pins two revisions of one repository under two node names, **When** it is scanned, **Then** each node's edges reach the revision it resolves to.
3. **Given** a lock whose node takes an input through `follows`, **When** it is scanned, **Then** the edge reaches the node the `follows` path resolves to.
4. **Given** one lock that pins two different repositories under one name (as nix-closure-slacklinker pins two `flake-compat`s), **When** it is scanned, **Then** each node's edge reaches the repository it takes.

---

### User Story 3 - Every requirements file the scan reads is connected to its project (Priority: P2)

A team scans a tree where a Python project keeps its development requirements in `dev-requirements.txt`. Those packages are dependencies of the project, as packages from its `requirements.txt` already are.

**Why this priority**: today such packages are listed but unreachable and unexplained. That is the census's last unexplained population in `/usr/lib`.

**Independent Test**: scan a Python project with `dev-requirements.txt` beside its manifest. The project depends on its packages.

**Acceptance Scenarios**:

1. **Given** a Python project with `dev-requirements.txt`, **When** it is scanned, **Then** the project depends on each package the file declares.
2. **Given** any file name the pip reader reads as a requirements file, **When** it is scanned, **Then** its packages are attached by the same rule as a `requirements.txt` in that place.

---

### User Story 4 - A file at a cargo virtual-workspace root is not given to one arbitrary crate (Priority: P2)

A team scans a Rust virtual workspace that keeps a `requirements.txt` (or a `flake.lock`) at its root. The file is not attributed to whichever member crate sorts first.

**Why this priority**: today the attribution is decided by alphabetical order, which is wrong whatever the right owner is.

**Independent Test**: the probe tree (a virtual workspace with two member crates and a root `requirements.txt`). Neither crate alone owns the file.

**Acceptance Scenarios**:

1. **Given** a cargo virtual workspace at the scan root with a root `requirements.txt`, **When** it is scanned, **Then** the file's packages are dependencies of the document's subject, as for a tree with no project, and of no member crate.
2. **Given** a cargo workspace whose root is itself a package, **When** it is scanned, **Then** that root crate owns a file at the root.

---

### Edge Cases

- **A flake with no project anywhere above it** (caliptra-sw's root and `host-runner` flakes): its root inputs are dependencies of the document's subject, with build scope. Its other inputs are reached through its nodes' edges.
- **A flake with a project below it but none beside or above it:** handled as a flake with no project; the project below does not own it.
- **A flake below a project with no project of its own** (`a/nix/flake.lock`): the project in `a/` owns it. Until now a project above never did (#961).
- **A flake beside two projects** (for example a crate and an npm package in one directory): every project there owns it, as today.
- **A requirements file beside two projects:** the Python project owns it, as today (spec 1537's ranks).
- **A file inside a git submodule:** the submodule is a project for this purpose, as spec 1537 decided.
- **A file inside an opened archive:** owners are looked for within the archive's own tree, as today.
- **A flake input that is also a project's own package** (a project depending on itself): no self-edge, as today.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The owner of a `flake.lock` and of a pip requirements file MUST be decided by one rule: the projects in the nearest directory, from the file's own up to the scan root, that holds any project (a main module of any ecosystem, or a git submodule).
- **FR-002**: When several projects share that directory, a requirements file MUST go to one of them by spec 1537's ranks (a Python project first), as today. A `flake.lock` MUST go to every main module there, as today, or to the submodule when a submodule is the only project there.
- **FR-003**: A project's directory MUST be its own. Where its reader records a directory hint, the hint decides: for a cargo crate, the directory of its `Cargo.toml`, not of the workspace's shared `Cargo.lock`; for an Erlang project, the directory above its `src/`. For every other ecosystem, the directory of its manifest or the project directory its reader records.
- **FR-004**: A cargo virtual workspace MUST NOT be represented by any one of its member crates. A file at its root MUST be handled as a file with no project there (FR-005): the nearest project above it, else the document's subject.
- **FR-005**: A file with no project from its directory up to the scan root MUST be attached to the document's subject, as spec 1537 attaches a requirements file today. This holds for a `flake.lock` too, with build scope.
- **FR-006**: Every file the pip reader reads as a requirements file MUST be attached by FR-001 to FR-005.
- **FR-007**: Every edge from a flake input to another MUST reach the node its lock resolves it to (with `follows` applied), including when the scan or one lock pins several revisions of one repository.
- **FR-008**: An edge from a project to a flake input MUST carry build scope, as today.
- **FR-009**: The document's subject MUST be chosen as before. Any change to root selection MUST be predicted and justified.
- **FR-010**: Every document change MUST be predicted per component before regeneration, and verified by a masked diff with controls.

### Key Entities

- **Project:** a main module of any ecosystem, or a git submodule. It owns the files in its own directory and below it, unless a nearer project owns them.
- **A project's own directory:** where its manifest is. It is not where a shared lockfile is.
- **A file found at a path:** a `flake.lock` or a pip requirements file. It declares dependencies, and its location says whose.
- **Flake input:** a node of a `flake.lock`, pinned to one revision. Its edges go to the nodes it takes as inputs.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On caliptra-sw, none of the 17 node-to-input flake edges lands on a revision its lock does not pin (before: 6).
- **SC-002**: On caliptra-sw, `fpga-boss` and `github-runner` each depend on their flake's root inputs, the document's subject depends on the root and `host-runner` flakes' root inputs, and none of the flake inputs is unreachable (before: no project owns a flake; all 12 inputs unreachable).
- **SC-003**: In the census's `/usr/lib`, the 15 packages from urllib3's `dev-requirements.txt` are dependencies of `urllib3`, and the document has no unexplained component (before: 15).
- **SC-004**: In the probe tree, the root `requirements.txt` is not attached to one member crate (before: `crate-a`), and the `dev-requirements.txt` package has an edge (before: none).
- **SC-005**: No committed document or corpus golden changes except as predicted. In particular, every document's subject is unchanged unless predicted.

## Assumptions

- **A file's location says whose dependencies it declares,** as spec 1537 decided for requirements files. Its name says nothing about which ecosystem's project owns it, except for ranking within one directory.
- **A flake's root inputs are build dependencies** of the project that owns it (the reader's existing scope).
- **The pip reader's set of requirements-file names is the authority** on what a requirements file is. The owner index follows it rather than keeping its own copy.

## Out of Scope

- #2028's Maven half: two projects with one coordinate merge into one main module.
- #2015: files inside a git submodule as the submodule's contents.
- Cargo target and scope selection (#2020, #2021, #2023).
- The Nix closure and evaluation tiers, which read `nix`, not `flake.lock`.

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in new fixtures.
- Documents change only as predicted, verified by a masked diff with controls.
- Corpus goldens only through `public-corpus.yml` `regen_goldens`, then a final read-only run with the PR.
- Iteration: a build-time subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Closes #2026, #2027", "Refs #2028").
- Mutations only on the decision points, after the PR opens:
  - the owner rule;
  - each own-directory rule;
  - the requirements-file test;
  - the virtual-workspace root;
  - the exact edge target.
