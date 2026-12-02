# US2: a build root reached by the prefix walk *(measured, 2026-11-30)*

**Verdict: reproduced (attribution).** With `Sub_DIR=<build>/lib/cmake/Sub`,
rule 3's prefix walk reaches `<build>`, and the project's own generated header
directory `<build>/include` is attributed to `Sub`. In this fixture the
resulting compile edge `top -> sub` coincides with the `find_package(Sub)`
declaration edge, so the edge set is unchanged and the visible damage is C246
`compile-edges: 1` where 0 is correct. Where the search is declared by a
different owner than the one compiling the generated header, the same
attribution would add a false edge (inference, not measured here).

## Setup

- Fixtures (CMake 4.4.5, Ninja; probe image as US1):
  - `c1673-build-root-prefix`: #1734's shape. `ExternalProject_Add(sub … INSTALL_DIR ${CMAKE_BINARY_DIR})`
    installs only `lib/cmake/Sub/SubConfig.cmake`; `find_package(Sub)` on the
    second configure; `app.c` includes the generated `<build>/include/gen/config.h`.
  - `c1673-staged-subpackage` (positive control, TheRock's shape): `INSTALL_DIR <build>/stage/sub`,
    with headers; `app.c` includes both the generated header and `<sub/sub.h>`.
- Binary: `main` `7be2231d`'s `waybill-cli/src` + `waybill-common`, built
  separately (US1's fix would change pairing here). Confirmed to be main's code: it
  still emits US1's dangling target.

## What main emits

`c1673-build-root-prefix`:

```text
== CycloneDX dependency edges (3)
  pkg:generic/top -> pkg:generic/sub
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/sub
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/top
== compile edges: in the scan, not in the baseline (0)
== CycloneDX targets not a component: 0
== SPDX 2.3 dependency relationships: 3; dangling: 0
== SPDX 3 dependency relationships: 3; dangling: 0
== C246
  {"build-dirs": 2, "build-only": 1, "build-trees": 1, "compile-edges": 1, "configured-values-applied": 0, "conflicts": 0, "declarations": {"incomplete": 0, "no-evidence": 0, "not-taken": 0, "taken": 0}, "file-api-replies": 1, "file-api-stale-replies": 0, "include-dirs-unresolved": 0, "signal-disagreements": 0, "source-mismatch": 0, "unreadable-files": 0}
== components by name (names with more than one component, and the US names)
  sub: ['pkg:generic/sub']
```

`c1673-staged-subpackage`:

```text
== CycloneDX dependency edges (3)
  pkg:generic/top -> pkg:generic/sub
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/sub
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/top
== compile edges: in the scan, not in the baseline (0)
== CycloneDX targets not a component: 0
== SPDX 2.3 dependency relationships: 3; dangling: 0
== SPDX 3 dependency relationships: 3; dangling: 0
== C246
  {"build-dirs": 2, "build-only": 1, "build-trees": 1, "compile-edges": 1, "configured-values-applied": 0, "conflicts": 0, "declarations": {"incomplete": 0, "no-evidence": 0, "not-taken": 0, "taken": 0}, "file-api-replies": 1, "file-api-stale-replies": 0, "include-dirs-unresolved": 0, "signal-disagreements": 0, "source-mismatch": 0, "unreadable-files": 0}
== components by name (names with more than one component, and the US names)
  sub: ['pkg:generic/sub']
```

## Attribution check

Same materialised trees, with `Sub_DIR` removed from both `CMakeCache.txt` and
the file-API `cache-v2` reply:

| fixture | with `Sub_DIR` | without |
|---|---|---|
| build-root-prefix | compile-edges 1, include-dirs-unresolved 0 | compile-edges 0, include-dirs-unresolved 0 |
| staged-subpackage | compile-edges 1, include-dirs-unresolved 0 | compile-edges 0, include-dirs-unresolved 0 |

In `build-root-prefix` the only include directory is `<build>/include`, so the
one compile edge with `Sub_DIR` present is that header attributed to `Sub`.
Without `Sub_DIR`, it falls to the own-directory check, as it should. In the
control, the edge comes from `<build>/stage/sub/include` and is correct.

(An earlier attempt edited a *copy* of the build tree. Its compile commands still
named the original directory, which made `include-dirs-unresolved` 1–2. That
was an artifact of the experiment, not a finding.)

## Cost of the clarified rule (spec edge case)

- Every `<Name>_DIR` in the committed fixtures (spec 1653's four and spec 1673's six):
  only `Sub_DIR` here points into a build tree. `hdronly_DIR=<build>/CMakeFiles/pkgRedirects`
  (FetchContent's redirect) is already excluded from `package_dirs`
  (`build_tree/mod.rs:361`). **No fixture has a dependency installed directly
  into a build root.**
- The TheRock census tree's metadata is not in this repository, so it was not
  checked here. T018 re-runs that census and records it.

## Test agreement on main (T014)

With `WAYBILL_BUILD_TREE_BIN` set to main's binary:
- `us2_generated_headers_under_the_build_root_are_not_a_dependency` fails on the
  defect (`compile-edges: 1`), which agrees with the verdict.
- `us2_a_staged_sub_package_keeps_its_edge` fails only because the new key
  `build-root-prefixes-skipped` is absent. Its compile-edge count (1) is already
  correct on main.

## Fix (T015–T016)

- `Resolver` gains `build_roots`: the canonical root of every build directory
  read, sub-builds included. In rule 3, a candidate prefix in that set is
  skipped and the walk continues. `resolve_noting` reports the skip, and
  `resolve` keeps its signature.
- `compile_edges` counts distinct include directories where a skip left nothing
  resolved into C246 `build-root-prefixes-skipped` (Principle X). The key is
  always emitted, like every C246 key.
- After the fix: `build-root-prefix` gives `compile-edges: 0` and
  `build-root-prefixes-skipped: 1`; `staged-subpackage` gives `compile-edges: 1`
  and `build-root-prefixes-skipped: 0`, and still has `top -> sub`.

## Mutation

| Mutation | Result |
|---|---|
| M3: rule 3 no longer `continue`s past a build root | `a_build_root_is_never_an_install_prefix` (unit) and `us2_generated_headers_under_the_build_root_are_not_a_dependency` (integration) fail |

Reverted; confirmed clean.
