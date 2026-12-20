# Contract: what a Maven source scan's document says (spec 1982)

What a second component can observe in CycloneDX, SPDX 2.3 and SPDX 3 output. The three formats carry the same values through the existing channels (scope, C122, C151, `waybill:source-files`).

## Which components exist

| Declared in | Component | Edge from the project |
|---|---|---|
| `<project><dependencies>` | yes, as today | yes |
| `<profiles><profile>` with `<activeByDefault>true</activeByDefault>`, in `<dependencies>` | yes, scoped as if in `<dependencies>` | yes |
| any other `<profiles><profile>`, in `<dependencies>` | yes, optional (below) | yes |
| `<build><plugins><plugin><dependencies>` | **no** (was runtime) | **no** |
| `<build><pluginManagement><plugins><plugin><dependencies>` | **no** (was runtime) | **no** |
| a profile's `<build>…<plugin><dependencies>` | **no** | **no** |

The plugins themselves are not components, as today.

## A component's scope

1. **One declaration:**
   - its own `<scope>` when present;
   - else the managed scope from the effective POM (the POM, its parents in the tree or the local repository, and the BOMs they import; nearest wins);
   - else compile.

   The mapping is unchanged: `test` → test (CycloneDX `excluded`); `provided` → build; `compile`, `runtime`, `system` → runtime.
2. **A dependency of a profile that is not active by default:** a runtime scope becomes optional, while test and build stay. It carries `waybill:lifecycle-scope=optional`, CycloneDX scope `excluded`, and C122 `waybill:optional-derivation=maven-profile`.
3. **Several declarations of one coordinate in the tree:** the merge of their scopes (runtime, then optional, then build, development, test), whatever order the files are read in. C122 is present only when the merged scope is optional, with the value of the declaration that made it so. Every declaring `pom.xml` is cited, as since #2094.

## A component's version

- **A versionless declaration:** takes the managed version from the whole in-tree parent chain, as one level did before. When that version is the module's own coordinate, the dependency and the module are one component.
- **When no managed version is found:** `@unknown`, design tier, as today. When the chain stopped at a parent that is neither in the tree nor in the local repository, C151 `waybill:unresolved-reason` names it: `no <version> in pom.xml; managed versions beyond <group>:<artifact>:<version> are unknown (the parent POM is neither in the scan root nor in the local repository)`. Otherwise the reason is unchanged.
- **A version managed only by a profile that is not active by default:** not applied.

## New vocabulary

- **C122 `waybill:optional-derivation`:** the value `maven-profile`, "declared in a Maven profile that is not active by default". `docs/reference/sbom-format-mapping.md` row C122 lists it.
- No new field, property or reason code.
