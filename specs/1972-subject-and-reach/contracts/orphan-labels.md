# Contract: the corrected orphan labels (C45)

The classifier runs after the reachable set is known (`pass:orphan-reasons`). Only the rows below change. Every other arm, and their order, is unchanged.

| Order | Condition (component unreachable unless stated) | Value |
|---|---|---|
| 0 | **reachable** | no `waybill:orphan-reason`; a reader's value is removed |
| Go, first | carries internal `waybill:go-indirect-require` | `unresolved-indirect-require` |
| Go | a reachable sibling version exists | `stale-go-sum-entry` (unchanged) |
| flake | sourced from a `flake.lock`, and either marked as an input of the lock's root node or targeted by a relationship from a component sourced from the same `flake.lock` | `reachable-only-through-unemitted-package` |
| flake | sourced from a `flake.lock`, referenced by nothing | `unreferenced-lock-node` (unchanged) |

## Meanings (documentation amendments)

- **`reachable-only-through-unemitted-package`**: the component is depended upon, but every path to it runs through a package the scan did not emit. That package is a closure derivation with a `pname` (milestone 1280), or the flake that owns a `flake.lock` (this spec).
- **`unresolved-indirect-require`**: a Go module version that a `go.mod` requires `// indirect` and that no edge reaches; or a Go module with no reachable sibling and no incoming edge (milestone 061).

## Must not

- `reachable-only-through-unemitted-package` must not be given to a flake input nothing references: that is `unreferenced-lock-node`.
- `stale-go-sum-entry` must not be given to a version a `go.mod` requires.
