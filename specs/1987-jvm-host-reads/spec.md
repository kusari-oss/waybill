# Feature Specification: A JVM project's document depends only on its tree, unless the operator opts in to a host repository; what the host contributes is recorded as the host's; and a dependency list the scan read reaches the document as edges (#2120, #2121, #2122)

**Feature Branch**: `1987-jvm-host-reads`
**Created**: 2026-12-21
**Status**: Draft
**Input**: User description: a Gradle scan reads the host's Gradle cache with no opt-in, and the cache changes the document (#2120); with `--maven-host-repository`, a dependency's POM read from the host gives no edges (#2121); a POM read in the tree, with no JAR beside it, gives no edges (#2122). Scope: the Maven and Gradle readers. Go's module cache (#2129) and cargo's git checkout cache (#2130) are separate specs.

## Measured starting point (main `07be8bf`, 2026-12-21, `--offline`)

Each case was run on main before this spec was written, on synthetic `waybill-fixture-*` trees (`measurements/gradle-cache-probe.sh`, `measurements/edges-probe.sh`; output and whole-document comparison in `measurements/specify-time.md`). Re-derive at plan time.

**#2120:** one `build.gradle` declaring `org.waybill.fixture.ext:waybill-fixture-dep:1.0.0`, `GRADLE_USER_HOME` unset, scanned with two `HOME`s:

| `HOME` | Components | `waybill:cache-freshness` | C104 |
|---|---|---|---|
| empty | `pkg:generic/waybill-fixture-app` (the Gradle project), `waybill-fixture-dep@1.0.0` (design tier) | — | `partial`, `transitive-edges-unresolvable: maven` |
| its Gradle cache holds `waybill-fixture-dep-1.0.0.pom`, which depends on `waybill-fixture-leaf:1.0.0` | `waybill-fixture-dep@1.0.0`, `waybill-fixture-leaf@1.0.0` (both source tier) | `fresh` | `complete` |

- **What the cache changes:**
  - the project component disappears, and the root depends on `dep` directly;
  - a coordinate only the host holds appears, with `waybill:source-files` `["build.gradle"]`, though `build.gradle` does not declare it;
  - the document claims `complete`;
  - nothing in the document names the host or the cached POMs.
- **Cause:** the cache tier (`gradle/ladder.rs::resolve` → `try_cache` → `cache_reader::resolve_via_cache`) runs on every scan after the subprocess tier. It finds the cache through `$GRADLE_USER_HOME`, else `$HOME/.gradle/caches/modules-2/files-2.1`, whatever the scan mode or root, and no flag gates it. Spec 1985 made Maven's host repository opt-in (#2100); Gradle's cache tier was not covered.
- **This machine has no `~/.gradle` cache**, so no real tree was measured here. CI's runners' caches are measured at plan time.

**#2121, #2122:** a `pom.xml` declaring `waybill-fixture-dep:1.0.0`, whose POM declares `waybill-fixture-child:1.0.0`:

| Where `dep`'s POM is | Components | `dep`'s edges | `dep`'s claim |
|---|---|---|---|
| a repository inside the tree, with its JAR (control) | dep, child | → child | `complete` |
| a repository inside the tree, no JAR (#2122) | dep, child | none | `unknown` |
| the host's repository, no flag | dep | none | `unknown` |
| the host's repository, `--maven-host-repository` (#2121) | dep | none | `unknown` |

- **Cause:** `maven.rs::bfs_transitive_poms` emits a walked coordinate, and with it the coordinate's edges, only when its POM came from the tree (`PomSource::Rootfs`) and its JAR is on disk (`jar_on_disk`). A declared dependency takes its edges from that emission (`bfs_index`).
- **Repository order:** the tree's repositories are consulted before the host's, which are only a fallback (`MavenRepoCache`).
- **Existing tests** set `WAYBILL_TEST_GRADLE_CACHE` to drive the cache tier (7 uses):
  - `tests/gradle_ladder.rs`;
  - `gradle_projects_merge.rs`;
  - `cdx_validity.rs`;
  - the `golden_inputs/gradle/no_wrapper_warm_cache` tree.

**Host reads outside these readers:**
- **Tracked separately:**
  - Go's module cache changes C104 and three components' claims (#2129);
  - cargo's git checkout cache supplies a git dependency's licence (#2130).
- **Not a scan read:** the m663 cache-probe resolver runs only in `sbom generate`'s pipeline. It matches paths a traced build opened, and reads no file.
- **Not yet checked:** Haskell's stack compiler and the nix caches.

## Clarifications

### Session 2026-12-21 (specify)

The input's four questions had informed defaults, recorded under Assumptions (A1 to A5). Clarify confirmed all five. The plan settled the two it was left: a host-only coordinate's `waybill:source-files` and `waybill:source-type` (A2, research R3), and `WAYBILL_TEST_GRADLE_CACHE`, which does not open the gate (research R1). It also limits A3 to manifest scope (Edge Cases, research R5).

- Q: How does an operator opt in to the host's Gradle cache? → A: A new `--gradle-host-cache` flag, off by default, reading `$GRADLE_USER_HOME`, else `$HOME/.gradle`, as `--maven-host-repository` does for Maven (A1).
- Q: Under `--maven-host-repository`, what happens to a coordinate that only a host POM names? → A: It is emitted, with the declarer's edge to it. The declarer carries a `host-repository` C345 record naming its POM; the coordinate carries its own when the host holds its POM, and otherwise its dependencies are `unknown` (A3).
- Q: How is a dependency list from the host recorded? → A: In C345. It gets a new `source` value, `gradle-cache` (`from` relative to `files-2.1`), and a new `decided` value, `dependencies`, which Maven host POMs use with `host-repository` (A2).
- Q: Does the opt-in replace anything the tree gives? → A: No, it only adds. Every component and edge of the no-flag document stays, the Gradle project component included, and the cache adds components and edges below it (A5).
- Q: Does a POM read in the tree give its declarer edges when the JAR is not on disk? → A: Yes. The dependency list is in the POM; the children are emitted as the walk already emits them, and the JAR's presence still decides only the component's own hashes and file evidence (A4).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A default Gradle scan gives one document per commit, on every host (Priority: P1)

An operator scans a Gradle project on a laptop with a warm `~/.gradle` and again in CI with a cold one, and gets two documents. In the warm one, the project's own component is gone. A coordinate the tree never declares is listed as if `build.gradle` declared it, and the document claims its graph is complete. A reader cannot tell which document describes the commit, and nothing in either says the host was read.

**Why this priority**: the document is a record of the commit scanned. A default scan that varies with the host breaks that for every Gradle project, silently, and is the one default host read left in the JVM readers.

**Independent Test**: `gradle-cache-probe.sh` with an empty `HOME` and a warm one, with and without the opt-in; `gradle-apache-solr` and `gradle-bitwarden-android` with an empty `HOME` and with a cache built for them.

**Acceptance Scenarios**:

1. **Given** the probe's Gradle tree and a `HOME` whose Gradle cache holds `dep`'s POM, **When** it is scanned without the opt-in, **Then** the document equals the empty-`HOME` document (whole-document masked comparison) in every format: the project component and `dep` (design tier), no `leaf`, C104 `partial`.
2. **Given** the same, with `$GRADLE_USER_HOME` pointing at the cache instead of `HOME`, **When** it is scanned without the opt-in, **Then** the same.
3. **Given** the same, **When** it is scanned with the opt-in (A1), **Then** the document is the static tier's, plus what the cache adds, and every component the cache decided carries a C345 record naming the cache (User Story 2).
4. **Given** an image or archive scan of a Gradle project, **When** the scanning host has a warm Gradle cache, **Then** without the opt-in the scan reads none of it.

---

### User Story 2 - What a host cache or repository contributes is recorded as the host's (Priority: P1)

With the opt-in, an operator accepts a document that uses the host's Gradle cache or Maven repository. Its reader still needs to know which components, edges and versions came from the host rather than the tree, as spec 1985 records for Maven's versions, scopes and hashes (C345).

**Why this priority**: an opt-in without a record turns the same host-dependence into a silent one; with the record, a consumer can tell a tree-derived fact from a host-derived one.

**Independent Test**: `gradle-cache-probe.sh` warm with the opt-in; `edges-probe.sh`'s `host-flag` case; spec 1985's and 1986's host-repository fixtures (unchanged except where predicted).

**Acceptance Scenarios**:

1. **Given** the warm Gradle tree scanned with the opt-in, **Then** each component whose dependency list came from a cached POM carries a C345 record:
   - `source` `gradle-cache`;
   - `from` the POM's path relative to the cache's `files-2.1` directory;
   - `decided` including `dependencies`.

   No absolute host path appears, in any of the three formats (A2).
2. **Given** the same, **Then** the Gradle project component and its edge to `dep` are present, as without the opt-in; the cache adds, and removes nothing the tree gives (A5).
3. **Given** `leaf`, which only the cache holds, **Then** it carries `waybill:source-type` `transitive`, as a Maven coordinate reached from a `pom.xml` does. Its `waybill:source-files` names the build file that led to it, and its C345 record names the cached POM (A2).
4. **Given** spec 1985's and 1986's C345 records (`version`, `scope`, `hashes`), **Then** they are unchanged.

---

### User Story 3 - A dependency list the scan read reaches the document as edges (Priority: P2)

A Maven dependency whose POM the scan read, in a repository inside the tree without the JAR (#2122) or in the host's repository under `--maven-host-repository` (#2121), has no edges, and its claim is `unknown`. The scan read the dependency list and dropped it.

**Why this priority**: an `unknown` the scan could have made `complete`. It is less severe than a false `complete`, but it is lost information from files the scan already opened.

**Independent Test**: `edges-probe.sh`'s four cases, and the census of committed Maven documents.

**Acceptance Scenarios**:

1. **Given** `dep`'s POM in a repository inside the tree with no JAR, **When** scanned, **Then** `dep` → `child`, and `dep`'s dependencies are `complete` (A4).
2. **Given** `dep`'s POM only in the host's repository, **When** scanned with `--maven-host-repository`, **Then** `child` is a component and `dep` → `child` (A3). `dep` carries a C345 record (`source` `host-repository`, `from` its POM's repository-relative path, `decided` including `dependencies`), and `child` carries one for its own POM when the host holds it.
3. **Given** the same without the flag, **Then** unchanged: `dep` only, no edges, `unknown`.
4. **Given** the control, `dep`'s POM and JAR in the tree, **Then** unchanged.

---

### Edge Cases

- **A POM in the tree and in the host's repository:** the tree's copy is read, as today; no host record.
- **Under the opt-in, a cached or host POM naming a coordinate whose own POM neither holds:** that coordinate is emitted with the edge to it, and its own dependencies are `unknown`.
- **A POM of packaging `pom` in the tree (a parent or BOM) with no JAR:** not a dependency, so it gives no component or edge. Spec 1985's parent and BOM handling is unchanged.
- **A dependency of type `pom`, declared with `<type>pom</type>`:** it has no JAR by design. Under A4, its POM's dependency list gives it edges.
- **A Gradle cache inside the scan root,** for example an image's `/root/.gradle`: not read today, and it stays unread. Reading it would be reading more, and is out of scope.
- **The opt-in given with no cache present:** the scan falls back to the next tier, as today's cold cache does, with no record.
- **`--gradle-resolve`:** its subprocess tier runs first and, when it succeeds, the cache tier is not reached, as today. The subprocess runs the project's own build, which may read the host. That is the flag's documented contract and is out of scope.
- **`WAYBILL_TEST_GRADLE_CACHE`:** a test-only override of the cache's location. It does not open the gate (research R1); the tests that set it also pass `--gradle-host-cache`.
- **An image or archive scan under `--maven-host-repository` (artifact scope):** a coordinate only the host holds is not emitted, as a coordinate with no bytes in the image is not today, and the declarer's edge to it is not counted, so the declarer stays `unknown`. A3's emission applies to manifest scope (directory scans, or `--include-declared-deps`). Otherwise a laptop's repository would put artifacts into an image's document (research R5).

## Requirements *(mandatory)*

### Functional Requirements

**The Gradle cache (User Story 1)**
- **FR-001**: A scan MUST NOT read the host's Gradle cache (`$GRADLE_USER_HOME`, or `$HOME/.gradle`) unless the operator passes `--gradle-host-cache` (A1). This holds in every scan mode.
- **FR-002**: Without the opt-in, a Gradle project's document MUST NOT depend on the scanning host's Gradle cache. The same tree gives the same document, whole-document masked, with an empty cache, a warm one, and `$GRADLE_USER_HOME` set or unset.

**The record (User Story 2)**
- **FR-003**: With the opt-in, every component whose dependency list came from the host's Gradle cache MUST carry a C345 record: `source` `gradle-cache`, `from` the POM's path relative to the cache's `files-2.1` directory, and `decided` including `dependencies`. This holds in all three formats, with no absolute host path (A2).
- **FR-004**: With `--maven-host-repository`, every component whose dependency list came from a host POM MUST carry a C345 record: `source` `host-repository`, `from` the POM's repository-relative path, and `decided` including `dependencies`. The existing `version`, `scope` and `hashes` records are unchanged (A2).
- **FR-005**: With the opt-in, the cache MUST only add to what the tree gives: every component and edge of the no-opt-in document stays, the Gradle project component included (A5). A coordinate only the host holds MUST carry `waybill:source-type` `transitive`, so it is not presented as declared by a file in the tree (A2).

**Edges from POMs read (User Story 3)**
- **FR-006**: A declared Maven dependency whose POM the scan read from a repository inside the tree MUST take its edges from that POM, whether or not its JAR is on disk (A4).
- **FR-007**: With `--maven-host-repository`, a declared dependency whose POM came from the host MUST take its edges from that POM. In manifest scope (directory scans, or `--include-declared-deps`), the coordinates those edges reach are emitted, each with its own C345 record when its POM came from the host (A3). In artifact scope they are not (Edge Cases).
- **FR-008**: A dependency whose edges came from a POM read under FR-006 or FR-007 has its dependency list read, in spec 1986's sense, only when every one of those edges reaches a component in the document. It is then `complete` unless an existing reason degrades it (research R6).

**Scope and predictions**
- **FR-009**: The spec's measurements MUST include an inventory of every read a default scan makes outside its root, by reader. It states which are closed (Maven since #2100, Gradle here) and which are tracked elsewhere (#2129, #2130). An issue is filed, with Mike's approval, for any new one found.
- **FR-010**: Every committed document, corpus golden, invariant declaration, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's, and verified by a whole-document comparison in every format. This covers every quality-corpus target, not only the Gradle and Maven ones.

### Key Entities

- **The opt-in:** the operator's permission for a scan to read the host's Gradle cache (A1). It mirrors `--maven-host-repository`.
- **A host record:** a C345 `waybill:management-source` array element, `{source, from, decided}`. `source` is `host-repository`, `deps.dev`, or new here `gradle-cache`. `from` is relative to the host location. `decided` gains `dependencies` alongside `version`, `scope` and `hashes`.
- **A POM read:** a POM file the walk opened and parsed, in the tree or (with the opt-in) on the host. Its dependency list gives the declarer's edges.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `gradle-cache-probe.sh` without the opt-in gives identical masked documents for the empty and warm `HOME`, and for `$GRADLE_USER_HOME` pointing at the cache. Each equals main's empty-`HOME` document, in all three formats.
- **SC-002**: `gradle-cache-probe.sh` warm with the opt-in gives `dep` → `leaf` and the project component → `dep`. Each of `dep` and `leaf` carries a `gradle-cache` C345 record with a `files-2.1`-relative `from`. No absolute path appears, and `leaf` carries `waybill:source-type` `transitive`.
- **SC-003**: `edges-probe.sh` gives:
  - `tree-pom-no-jar`: `dep` → `child`, `complete`;
  - `host-flag`: `child` emitted, `dep` → `child`, with `host-repository` C345 records naming repository-relative POM paths;
  - `host-no-flag` and `tree-with-jar`: unchanged.
- **SC-004**: `gradle-apache-solr` and `gradle-bitwarden-android`, scanned without the opt-in, give identical masked documents with an empty `HOME` and with a cache built for them.
- **SC-005**: `measurements/` holds the inventory of default reads outside the scan root. Each package-manager cache a default `sbom scan` reads (`host-reads.md` class A) is closed by spec 1985 or this one, or names its issue; the cargo registry entry names one once Mike approves it (T026). Waybill's own caches (class B) are listed, out of scope.
- **SC-006**: Every changed committed document, corpus golden, invariant declaration, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else.

## Assumptions

Defaults for the input's questions, all confirmed in clarify:

- **A1 (the opt-in; confirmed in clarify):** a new flag, `--gradle-host-cache`, which does for the Gradle cache what `--maven-host-repository` does for Maven's repository. It is off by default, and it reads `$GRADLE_USER_HOME`, else `$HOME/.gradle`.
  - **Not one flag for every host cache:** Go (#2129) and cargo (#2130) have not decided theirs. A shared flag named now would either cover readers it does not gate or change meaning when they join.
  - **Not removing the cache tier:** it is the only offline way to give a Gradle project transitive edges without running its build. With the opt-in, an operator who wants those edges keeps them.
- **A2 (the record; confirmed in clarify):** C345, extended.
  - **Gradle:** a new `source` value, `gradle-cache`, with `from` relative to `files-2.1` (`<group>/<artifact>/<version>/<sha1>/<file>.pom`).
  - **New `decided` value:** `dependencies`, meaning the component's dependency list, and so its outgoing edges, came from that file. Maven host POMs (#2121) use it with `source` `host-repository`.
  - **A coordinate only the host holds (settled at plan time, research R3):** it follows the Maven reader's convention for a coordinate reached from a manifest. `waybill:source-files` names the build file that led to it, and `waybill:source-type` is `transitive`. Its C345 record names its cached POM. The cache tier sets no source type today.
  - **`waybill:cache-freshness`:** stays as today under the opt-in.
- **A3 (#2121, host-resolved coordinates; confirmed in clarify):** emitted. Under `--maven-host-repository`, a host POM's dependency list gives the declarer its edges, and the coordinates those edges reach become components (source tier, each with its own C345 record when the host holds its POM). This matches what the Gradle cache tier does under its opt-in. The operator asked for the host's repository to be read, and leaving the declarer `unknown` would read the file and drop its content.
- **A4 (#2122; confirmed in clarify):** a POM read in the tree gives its declarer edges whether or not the JAR is on disk. Maven's dependency list is in the POM, not the JAR. The children are emitted as the walk already emits them (cache-miss leaves in manifest scope). `jar_on_disk` keeps deciding what it decides today for the component itself (its hashes and file evidence), not its edges.
- **A5 (the opt-in adds only; confirmed in clarify):** with the opt-in, the cache tier adds components and edges to the tree's, and does not replace the Gradle project component (spec 1983). Today the warm document drops it. Why the cache tier's graph replaces the static one is measured at plan time.

## Out of Scope

- **Reading POMs or caches from the network:** deps.dev's graph online is unchanged.
- **Gradle's `--gradle-resolve` subprocess tier,** which runs the project's own build.
- **Reading a Gradle cache inside the scan root,** for example an image's `/root/.gradle`.
- **#2124** (Bazel's `maven_install.json`) and **#2123** (NuGet).
- **Go's module cache (#2129) and cargo's git checkout cache (#2130):** separate specs. Go's cache is how its transitive graph is resolved today, so an opt-in there is a larger trade-off.
- **The m663 cache-probe resolver in `sbom generate`,** which matches paths a traced build opened and reads no file.

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in new fixtures.
- The Maven and Gradle readers read nothing outside the scan root without an opt-in. For them, a default scan gives one document per commit on every host.
- Documents change only as predicted, verified by a whole-document masked diff with controls, in every format.
- Corpus goldens only through `public-corpus.yml` `regen_goldens` (dispatched with `-f branch`), then a final read-only run with the PR. Dispatch `quality-corpus.yml` and `bench.yml` on the branch before opening the PR.

## Measure before changing

- The probes on main and the head, with every control unchanged.
- **Gradle trees with and without a warm cache:**
  - the quality corpus's `gradle-apache-solr` and `gradle-bitwarden-android`;
  - the public corpus has no Gradle target (research R7);

  each with an empty `HOME` and with a cache built for it.
- **What CI's runners hold in `~/.gradle`:** the bench and the public corpus scan with the runner's `HOME`. If a runner's cache is warm, today's goldens and bands may already hold cache-tier results that this spec removes.
- The inventory of default reads outside the scan root (FR-009).
- **Predictions from the base binary against the head:**
  - the full test suite (the census of byte-compared baselines);
  - `scripts/corpus-diff-local.sh` (whole documents, and both runs' failing tests);
  - **every** quality-corpus target;
  - the bench, with the local harness.

## Iteration

- **Per step:** a build-time subset, plus `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace`, which is also the baseline census.
- **Before the PR:** `scripts/corpus-diff-local.sh`, and every quality-corpus target base against head.
- **At the end:** the gate, once.
- **The PR** opens with the corpus dispatch ("Closes #2120, #2121, #2122", adjusted to what is fixed).
- **Mutations** only on the decision points, after the PR opens:
  - the cache tier's gate, and its record;
  - host-resolved coordinates and their edges (#2121);
  - the no-JAR edge rule (#2122), and the JAR-present control.
