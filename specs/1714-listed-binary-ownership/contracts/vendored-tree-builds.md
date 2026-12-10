# Contract: vendored-tree builds (US3, FR-007 to FR-010)

Revised at T018 (clarification): the first version created tree components
(`pkg:generic/<tree>`) and a chain file ⊂ tree ⊂ project. That identity is the
one spec 1534 gives the same tree nested inside other binaries, and CycloneDX
nesting and SPDX both key containers by PURL: on the SDK, `timemory` is nested
in 10 other binaries, so `libgotcha.so.2.4.2` would have been emitted under
each of them.

## Which binaries

A binary file component B qualifies when all of these hold:
- **Its reader finding has a chain:** `sole_tree` is `Some(chain)`. Every compiled, non-toolchain source path in its read-only data lies under a vendored marker (`external`, `third_party`, `third-party`, `3rdparty`, `_deps/<x>-src`, and spec 1687's others), and all paths share one chain `[project, tree₁, …, treeₙ]`. A path through an excluded tree (`sysdeps`) has no chain.
- **Nothing else owns it:** B is not listed in any C227, has no owner under FR-018's record selection, and is not contained (`parent_purl` is `None`, so pip ownership wins).
- **It is a library** (clarification, T025): `binary_role` is a shared or static library. On the SDK, 48 test programs that link googletest statically carry only googletest's paths; they are not googletest builds.

## What happens

- **A project record:** the installed versioned records whose lowercase name equals `project` (spec 1534's `STOPLIST` excluded). When they state one PURL, that record contains B.
- **Several records of that name with different PURLs:** nothing contains B (counted).
- **No such record:** B stays top-level and carries the internal annotation `waybill:vendoring-project` (`project`). When unreachable, its C45 is `unrecorded-vendoring-project`.
- **Nested children:** unchanged. B keeps spec 1534's nested tree identities (`dyninst`; `timemory` and `gotcha`). No component is created and none is removed, so no cycle can form (FR-009a).

## Not done

- **Install location and file name are not used** (FR-009). File-name versions (`libgotcha.so.3.0.0`) are not read.
- **Builds with a path outside the tree, or in two trees,** are unchanged.

## Formats

As `containment.md`: CycloneDX nesting, SPDX `CONTAINS`/`contains`.
