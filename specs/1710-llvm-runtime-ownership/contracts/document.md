# Contract: what the documents say

## A file named by a versionless CMake package

- **CycloneDX:**
  - a component `pkg:generic/<name>` with no `version`, properties `waybill:version-absence` = `not-declared` and `waybill:source-mechanism` = `cmake-package-config`;
  - each named file's component lists it in `dependencies[].dependsOn`.
- **SPDX 2.3:** a package with no `versionInfo`, the two annotations, and `DEPENDS_ON` from each file's package.
- **SPDX 3:** a `software_Package` with no `software_packageVersion`, the two annotations, and `dependsOn` from each file's package.

## A static library whose members carry source paths

- **With a TheRock manifest:** it is listed in the submodule component's `waybill:embedded-path-binaries` and `waybill:source-files`, exactly as a shared library with the same paths is (spec 1705).
- **With an installed record named by its paths:** it is attributed to that record (spec 1534).
- **With vendored paths:** bundled-tree components are nested under it (`parent_purl`, CycloneDX nested `components[]`), as under a shared library.

## C225

New keys per data-model. A tree without a self-deriving config and without static libraries carrying paths has a C225 byte-identical to the base.

## Never

- A version on a versionless package, from any source.
- An attribution from the compiler stamp, the OpenMP interface version or a directory name.
- A component for an archive member.
