# Contract: what a document says about a declared version, and what it counts as unread (spec 1984)

What a second component can observe in CycloneDX, SPDX 2.3 and SPDX 3 output, through the existing channels.

## A declared version (composer, cocoapods, hex, Maven, Gradle in both DSLs, sbt, helm, NuGet, pub)

With no lockfile that pins the dependency:
- **An exact version:** the package URL's version, without any exact operator. Exact means a plain version (`1.4.0`, `1.2.3+build.5`, `r09`) or the ecosystem's explicitly exact form (`=1.4.0`, `==1.4.0`, `[1.4.0]`, Gradle's `1.4.0!!`), each giving `1.4.0`. A NuGet or Maven bare version is exact. A plain version is unchanged; an exact form loses the operator it carried into the version before.
- **Anything else** (a range, `1.+`, `latest.release`, `RELEASE`, `1.*`, `*`, `any`, a helm partial `1.2`, a composer branch such as `dev-main`):
  - a package URL with no version;
  - `waybill:requirement-ranges` holding the requirement as written;
  - design tier;
  - C151 `waybill:unresolved-reason`, in the reader's words. Maven and NuGet, new: `version range in pom.xml; no version resolved` and `version range in <file>; no packages.lock.json pins it`.
- **No version declared** (an SDK, path or git dependency, or no constraint): a package URL with no version, never `unspecified`, and no `waybill:requirement-ranges` entry.

With a lockfile, the locked version, as today.

## conan

- **`[test_requires]` and `test_requires = [...]`:** each entry is a component with test scope.
- **A quoted list element is one requirement, spaces included:** `"r/[>=1.0 <2]"` gives a versionless `pkg:conan/r` with `[>=1.0 <2]` in `waybill:requirement-ranges`.

## Counting unread declarations

- **Every C341 `waybill:unnamed-declarations` record counts** in C105's `declarations-unread: <n> <reader>`. pip's records count under `pip`.
- **A counted record makes C104 `partial`,** and CycloneDX `compositions[]` does not claim its ecosystem complete (`pip` → `pypi`).

## Vocabulary

- **No new field or property.** `declarations-unread` gains the reader name `pip`.
- **C151 gains two display-only strings** (Maven, NuGet).
