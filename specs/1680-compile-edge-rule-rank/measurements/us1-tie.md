# US1: can the fetch/search tie misattribute a compile include? *(measured, 2026-12-01)*

**Verdict: reproduced.** In every built shape, a rule-3 include of an installed
ZLIB prefix went to a **fetch** of the same name, because FetchContent ranks 0, or
because the fetch's PURL sorted first. In the split-owner layouts, this gives the top
project a false compile edge to the fetch, in all three formats. In all four, it puts
C245 `compile-include` on the fetch. A variant that ranks by the matching rule
removes both and changes nothing else. US2 runs.

## Setup

| | |
|---|---|
| Host | macOS 26.6.2, arm64 |
| Image | `debian@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e` |
| CMake | 3.31.6 and 4.4.5 (PyPI), Ninja 1.11.1, gcc 12.2.0 |
| Probe | `probe/` (copied from spec 1673's, research R5). Run with `CONFIGS="fc-wrapper-same fc-wrapper-split ep-case-same ep-case-split" probe/run.sh <out>` |
| Builds | all 8 (4 configurations × 2 CMake versions) `rc=0`. Nothing was downloaded: `DOWNLOAD_COMMAND` copies `deps/zlib-1.3` (`_deps/zlibdep-src/include/zlib.h` is present) |
| Binaries | *current*: this branch at `da44e8b3` (spec 1673's code). *variant*: research R4 (`Target::Name(name, RuleKind)`, lookup by kind with today's choice as fallback) |
| Read path | every fixture takes the tree-wide walker path, where R7.1 runs. The other read path is not measured (spec Edge Cases) |

Every fixture declares `find_package(ZLIB CONFIG REQUIRED)` against a prefix outside
the source tree (`@PREFIX@`). It also declares a fetch through a wrapper,
`my_fetch(zlibdep <literal URL>)`, which spec 1539's `name_from_archive` names from
the archive. R7.1 pairs a search with a fetch by the fetch's **declared** name
(`zlibdep`), so the search for `ZLIB` is not paired and both survive.

| Configuration | Fetch | Fetch entry | Layout |
|---|---|---|---|
| `fc-wrapper-same` | FetchContent (rank 0), `…/zlib-1.3.tar.gz` | `pkg:generic/zlib@1.3` | top declares both; `a.c` includes the fetched source, `b.c` the installed prefix |
| `fc-wrapper-split` | the same | the same | fetch declared in `sub/` (`project(sub)`); top declares the search and compiles only `b.c` |
| `ep-case-same` | ExternalProject (rank 1), `…/ZLib-1.3.tar.gz` | `pkg:generic/ZLib@1.3` | as `fc-wrapper-same` |
| `ep-case-split` | the same | the same | as `fc-wrapper-split` |

`pkg:generic/ZLib@1.3` sorts before the search's `pkg:generic/zlib` (`Z` 0x5A <
`z` 0x7A), so the ExternalProject wins a rank-1 tie. `archive_name` keeps case, as its
`Catch2-3.8.1` unit test shows.

## Results

CMake 3.31.6 and 4.4.5 gave the same edges, components and C245 for every
configuration. The 3.31.6 trees were reduced into the scratchpad, scanned and
discarded; the 4.4.5 trees are the committed fixtures `c1680-*`.

| Configuration | Components named zlib | Rule-3 include of `@PREFIX@/include` → *current* | → *variant* | Document difference (current vs variant) | Verdict |
|---|---|---|---|---|---|
| `fc-wrapper-same` | `zlib@1.3` only. The search merged into it by deduplication (`also-detected-via: ["cmake-find-package"]`) | `zlib@1.3` (FetchContent, rank 0) | `pkg:generic/zlib` (search). After the merge this is the same component, so the edge is unchanged | C245 `basis` loses `compile-include` (CycloneDX, SPDX 2.3, SPDX 3) | **reproduced** (annotation) |
| `fc-wrapper-split` | `zlib`, `zlib@1.3` | `zlib@1.3`: **false edge `us1 → zlib@1.3`** | `zlib`; the edge already exists as a declaration edge | edge `us1 → zlib@1.3` removed in all three formats; C245 `basis` loses `compile-include` | **reproduced** (edge + annotation) |
| `ep-case-same` | `ZLib@1.3`, `zlib` | `ZLib@1.3` (lower PURL) | `zlib` | C245 `basis` loses `compile-include` | **reproduced** (annotation) |
| `ep-case-split` | `ZLib@1.3`, `zlib` | `ZLib@1.3`: **false edge `us1 → ZLib@1.3`** | `zlib` | edge `us1 → ZLib@1.3` removed in all three formats; C245 `basis` loses `compile-include` | **reproduced** (edge + annotation) |

What *current* emits for `fc-wrapper-split`:

