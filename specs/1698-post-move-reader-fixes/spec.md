# Feature Specification: Three fixes after the reader moves

**Feature Branch**: `1698-post-move-reader-fixes`
**Created**: 2026-12-06
**Status**: Draft
**Input**: #1866, #1848, #1850. Related: #1483, #1851. Builds on specs 1692 and 1695.

## Context

Specs 1689 to 1697 moved every reader behind one interface. Three defects were found on the way and left for later, because fixing each changes what a scan produces. This spec fixes them. They are independent of one another.

| Issue | What is wrong today | Who it affects |
|---|---|---|
| #1866 | An Erlang project's directory is taken to be its `src/` directory, one level too deep | a scan of a tree with an Erlang project, when something else in the scan was lost |
| #1848 | One `package-lock.json` at format version 1 anywhere in a tree makes the scan report no npm package at all | any tree holding an old lockfile beside current ones |
| #1850 | A scan that records a lost reader exits 0, like a clean scan | a CI job that checks only the exit status |

**Read at `main`, `5da4d0a`, before writing this** (each re-measured by FR-001 to FR-005; nothing below is a result yet):

- The Erlang reader emits one main module per `*.app.src` file and records that file as its source. A project's directory is derived from the recorded path as its parent, which for `<project>/src/<name>.app.src` is `<project>/src`.
- The npm reader loops over the projects it found. Before reading each, it checks that project's `package-lock.json`; on format version 1 it returns one error for the whole scan, and everything read from earlier projects in the loop is discarded with it. The comment says "fail closed before emitting anything partial".
- Since spec 1692 that error is recorded in the document: row C255 `waybill:cataloger-failures` names npm and the lockfile, with reason `unsupported-lockfile-version`, a known gap. Graph completeness is `partial`. A C255 entry means "this reader's whole output is missing".
- The scan command exits 0 whenever it writes a document. Other statuses in the binary are a general error status and 124 for a timeout.
- No committed `package-lock.json` under `waybill-cli/tests` is at version 1 (searched). `tests/polyglot_legacy_lockfile_robustness.rs` builds its own tree and asserts that a scan with a version 1 lockfile exits 0.

**The standing assumption** (stated by the maintainer for the plugin work): no document changes except where a defect is fixed deliberately, with each change predicted before the code.

## Clarifications

### Session 2026-12-06

