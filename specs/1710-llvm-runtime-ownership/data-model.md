# Data model

## Versionless CMake package (R1, R2)

Made per directory when all of these hold:
- the directory's export set or hand-written config names at least one shipped file;
- no version record exists (same directory, or same prefix and name);
- the directory holds no file whose name ends `version.cmake` (otherwise its locations count `version-file-present`);
- no versioned record of the same lowercase name exists anywhere in the scan (otherwise they count `named-by-versioned-record`).

| Field | Value |
|---|---|
| name | the directory's name, lowercased (`openmp`, `amddevicelibs`) |
| purl | `pkg:generic/<name>` (no version) |
| version | empty |
| C197 `waybill:version-absence` | `not-declared` |
| C55 `waybill:source-mechanism` | `cmake-package-config` (new value) |
| `waybill:source-files` | the declaring files and the shipped files they name, as for a record |
| record kind | `RecordKind::CmakeConfig` |

## File-to-package edge, extended (spec 1705)

A file component's owners are the packages whose declarations name it.

| Owners | Edge |
|---|---|
| versioned records only, one version | edge to each (spec 1705, unchanged) |
| versioned records, different versions | none, `ambiguous` (unchanged) |
| versioned and versionless | the versioned rule only; versionless owners are ignored |
| exactly one versionless package | edge to it (new) |
| two or more versionless packages | none, counted `ambiguous` |

## Self-derived prefix (R2)

```text
get_filename_component(<V> "${CMAKE_CURRENT_LIST_FILE}" PATH)   # V = directory of the file
get_filename_component(<V> "${<V>}" PATH)                        # repeated n times: n raises
IMPORTED_LOCATION[_<CONFIG>] "${<V>}/<rest>"                     # resolved: dir raised n times, joined with rest
```

A location that does not begin with `${<V>}/` is `unresolved-location`. One variable per file: the first derived from `${CMAKE_CURRENT_LIST_FILE}`.

## Static-library string region (R3)

For each ELF member of an `!<arch>` archive, in member order: `.rodata*` and `.data.rel.ro*` section data, concatenated, capped at 16 MB in total. Non-ELF members, debug sections and thin archives contribute nothing. Nothing is extracted to disk.

## C225 additions (R6)

- **`exported-targets.versionless`:** locations attached to a versionless package.
- **`exported-targets.version-file-present`** and **`exported-targets.named-by-versioned-record`:** locations given no versionless package by the two guards, present only when non-zero.
- **`package-config`:** `{attached, locations, not-shipped, read, unresolved-location, versionless}`. Present only when a self-deriving config was read.
- **`embedded-paths.static-libraries`:** how many of `embedded-paths.read` were static libraries.