```text
== CycloneDX dependency edges (6)
  pkg:generic/sub -> pkg:generic/zlib@1.3
  pkg:generic/us1 -> pkg:generic/sub
  pkg:generic/us1 -> pkg:generic/zlib
  pkg:generic/us1 -> pkg:generic/zlib@1.3
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/sub
  pkg:generic/waybill-fixture-root@1 -> pkg:generic/us1
== compile edges: in the scan, not in the baseline (1)
  pkg:generic/us1 -> pkg:generic/zlib@1.3
== C245 on zlib / zlibdep candidates
  pkg:generic/zlib@1.3: {"basis":["compile-include","deps-src-dir","fetchcontent-source-dir-entry"],…}
```

`us1` compiles only `b.c`, whose one include is the installed ZLIB's. Its edge to the
fetch `sub` declared is false. With the variant, the CycloneDX edges are 5 (that edge
is gone), `compile-edges` is still 1 (now `us1 → zlib`), and `dangling` is 0 in every
format. `ep-case-split` behaves the same with `ZLib@1.3`. Its SPDX 3 diff is larger
(29 lines) only because the relationship element for `us1`'s `dependsOn` set is
re-identified when one target leaves it.

In every row and both binaries, C246 `compile-edges` = 1, `compile-edges-dropped` = 0,
and no target is dangling. The variant never loses an edge (Principle VIII).

## Shape (c) as first written: unreachable (by reading)

A tie decided by **version** order between two `pkg:generic` candidates can't happen.
A search's PURL is `pkg:generic/<lower-cased name>` with no version (`cmake.rs` ~831),
so it is a prefix of any same-named generic fetch PURL and always sorts first.
#1757's `pkg:bitbucket` example can't happen either: the CMake reader emits only
`pkg:github` and `pkg:generic` for fetches, and every fetch above was `pkg:generic`.

## Side observation (not in scope)

In the same-owner layouts, `a.c`'s include of the fetched source (rule 1
`_deps/zlibdep-src`, or rule 2 for the ExternalProject) resolves to the **declared**
name `zlibdep`. Because the wrapper renamed the entry to `zlib`, no candidate carries
that name, and the include is counted as `include-dirs-unresolved: 1`. It's lost,
not misattributed. The rule-kind fix doesn't change this. It's a separate gap:
naming a wrapped fetch from its archive breaks the link from its build directory to
its component.

## US2: the fix and its mutation check

The variant is the fix. `Target::Name` carries a `RuleKind` (`compile_db.rs`):
rules 1–2 give `Fetch` and rule 3 gives `Search`. `Candidates` (`cmake.rs`) keeps the
best declaration per (name, kind) and per name, and `pick` takes the rule's kind
first, falling back to the best over all kinds (contract C6).

Tests:
- `compile_candidates_follow_the_rule_kind` (unit, `cmake.rs`);
- `resolution_rules_in_order` (unit, `compile_db.rs`, now asserting the kind per rule);
- `us1680_an_installed_prefix_include_is_not_a_same_named_fetch` and
  `us1680_same_owner_compile_include_stays_off_the_fetch` (`tests/cmake_compile_edges.rs`).

**Mutation** (FR-007, SC-004): `pick` reduced to `by_name` only (pre-1680 behaviour),
then

```sh
cargo nextest run -p waybill --test cmake_compile_edges --bin waybill --color never --no-fail-fast \
  -E 'test(us1680) | test(compile_candidates_follow_the_rule_kind) | binary(cmake_compile_edges)'
```

gave `8 tests run: 5 passed, 3 failed`. The failures were
`compile_candidates_follow_the_rule_kind`,
`us1680_same_owner_compile_include_stays_off_the_fetch` and
`us1680_an_installed_prefix_include_is_not_a_same_named_fetch`. Spec 1673's five
tests passed. The mutation was reverted.

## FR-006: nothing else moved

- `cargo nextest run -p waybill --test cmake_build_tree --test cmake_compile_edges`:
  38 passed, including the `ctl-golden` byte-compared golden.
- Every other build-tree fixture (`c1673-*` ×6, `confonly`, `failed`, `fetch`,
  `system`) was scanned with the *current* and the fixed binary. That gave **0** diff
  lines in CycloneDX (`serialNumber` removed), SPDX 2.3 and SPDX 3.
- No public-corpus target scans with `--cmake-build-tree` (`grep -rln
  cmake-build-tree waybill-cli/tests/corpus_harness_195
  waybill-cli/tests/fixtures/public_corpus` → 0 files). Corpus output can't change.

## Gate

`./scripts/gate.sh` with both `--expect` lines over `./scripts/pre-pr.sh`, default
features, no `+toolchain` (rustc 1.98.1), 2026-12-01: `GATE_EXIT=0`,
`GATE_RESULT=pass`, both expectations found.

```text
     Summary [ 151.870s] 9540 tests run: 9540 passed, 56 skipped
>>> all pre-PR checks passed.
```

Every doctest suite reported `test result: ok.` with `0 failed`. FR-008:
`git diff --exit-code 1673-cmake-compile-edge-findings -- Cargo.lock ':(glob)**/Cargo.toml'`
exited 0.
