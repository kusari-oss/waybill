# Contract: compile-edge resolution after spec 1673

Extends spec 1653 FR-009 and `specs/1653-cmake-build-tree/contracts/`. The CLI
surface is unchanged: no new flags. Scans without `--cmake-build-tree` are
byte-identical to `main`.

## C1. Every compile edge resolves (US1)

For every relationship with `cmake-compile-include` provenance:
- CycloneDX: its `dependsOn` target is a `components[].bom-ref` or the
  `metadata.component`.
- SPDX 2.3 and SPDX 3: the edge exists, with the same endpoints as in CycloneDX
  (parity check).

An edge whose search entry was paired targets the absorbing component. An edge
that no component can take is not emitted, and C246 `compile-edges-dropped`
counts it. The key is added only if US1 reproduces.

## C2. A build root is never an install prefix (US2)

For any `<Name>_DIR`, an include path gives an edge to `<Name>` by rule 3 only if
the matched prefix is not a configured build directory. Given
`Sub_DIR=<b>/lib/cmake/Sub`, an include of `<b>/include/…` gives no edge to `Sub`.
Given `Sub_DIR=<b>/stage/sub/lib/cmake/Sub`, an include of
`<b>/stage/sub/include/…` still gives one. Each skipped match is counted in C246
`build-root-prefixes-skipped`.

## C3. Fetch outranks search (US3, conditional)

If US3 reproduces: when a name has a fetch component and a package-search
component, a compile include resolved to that name targets the fetch. If it does
not reproduce: behaviour is unchanged, and the code comment states the ranks as
they are.

## C4. Launcher and SYSTEM-include spellings (US5, conditional)

Compiler detection and include-flag reading handle exactly the spellings recorded
in `measurements/us5-msvc.md`, in both the compilation database and file-API
fragments. A spelling absent from every capture is not handled.

## C5. Performance (US4, conditional)

If US4's cost exceeds the R4 threshold, the change is output-neutral: every
compile-edge fixture and every spec 1653 fixture is byte-identical before and
after.
