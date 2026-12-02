# Contract: the bootstrap compiler's boot set (spec 1679)

**Applies to**: `waybill sbom scan --nix-closure`, when the closure's C219 names at least one bootstrap compiler (`ghc-binary-*`) that is not also the project compiler.

## Selection

For each such compiler, where C219 marks the release `in-table`:
- Each library of that release in spec 1653's dependency table that milestone 966's boot table gives a version for on the closure's system (`all` rows, plus the system family's rows) is a **candidate**.
- A candidate whose purl `pkg:hackage/<name>@<version>` no component holds becomes a component.
- A candidate whose purl a component already holds adds nothing. That component is unchanged, whatever its compiler, scope or source.
- A release that C219 marks `absent-from-table` adds nothing.

## Identity of an added component

| field | value |
|---|---|
| purl | `pkg:hackage/<name>@<table version>` |
| C218 `waybill:boot-library-compiler` | the bootstrap compiler's label, for example `ghc-binary-9.8.4` (also for a version the project compiler ships: research R2) |
| `waybill:sbom-tier` | `build` |
| C247 `waybill:boot-library-dependencies` | as for every boot library (spec 1653) |

## Marking (spec 1671, unchanged and applied to added components too)

| format | marker |
|---|---|
| CycloneDX | `scope: excluded` |
| SPDX 2.3 | `BUILD_TOOL_OF`, plus incoming `BUILD_DEPENDENCY_OF` |
| SPDX 3 | `usesTool`, with `scope: build` on relationships into it |
| all | C203 `waybill:scope-classification-source` = `bootstrap-compiler` |

## Edges

- An added component's dependencies are drawn by spec 1653's step from the committed table. A dependency resolves to a component of the same label by name, or else to whichever component holds the version that release ships (spec 1655 R1).
- No component that is not build-only gains a dependency on an added component (FR-004).

## Document-scope effects (expected, predicted per golden)

- C190 `boot-library-edges-incomplete`: its counts change with the added C247 values.
- CycloneDX `compositions` and the SPDX completeness annotations: the added components join the Hackage group (spec 1677).
- No other document-scope field changes.

## Unchanged

- Documents without `--nix-closure`.
- Closures naming no bootstrap compiler.
- The project compiler's set (spec 1674).
- Every component present before the change.
