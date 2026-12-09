# Baselines at the base (T004)

## Predictions (written before the first run)

All at `02d303b1`.

| Tree | Predicted at the base |
|---|---|
| `config_versionless` | Three bitcode file components, no owner. No package component. The config is not read, so C225 is absent or has no `exported-targets`. |
| `config_with_version` | `waybillfixturedev@4.5.6` from the version file, listing only its version file. The bitcode has no edge (the config is not read). |
| `config_generated` | The library, no owner; no package component. |
| `exports_versionless` | The library with no edge. C225 `exported-targets.no-package-version` = 1. |
| `exports_also_versioned` | The library depends on `waybill-fixture-xb@2.0.0` only. `no-package-version` = 1 (from `xa`). |
| `two_versionless` | No edge. `no-package-version` = 2. |
| `search_pairs_versionless` | The project `waybill-fixture-app@1.0`. The search for `WaybillFixtureV` is unresolved (C243), since no record answers it. The library has no edge. |
| `test_package_versionless` | The program is not test-scoped: a test package needs a record today. `no-package-version` = 1. |
| `static_paths_therock` | The shared library is listed by the submodule component. The static library is a component (spec 1709) and is not listed. |
| `static_debug_only`, `static_headers_only` | The static library is a component, not listed. The submodule component exists with no binaries listed. |
| `static_vendored` | The static library is a component; no bundled tree. |
| `static_thin` | One `ar` component. |
| `traps` | The three libraries are components with no owner and no listing. |
| `control` | The library depends on `waybill-fixture-k@1.2.3`. |

## Measured (15 baselines saved at the base)

| Tree | | Note |
|---|---|---|
| `config_versionless`, `config_generated` | held | no package, no C225 |
| `config_with_version` | held | `waybillfixturedev@4.5.6`; bitcode unowned; C225 has no `exported-targets` |
| `exports_versionless`, `exports_also_versioned`, `two_versionless` | held | `no-package-version` 1, 1, 2 |
| `search_pairs_versionless` | **failed** | An unanswered `find_package(WaybillFixtureV)` already makes a versionless `waybillfixturev` component (C55 `cmake-find-package`) and an edge from the project to it. C243 `unresolved` is 0. The new versionless package has the same PURL (`pkg:generic/waybillfixturev`), so it will merge with that component, not pair with a record. |
| `test_package_versionless` | **failed** | The program is already test-scoped (`exported-targets-test-package`). `attach_exported_targets` declares a test package's files before looking for a record. Research R5's `test_scope.rs` row covers only the package component's own scope. |
| `static_paths_therock` | held | The shared library is listed by `waybill-fixture-llvm`; the static one is not |
| `static_debug_only`, `static_headers_only`, `static_vendored`, `static_thin` | held | |
| `traps`, `control` | held | |

**Consequences for the implementation:**
- **R5's search-pairing row is restated.** Where the tree searches for a package that only a versionless export set or config declares, the search's versionless component and the new package are one PURL. The expected after-state: one component whose files depend on it and whose searcher depends on it. Whether `cmake_search_pair.rs` needs to match `cmake-package-config` at all is decided when T008 runs this tree.
- **US1's `test_package_versionless` assertion** becomes: still scoped, and the new package component scoped too (as a versioned test package's is).
