# Research: spec 1677

Read against branch `1677-compile-edge-rule-rank` at `7488be75` (PR #1758 merged
with `main` at `281428cd`) on 2026-12-01. Items marked *read* come from the code and
decide only where a fixture goes, never a verdict. Every verdict comes from a fixture
(FR-003).

## R1. Which PURLs can tie, and who wins today *(read)*

`compile_edges` (`cmake.rs:483`) keys `by_name` by `entry.name.to_lowercase()`, ranks
FetchContent 0 and ExternalProject and `find_package` both 1, and takes the smallest
`(rank, purl, index)`.

- **Search PURLs.** A `find_package` entry is `pkg:generic/<lowercased name>` with
  **no version** (`cmake.rs:831`).
- **Fetch PURLs.** Only `pkg:github/<owner>/<repo>[@tag]` or
  `pkg:generic/<name>[@version]` (`cmake.rs:1378–1420`, `1531`; `fetches.rs:534`).
  No other PURL type is produced, so **#1757's `pkg:bitbucket` example cannot
  occur.** The spec's assumption is confirmed by reading; US1 still records it from
  output.
- **Rank-1 ties (ExternalProject vs search).** The search's `pkg:generic/zlib` sorts
  before `pkg:github/…` (`gen` < `git`). It also sorts before `pkg:generic/zlib@…`,
  because it is a prefix of that string. The only way for an ExternalProject to win a
  rank-1 tie is a **case difference**: a fetch named `ZLib` (`pkg:generic/ZLib@1.3`)
  sorts before `pkg:generic/zlib` (`Z` 0x5A < `z` 0x7A). Fetch names keep their case
  (`fetches.rs:534` uses the archive stem as written).
- **Rank-0 ties (FetchContent vs search).** FetchContent always wins, whatever the
  PURLs. A rule-3 include of the search's install prefix then goes to the fetch.
  **This is the most likely reproduction.**

**Decision:** the US1 shapes are re-ranked by likelihood:
- **(b) FetchContent named by a wrapper, beside `find_package` of that name.** This
  is the primary candidate.
- **(c) A case-differing ExternalProject named from its archive.** This is the rank-1
  route.
- **(a) Different owners.** This is applied to (b) and (c) so that a wrong target is
  visible (R3), not tested on its own. With an ExternalProject alone, R1 shows the
  search always wins a rank-1 tie unless (c) holds.

## R2. How a fetch and a search of one name both survive *(read)*

R7.1 (`cmake.rs:327`) pairs a search whose lower-cased name is a key of
`fetch_purls`. `fetch_purls` (`fetches.rs:405`) is keyed by each declaration's
**declared** name (`d.name`), while `by_name` is keyed by the **entry** name. The two
differ when:

- a wrapper call (spec 1539) is bound (`chain` non-empty, `fetches.rs:356`), and
  `name_from_archive` renames a `URL …/<stem>-<version>.<ext>` fetch to `<stem>`. This
  applies to **both** FetchContent and ExternalProject wrappers: the kind comes from
  the bound body;
- a declared name that can't be expanded takes the GitHub repository name (spec 1638;
  measured by spec 1673 for ExternalProject).

So `my_fetch(zlibdep URL ${DEPS}/zlib-1.3.tar.gz)`, wrapping `FetchContent_Declare`,
gives a declared name `zlibdep`, an entry `zlib`, `pkg:generic/zlib@1.3`, rank 0.
Beside it, `find_package(ZLIB)` is not paired (`zlib` ≠ `zlibdep`), and both survive.

