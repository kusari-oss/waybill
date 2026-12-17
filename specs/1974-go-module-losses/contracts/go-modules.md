# Contract: which Go modules a scan reads, and what they emit

## C1. Modules under `.` and `_` directories

- **Given** a `go.mod` under a `.`- or `_`-prefixed directory below the scan root, not under `testdata/`, VCS metadata, a tool home, a cache or editor state,
- **then** the module is read like any other.
- Each component only such modules contribute is `Development`, with C62 `hidden-directory` (or `ci-directory` under a listed CI directory, as today).
- A component a module elsewhere also contributes keeps that module's scope.

## C2. Not read

- `testdata/`, `vendor/`, VCS metadata (`.git`, `.hg`, `.svn`, `.bzr`).
- Tool homes and caches (research R2's list).
- A module cache: a `go/pkg/mod` path, or a directory named `<name>@v<semver>`.
- The GOROOT tree (milestone 217).

## C3. A `go.mod` with no `go.sum`

- Each requirement, direct or `// indirect`, after `replace` and `exclude`, is a component at the version `go.mod` states: tier `design`, no hash. The module depends on each.
- A requirement on a workspace member or a local-path replacement is not a separate component.
- With a `go.sum`, nothing changes.

## C4. `+incompatible`

- A version `go.mod` requires is a component, `+incompatible` or not, beside its `/vN` sibling or not.
- A `go.sum` entry for an `+incompatible` version that no requirement names, beside a `/vN` sibling, is dropped.

## Unchanged

- Other ecosystems' readers and the dot-directories they enter (specs 1613, 1615).
- Go's graph resolution (`go mod graph`, proxy fetches).
