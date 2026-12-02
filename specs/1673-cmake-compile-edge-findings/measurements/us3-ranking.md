# US3: fetch vs package-search ranking *(measured, 2026-11-30)*

**Verdict: not reproduced.** The tie #1734 describes does occur: an
ExternalProject and a package search with the same component name both survive
and both rank 1. But the output is identical whichever wins. The tie goes to the
search, which is the right target for the include that reaches it. Making
"fetches win", as the old comment claimed, would attribute an installed prefix's
include to the fetch. The comment is corrected and no ranking code changes. One
latent dependence on PURL sort order is left for a follow-up issue (below).

## Fixtures (CMake 4.4.5 and 3.31.6, Ninja; probe image as US1)

Each one declares `find_package(ZLIB CONFIG)` against a prefix **outside** the
source tree (`@PREFIX@`), plus an ExternalProject whose "download" is a local
copy. `a.c` includes the ExternalProject's source; `b.c` includes the
installed prefix.

| Fixture | ExternalProject | Components named zlib / foo_ep |
|---|---|---|
| `c1673-archive-named-ep` | `foo_ep`, `URL …/zlib-1.3.tar.gz` | `foo_ep@1.3` (fetch), `zlib` (search) |
| `c1673-github-named` | name from `string(TOLOWER …)` (unexpandable), `GIT_REPOSITORY …/madler/zlib.git` | `pkg:github/madler/zlib@v1.3` (fetch), `pkg:generic/zlib` (search), plus build-only `zlibdep` |
| `c1673-plain-named` | `zlib`, `URL …/zlib-1.3.tar.gz` | `zlib@1.3` only (R7.1 paired the search) |

## Research R3 corrected

- **`name_from_archive` does not apply here.** It names only fetches made
  through wrapper functions (spec 1539 FR-005). A direct `ExternalProject_Add(foo_ep URL …/zlib-1.3.tar.gz)`
  stays `foo_ep`, so it can't tie with `zlib`. R3 was wrong about this case;
  only the GitHub-named case ties.
- **First fixture attempt (discarded):** with the ZLIB prefix inside the source
  tree, its `ZLIBConfig.cmake` was a config file the tree provides (spec 1614
  R9, pairing case 4). The search was removed with nothing absorbing it, and
  main emitted a dangling `pkg:generic/zlib`, which is US1's defect again, not a
  ranking one. US1's fix drops and counts such an edge. The prefix was moved out
  of the tree and the three fixtures regenerated
  (`CONFIGS="archive-named-ep github-named plain-named" probe/run.sh`).

## What main emits for `c1673-github-named`

```text
== CycloneDX dependency edges (4)
  pkg:generic/us3 -> pkg:generic/zlib
  pkg:generic/us3 -> pkg:generic/zlibdep
  pkg:generic/us3 -> pkg:github/madler/zlib@v1.3
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/us3
== compile edges: in the scan, not in the baseline (0)
== CycloneDX targets not a component: 0
== C246
  {"build-dirs": 1, "build-only": 1, "build-trees": 1, "compile-edges": 2, "configured-values-applied": 0, "conflicts": 0, "declarations": {"incomplete": 0, "no-evidence": 0, "not-taken": 0, "taken": 0}, "file-api-replies": 1, "file-api-stale-replies": 0, "include-dirs-unresolved": 0, "signal-disagreements": 0, "source-mismatch": 0, "unreadable-files": 0}
== components by name (names with more than one component, and the US names)
  zlib: ['pkg:generic/zlib', 'pkg:github/madler/zlib@v1.3']
  zlibdep: ['pkg:generic/zlibdep']
```

C246 `compile-edges: 2`, `include-dirs-unresolved: 0`.

## How the tie is decided (read from `compile_edges`, cmake.rs ~496)

- `a.c`'s include (the ExternalProject's source) resolves by rule 2 to the
  **stamp** name `zlibdep`, not `zlib`. It gives the edge to the build-only
  `zlibdep` component and is not part of the tie.
- `b.c`'s include (`@PREFIX@/include`) resolves by rule 3 to `ZLIB`, and
  `by_name["zlib"]` holds both candidates at rank 1. The lower PURL,
  `pkg:generic/zlib` (the search), wins. That's the right target: the header is
  the installed ZLIB's.

## Ranking the fetch first: measured, no change

A variant binary ranked FetchContent and ExternalProject 0 and the search 1,
which is what the old comment claimed. Both binaries scanned `c1673-github-named`:

| Document | Current vs fetch-first |
|---|---|
| CycloneDX | identical except `serialNumber` (a random UUID per run) |
| SPDX 2.3 | byte-identical |
| SPDX 3 | byte-identical |

The two candidates already have declaration edges from the same project, so
which one the compile edge picks doesn't show. The variant was reverted and the
source rebuilt clean.

## Latent risk (#1757, not fixed here)

The right answer here comes from PURL sort order (`generic` < `github`). A
fetch whose PURL type sorts before `generic` (`pkg:bitbucket/…`) would win the
tie and take a rule-3 include of the installed prefix. That is still invisible
while both candidates have declaration edges from the compiling project. It would
show when the search is declared by a different owner. The robust rule is to
rank by the resolution rule, not by mechanism: rules 1–2 identify a fetch, and
rule 3 identifies a package search. That isn't reproduced, so FR-003 holds it
back. Filed as #1757.

*Follow-up (2026-12-01):* spec 1680 reproduced it with a wrapper-named FetchContent (rank 0) and a mixed-case archive-named ExternalProject beside `find_package(ZLIB)`. In the split-owner layouts the project got a false edge to the fetch. It now ranks by the matching rule; see `specs/1680-compile-edge-rule-rank/measurements/us1-tie.md`.

## Close (T031a)

The `compile_edges` comment now states the ranks as they are and why. The tests
`us3_a_fetch_and_a_search_of_one_name_both_survive_and_resolve` and
`us3_same_named_declarations_pair_and_different_names_do_not` keep the fixtures
as regression tests.
