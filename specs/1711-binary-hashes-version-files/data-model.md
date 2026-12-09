# Data model: spec 1711

## File-level binary entry (changed)

`PackageDbEntry` built by `entry::make_file_level_component_hashed` and `entry::make_device_code_component`.

| Field | Before | After |
|---|---|---|
| `purl` | `pkg:generic/<file>?file-sha256=<hex>` | unchanged |
| `hashes` | `[]` | `[ContentHash { Sha256, <hex> }]`, the PURL's digest |

Invariant: for every entry whose PURL carries `file-sha256=<hex>`, `hashes` holds exactly one SHA-256 and it equals `<hex>`. Static-library and archive entries already satisfy it.

## CMake version record (changed)

`installed_lib::Record`, kind `RecordKind::CmakeVersion`.

| Field | Meaning |
|---|---|
| `path` | the version file: one of the four names (R4), or a file a config includes (R5) |
| `name` | the config stem: the part before `Config` / `-config` |
| `included_by` (**new**, `Option<PathBuf>`) | `Some(config path)` when the version file was found through the config's `include()`; `None` for the four names |

Selection rules, per directory:
1. A file whose name is one of the four spellings is a record.
2. When both `<X>Version.cmake` and `<X>-version.cmake` exist for one config stem `<X>`, only `<X>-version.cmake` is a record (CMake's order, R4).
3. A config `<X>.cmake` (`classify_config`) whose top-level `include(${CMAKE_CURRENT_LIST_DIR}/<f>)` names `<f>` ending `-version.cmake` or `Version.cmake`, in the same directory, makes `<f>` a record with `included_by = Some(<X>.cmake)`, unless rule 1 already gave that config stem a record.

## `targets::Parsed` (changed)

| Field | Meaning |
|---|---|
| `version_includes` (**new**, `Vec<String>`) | the `<f>` of each qualifying top-level `include(${CMAKE_CURRENT_LIST_DIR}/<f>)`, file order |

## Guard (spec 1710, changed)

`NoRecord::VersionFilePresent` holds for a directory with no live record when a CMake version record of any outcome came from that directory, not when any file name there ends `version.cmake`.

## Emitted

- Component of an included-version record: C55 `cmake-package-version`, plus C261 `waybill:cmake-version-included-by` = the config's root-relative path.
- No new document-scope keys. C225's existing keys move as predicted in research R7.
