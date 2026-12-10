# Feature Specification: Listed binaries are not orphans, and more of ROCm's unowned binaries get their owner

**Feature Branch**: `1714-listed-binary-ownership`
**Created**: 2026-12-10
**Status**: Draft
**Input**: User description: "Binaries attributed by listing are not orphans, and more of ROCm's unowned binaries get their owner (#1914)". Measurements are in `measurements/base.md`; the queries are beside it.

## Context

A binary that a package ships is reported in one of two ways today:
- **An edge:** a file → package edge, from an exported target, a record's name, or spec 1705's file → package rule.
- **A listing:** the package, or a TheRock submodule, lists the file in C227 `waybill:embedded-path-binaries`. That comes from the binary's compiled-source paths (specs 1534 and 1705).

A listing is not a graph edge, so a listed binary is unreachable from the document's root, and the orphan classifier calls it `unowned-binary`. On the ROCm SDK (gfx1150 `7.14.0a20260612`) that is **794 binaries whose document lists their owner and then calls them unowned**, such as `bin/rocminfo`, which `rocm-systems` lists. Another 638 components inherit the same state from them: 630 bundled-tree identities nested inside them, and 8 linkage stand-ins they reach. The first count, 1,432, counted those too (T004). The SDK has 3,293 `unowned-binary` reasons in all.

A record's own listing (spec 1705's file → package edge) has the same effect. That edge points from the file to its package, so **964 more binary files that a record lists are unreachable and called `unowned-binary`**; 6 files are in both groups (T004).

With listings counted, **179** runtime host binaries have no owner at all, not the "about 499" in #1914, which counted only edges. Waybill's own reader, run over each of them, finds three kinds of evidence that is in the tree but unused:
- **pkg-config link names.** `libnl-3.0.pc` and five other libnl records, `libcap.pc` and `libpsx.pc` state `Libs: -L${libdir} -l<x>`. Records match files only by the record's name, so none of these files is listed. Upper bound 11 files.
- **Vendored-tree builds.** Ten rocprofiler-systems libraries carry source paths only under `…/rocprofiler-systems/external/dyninst/`, and `libgotcha.so` only under `…/external/timemory/external/gotcha/`. Each is a build of a tree the project vendors, and nothing attributes it.
- **TheRock's sysdeps paths.** The renamed system libraries' paths name their upstream (`…/third-party/sysdeps/linux/libnl/`, `…/elfutils/`). Spec 1705 names the upstream from a 22-row table keyed on the file name instead, which has no row for these. Its key is read from a source path that, since spec 1681, can be a link sorting first.

