# Data model: spec 1995

- **`ReasonCode::DeclaredDependenciesUnresolved { counts }`** (existing): now counted for `gem` beside `npm`.
- **`ReasonCode::FileComponentsUnattached { count }`** (new): file-tier components with no edge. Rendered `file-components-unattached: <n>`. Lowers `complete` to `partial`.
- **`UNRESOLVED_COUNTED`**: `["gem", "npm"]`.
- **`is_native_declaration`** (was `is_cmake_declaration`): CMake mechanisms plus `VcpkgManifest` and `ConanRecipe`.
- **`waybill_common::types::vocab::reader_ecosystem(reader) -> &str`** (moved): `gradle` → `maven`, `pip` → `pypi`, else the reader.
