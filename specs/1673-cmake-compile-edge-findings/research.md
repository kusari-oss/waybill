# Research: spec 1673

Read against `main` at `7be2231d` on 2026-11-30. Items marked *measured* were run.
Items marked *read* come from the code and decide only where a fixture goes, never a
verdict. Every verdict comes from the story's fixture (FR-003).

## R1. Where a stale compile edge would go *(read)*

- `compile_edges` (`cmake.rs:483`) maps a resolved name to an entry's PURL inside
  the reader (`by_name`) and returns `(owner file, PURL)` pairs.
- `cmake_search_pair::pair` (`scan_fs/mod.rs:1650`) then removes a package-search
  component in four cases (installed record, submodule, in-tree project, name built
  in-tree). The PURL goes with it. The returned `Pairing` records the declaring file
  and the **absorbing** PURL, but not the PURL of the search entry it removed.
- `attach_compile` (`mod.rs:1666`) emits edges to the captured PURLs unchanged. No
  later pass in `scan_fs` or `scan_cmd` drops an edge whose target is absent. The
  `--tier` and `--exclude-scope` filters drop edges only to PURLs they removed
  themselves, and the reconciler rewrites only its own renames
  (`reconciler.rs:248`).
- The emitters differ. CycloneDX keeps a `dependsOn` to an absent component on
  purpose (`cyclonedx/dependencies.rs:14`, for deps.dev declared dependencies).
  SPDX drops edges it cannot resolve to an element. **Prediction:** a stale compile
  edge shows up as a CycloneDX-only dangling `dependsOn` and a parity difference,
  not as an invalid SPDX document.

**Fixture shape most likely to reproduce:** `find_package(Foo)` with `Foo_DIR`
pointing into an installed prefix, a pkg-config or `cmake-package-version` record
for `foo` in the scanned tree, and a unit including `<prefix>/include`. Pairing
case 1 then absorbs the search.

**Decision (applies only if the fixture reproduces):** `pair` also returns a map
from each removed search PURL to its absorbing PURL. Case 4 (built in-tree) maps to
nothing. `attach_compile` rewrites each target through the map. A target still
absent from `components` is dropped and counted under a new C246 key
`compile-edges-dropped`.

**Rationale:** this keeps the compile evidence on the component that now stands for
the search, which is what `cmake_search_pair::attach` already does for declaration
edges.

**Alternatives rejected:**
- Resolving names late, as `cmake_fetch_attach::attach` does with `c.purl`: compile
  edges come from resolved *paths*, not names, and by `attach_compile` time the
  path-to-name step is gone.
- A generic "drop edges to absent PURLs" pass for every edge: it would silently
  change CycloneDX's deliberate deps.dev behaviour.

## R2. What a "build root" is *(read)*

`compile_edges` iterates `ev.dirs`. Each has a `root`: the directory holding the
`CMakeCache.txt` it read. That includes sub-builds, which `BuildEvidence` already
lists. Rule 3 (`compile_db.rs` ~283) walks `dir.ancestors().skip(1).take(3)`. For
`Sub_DIR=<b>/lib/cmake/Sub` that walk is `<b>/lib/cmake`, `<b>/lib`, `<b>`.

**Decision (Clarifications, option A):** the `Resolver` gets the set of every build
root, canonical. In rule 3, a prefix candidate equal to a build root is skipped and
the walk continues. A prefix strictly beneath a build root is kept. After that, an
include under the build directory that nothing resolves hits the existing
`None if own(&inc) => continue`.

**Alternatives rejected:**
- Skipping only the current unit's own build root. A superbuild's sub-build can
  name a sibling's build root as a prefix, and the clarification covers every
  build root.
- Stopping the walk at a build root. A deeper staging directory would still be
  found at a lower depth, but the order would no longer match rule 3's "deepest
  prefix" semantics.

## R3. Can a fetch and a search of one name both survive? *(read)*

- `declared` (`fetches.rs:494`) lowercases the declared name, and R7.1 (`cmake.rs:327`)
  pairs a search whose lowercased name is a declared fetch name. Case alone cannot
  separate them.
- But R7.1 keys on the **declared** name, while `compile_edges`' `by_name` keys on
  `entry.name`. The two differ when:
  - `name_from_archive` renames a URL fetch from its archive filename
    (`ExternalProject_Add(foo_ep URL …/zlib-1.3.tar.gz)` → entry name `zlib`); or
  - an unexpanded declared name takes the GitHub repository name.

  A `find_package(ZLIB)` beside the first case is not paired by R7.1
  (`zlib` ≠ `foo_ep`). Both entries survive, both are named `zlib`, and both rank 1
  under `.min(1)`, so the PURL tiebreak decides. This is a concrete candidate the
  #1717 fixture did not try.
- R7.1 runs only when `tree_wide` (the shared walker). The binary tier's `read`
  path does not pair at all.
- A related question for the same fixture: rule 2 returns the ExternalProject's
  stamp name (`foo_ep`), and `by_name` has no `foo_ep` key. The include may then be
  **unresolved** rather than mis-ranked. US3's record must state which.

