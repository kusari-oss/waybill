# Contract: vendored-tree builds (US3, FR-007 to FR-010)

## Which binaries

A binary file component B qualifies when all of these hold:
- **Its reader finding has a chain:** `sole_tree` is `Some(chain)`. Every compiled, non-toolchain source path in its read-only data lies under a vendored marker (`external`, `third_party`, `third-party`, `3rdparty`, `_deps/<x>-src`), and all paths share one chain `[project, tree₁, …, treeₙ]`.
- **Nothing else owns it:** B is not listed in any C227, has no owner under FR-018's record selection, and is not contained (`parent_purl` is `None`).

## What is created

For each distinct chain, as a prefix tree across all qualifying builds:
- **One tree component per tree name, per container:** `pkg:generic/<alias(treeᵢ)>`.
  - It is versionless, with `waybill:version-absence` `not-declared`.
  - Its `waybill:source-mechanism` is `vendored-tree-build`.
  - Its C227 lists the builds it contains directly.
- **Containment:**
  - each build in `treeₙ`'s component;
  - `treeᵢ` in `treeᵢ₋₁`;
  - `tree₁` in the vendoring project's installed record, when `project` names one exactly as spec 1534 names a package from a path segment.
- **No such record:** `tree₁` is top-level. When unreachable, it carries C45 `unrecorded-vendoring-project`.

## What is removed

For a qualifying B only, removed in the same pass that contains it, its nested bundled-tree children (spec 1534) whose name is on its own chain. A binary with `sole_tree` that does not qualify keeps its children. Predicted on the SDK (T004 confirms which of these binaries qualify):
- `dyninst` under 8 Dyninst libraries;
- `gotcha` and `timemory` under `libgotcha.so.2.4.2`;
- `gotcha` under `libgotcha.so.3.0.0`.

Other nested children stay.

## Not done

- **Install location and file name are not used** (FR-009). File-name versions (`libgotcha.so.3.0.0`) are not read.
- **Builds with a path outside the tree, or in two trees,** are unchanged.

## Formats

As `containment.md`: CycloneDX nesting, SPDX `CONTAINS`/`contains`.
