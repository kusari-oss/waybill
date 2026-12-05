# Consumers of the four readers (FR-001)

Read from `main` at `03af5fe5`. Paths are under `waybill-cli/src/scan_fs/`.

## Where each is run

All four are registered by hand in `build_pilot_registry` (`package_db/mod.rs`: pip `:2773`, git-submodule `:2832`, installed-lib `:2835`, cmake `:2841`) and finalized by hand in `run_shared_walker_pilot`, after `finalize_all` has run the 20 catalogers, in this order: pip (`:3003`), git_submodule (`:3040`), installed_lib (`:3052`), cmake (`:3064`).

## What each takes

| Reader | Scan-wide values | From another reader |
|---|---|---|
| pip | root, `include_dev`, exclusions | nothing |
| git_submodule | root | nothing |
| installed_lib | root, exclusions | nothing |
| cmake | root, exclusions, `include_vendored` (the `WAYBILL_INCLUDE_VENDORED` variable, read in `read_all` at `:1704`) | git_submodule's `SubmoduleDirs` (`:3070`) |

`include_vendored` is not in `CatalogContext` today. It joins it the way spec 1690 moved the gradle options (`catalog/context.rs`).

**Edges between readers at finalize: one.** git_submodule → cmake. No cycle.

Inside cmake the directories have one use: rule 4 of the build-tree compile-edge resolver (`package_db/cmake/build_tree/compile_db.rs:375`), which turns an include directory under a submodule into an edge to the submodule's component. It runs only when a build tree is given. Its control is the existing test `cmake_build_tree.rs::an_include_inside_a_submodule_is_an_edge_to_it`.

## What each returns, and who reads it

| Value | Carried in | Read at |
|---|---|---|
| pip entries | `SharedPilotOutput.pip` | `package_db/mod.rs:1952` (appended to `out`) |
| cmake entries | `.cmake` | `:2281` |
| cmake declared-download counts (C229, already the wire string) | `.cmake_declared_downloads` | `:2282` → `diagnostics.cmake_declared_downloads` |
| cmake fetch accounting | `.cmake_fetches` | `:2291`; edited by `cmake::fetches::merge_into_existing` at `:2523` once every reader's entries are in; split into `diagnostics.cmake_fetch_coverage`, `cmake_build_tree_coverage`, `cmake_find_coverage`, `cmake_links`, `cmake_compile_edges` at `:2526`–`:2539` |
| git_submodule entries | `.git_submodule` | `:2288` |
| git_submodule coverage (C222) | `.git_submodule_coverage` | `:2289` → `diagnostics.git_submodule_coverage` |
| git_submodule directories | `.git_submodule_dirs` | cmake (`:3070`); `:2290` → `diagnostics.git_submodule_dirs`, then `scan_fs/mod.rs:614`, read by `cmake_search_pair::pair` (`:1641`), `cmake::projects::mark_vendored` (`:1644`), `declared_attach::OwnerIndex::build` (`:1648`, `:1814`) |
| installed_lib records | `.installed_lib` | `:2559` → `DbScanResult.installed_lib_records`, then `scan_fs/mod.rs:659`–`:774` (`installed_lib::resolve::*`, after the binary scan) |

Eight fields of `SharedPilotOutput` (18 today).

## Why pip was not moved in spec 1689

`specs/1689-cataloger-trait/measurements/slice.md:38` gives the reason: "followed by `collect_record_owners`; its `RecordOwners` feed the Go binary reader". Read again: `pip::collect_record_owners(rootfs)` (`package_db/mod.rs:2007`) takes only the root and does its own walk. It reads nothing `pip::finalize` returns. So the reason recorded does not block the move; pip returns only entries.

## The registry-build fallback

When `ReaderRegistryBuilder::build` fails, the pilot logs one WARN and returns `SharedPilotOutput::default()` (`:2977`–`:2983`): every shared-walker reader's results are dropped, the four included, and nothing in the document says so. `build` fails only on a repeated reader identifier, which a test rules out for the built-in list. Unchanged by this feature; listed with spec 1692's silent drops for #1483.