- Q: What does a project with a version 1 lockfile contribute? → A: What a project with a `package.json` and no lockfile contributes today (measured by FR-003), plus the record that its lockfile was not read. The lockfile is treated as absent for reading and present for recording.
- Q: How is a skipped version 1 lockfile recorded? → A: With the existing C255 entry (npm, `unsupported-lockfile-version`, the lockfile's path relative to the scan root), one per skipped lockfile. The row's definition is amended: an entry that names a file can mean that only that file's project is missing. No new field, reason or row; a general design for partial losses is #1864.
- Q: Is the new exit status the default or behind a flag? → A: Behind a new opt-in flag with a matching environment variable (names settled at plan). Without the flag every exit status is what it is today.
- Q: Which states give the new status? → A: A failure and a known gap, one status for both. An `input-unavailable` entry never occurs without the loss that caused it, so it needs no rule of its own.
- Stated, not asked: the status value is the lowest value the measurement (FR-005) finds unused, distinct from the general error status and from 124. Under `--split` the scan has one status, and it is the new one if any written document records a lost reader.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One old lockfile does not hide the tree's other npm projects (Priority: P1)

Someone scans a repository that holds a current npm project and, elsewhere, an old one whose `package-lock.json` is at format version 1. They get the current project's packages. The document says that the old project was not read, names its lockfile, and does not claim the npm inventory is complete.

**Why this priority**: it is the only one of the three where packages that are present and readable are missing from the document.

**Independent Test**: scan a tree with `web/` (lockfile version 3, one dependency) and `legacy/` (lockfile version 1). The document holds `web/`'s dependency and records `legacy/package-lock.json` as not read.

**Acceptance Scenarios**:

1. **Given** a tree with a version 3 project and a version 1 project, **When** it is scanned, **Then** the version 3 project's packages are in all three formats, whichever project the reader meets first.
2. **Given** the same tree, **When** it is scanned, **Then** the document names the version 1 lockfile as not read, and npm is not stated complete.
3. **Given** a tree whose only npm project has a version 1 lockfile, **When** it is scanned, **Then** the document records the loss as it does today, plus what the same project would contribute with no lockfile.
4. **Given** a tree with two version 1 projects, **When** it is scanned, **Then** each lockfile is named.
5. **Given** a tree with no version 1 lockfile, **When** it is scanned, **Then** the document is byte-identical to today's.

---

### User Story 2 - A CI job can tell a scan with a lost reader from a clean one (Priority: P2)

Someone runs a scan in CI and checks its exit status. When a reader's results are missing from the document, the status says so when they ask for it with a flag, and the document is still written.

**Why this priority**: the information is already in the document; this makes it reachable without parsing.

**Independent Test**: scan a clean tree, a tree with a known gap and a tree with a failed reader; compare the three exit statuses and confirm a document was written each time.

**Acceptance Scenarios**:

1. **Given** a clean tree, **When** it is scanned, **Then** the status is 0.
2. **Given** a tree on which a reader fails, **When** it is scanned with the flag, **Then** the document is written and the status is the new value.
3. **Given** a tree with a known gap only, **When** it is scanned with the flag, **Then** the status is the new value.
4. **Given** a scan that cannot write a document (a fatal error), **When** it ends, **Then** its status is what it is today and differs from the new value.
5. **Given** `--split` and the flag, **When** any written document records a lost reader, **Then** the scan's one status is the new value.
6. **Given** any tree, **When** it is scanned without the flag, **Then** the status is what it is today.

---

### User Story 3 - An Erlang project's directory is the project's (Priority: P3)

Someone scans a tree with an Erlang project in a subdirectory, and another reader in the scan loses its results inside that project's directory but outside `src/`. The Erlang project is still inferred as the document's root, because the loss is inside it.

**Why this priority**: the error is in the safe direction (a root is withheld, never wrongly given) and needs a loss to show.

**Independent Test**: a tree `sub/erl/` with `src/<name>.app.src` and a loss recorded at `sub/erl/`; before, the root is withheld; after, the Erlang project is the root.

**Acceptance Scenarios**:

1. **Given** a project `p/src/<name>.app.src`, **When** its directory is derived, **Then** it is `p`.
2. **Given** an umbrella with `apps/a/src/a.app.src` and `apps/b/src/b.app.src`, **When** directories are derived, **Then** they are `apps/a` and `apps/b`.
3. **Given** a `*.app.src` that is not in a directory named `src`, **When** its directory is derived, **Then** it is what the measurement and plan settle (the file's parent is the default).
4. **Given** any tree with no lost reader, **When** it is scanned, **Then** the document is byte-identical to today's.

### Edge Cases

- A version 1 lockfile that is not valid JSON, or has no version field: treated as today (not version 1).
- A version 1 lockfile in a directory the walk excludes: never seen, as today.
- A version 1 project that also has a `yarn.lock`, `pnpm-lock.yaml` or `bun.lock`: the other lockfile is read, because the project is treated as having no `package-lock.json`. Intended; today the version 1 check runs first and nothing is read. Measured by FR-002 on the tree `npm-v1-with-yarn`.
- A workspace root at version 1 with member packages: measured; members are part of that project.
- A scan with both a known gap and a failure: the new status, once.
- A scan inside an opened archive that records a loss: it is part of the outer scan's status.
- `repo report` and other commands that scan: unchanged unless the plan shows they share the status path; stated either way.
- An Erlang main module's recorded source file does not change; only the directory derived from it.

## Requirements *(mandatory)*

### Measured first

- **FR-001**: Before any code, record every path the Erlang reader records for a main module (`src/<name>.app.src`, an umbrella under `apps/*`, a `*.app.src` outside `src/`, a `rebar.config` with no `*.app.src`) and the directory derived from each. Record it for each place that derives one: root inference, the detected-workspaces list, declared-dependency attachment and `--split`. Build one tree where the too-deep directory withholds a root that should be inferred, and record the root today.
- **FR-002**: Before any code, record what each format holds today for: two npm projects (version 3 and version 1) in both walk orders; a lone version 1 project; a version 1 project that also holds another lockfile; a version 1 workspace root with members.
- **FR-003**: Before any code, record what a project with a `package.json` and no lockfile contributes today, in three formats.
- **FR-004**: Before any code, search the corpus targets and the cached census targets for a version 1 `package-lock.json`, and state for each one found what the document would gain. State the count if none.
- **FR-005**: Before any code, record every exit status the scan command returns and what each means, and the status of a scan that records each kind of C255 entry (known gap, failure, `input-unavailable`), alone and under `--split`.
- **FR-006**: Before the gate, search committed goldens and fixtures for trees any of the three changes will alter, and list them with a predicted change each.
- **FR-007**: Baselines are saved at the base commit for every tree used, in three formats, with the warning set and the exit status. Fixture package names are `waybill-fixture-*`.

### Behaviour

- **FR-008**: A `package-lock.json` at version 1 MUST cause only its own project to be skipped. Every other npm project of the scan is read as if the version 1 project were absent, whatever the order they are met in.
- **FR-009**: The skipped project MUST contribute exactly what the same project contributes with its `package-lock.json` removed (FR-003), compared in three formats: every package and every edge among packages. (Measured: a file component for a `package.json` with no lockfile beside it follows the files on disk, so the twin can hold one the tree does not; that rule is not this change's.)
- **FR-010**: Each skipped lockfile MUST be recorded in the document, by path relative to the scan root, as a C255 entry with reason `unsupported-lockfile-version`, one per lockfile, in all three formats. The row's definition in the format-mapping document MUST say that an entry naming a file can mean only that file's project is missing.
- **FR-011**: When any project is skipped, the document MUST NOT state the npm inventory or the npm dependency graph complete.
- **FR-012**: One warning is logged per skipped lockfile, naming the lockfile and saying that its project's lockfile was not read. The old text said the npm reader was skipped for the scan, which is no longer true.
- **FR-013**: A scan that wrote a document from which a reader's results are missing MUST exit with one new status when the scan is given a new opt-in flag (or its environment variable), for a failure and for a known gap alike. The document is written in every such case. Without the flag, every exit status is unchanged. Under `--split` the scan has one status, the new one if any written document records a lost reader.
- **FR-014**: The new status MUST be the lowest value FR-005 finds unused, MUST differ from every status FR-005 finds, and MUST be documented in `--help` and the CLI reference.
- **FR-015**: An Erlang main module read from `<p>/src/<name>.app.src` MUST have `<p>` as its project directory when the document's root is inferred (spec 1695's rule, the effect #1866 reports). What it records as its source file is unchanged. The other places that derive a directory from a recorded path (the detected-workspaces list, attaching declared dependencies, `--split`) are measured for an Erlang project by FR-001 and reported; they are not changed here, because each would change documents of trees with no lost reader (User Story 3, scenario 4).
- **FR-016**: Everything not named in FR-008 to FR-015 MUST be byte-identical: every baseline tree with no version 1 lockfile, no lost reader and no Erlang project.
- **FR-017**: Every document change MUST be predicted in writing before the code that causes it, and the prediction compared with the result.
- **FR-018**: No new dependency is added; `Cargo.lock` and every `Cargo.toml` are unchanged.

## Success Criteria *(mandatory)*

- **SC-001**: On the two-project tree, the readable project's packages are present in all three formats in both walk orders, where today there are none.
- **SC-002**: Every skipped lockfile is named in the document; zero documents state npm complete while naming one.
- **SC-003**: A clean scan, a scan with a failed reader and a scan that writes no document give three different exit statuses with the flag; without it the first two are both 0, as today.
- **SC-004**: The Erlang tree of FR-001 has the Erlang project as its root, where today the root is withheld.
- **SC-005**: Every baseline not predicted to change is byte-identical in three formats; format goldens are unchanged; all 87 corpus goldens are byte-identical after regeneration through the corpus workflow, except changes approved at clarify.
- **SC-006**: Zero prediction mismatches, or each mismatch explained and the prediction file corrected before the gate.
- **SC-007**: Three scans of each tree give identical output, and the three formats hold the same packages.
- **SC-008**: Every mutation of the three behaviours is caught by a test: reading past a version 1 project, recording the skip, withholding the completeness claim, each exit status, and the Erlang directory.
- **SC-009**: `tests/polyglot_legacy_lockfile_robustness.rs` passes unchanged.

## Assumptions

- A "project" for #1848 is what the npm reader already treats as one project root; this spec does not change how projects are found.
- Version 1 lockfiles are not read. Reading them is a separate decision.
- The exit status is decided from the scan's final list of lost readers, the same list C255 is written from.
- One gate, one PR.

## Out of Scope

- #1862 (who made a claim), #1864 (partial losses of other readers), #1863 (the Berkeley DB flag), #1869 to #1871 (Helm).
- The binary tier, the file tier and archives (slice 3c proper).
- The longest-common-prefix rule's wrong directory for pip, npm and maven markers, noted in spec 1695.
