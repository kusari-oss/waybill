# Data Model: Go modules the reader loses

No new emitted field. In-process only.

## `DescendRule` (new, `scan_fs/walk_registry`)

| Field | Meaning |
|---|---|
| `include` | Glob set over a skipped directory's name: the reader descends into a match. |
| `exclude` | Optional glob set: a name matching it is not descended into, even if `include` matches. |

`From<GlobSet>` gives a rule with no exclusion, so every existing registration keeps its behaviour.

## Hidden module directory

A `go.mod` whose path, relative to the scan root, has a directory segment starting with `.` or `_`, except when a segment is:
- `testdata`, or one of the excluded names (VCS metadata, tool homes, caches, editor state: research R2);
- part of a module cache: a `go/pkg/mod` window, or a segment shaped `<name>@v<semver>` (Go's module cache layout).

## Scope class `HiddenGo` (`scan_fs/ci_scope.rs`)

- **Applies to:** a runtime `pkg:golang` component whose every source file lies under a hidden module directory and under no listed CI or docs directory.
- **Result:** `LifecycleScope::Development`, C62 `waybill:lifecycle-scope-derivation` = `hidden-directory`.

## A requirement-only Go entry (no `go.sum`)

| Field | Value |
|---|---|
| package URL | `pkg:golang/<path>@<version>`, after `replace`/`exclude` |
| tier | `design` |
| hashes | none |
| source path | the `go.mod` |
| depends | from the module-graph lookup, when known |

Not emitted for a requirement on a workspace member (an enclosing `go.work`'s `use`) or a local-path replacement.

## Residue (`+incompatible`)

A `go.sum` module entry whose version ends `+incompatible`, beside a `/vN` sibling, that no `go.mod` requirement names: dropped (#256). One a requirement names: kept.
