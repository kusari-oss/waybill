# Contract: C261 `waybill:cmake-version-included-by`

- **Scope:** component.
- **Present on:** a component made from a CMake version record whose version file was found through its config's `include(${CMAKE_CURRENT_LIST_DIR}/<file>)` (spec 1711 FR-012). Absent everywhere else.
- **Value:** string, the including config file's path relative to the scan root, `/`-separated. Example: `lib/cmake/rocprofiler-systems/rocprofiler-systems-config.cmake`.
- **Meaning:** the component's version is the one the package's own files state, read from a file its config loads. CMake's `find_package` version selection does not read that file (measured, research R4): a `find_package(<Name> <version>)` against this package fails, and `<Name>_VERSION` is not set.
- **Carriers:** CycloneDX `properties[]`; SPDX 2.3 per-package `annotations[]` envelope; SPDX 3 `Annotation`. Parity: `SymmetricEqual`, not order-sensitive.
- **Native audit (Principle V):** none of CycloneDX 1.6/1.7, SPDX 2.3 or SPDX 3.0.1 has a field for the file a version was read from. C55 stays `cmake-package-version`.
