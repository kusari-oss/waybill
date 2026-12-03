# Contract: one component per library file; resolved linkage is an edge

Scope: `waybill sbom scan --path <dir>` and image scans, binary tier only.

## C1. A link to an in-root binary is an occurrence

Given `lib/libx.so → libx.so.1 → libx.so.1.2.3`, where the last is an unclaimed supported binary under the root:
- **One component:** `pkg:generic/libx.so.1.2.3?file-sha256=<h>`, named `libx.so.1.2.3`.
- **Occurrences:**
  - CycloneDX `evidence.occurrences[].location`: `lib/libx.so`, `lib/libx.so.1`, `lib/libx.so.1.2.3`, in lexicographic order, as `deduplicator::canonicalize_source_files_by_purl` (spec 148) sorts every component's paths.
  - All three formats: the same set in C18 `waybill:source-files`, the cross-format carrier for a binary-tier component's paths, checked with `assert_parity`. C92 `waybill:file-paths` is file-tier only and does not apply.
- **Gone:** no `pkg:generic/libx.so?…` or `pkg:generic/libx.so.1?…` component.

## C2. Unchanged cases

| Link leads to | Result |
|---|---|
| a file outside the root | as today: a component named for the link |
| nothing (dangling), or a loop | no component |
| a path a package-db reader claimed | as today |
| a target the binary tier skips (test input, excluded, out of size bounds, build intermediate) | no component for the link either |
| a target collapsed into a CPython or OpenJDK runtime component | the link's path joins that runtime component's paths, as today |
| a directory | #1056's handling, unchanged |

## C3. A resolved soname is a runtime dependency edge

Given `bin/tool` needing `libx.so.1`, which resolves under the root (standard dirs, or `RUNPATH`/`RPATH` per research R2) to `lib/libx.so.1.2.3`:
- **CycloneDX:** `dependencies[]`: `bin/tool`'s component `dependsOn` `pkg:generic/libx.so.1.2.3?file-sha256=<h>`.
- **SPDX 2.3:** `DEPENDS_ON` between the same two packages.
- **SPDX 3:** the equivalent `dependsOn` relationship, runtime.
- **Gone:** no `pkg:generic/libx.so.1` component.
- **Occurrences:** `libx.so.1.2.3`'s are only its own and its links' paths. `bin/tool` is not among them.
- **Several sonames reaching one file** give one edge per needing binary.

## C4. Unresolved, partial and claimed sonames

- **Resolves nowhere for any needing binary:** as today, one `pkg:generic/<soname>` component whose occurrences are the needing binaries.
- **Resolves for some needing binaries:** they get C3's edge. The soname component remains, listing only the binaries it does not resolve for.
- **Resolves to a claimed path:** as today, no component.

## C5. Determinism

The same tree scanned three times, or with directory entries in another order, gives identical documents, apart from serial number and timestamp, which the existing harnesses mask.
