# Feature Specification: Go modules the reader loses (#2030, #2032, #2033, #2034)

**Feature Branch**: `1974-go-module-losses`
**Created**: 2026-12-17
**Status**: Draft
**Input**: #2030, #2032, #2033, #2034. Four ways the Go reader silently drops modules a repository builds with:
- **#2030:** a module under a dot-directory (`.citools/`, `.tools/`, `.ci/`) is never read.
- **#2034:** a module under a `_`-prefixed directory (`_tools/`, kubernetes' `_mock/`) is never read.
- **#2032:** a module with a `go.mod` and no `go.sum` gives no module components, only itself and `stdlib`.
- **#2033:** a required `+incompatible` version is dropped when its `/vN` sibling is also required.

Each was measured on a public repository, and each leaves a document that still says `waybill:graph-completeness: complete`.

## Clarifications

### Session 2026-12-17 (specify)

- Q: How is a Go module whose `go.mod` sits under a `.`- or `_`-prefixed directory treated? → A: Read it as a module, with a non-runtime (Development) scope: tools, mocks and CI helpers the repository builds but does not ship. This matches what pip and npm already get under `.ci/` and `.github/` (spec 1613's `ci-directory`), extended to any `.` or `_` directory for Go. `testdata/`, VCS directories and Go module caches stay unread.
- Q: What does a Go module with a `go.mod` and no `go.sum` emit? → A: Each `go.mod` requirement becomes a component at the version `go.mod` states, at tier `design`: declared but unverified, since without `go.sum` the module cannot build as it stands and nothing confirmed the versions resolve.

## Context

**Measured** (2026-12-17, main `073ff2c1f`, spot check; to be re-derived at plan time). Each issue's central claim reproduced on a synthetic tree with no `go` on `PATH`.

**#2030, dot-directories.**
- **Synthetic:** one `go.mod`/`go.sum` with one requirement gives its module and the requirement at `citools/lint`, and no `pkg:golang` component at `.citools/lint`, `.tools/lint`, `.ci/lint` or `.github/lint`.
- **Real:** golangci-lint's `go.mod`/`go.sum`, as grafana keeps them at `e555f0b2`, give 234 Go components at `citools/lint` and none under `.citools`, `.tools` or `.ci`. grafana keeps six tool modules under `.citools/`; the issue's figure of 247 missing module versions is not re-measured.
- **Who reads dot-directories:** the scan's shared walk skips dot-directories except seven listed ones (`.github`, `.ci`, `.gitlab`, `.circleci`, `.buildkite`, `.devcontainer`, `.sphinx`; specs 1613 and 1615). The listed ones are entered for pip, npm and CMake only. Every other dot-directory (VCS metadata, virtualenvs, tool caches, editor state) stays skipped by design. A component declared only under a listed directory is made non-runtime (`Development`, C62 `ci-directory`).
- **Record:** the document's only trace is `waybill:file-inventory-skipped-build-dirs`, a bare count present only when the directory exists, naming neither directory nor manifest.

**#2034, `_` directories.**
- **Synthetic:** a module at `tools/gen` gives its dependencies; at `_tools/gen` or `tools/_gen`, nothing. A `_` at or above the scan root suppresses nothing.
- **Real:** kubernetes at `0a80eebe`, `staging/src/k8s.io/kms/internal/plugins/_mock/` is its own module (`k8s.io/kms/plugins/mock`, with `go.mod`, `go.sum`, `go.work` and a Dockerfile), with 1 direct and 9 indirect requirements. Its files scanned in isolation give no components under `_mock`, and 27 under `mock`.
- **Why:** the reader drops any `go.mod` below a `_`-prefixed or `testdata` directory, mirroring the Go tool, whose `./...` pattern ignores `_`, `.` and `testdata` directories. A test pins it.
- **Record:** the document says nothing of the module.

**#2032, no `go.sum`.**
- **Synthetic:** `go.mod` requiring `github.com/gorilla/mux v1.8.0`, with no `go.sum`, gives only the module and `stdlib@v1.21`. The main module carries `waybill:unresolved-declared-dep: github.com/gorilla/mux v1.8.0`, and the document `waybill:unresolved-declared-dep-count: 1`; the document still says `graph-completeness: complete`.
- **Real:** newrelic/go-agent at `ca833510` has 63 `go.mod` files and no `go.sum` at all. A scan of the 63 gives only main modules and `stdlib`, with 92 unresolved declared dependencies.
- **Why:** module components come from `go.sum` only.
- **Context (inference, checked at plan time):** since Go 1.17, a tidied `go.mod` lists every module providing a package the main module builds, at the version minimal version selection chose. `go.sum` adds hashes and the larger graph used for verification.

**#2033, `+incompatible` beside `/vN`.**
- **Synthetic:** requiring both `github.com/golang-jwt/jwt v3.2.2+incompatible` and `.../jwt/v5 v5.4.0` gives only `/v5`, and the main module records the dropped one as unresolved. Requiring only the old one gives it.
- **Real:** argo-cd at `d8e3800c` requires `github.com/evanphx/json-patch v5.9.11+incompatible` and `.../json-patch/v5 v5.9.11 // indirect`; only `/v5` is reported.
- **Why:** a filter added for #256 (`go.sum` residue emitted as orphans) drops an `+incompatible` version whenever a `/vN` sibling is among the project's entries, without checking what `go.mod` requires.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A Go module the repository builds is in its document (Priority: P1)

A team scans a repository that keeps Go tooling, mocks or CI helpers as separate modules under `.citools/`, `_tools/` or `_mock/`. Each such module and its dependencies appear in the document, so a vulnerability in a linter's dependency is not invisible.

**Why this priority**: today such modules are silently absent while the document claims completeness: 234 golangci-lint dependencies in grafana, kubernetes' KMS mock plugin.

**Independent Test**: scan a tree with one module at `tools/gen` and the same module at `.citools/lint` and `_tools/gen`. All three are read, as clarified below.

**Acceptance Scenarios**:

1. **Given** a module with its `go.mod` and `go.sum` under `.citools/lint`, **When** the tree is scanned, **Then** the module and its dependencies are components with a non-runtime (Development) scope, reachable from the document's subject.
2. **Given** the same module under `_tools/gen`, **When** the tree is scanned, **Then** it is handled the same way.
3. **Given** a module under `testdata/`, **When** the tree is scanned, **Then** it is not read, as today: the Go tool's test fixtures are rarely real modules.

---

### User Story 2 - A module with no `go.sum` still lists what it requires (Priority: P1)

A team scans a repository of Go modules that commit only `go.mod`, like newrelic/go-agent's 63 integrations. The modules each one requires appear in the document, or the document says plainly that it cannot list them and why.

**Why this priority**: today the document lists none of 92 declared dependencies and still says it is complete.

**Independent Test**: a module whose `go.mod` requires two modules, one `// indirect`, with no `go.sum`.

**Acceptance Scenarios**:

1. **Given** that module, **When** it is scanned, **Then** both requirements are components at the versions `go.mod` states, tier `design`, and the module depends on each.
2. **Given** the same module with a `go.sum`, **When** it is scanned, **Then** the result is as today.

---

### User Story 3 - A required `+incompatible` version is kept (Priority: P2)

A team scans a repository that requires both an `+incompatible` release of a module and its `/vN` successor, as argo-cd does with `json-patch`. Both are in the document.

**Why this priority**: the old major version is part of the build and can carry advisories of its own; dropping it hides them.

**Independent Test**: a `go.mod` requiring `github.com/golang-jwt/jwt v3.2.2+incompatible` and `.../jwt/v5 v5.4.0`, with a matching `go.sum`.

**Acceptance Scenarios**:

1. **Given** that module, **When** it is scanned, **Then** both versions are components.
2. **Given** a `go.sum` that lists an `+incompatible` version `go.mod` does not require, beside a required `/vN` sibling (the #256 residue), **When** it is scanned, **Then** the residue is still dropped.

---

### Edge Cases

- **A `_` or `.` at or above the scan root:** suppresses nothing, as today.
- **A module cache, VCS directory, tool home or editor state** (`.git/`, `.cargo/`, a Go module cache under `.cache/`): never read as a project (FR-002). A cached module is not a module the repository builds.
- **A module both skipped and not:** a module reachable by two paths (a symlink from `.tools/` to `tools/`) is read once, by the walker's canonical visited set (specs 054, 1717). The suite checks it.
- **An `+incompatible` version required only `// indirect`:** kept, as a direct requirement is.
- **A `go.mod` with no `go.sum` and no requirements:** gives its module and `stdlib`, as today.
- **A `replace` directive in a module with no `go.sum`:** the replacement's version and path are used, as the reader already applies `replace`.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A Go module whose `go.mod` lies under a `.`- or `_`-prefixed directory below the scan root MUST be read, and what it alone contributes MUST carry a non-runtime (Development) scope, with a derivation saying why (as spec 1613's `ci-directory` does). A component the repository also requires from a module outside such a directory keeps that module's scope.
- **FR-002**: A module under any of these MUST NOT be read as a project: a `testdata/` directory; VCS metadata (`.git`, `.hg`, `.svn`, `.bzr`); a tool home or cache (`.cache`, `.cargo`, `.rustup`, `.venv` and the rest of research R2's list); editor state (`.idea`, `.vscode`); a Go module cache (a `go/pkg/mod` path, or a directory named `<path>@v<semver>`). None of these is a module the repository builds, and walking tool homes costs seconds per 50,000 files (research R2).
- **FR-003**: A Go module with a `go.mod` and no `go.sum` MUST list each requirement (direct and `// indirect`, after `replace`) as a component at the version `go.mod` states, tier `design`. The module depends on each direct requirement; an `// indirect` one is reached through the graph or labelled as it is with a `go.sum` (spec 1972's `unresolved-indirect-require`), because a main-module edge to it would state a direct dependency the module does not declare (spec 866). *Amended at implement: the first wording had the module depend on each requirement, which would give a `go.sum`-less module more edges than the same module with its `go.sum`.* No hash is claimed. For a tidied module the components equal those its `go.sum` would give, apart from tier and hashes (research R1).
- **FR-003a**: A document holding a `go.sum`-less module's requirements MUST NOT claim its Go inventory complete. #2032's documents said `waybill:graph-completeness: complete` with none of the requirements listed; `design`-tier requirements are declared, not resolved. T002 predicts what the existing completeness rules (spec 1677) already say for it; if they would say `complete`, the implementation changes that.
- **FR-004**: An `+incompatible` version that a module's `go.mod` requires, directly or `// indirect`, MUST be a component, whether or not a `/vN` sibling is required too.
- **FR-005**: An `+incompatible` version that only `go.sum` lists, beside a `/vN` sibling, MUST still be dropped (#256).
- **FR-006**: A module root the scan does not read under FR-002 changes nothing, as today: `testdata/` fixtures, VCS directories and module caches are not the repository's modules.
- **FR-007**: A scan's result MUST NOT depend on whether a `go` toolchain is on `PATH` for any case in this spec, or the difference MUST be stated.
- **FR-008**: Every document change MUST be predicted per component before regeneration, and verified by a masked diff with controls.

### Key Entities

- **Go module root:** a directory holding a `go.mod`. A repository can hold many, each built on its own.
- **Hidden directory:** a directory whose name starts with `.` or `_`, below the scan root. The Go tool's `./...` ignores it; a module root inside it is still a module.
- **`go.mod` requirement:** a module path and version the module requires, direct or `// indirect`. Since Go 1.17 (inference, verified at plan) a tidied `go.mod` lists the build's modules.
- **`go.sum` residue:** a module version `go.sum` lists that no requirement names, such as an old `+incompatible` release (#256).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: grafana's six `.citools/` tool modules and kubernetes' `_mock` module are read, and the dependencies only they contribute are non-runtime (before: no components).
- **SC-002**: newrelic/go-agent's 63 `go.sum`-less modules list their declared dependencies as `design`-tier components (before: none of 92).
- **SC-003**: argo-cd's document lists `github.com/evanphx/json-patch@v5.9.11+incompatible` beside `/v5@v5.9.11` (before: `/v5` only).
- **SC-004**: No committed document or corpus golden changes except as predicted, including the corpus goldens' compositions and graph-completeness reasons.

## Assumptions

- **A separate module root is built on its own.** The Go tool's `./...` ignoring a directory says what one build of the parent module includes, not whether the directory's own module is part of the repository.
- **`go.mod` versions are exact.** A requirement names one version, the one minimal version selection chose; a tidied `go.mod` since Go 1.17 lists every module a build uses (to verify at plan).
- **#256's filter was for `go.sum` residue,** not for required versions; keeping required ones restores what that issue meant.

## Out of Scope

- #2031 (npm lockfile precedence).
- Go's graph resolution beyond the readers named here (`go mod graph`, proxy fetches).
- `vendor/modules.txt` handling, unless a case above touches it.
- Changing which dot-directories other ecosystems' readers enter (specs 1613, 1615).

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` and `example.com/waybill-fixture-*` names in new fixtures.
- Documents change only as predicted, verified by a masked diff with controls.
- Corpus goldens only through `public-corpus.yml` `regen_goldens`, then a final read-only run with the PR.
- Iteration: a build-time subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Closes #2030, #2032, #2033, #2034").
- Mutations only on the decision points, after the PR opens:
  - each skip rule;
  - the no-`go.sum` path;
  - the residue filter's requirement check.
