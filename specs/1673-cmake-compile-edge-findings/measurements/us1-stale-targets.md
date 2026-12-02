# US1: stale compile-edge targets *(measured, 2026-11-30)*

**Verdict: reproduced.** A compile edge targets the PURL of a package-search
entry that pairing removed. CycloneDX emits it as a `dependsOn` to a
non-component, while SPDX 2.3 and SPDX 3 drop it, so the formats disagree on the
edge set.

## Setup

- Fixture: `waybill-cli/tests/fixtures/cmake_build_tree/c1673-paired-search/`,
  reduced from probe configuration `paired`
  (`measurements/probe/project/paired/`).
- The project runs `find_package(Foo 1.2 CONFIG REQUIRED)` against an in-tree
  prefix `sysroot/` that holds `lib/cmake/Foo/FooConfigVersion.cmake`
  (`set(PACKAGE_VERSION 1.2.3)`) and `include/foo/foo.h`. Its one unit
  includes `<foo/foo.h>`.
- Build: probe container (`debian@sha256:e67eeead…`), Ninja 1.11.1, gcc 12.2.0,
  CMake **4.4.5** (committed fixture) and **3.31.6** (re-checked, same result).
- Binary: `target/debug/waybill` built at `ade1dcc0`, whose `waybill-cli/src`
  and `waybill-common` are identical to `main` `7be2231d`.
- Commands:
  `probe/scan-fixture.sh target/debug/waybill c1673-paired-search <work>`, then
  `python3 -I -B probe/analyze.py <work>/scan <work>/baseline`. The baseline is
  the same scan with the compilation database and file-API reply removed.

## What main emits (CMake 4.4.5)

```text
== CycloneDX dependency edges (3)
  pkg:generic/paired -> pkg:generic/foo   [TARGET NOT A COMPONENT]
  pkg:generic/paired -> pkg:generic/foo@1.2.3
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/paired
== compile edges: in the scan, not in the baseline (1)
  pkg:generic/paired -> pkg:generic/foo   [TARGET NOT A COMPONENT]
== CycloneDX targets not a component: 1
== SPDX 2.3 dependency relationships: 2; dangling: 0
== SPDX 3 dependency relationships: 2; dangling: 0
== C246
  {"build-dirs": 1, "build-only": 0, "build-trees": 1, "compile-edges": 1, "configured-values-applied": 0, "conflicts": 0, "declarations": {"incomplete": 0, "no-evidence": 0, "not-taken": 0, "taken": 0}, "file-api-replies": 1, "file-api-stale-replies": 0, "include-dirs-unresolved": 0, "signal-disagreements": 0, "source-mismatch": 0, "unreadable-files": 0}
== components by name (names with more than one component, and the US names)
  foo: ['pkg:generic/foo@1.2.3']
```

Baseline (no compile evidence):

```text
== CycloneDX dependency edges (2)
  pkg:generic/paired -> pkg:generic/foo@1.2.3
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/paired
== CycloneDX targets not a component: 0
```

## Reading

- The compile edge's target `pkg:generic/foo` is the search entry's PURL,
  captured in `compile_edges` (`cmake.rs:483`). `cmake_search_pair::pair`
  (`scan_fs/mod.rs:1650`) then removed that entry under case 1: an installed
  `cmake-package-version` record of the same name, `foo@1.2.3`, absorbed it.
- No later pass rewrites or drops the edge (research R1). CycloneDX keeps it
  deliberately (`cyclonedx/dependencies.rs:14`), and the SPDX emitters drop it
  for lack of an element. That gives 3 CycloneDX edges against 2 relationships in
  each SPDX format.
- C246 `compile-edges: 1` counts the edge as supported.
- The component the edge should target, `foo@1.2.3`, already has the
  declaration edge from `paired`. After the fix, the compile edge is
  deduplicated against it, and `compile-edges` still counts the pair as
  supported.

## Test agreement on main (T008)

\`us1_every_compile_edge_target_is_a_component\` failed on the unfixed source:
\`dependsOn targets that are not components: {"pkg:generic/foo"}\`, which agrees
with the verdict. The harness's \`parity()\` and the B1 dependency-edge parity row
both **passed** on main. B1 compares edges between components each format knows,
so a CycloneDX edge to a non-component is invisible to it. Only the explicit
dangling-target check catches this defect.

## Fix (T009–T011)

- \`cmake_search_pair::pair\` also returns \`SearchRewrites\`: each removed search
  PURL mapped to the set of components that absorbed it. The set is empty for a
  name the tree builds itself (case 4), and has several members when an installed
  name has several records.
- \`cmake_fetch_attach::attach_compile\` rewrites each captured target through it,
  keeps only targets present in the components, and drops and counts the rest
  in C246 \`compile-edges-dropped\` (always emitted, like every C246 key).
- After the fix, the fixture gives \`paired -> foo@1.2.3\` (deduplicated against
  the declaration edge), \`compile-edges: 1\`, \`compile-edges-dropped: 0\`, and no
  dangling target.

## Mutations

| Mutation | Command | Result |
|---|---|---|
| M1: \`compile_targets\` ignores the rewrite map | \`cargo test -p waybill --test cmake_compile_edges\`; \`cargo test -p waybill --bin waybill cmake_fetch_attach\` | integration test fails (\`compile-edges: 0\`, \`compile-edges-dropped: 1\`), and \`a_paired_search_target_is_rewritten_to_the_absorbing_component\` fails |
| M2: absent targets are kept | \`cargo test -p waybill --bin waybill cmake_fetch_attach\` | \`an_absent_target_is_dropped_and_a_present_one_kept\` fails |

Both mutations were reverted. The source was confirmed clean afterwards
(no \`MUTATION\` marker remains).
