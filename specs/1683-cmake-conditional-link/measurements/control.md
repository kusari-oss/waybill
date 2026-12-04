# Control: the link half under each enclosing condition *(measured, 2026-12-02)*

`main` at `bb8dc224`, after #1758 and #1783 merged (the link half is unchanged
since spec 1543). First measured at `55a095bf`, spec 1680's head; every row was
the same there. `cargo build --release`, macOS arm64.
Each case is one tree: an installed-library record
(`shared/sdk/lnx/lib/cmake/waybill-fixture-sdk/waybill-fixture-sdkConfigVersion.cmake`,
version 1.0.0) linked from the top `CMakeLists.txt` by
`target_link_directories(… shared/sdk/lnx/lib)` + `target_link_libraries(… waybill-fixture-sdk)`.

Reproduce: `probe/probe.sh <waybill> <out-dir>`.

| Case | CycloneDX scope | C122 | C235 |
|---|---|---|---|
| `none` | required | - | `-` |
| `if-linux` | excluded | cmake-conditional-link | `["CMAKE_SYSTEM_NAME STREQUAL Linux"]` |
| `if-unix` | excluded | cmake-conditional-link | `["UNIX"]` |
| `else-of-win32` | excluded | cmake-conditional-link | `["else: WIN32"]` |
| `superbuild` | excluded | cmake-conditional-link | `["NOT CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR"]` |
| `option-on` | excluded | cmake-conditional-link | `["X"]` |
| `option-off` | excluded | cmake-conditional-link | `["X"]` |
| `unknown-var` | excluded | cmake-conditional-link | `["SOME_UNSET_THING"]` |
| `function-body` | excluded | cmake-conditional-link | `["function: helper"]` |
| `search+link-if-unix` | required | - | `-` |
| `search+link-option-off` | excluded | cmake-conditional | `["X"]` |

**Reading.** Every link inside a block makes the record Optional
(`excluded`, C122 `cmake-conditional-link`), whatever the condition: a
platform check, the `else` of `if(WIN32)`, the super-build guard and a
default-ON option all exclude a library the tree links in its default
configuration. Only `option-off` is optional by default. `unknown-var` is
excluded too, where spec 1641 keeps an unknown chain in scope.

**The last two rows** add a `find_package` of the same name beside the link.
There, spec 1641's evaluation of the search decides: `if(UNIX)` is required,
the default-OFF option Optional with the search half's C122 `cmake-conditional`.
So the defect reaches only records that **links alone** bring into the graph,
the vendored-SDK shape spec 1543 was written for (TheRock's `wkmi`).

How many such records exist on TheRock, the quality corpus or the public
corpus is **not measured yet** (SC-001).