Of the rest:
- 37 are LLVM runtimes with no usable evidence (spec 1710).
- About 57 are test, sample and benchmark payload (#1913).
- About 25 carry nothing usable: `hipcc`, `rdci`, `clinfo`, `libOpenCL`, ….

These stay as they are. A name match alone is not evidence: measured, it maps `rocr` to `rocrand` (#1938).

## Clarifications

### Session 2026-12-10

- Q: How does a listed binary appear (FR-002)? → A: As a native "contains" relationship from its lister to the file: SPDX 2.3 `CONTAINS`, SPDX 3 `contains`, and in CycloneDX the file nested under its lister. The binary is then reachable through its lister and is not an orphan.
- Q: What is a vendored-tree build attributed to (FR-008)? → A: Both: the file to a component for the tree (the identity spec 1534 gives a bundled tree), and the tree component to the project that vendors it.
- Q: Which vendored trees does the rule cover (FR-010)? → A: Every vendored marker spec 1687 knows (`external`, `third_party`, `third-party`, `3rdparty`, `_deps`), with the strict condition that every compiled-source path lies in one tree.
- Q (implementation, T004): 964 binary files that a record lists directly (exported targets, record names) are tied to it by spec 1705's file → package `dependsOn` edge, so they stay unreachable and carry `unowned-binary` too. How are they treated? → A: Contained in the record, like a C227 listing, under spec 1705's existing selection (versioned records stating one version, else one versionless package). Spec 1705's file → package edge is removed: it stood in for containment and states a dependency that does not exist (FR-018).
- Q (implementation, T018): Q2's chain (file ⊂ tree component ⊂ project) gives the tree component the PURL spec 1534 already gives the same tree nested inside other binaries, and CycloneDX nesting and SPDX both key containers by PURL. On the SDK, `timemory` is nested in 10 other rocprofiler-systems binaries and `gotcha` in `libgotcha.so.3.0.0`. So `libgotcha.so.2.4.2` would be emitted under every `timemory` copy, and SPDX would imply those binaries contain it. How is a vendored-tree build represented? → A: The vendoring project's record contains the build directly, and the build keeps spec 1534's nested tree identity. No tree component is created and no nested child is removed. This replaces Q2's answer (option B of the question).
- Q (implementation, T025): on the SDK, 48 test programs that link googletest statically carry only googletest's compiled paths (their own sources leave none), so FR-007 called them googletest builds. Every true case measured is a library (10 Dyninst libraries, 2 `libgotcha`, 2 `libfftw3*_threads`, `rdctst`'s `libgtest` and `libgtest_main`, `libre2.a`). How should FR-007 treat programs? → A: Only shared and static libraries qualify. A program whose only embedded paths are a library's is taken to link that library, and keeps its reason.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A binary its document attributes is not called unowned (Priority: P1)

A consumer reading an SBOM's orphan reasons to find what nobody owns finds only binaries that nothing in the document attributes. Today, 1,432 of the SDK's `unowned-binary` reasons sit on binaries the same document lists under their package.

**Why this priority**: It is a contradiction inside the document. It is the largest single error in the SDK's orphan accounting, and it hides the 179 binaries that really have no owner among 3,293.

**Independent Test**: Scan a synthetic tree with a package whose CMake record lists one binary by compiled-source path (C227), plus one binary nothing attributes. The first is contained in its package (SPDX 2.3 `CONTAINS`, SPDX 3 `contains`, nested in CycloneDX) and carries no orphan reason. The second keeps `unowned-binary`.

**Acceptance Scenarios**:

1. **Given** a binary that a package lists in C227, **When** the tree is scanned, **Then** the package contains it in all three formats, it is reachable through the package, and it carries no orphan reason.
2. **Given** a binary that a TheRock submodule lists, **When** the tree is scanned, **Then** the same holds.
3. **Given** a binary listed by nothing and linked by no edge, **When** the tree is scanned, **Then** it keeps `unowned-binary` (unchanged).
4. **Given** a listed binary under a test-data directory, **When** the tree is scanned, **Then** it is treated as scenario 1. Test-data scope is #1913's.
5. **Given** a listed binary whose lister is itself unreachable from the root, **When** the tree is scanned, **Then** the binary is still contained in its lister. It is an orphan only because its lister is, and its reason says so (FR-017), never `unowned-binary`.
6. **Given** a library a CMake record names through its exported target, **When** the tree is scanned, **Then** the record contains it in all three formats, there is no file → package `dependsOn` edge, and the library carries no orphan reason (FR-018).
7. **Given** a library two records of different versions name, **When** the tree is scanned, **Then** no record contains it, as spec 1705 left it without an edge, and C225's `file-package-containment.ambiguous` counts it.

---

### User Story 2 - A pkg-config record owns the files its link flags name (Priority: P2)

An installed tree's `.pc` file says which library it describes: `Libs: -L${libdir} -lnl-3` names `libnl-3.so` in `libdir`. Waybill attributes that file to the record, as it does a file the record's name or an exported target names.

**Why this priority**: It is the record's own statement, and exact. On the SDK it reaches up to 11 files no other rule reaches, the renamed libnl, libcap and libpsx libraries among them.

**Independent Test**: A synthetic prefix with `lib/pkgconfig/waybill-fixture-nl-3.0.pc` stating `Libs: -L${libdir} -lwaybill-fixture-nl-3`, `libdir` reached through two variables, and `lib/libwaybill-fixture-nl-3.so` a link to a renamed library. The file component is attributed to the record and gets spec 1705's file → package edge.

**Acceptance Scenarios**:

1. **Given** a `.pc` file whose `Libs` names `-l<x>`, with `lib<x>.so` in the `-L` directory, **When** the tree is scanned, **Then** the file is attributed to the record, and the record contains it (FR-018) when the record states one version.
2. **Given** `libdir` defined through `exec_prefix` and `prefix`, or relative to `${pcfiledir}`, **When** the tree is scanned, **Then** the variables resolve as pkg-config resolves them.
3. **Given** `-l<x>` where `lib<x>.a` exists and no `.so`, **When** the tree is scanned, **Then** the static library is attributed.
4. **Given** `-l<x>` whose file is not in the tree, or a `Libs.private` entry, or a `-l` naming a system library outside the tree, **When** the tree is scanned, **Then** nothing is attributed (no new component, no edge).
5. **Given** two records naming the same file, **When** the tree is scanned, **Then** both attribute it, and FR-018's "one version" condition decides the containment.

---

### User Story 3 - A build of a vendored tree is contained in the project that vendors it (Priority: P2)

When all of a shipped library's compiled-source paths lie in one vendored tree of one project, the library is a build of that tree, shipped by that project. `libdyninstAPI.so`'s 100 paths are all under `rocprofiler-systems/external/dyninst/`. The document attributes the file per FR-008.

**Why this priority**: Eleven files on the SDK, all named by their own bytes. It reuses spec 1687's tree detection; nothing is guessed from the directory the file sits in.

**Independent Test**: A synthetic library whose read-only data holds source paths only under `…/waybill-fixture-proj/external/waybill-fixture-tree/` is contained in `waybill-fixture-proj`'s installed record, and keeps its nested `waybill-fixture-tree` identity. A second library with one path outside that tree is not.

**Acceptance Scenarios**:

1. **Given** a library whose every compiled-source path lies in one vendored tree, **When** the tree is scanned, **Then** the vendoring project's record contains it, and it keeps its nested component for the tree (spec 1534).
2. **Given** nested trees (`external/timemory/external/gotcha/`), **When** the tree is scanned, **Then** the vendoring project is the directory before the outermost marker (`rocprofiler-systems`), and the library keeps its nested `timemory` and `gotcha` (spec 1687).
3. **Given** a library with paths in two trees, or in a tree and its project's own sources, **When** the tree is scanned, **Then** nothing changes.
4. **Given** a library already listed or linked by an edge, **When** the tree is scanned, **Then** this rule does not apply.
5. **Given** a vendoring project with no installed record, **When** the tree is scanned, **Then** nothing contains the library, and its orphan reason says that no record for the project was found (FR-017).
6. **Given** a `_deps/<x>-src/` or `third_party/<x>/` tree, **When** the tree is scanned, **Then** the same rule applies as for `external/<x>/`.

---

### User Story 4 - TheRock's sysdeps libraries the table lacks are named from their own build paths (Priority: P3)

A renamed TheRock system library (`librocm_sysdeps_nl_3.so.200`) carries the path of the directory it was built from, `…/third-party/sysdeps/linux/libnl/`. Spec 1705's table names the upstream for the stems it has, as today. Its rows were measured against the names the tree's own records use: `dw` → `libdw`, although libdw is built in `…/linux/elfutils/`. For a stem the table lacks, the name is taken from the build directory, so those libraries are named too. The upstream then contains the file, as FR-018 makes a record contain the files it attributes, instead of the file depending on it.

**Why this priority**: It covers the 11 files spec 1705 left without a row, using the tree's own evidence, and changes nothing the table already names. Some of them US2 may already reach.

**Independent Test**: A synthetic TheRock tree (manifest at the scan root) with `lib/rocm_sysdeps/lib/librocm_sysdeps_waybill_fixture.so` holding source paths under `…/third-party/sysdeps/linux/waybill-fixture-up/`. A component named `waybill-fixture-up` contains it, as one would for a table row (FR-018 applies to spec 1705's sysdeps edge too, T021).

**Acceptance Scenarios**:

1. **Given** a renamed sysdeps library whose stem has no table row, with such paths, and no record listing it, **When** the tree is scanned, **Then** its upstream is named from the path, per spec 1705's rule (records of that name in one version, else a versionless component).
2. **Given** a renamed library whose stem has a table row, **When** the tree is scanned, **Then** spec 1705's table applies as today, whatever its build path says (`librocm_sysdeps_dw` stays `libdw`, not `elfutils`).
3. **Given** a component whose first source path is a link (`libdrm.so`) and whose other path is the renamed file, **When** the tree is scanned, **Then** the renamed file's stem is used. This applies if measurement shows today's read drops rows (FR-012).

### Edge Cases

- A binary listed by two components (a package and a submodule, or two packages): both contain it. SPDX has one package with two `CONTAINS`; CycloneDX nests a copy under each lister, as spec 1536 does (FR-002).
- A binary listed by a package and also linked by an edge: unchanged; it is not an orphan.
- A `.pc` file's `-L` naming a directory outside the scan root: no file is attributed there.
- `-l` with a name containing pkg-config variables: resolved before matching. Undefined variables attribute nothing.
- A file reached both through a `.pc` `-l` and a record's name: attributed once per record, not duplicated.
- A vendored-tree build that is also a spec 1687 bundled tree nested in another binary: the standalone file is attributed per FR-008, and the nesting is unchanged.
- A sysdeps path naming an upstream that the tree also has records for in two versions: as spec 1705, a versionless component, not an edge to either.
- No TheRock manifest: US4 does nothing; US1 to US3 still apply.
- Output for a tree with no listed binaries, no `.pc` `-l` matches, no vendored-tree builds and no sysdeps paths is byte-identical.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A binary file component that any component lists in C227, or that a record attributes under spec 1705's selection (FR-018), MUST NOT carry `waybill:orphan-reason` `unowned-binary`, in any format.
- **FR-002**: A listed binary MUST be contained in its lister: SPDX 2.3 `CONTAINS` from the lister, SPDX 3 `contains`, and in CycloneDX the file component nested under the lister. Reachability, and so orphan classification, MUST follow containment as it follows a dependency, so a binary contained in a reachable component is not an orphan.
  - A binary with several listers (1 of 805 on the SDK) is contained in each: one SPDX package that each lister `CONTAINS`, and in CycloneDX a copy nested under each lister. This is spec 1536's precedent (research R1).
  - C227 stays: it records the evidence, and containment states the fact.
- **FR-003**: Before any `waybill:*` row is added for FR-002, the CycloneDX 1.6/1.7 and SPDX 2.3/3.0.1 constructs for "a package ships this file" MUST be audited and recorded (Principle V).
- **FR-004**: A pkg-config record MUST attribute each file its `Libs:` `-l<x>` names: `lib<x>.so`, `lib<x>.so.*` or `lib<x>.a`. The file must be found in a directory the same line's `-L` gives. `-L` and the file's variables are resolved as pkg-config resolves them, including `${pcfiledir}` and variables defined through other variables.
- **FR-004a** (measured at T004): A `Libs:` line MUST attribute only when it names exactly one library whose file is in the tree. A file that a record already attributes by its name or an exported target MUST NOT be attributed again by another record's `-l`. A `Libs:` line can name the libraries the package links against: `mpfr.pc` has `-lmpfr -lgmp`, and `gmp.pc` owns `libgmp`. Of the SDK's 143 `Libs:` lines, 139 name one library and 4 name two; of those four, `mpfr` and `utf8_range` name two in-tree libraries.
- **FR-005**: `Libs.private`, `Requires` and `-l` names whose file is not in the scanned tree MUST attribute nothing, and MUST create no component and no edge.
- **FR-006**: A file attributed under FR-004 MUST be attributed as a file named by the record's name or an exported target is today, so FR-018's containment applies unchanged. FR-004's match applies whatever the file's binary role: on the SDK, `libcap.so` is an executable shared object, typed application, and `libcap.a` is a static library, both skipped by today's shared-library-only record-name match (research R4). Record-name matching keeps its role filter.
- **FR-007**: A shipped binary MUST be treated as a build of a vendored tree when all of the following hold:
  - every compiled-source path in its read-only data lies in one vendored tree, the innermost per spec 1687;
  - it has at least one such path;
  - it is not listed and not linked by an edge;
  - it is a shared or static library (clarification, T025): a program carrying only one tree's paths links that tree's library.
- **FR-008**: A vendored-tree build MUST be contained in the vendoring project's installed record when one is found. It keeps the nested component spec 1534 gives the tree it was built from (`pkg:generic/<tree>`, after spec 1687's aliases).
  - The vendoring project is identified as spec 1534 identifies a package from a source path: the path segment before the outermost vendored marker, matched against installed versioned records' names as spec 1534 matches them. More than one record of that name, stating different PURLs, contains nothing.
  - No tree component is created (clarification, T018). A tree component would share its PURL with spec 1534's nested copies of the same tree, and both formats key containers by PURL.
- **FR-009**: Vendored-tree attribution MUST NOT use the directory the file is installed in or its file name.
- **FR-009a**: No containment cycle MUST be formed. With the record containing the build, and the build containing its tree's identity, there is none; spec 1534's nested children (`dyninst` inside each Dyninst library, `gotcha` and `timemory` inside `libgotcha.so`) stay as they are.
- **FR-010a** (measured at T004): The reader's compiled-source suffixes MUST include C++'s `.C`, `.cp` and `.CPP`, case-sensitive, beside the lower-case ones it has. Apple clang 21 compiles all three as C++ (`-x c++`). Dyninst names its sources `.C`, so without this its ten libraries show no compiled path, and US3 reaches none of them. On the SDK, those ten are the only binaries with such paths in the region the reader reads (probe, `measurements/base.md`).
- **FR-010**: FR-007 MUST apply to every vendored marker spec 1687 knows (`external`, `third_party`, `third-party`, `3rdparty`, `_deps`), under the same condition that every compiled-source path lies in one innermost tree.
- **FR-011**: For a renamed TheRock sysdeps library no record lists, spec 1705's table MUST name the upstream when it has a row for the stem. Only for a stem without a row MUST the upstream name come from the `third-party/sysdeps/linux/<name>/` directory in the file's own compiled-source paths, when those paths name exactly one such directory. The table's rows match the tree's record names, which the build directory does not always (`dw` → `libdw`, built in `elfutils/`). The rest of spec 1705's rule is unchanged (records of that name in one version, else a versionless component).
- **FR-012**: The sysdeps stem MUST be read from the component's renamed file (any source path matching `librocm_sysdeps_*`), not only its first source path. This applies if measurement shows today's read drops a row; otherwise it is recorded as checked and left.
- **FR-013**: Binaries with none of this evidence MUST keep `unowned-binary`. No rule may attribute by install location or file name alone.
- **FR-014**: Output MUST be byte-identical for a tree with none of these inputs.
- **FR-015**: Every count in the success criteria MUST be predicted before the measuring run, with its method, and the probe that measures the reader's findings MUST be committed with the spec.
- **FR-016**: No new Cargo dependency.
- **FR-018**: A binary file that installed records attribute (exported targets, record names, and US2's `-l` names) MUST be contained in its owning record under spec 1705's selection: versioned owners stating one version, else exactly one versionless owner; several owners, one copy each (FR-002). Spec 1705's file → package `dependsOn` edge MUST NOT be emitted any more. C225's `file-package-edges` count becomes `file-package-containment` (`{added, ambiguous}`), with the same meaning for `ambiguous`. A file with ambiguous owners is unchanged: no containment, and `unowned-binary` if unreachable. Every rule that read those edges MUST read containment instead; one is spec 1713's shipped-package exemption (FR-019 there).
- **FR-017**: A component unreachable only because the component containing it is unreachable MUST NOT carry `unowned-binary`. Its reason MUST name that it is contained in an orphan. A vendored-tree build whose vendoring project has no installed record MUST carry a reason saying so. Both are new values of C45 `waybill:orphan-reason`, and invariant I7 holds (research R3).

### Key Entities

- **Listed binary**: a binary file component whose path appears in some component's C227 `waybill:embedded-path-binaries`. Its lister is a package (spec 1534) or a TheRock submodule (spec 1705), and the lister contains it.
- **Containment**: the relationship "this component ships that file": SPDX `CONTAINS`/`contains`, CycloneDX nesting. Reachability follows it.
- **pkg-config link name**: an `-l<x>` in a `.pc` file's `Libs:` line, with the `-L` directories and variables that resolve where `lib<x>` is.
- **Vendored-tree build**: a shipped binary whose compiled-source paths all lie in one vendored tree, the innermost: `<project>/<marker>/<tree>/` for any marker in FR-010. The vendoring project's record contains it; it contains the tree's identity (spec 1534).
- **Sysdeps build path**: a compiled-source path containing `third-party/sysdeps/linux/<name>/`, naming the upstream of a TheRock system library.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001 (SDK, US1)**: 0 binaries that a component lists in C227 carry `unowned-binary`, from 794. 0 binaries a record attributes under FR-018 carry it, from 964 (6 are in both groups). Each is contained in its lister in all three formats. How many become reachable, and how many become orphans contained in an orphan, is predicted per lister before the run. The `unowned-binary` total drops by those binaries, plus the nested components (645 carry it today) and edge targets whose reachability follows, predicted per container (`measurements/predictions.md`). 0 file → package `dependsOn` edges remain; 0 shipped packages change scope (spec 1713's FR-019 reads containment).
- **SC-002 (SDK, US2)**: The files that the tree's `.pc` link names newly reach are attributed to their records: predicted 10 (the six libnl libraries, `libcap` and `libpsx` as `.so` and `.a`; `measurements/predictions.md`), from an upper bound of 11. Each is contained in its record when the record states one version (FR-018).
- **SC-003 (SDK, US3)**: The 11 vendored-tree builds (10 Dyninst libraries and `libgotcha.so.2.4.2`) are contained in `rocprofiler-systems`'s record. Each keeps its nested tree identity (`dyninst`; `timemory` and `gotcha`). libpfm, TBB and libunwind, which carry no paths, are not attributed.
- **SC-004 (SDK, US4)**: The sysdeps libraries named from their build paths are predicted by name before the run. `sysdeps_named` is reported against today's 2. No library named by the table today changes its name.
- **SC-005 (SDK)**: Unowned runtime host binaries go from 179 to a predicted N, per group in `measurements/base.md`. `lib/llvm`'s 37, the payload groups and the no-evidence list are unchanged.
- **SC-006 (no regression)**: No other component changes on the SDK beyond this spec's predicted changes: containment, the nested `dyninst` that FR-010a's `.C` paths give two more Dyninst libraries, the reachability and orphan reasons that follow from them, and the attributions of US2 and US4. This is checked with a normalised diff that accounts for CycloneDX nesting (a nested component compared by `bom-ref`). The corpus goldens change only where a target has listed binaries today, or a build that lies wholly in one vendored tree, predicted per target before the run. All other committed baselines are byte-identical, unless a change is predicted with its cause.
- **SC-007 (validity)**: The SDK documents and this spec's fixture documents validate against the CycloneDX 1.6 and 1.7 schemas and the SPDX 2.3 schema, and pass `spdx3-validate`, each with a positive control.
- **SC-008 (size)**: Document growth on the SDK is measured and stated per format.

## Assumptions

- **Measured state:** the SDK copy and binary are those of `measurements/base.md`. Counts there are from one scan; predictions for SC-001 to SC-005 are made against the same copy at plan time.
- **Version reading:** no tree component is created (clarification, T018), so no tree version is read. The nested tree identity stays as spec 1534 emits it, versionless. The Dyninst and gotcha `CMakeLists.txt` files are not shipped.
- **Reader output:** the binary reader's region (`.rodata`, `.data.rel.ro` for ELF) is the evidence for US3 and US4, as for specs 1534 and 1705. Debug sections are not read.
- **pkg-config semantics:** spec 1531's reader (`installed_lib/pkgconfig.rs`) expands `${var}` in definition order, and leaves an undefined variable as written. It defines no `${pcfiledir}` and reads only the `Version` field, never `Libs`. Every SDK `.pc` file named here derives `prefix` from `${pcfiledir}`, so FR-004 needs both: `${pcfiledir}` as the `.pc` file's own directory, as pkg-config defines it, and the `Libs:` line. `Cflags` and `Requires` are not read for this.
- **Output form:** synthetic `waybill-fixture-*` trees only, for fixtures.

## Out of Scope

- **`lib/llvm`'s 37 unowned runtimes:** no usable evidence (spec 1710).
- **Test, sample and benchmark payload:** HIP catch tests, rocprofiler-systems examples, rdctst gtest, hipBLASLt samples, and benchmarks and examples in `bin/` (#1913).
- **GPU device code ownership:** #1807.
- **The 25 binaries with no usable evidence:** beyond keeping them reported.
- **Matching by directory or file name alone:** measured unsafe (`rocr` → `rocrand`, #1938).
- **Dependency edges from pkg-config:** `-l` and `Requires` are not dependencies here.