**Decision:** US3's fixtures are (a) the archive-renamed ExternalProject beside
`find_package` of the archive name, (b) the GitHub-named case, and (c) a
plain-named control. A fix happens only for what they show. If they show nothing,
the comment is corrected to describe `.min(1)` as it is.

## R4. US4 decision rule, set before measuring *(policy, not measurement)*

- **Metric:** compile-edge cost is the median scan wall time of the tree minus the
  median for the same tree with every `compile_commands*.json` and file-API reply
  removed. Each is the median of 5 runs, release build, on one machine. The record
  states the host.
- **Trees:**
  - (a) the TheRock `census-buildtree` subset (spec 1653
    `measurements/therock.md`), reproduced by that workflow, plus a scan step;
  - (b) a generated project configured by real CMake with at least 10× (a)'s
    translation units and `<Name>_DIR` entries. Its generator script is committed.
- **Revised 2026-11-30 (user-approved):** tree (a) turned out to be 41 units, 7
  include directories and 39 `<Name>_DIR` entries (from the census run's
  existing artifact). Timing it would need a TheRock source checkout and would
  say little, so it is the sizing baseline only. Tree (b) becomes a ladder at
  about 10×, 100× and 1,000× (a), because the concern is how cost grows
  (units × includes × package directories), which one size cannot show.
- **Threshold:** change code only if compile-edge cost exceeds **10% of scan wall
  time** or **2 s**, on either tree. Both numbers are a policy choice made here,
  before measuring. They are not a measured property.
- **Candidate change if over:** memoise `canonical_lenient` and `Resolver::resolve`
  per distinct include path within a build directory. FR-007 (byte-identical
  output) is the gate.

## R5. MSVC launcher and SYSTEM-include spellings

*Measured (2026-11-30, macOS 26, CMake 4.5.1, Unix Makefiles, AppleClang):* with
`CMAKE_C_COMPILER_LAUNCHER` set, `compile_commands.json` begins with the compiler
(`/usr/bin/cc`), **not** the launcher. The file-API target reply carries the SYSTEM
include as `includes[]` with `"isSystem": true`, not as a flag, and has no
`launchers` key for a compiler launcher. Probe: `measurements/launcher-probe.sh`
(T-task, committed with the record).

**Consequence:** for CMake-written inputs, the `args[0]` concern holds only if some
generator writes the launcher. Unix Makefiles does not. Ninja and the Visual Studio
generators were not measured: Ninja is not installed on this host, and Visual Studio
generators write no compilation database at all. The file-API path reads SYSTEM
includes structurally, so `/external:I` and `-imsvc` matter there only inside
`compileCommandFragments` (flags-passed includes, #1739).

**Decision:** a Windows probe captures the matrix {MSVC `cl`, `clang-cl`} ×
{Ninja, NMake Makefiles} × {plain, launcher, SYSTEM include}, plus Ninja on Linux
with a launcher. It records `compile_commands.json` and the file-API reply for
each. It runs as a temporary workflow on this feature branch, on `windows-latest`
and `ubuntu-24.04`, with the run IDs recorded. It is triggered by `push` to
`1673-cmake-compile-edge-findings` with
`paths: [.github/workflows/msvc-probe-1673.yml, specs/1673-cmake-compile-edge-findings/measurements/msvc-probe/**]`.
A `workflow_dispatch` workflow can't be dispatched until it exists on the default
branch (GitHub documentation; not tested here). The workflow is
deleted before the PR leaves draft, so CI gains no permanent surface. Outputs are
reduced into fixtures with `@SRC@`/`@BUILD@` placeholders, using spec 1653's
`reduce.py` pattern.

**Alternatives rejected:**
- A sandbox repository, as spec 1653 used for TheRock: there is no large checkout
  here to justify one.
- Hand-written MSVC databases: the spec allows them only as labelled stand-ins.

## R6. Fixture production *(read)*

Spec 1653's probe (`specs/1653-cmake-build-tree/measurements/probe/`) builds real
trees in a pinned `debian:bookworm-slim` container with CMake 3.25.1 / 3.31.6 / 4.0.3
and local-only sources. `reduce.py` replaces absolute paths with placeholders, and
`tests/cmake_build_tree.rs` `materialise`s a fixture into a temp dir.

**Decision:** spec 1673's probe extends that pattern with new configurations (one
per US1–US3 shape) under `measurements/probe/`. It reuses `reduce.py` by path
rather than copying it, and adds fixtures under
`tests/fixtures/cmake_build_tree/<1673-config>/`. The tests go in a new
`tests/cmake_compile_edges.rs`, which reuses the harness through a shared
`tests/cmake_bt_harness/` module extracted from `cmake_build_tree.rs` (not
`tests/common/`, which 196 test files include while only 18 include the
`corpus_harness_195` module the harness needs). CMake versions are 3.31.6 and
4.4.5 from PyPI (4.5.1 is not published there, checked 2026-11-30). A finding that differs between them is
recorded per version.
