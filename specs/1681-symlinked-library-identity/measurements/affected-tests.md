# Spec 1681 T001: affected existing tests, predicted before any code change

Survey (2026-12-03, branch base `f7c7c35e`): every test that creates a symlink, and every test that asserts a soname or linkage component. Each was read; the prediction is written before T010. The actual outcome is recorded under it after T013 and T022.

## Tests that create symlinks

| Test | What the link is | Prediction |
|---|---|---|
| `scan_binary.rs` 295, 390 | directory links (`bin → usr/bin`) | **Unchanged**: #1056's directory handling is untouched (FR-011). |
| `scan_binary.rs::python_collapse_catches_unversioned_symlink` (722) | `usr/local/bin/python3 → python3.11` and `python → python3.11`. It asserts no file-level component, one `cpython@3.11`, and `waybill:source-files` listing all three paths. | **Unchanged, but only with T011's collapse handling.** The two links become aliases of `python3.11`, and T011 hands them to the CPython collapser with their target. Without that, the umbrella's `source-files` would lose `python3` and `python` and the test would fail. That makes this test the regression guard for U1. |
| `scan_determinism.rs::d1_symlink_chains_to_different_bytes_stay_apart` (170) | two chains `libwaybill-fixture-g.so → .so.3 → .so.3.0.0` and `→ .so.2 → .so.2.4.2`. It asserts 2 file components *named `libwaybill-fixture-g.so`*, the chains' head link. | **Changes.** After folding, the components are named for the real files, `libwaybill-fixture-g.so.3.0.0` and `libwaybill-fixture-g.so.2.4.2`, so there are 0 components named `libwaybill-fixture-g.so`. The test's intent, two chains to different bytes staying two components, still holds; its name filter must move to the real file names, one each. |
| `scan_determinism.rs::control_the_comparison_detects_a_difference` (115) | `libwaybill-fixture-c.so → .so.1`, in two trees with different bytes | **Unchanged**: the two trees still differ. |
| `installed_lib_us1.rs` (153, 183, 193) | `.pc` file links | **Unchanged**: not binaries, and the binary tier ignores them. |
| `installed_lib_targets.rs` (314) | directory link `opt/rocm → rocm-7.0` | **Unchanged**: a directory link. |
| `closure_runtime_scope.rs::lib_links_store` (1895) | links between Nix store outputs in a separate store tempdir, read by the runtime-closure rules | **Unchanged**: not binary-tier discovery of the scan root. The closure tier's `embedded_contents` (`binary/embedded.rs`) also calls `discover_binaries`; it is given `paths` plus every alias link, the same set as today, so closure documents cannot move (T010). |
| `scan_walker_loops.rs`, `cmake_walker_depth_symlink_cycle.rs` | directory loops | **Unchanged**: directory links. |
| `path_target_name.rs` (153), `project_discovery_haskell.rs` (454) | the scan root itself is a link | **Unchanged**: the root's own link is resolved by the existing root handling, not by file-link folding. |

## Tests that assert soname or linkage components

| Test | Fixture | Prediction |
|---|---|---|
| `binary_kind_technique.rs` k1 and k6 | Mach-O dylibs loading `/usr/lib/libwaybill-fixture-dep.1.dylib` (absolute path) | **Unchanged**: a soname containing `/` is never resolved (Mach-O path loads are out of scope, T018). |
| `binary_source_paths.rs::every_source_path_is_relative_and_separate` | `/bin/ls` copied to `a/bin/tool` and `b/bin/tool` | **Unchanged**: the libraries it needs are not in the tree. |
| `scan_binary.rs::linkage_evidence_dedups_across_parent_binaries` (967) and the `/bin/ls` control (121) | host binary copies | **Unchanged**: same reason. |
| `python_owned_binaries.rs` control (33), 522, 528, 793 | Mach-O loads with `@loader_path`/`$ORIGIN` paths, and owned-package notes | **Unchanged**: spec 1536's same-package match runs first, and path-shaped loads are not resolved (FR-009). |

## Outcomes

### After US1 (T012)

- **`scan_binary.rs::python_collapse_catches_unversioned_symlink`:** passes, as predicted. The links are handed to the CPython collapser with their target (T011).
- **`scan_determinism.rs::d1_symlink_chains_to_different_bytes_stay_apart`:** failed, as predicted (0 components named for the head link). Its filter now checks that no component is named for the head link and that there is one component per chain under the real file names. The intent (two chains, two components, both identifications nested) is kept. All 8 `scan_determinism` tests pass.
- **`binary/discover.rs` and `binary/embedded.rs` unit tests:** 23 of 23 pass.

### After US2 (T020)

- **`binary_kind_technique` (k1, k6), `binary_source_paths` and `scan_binary`:** pass unchanged, as predicted.
- **`python_owned_binaries.rs::us2_unowned_binary_linking_a_pip_library_reports_linkage`: NOT predicted.** Its Mach-O app loads `libwaybill-fixture-shared.dylib` by a **bare name**. The library ships in the tree at `usr/lib/`, as a spec 1536 owned binary, so FR-006 resolves it through the standard directories, and the soname component becomes an edge from the app to the library's file component.
  - **Why the prediction missed:** it assumed every Mach-O load is path-shaped (`@rpath/…`, `/usr/lib/…`). A bare-name load is resolved like an ELF soname.
  - **Test change:** the test now asserts the edge, and no soname component. Its intent (the pip claim no longer hides the linkage) is kept.
  - The other 21 `python_owned_binaries` tests pass unchanged.

### Gate (T022)

`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` reported `GATE_RESULT=pass` and `9667 tests run: 9667 passed (1 slow), 56 skipped`. No in-repo golden changed, so no regeneration was needed.