R7.1 runs only on the tree-wide walker path. The fixtures use the default scan, which
takes that path (spec 1673's fixtures do).

**Open point the fixture settles:** whether `name_from_archive` needs the archive's
version to match what the URL gave (`archive_name(&url, &entry.version)`). The probe
uses `zlib-1.3.tar.gz` with version `1.3` derived from the URL, as spec 1539's tests
do.

## R3. When a wrong target is visible *(read)*

A compile edge is `(owner_file, purl)` with `owner_file = <build home>/CMakeLists.txt`
(`cmake.rs` `compile_edges`). `attach_compile` maps it through `OwnerIndex::owner_of`,
the nearest enclosing project (`declared_attach.rs:242`). Declaration edges use the
same index on the **declaring** file.

- If the compiling project also declares the winning candidate, the compile edge
  duplicates a declaration edge, and nothing changes in the edge set. This is what
  spec 1673 measured.
- If the winner is declared only in a **subdirectory with its own `project()`**, its
  declaration edge comes from that sub-project. A wrong compile edge then adds
  `top → winner`, an edge visible in all three formats.
- C245 (`waybill:cmake-build-settlement`) gets `compile-include` added to its `basis`
  on the chosen entry (`compiled.insert(i)`). That is visible even when the edge set
  is unchanged, **if the entry carries C245.** Searches and fetches that the build
  tree settles do. US1 records whether either candidate carries it.

**Decision:** each of (b) and (c) is built in two layouts:
- *same-owner*: both declared by the top project;
- *split-owner*: the fetch is declared in `sub/CMakeLists.txt` with its own
  `project(sub)`, and the top project declares `find_package` and compiles the
  installed prefix's include.

## R4. The fix, if US1 reproduces *(design, conditional)*

- `Target::Name` gains the rule kind: `Target::Name(name, Kind)` with
  `Kind::{Fetch, Search}`. Rules 1–2 give `Fetch` and rule 3 gives `Search`. Rule 4
  stays `Target::Purl`.
- In `compile_edges`, `by_name` keeps one best candidate **per kind** per name:
  `BTreeMap<(String, Kind), (usize, String, usize)>`, with the existing
  `(rank, purl, index)` order within a kind (FR-004, spec AS 2.2). There is also a
  fallback map, which is today's `by_name` unchanged.
- Lookup takes `(name, kind)` and falls back to today's choice when no candidate of
  that kind exists (FR-005). So a name with one candidate resolves exactly as now.

**Rationale:** the rule that matched is the only direct evidence of what the include
directory is. Rules 1–2 look at a fetch's own source directory, and rule 3 at a
search's install prefix. The fallback keeps FR-006 (byte-identical output) structural
rather than incidental: output can change only where both kinds exist **and** they
disagree with today's order.

**Alternatives rejected:**
- Re-ranking mechanisms ("search before fetch"). This swaps one wrong order for
  another: a rule-1 include of `_deps/<n>-src` would then go to a search.
- Dropping the edge on a tie. That loses a real compile edge, against Principle VIII.

## R5. Fixture production and the byte-identical gate *(read)*

- The probe is spec 1673's `measurements/probe/` (`run.sh`, `inner.sh` with
  `CONFIGS=`, `reduce.sh`, `analyze.py`). `run.sh` mounts its own directory as
  `/probe` and has no project override (`run.sh:13`). **Decision:** copy
  `run.sh`, `inner.sh`, `reduce.sh`, `analyze.py` and `project/deps/` into this
  spec's `measurements/probe/`, and add the new configurations there. That leaves
  spec 1673's committed probe, and the records that cite it, unchanged and
  reproducible. The copy keeps the pinned image digest and the CMake versions.
- The fixtures go under `waybill-cli/tests/fixtures/cmake_build_tree/c1677-*`. The
  tests go in `waybill-cli/tests/cmake_compile_edges.rs` (spec 1673's file, a US-1677
  section) and reuse `cmake_bt_harness`.
- The rule-ranking **variant** for US1 AS2 is a local patch of R4, built as a separate
  binary and reverted. It is the same method as spec 1673's US3 variant.
- **FR-006 / SC-003:** no public-corpus golden scans with `--cmake-build-tree`
  (spec 1673 SC-004 record). So corpus byte-identity holds by construction, and is
  confirmed by the corpus tests in the gate. Every existing build-tree fixture is
  covered by `cmake_build_tree.rs` and `cmake_compile_edges.rs`, which assert exact
  edges and C246.
