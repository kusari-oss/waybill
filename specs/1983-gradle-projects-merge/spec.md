# Feature Specification: A Gradle declaration is a dependency of the project that declares it, and a merged component's annotations agree with what was merged (#2089, #1843, #2092, #2064, #2098)

**Feature Branch**: `1983-gradle-projects-merge`
**Created**: 2026-12-20
**Status**: Draft
**Input**: User description: the static Gradle reader emits components with no edge from their project, cites a root project by an absolute host path, and (in Kotlin DSL) drops unreadable declarations silently; and the deduplicator keeps annotations a merge contradicts (#2089, #1843, #2092, #2064, #2098). Measured on main `543f447` with synthetic fixtures.

## Measured starting point (main `543f447`, 2026-12-20, `--offline`, an empty `HOME`)

Each case was run on current `main` before this spec was written. Re-derive at plan time.

| Issue | Input | Today |
|---|---|---|
| #2089, no edges | `settings.gradle` includes `svc`. The root `build.gradle` declares `implementation 'org.waybill.fixture:waybill-fixture-rootdep:1.0.0'`. `svc/build.gradle` declares `implementation …impl:1.0.0`, `testImplementation …testdep:2.0.0` and `compileOnly …compileonly:3.0.0`. | Four design-tier components. Each has an edge from the directory's root (`pkg:generic/<dir>@0.0.0`), because that root has nothing else. `svc` is not a component, so nothing says which project declares what. |
| #2089, another subject | The same tree with a root `package.json` (one npm dependency) | The npm project is the document's subject, and the four Gradle components have no incoming edge. |
| `compileOnly` (found while measuring) | `svc`'s `compileOnly` declaration | Runtime (no scope). The lockfile reader marks a compile-only dependency optional, with C122 `gradle-compile-only`. |
| #1843, host path | The root project's declaration | `waybill:source-files` is the scan root's absolute path without its leading `/` (`private/tmp/…/<dir>`). A subproject's cites `svc`. The build-script record's occurrence is the project directory, with an empty hash. |
| #2092, Kotlin DSL | `build.gradle.kts` with `implementation("org.waybill.fixture:waybill-fixture-literal:2.0.0")` and `implementation("org.waybill.fixture:waybill-fixture-x:" + v)`, scanned with `--include-declared-deps` | Only the literal. No C341 record, no `declarations-unread`, and the log does not name `--gradle-resolve`. **Control:** the same two in `build.gradle` give a C341 `gradle-notation-unread` record, C105 `declarations-unread: 1 gradle`, and a log line naming `--gradle-resolve`. |
| #2064, C151 after a merge | `jvmapp/build.gradle` declares `org.waybill.fixture:waybill-fixture-lib:1.2.3`; `jvmapp/gradle.lockfile` pins it. | One component: tier `source`, with C151 "declared in build.gradle; US2 cache reader had no matching seed". `waybill:source-files`: `jvmapp`, `jvmapp/gradle.lockfile`. |
| #2098, C122 and C151 after a merge | A `pom.xml` declares `waybill-fixture-shared:2.0.0` `<optional>true</optional>`; a `build.gradle` in the same directory declares it plainly. | One component: runtime (no scope, no lifecycle), with C122 `maven-optional-element`, and with C151 although its tier is `source`. |

Causes, by code:
- **#2089:** `gradle/static_parser.rs:481`, "US3 emits COMPONENTS ONLY", returns no edges, and no component stands for a Gradle project.
- **`compileOnly`:** `static_parser.rs:79` maps `compileOnly` to `Runtime`; `gradle/lockfile.rs:159` gives a compile-only dependency C122 `gradle-compile-only`.
- **#1843:** `static_parser.rs:458`, `source_path = project_dir.to_string_lossy()`.
- **#2092:** the Kotlin DSL reader records in C341 only a declaration whose group or name names a variable it cannot resolve (`kotlin_dsl/build_script.rs:196`, spec 1978). A notation its extractor does not match, such as a concatenation, is never recorded.
- **#2064, #2098:** `resolve/deduplicator.rs` raises the merged tier (spec 1968) and merges the scope (`merge_lifecycle_scope`), then folds the other record's annotations with `entry(key).or_insert(value)`. Nothing removes one that the merged tier or scope no longer supports. The deduplicator also ranks optional below test, while since spec 1982 the Maven reader's own merge ranks `<optional>` just below runtime.

Real tree:
- **opfab/operatorfabric-core** (`b5f9068`): 42 Maven components from its `build.gradle` files, none with an incoming edge. C105 `orphaned-components-detected: 547`.

## Clarifications

### Session 2026-12-20 (specify)

The input's questions have informed defaults, recorded under Assumptions (A1 to A8) for `/speckit-clarify` to confirm or change. A1 (what stands for a Gradle project) shapes the most output, so clarify should take it first.

### Session 2026-12-20 (clarify)

- Q: What stands for a Gradle project? → A: A component per project and subproject, role `main-module` (the role superseded at implement time: none, below), named only by what the build gives: `pkg:maven/<group>/<name>@<version>` when the build files set `group` and `version`, otherwise a versionless `pkg:generic/<name>` (purl-spec's `maven` type requires a namespace, and no version is invented). Kotlin DSL's existing `pkg:generic/<rootProject.name>@0.0.0` root is reconciled with it at plan time, not duplicated (FR-001, A1).
- Q: When another build system's project is the document's subject, what connects the Gradle projects to it? → A: No edge. The Gradle root project gets the existing orphan reason `foreign-build-system` (spec 1218), as conan components do under a CMake subject, and every Gradle component hangs off a project component below it. An edge from the subject would claim a dependency nobody declared (FR-004, A3).
- Q: How does the deduplicator rank optional when it merges two records of one component? → A: For Maven coordinates (`pkg:maven`) only, optional ranks just below runtime, above build, development and test, as the Maven reader does since spec 1982: Maven's `<optional>` and Gradle's compile-only are used by production code. Every other ecosystem keeps today's rule, with pip's optional (a CI or docs file) below test (FR-011, A8).
- Q: What scope does a Gradle `compileOnly` dependency get? → A: Optional, with C122 `gradle-compile-only`, as the Gradle lockfile reader already gives a compile-only dependency, so two Gradle readers agree. Under A8 it still ranks above test, and a runtime declaration elsewhere wins (FR-005, A4).
- Q: What path does a Gradle declaration cite? → A: Its build file (`build.gradle`, `svc/build.gradle`), as a Maven declaration cites its `pom.xml`. The project component cites its directory, the root as `.`. The occurrence is the build file, with no empty hash. Every Gradle static component's source files change from directory to file (FR-006, FR-007, A5).

### Session 2026-12-20 (plan)

Plan-time refinements (research R1, R3, R5):
- **A project component cites its build file as well as its directory.** The orphan classifier names a build system from a source file named in its manifest list (`build.gradle` among them). With the directory alone, a Gradle root under another subject would be an orphan with no reason, against FR-004. A Maven module likewise cites its directory and the poms that name it (#2086).
- **The directory is cited through the `path+file://` main-module marker,** rewritten to `.` or `svc` in documents (#1084). A plain path equal to the scan root was what stayed absolute (#1843).
- **Q (analyze, G1): a project component's role `main-module` makes it a candidate for the document's subject (spec 1972's selector, `root_selector.rs`). Which role?** → A: `main-module`, as a Maven module. **Superseded at implement time, below.**
- **#1843 in the other two tiers (implement, 2026-12-20):** removing `gradle_options_context.rs`'s scan-directory replacement (T014, which #1843 names as its closing condition) showed that the subprocess tier (`--gradle-resolve`) and the cache tier cite the project directory too: the scan root's absolute path, with an empty occurrence hash, or `<dir>:sub` for a subproject. FR-006 covers every Gradle record, so all three tiers now cite the declaring build file (`gradle::declaring_build_file`: `build.gradle`, else `build.gradle.kts`, else the directory). The five `--gradle-resolve` baselines change only in those paths, which `check.py` verifies by rewriting the base (`measurements/baselines.md`).
- **FR-005 in the Kotlin DSL reader (implement, 2026-12-20):** FR-005 covers every `compileOnly` declaration, but the plan changed only the Groovy parser; the Kotlin DSL reader also gave runtime. It now gives optional with C122 `gradle-compile-only` too (`us4_kotlin_compile_only_is_optional`). No committed fixture or measured tree has a Kotlin DSL `compileOnly`.
- **`testFixtures(…)` (implement, 2026-12-20):** measured on bitwarden (`d817f6b`), the Kotlin DSL rule's first version recorded 12 declarations, all `testFixtures(project(":…"))`: a project's test fixtures, which name no external coordinate. Groovy (spec 1981) records the same on main. Both readers now share `names_no_external`, which looks inside `testFixtures(…)` before checking `NOT_EXTERNAL`; `testFixtures("g:a:v")` names an external module and is still recorded. Bitwarden then records 0.
- **Implement-time refinement of FR-009 (2026-12-20):** the full suite found the pip reader's unnamed VCS line (spec 1978's `us1_an_unnamed_vcs_line_is_its_repository`) emitting one record that is source tier with C151, against C151's own contract ("iff design"). "Drop C151 unless the merge is design" dropped it when the line appeared in two files and kept it for one. The rule is now that a merge adds no contradiction: C151 stays if a record carrying it had the merged tier. #2064 and #2098 are fixed either way; the reader's own C151 on a source record is a follow-up.
- **Q (implement, 2026-12-20): measured on real trees, `main-module` made the root project the subject, which reached far less than the subject it replaced (solr: 1,195 of 1,241 components unreachable, 758 lockfile pins labelled `foreign-build-system`; on main, 0). Which role?** → A: no role. Project components and their edges stay, but no project is a subject candidate, so no document's subject changes. "A Gradle root project as the subject" is a follow-up: it first needs each project to own its `gradle.lockfile` pins, and a Kotlin DSL subproject a Groovy `settings.gradle` includes to get a component (`measurements/subject.md`).
- **A `project(':x')` declaration is an edge to that project's component** (analyze U1), now that A1 makes projects components. It was ignored (FR-002).
- **Project components are emitted for the static tier (`build.gradle`) only.** A Kotlin DSL project keeps the `kotlin_dsl` reader's existing root component, and its `@0.0.0` is left as a follow-up. `--gradle-resolve` documents are unchanged apart from #1843's paths (below).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A Gradle declaration hangs off the project that declares it (Priority: P1)

A security engineer walks the SBOM's graph from the product to find what pulls in a vulnerable library. Each library a `build.gradle` declares must be reachable from the Gradle project that declares it, with that declaration's scope, however the repository's other build systems are arranged.

**Why this priority**: an orphan can't be traced to whoever uses it. On operatorfabric-core, every one of the 42 Maven components is an orphan, and the document says only that 547 components are unreachable.

**Independent Test**: scan the #2089 fixture, with and without a root `package.json`. Each Gradle component has an incoming edge from its project's component.

**Acceptance Scenarios**:

1. **Given** the #2089 tree, **When** scanned, **Then** `svc` and the root project are components (A1). `impl`, `testdep` and `compileonly` are dependencies of `svc`, `rootdep` is a dependency of the root project, and each edge carries its declaration's scope.
2. **Given** the same tree, **When** scanned, **Then** the root project depends on `svc` (A2).
3. **Given** the tree with a root `package.json`, **When** scanned, **Then** the npm project stays the subject, and no Gradle component is an orphan without a recorded reason (A3).
4. **Given** operatorfabric-core, **When** scanned, **Then** each of its 42 Maven components has an incoming edge from a Gradle project.
5. **Given** the #2089 tree alone (no `package.json`), **When** scanned, **Then** the document's subject is unchanged (`pkg:generic/<dir>@0.0.0`), and it reaches the root project's component.
6. **Given** `implementation project(':core')` in `svc`, **When** scanned, **Then** `svc` depends on `core`'s project component.

---

### User Story 2 - A merged component's annotations say what the merge says (Priority: P1)

A reviewer reads a component's tier and scope, and the annotations that explain them. When two records of one component merge, every annotation left on it must agree with the merged tier and scope.

**Why this priority**: an annotation that contradicts its component misleads a consumer and every tool that reads the property. C151 on a source-tier component says a resolved version is unresolved. C122 on a runtime component says it is optional.

**Independent Test**: scan the #2064 and #2098 fixtures, and run the invariant census over every committed document.

**Acceptance Scenarios**:

1. **Given** a build-script record and a lockfile record of one component, **When** scanned, **Then** the merged component is source tier and has no C151.
2. **Given** a Maven `<optional>` record and a plain Gradle record of one component, **When** scanned, **Then** the merged component is runtime, with no C122 and no C151.
3. **Given** two records that are both optional, **When** merged, **Then** C122 stays, with the value of one of them.
4. **Given** a design-tier component that nothing raised, **When** scanned, **Then** its C151 stays.

---

### User Story 3 - A Gradle document holds no host path (Priority: P2)

A compliance team compares two scans of one commit made on different machines. A Gradle document cites every file by its path inside the scanned tree.

**Why this priority**: a host path makes each machine's document different, and it discloses the host's layout and user name. #1843 has been open since 0.20.1.

**Independent Test**: scan the #2089 tree from two different directories. The documents are identical apart from the serial number and timestamp.

**Acceptance Scenarios**:

1. **Given** a root project's declaration, **When** scanned, **Then** its source file is `build.gradle` (A5), never the scan root's absolute path.
2. **Given** a subproject's declaration, **When** scanned, **Then** its source file is `svc/build.gradle`, not the directory `svc`.
3. **Given** any Gradle record, **When** scanned, **Then** no occurrence carries an empty hash.

---

### User Story 4 - A configuration's scope is what Gradle gives it (Priority: P2)

A `compileOnly` dependency is not on the runtime classpath, so the document must not call it runtime.

**Why this priority**: a false runtime claim, though one rarer than the orphans.

**Independent Test**: scan the #2089 tree. `compileonly` is optional, with C122 `gradle-compile-only` (A4).

**Acceptance Scenarios**:

1. **Given** `compileOnly 'g:a:v'`, **When** scanned, **Then** the component is optional, with C122 `gradle-compile-only`, as the lockfile reader gives a compile-only dependency.
2. **Given** `testCompileOnly 'g:a:v'`, **When** scanned, **Then** it is test, as today.
3. **Given** the same coordinate under `compileOnly` and `implementation`, **When** scanned, **Then** it is runtime.

---

### User Story 5 - A Kotlin DSL declaration the reader cannot read is recorded (Priority: P3)

A reviewer counting a Kotlin DSL project's dependencies must see the declarations the reader could not read, as for Groovy since spec 1981.

**Why this priority**: a silent false count, but only on an opt-in path (`--include-declared-deps`).

**Independent Test**: scan the #2092 fixture with `--include-declared-deps`.

**Acceptance Scenarios**:

1. **Given** `implementation("…:waybill-fixture-x:" + v)`, **When** scanned, **Then** C341 holds a `gradle-notation-unread` record for it, C105 includes `declarations-unread: 1 gradle`, and the log names `--gradle-resolve` (A6).
2. **Given** a literal declaration, **When** scanned, **Then** it is read as today.

---

### Edge Cases

- **Projects:** a subproject included in `settings.gradle` with no `build.gradle`. It is a project with no declarations, and is a component only if A1 says so.
- **Projects:** a nested subproject (`include 'a:b'`), whose parent is `a`. Measure at plan time whether `a` depends on `a:b` or the root does.
- **Projects:** a Kotlin DSL project (`build.gradle.kts`) beside Groovy ones. Its declarations are read only with `--include-declared-deps`; its project component follows the same rule.
- **Projects:** a declaration of another project (`implementation project(':core')`). An edge between project components, if A1 makes projects components; today it is ignored.
- **Merge:** two records that are both design tier, one with C151 and one without. The merged component is design tier, and C151 stays.
- **Merge:** a record raised by the Go rule (analyzed to source). No C151 is involved; unchanged.
- **Paths:** a scan root reached through a symlink (macOS `/tmp` → `/private/tmp`). Paths are still inside the tree.

## Requirements *(mandatory)*

### Functional Requirements

**Projects and edges (#2089)**

- **FR-001**: Each Gradle project and subproject the static reader reads MUST be a component (A1), citing its build file.
- **FR-002**: Each declaration MUST be a dependency of the component of the project whose build file declares it, with the declaration's scope. A `project(':x')` declaration MUST be an edge to project `x`'s component.
- **FR-003**: The root project's component MUST depend on each subproject `settings.gradle` includes (A2). `include 'a:b'` includes `a` implicitly: each project of an include path hangs off the nearest one before it that has a component.
- **FR-004**: When the document's subject is another build system's project, no Gradle component MAY be left an orphan without a recorded reason (A3).
- **FR-014**: A Gradle project component MUST carry no `waybill:component-role`, and so be no candidate for the document's subject: no document's subject changes (implement-time decision, superseding analyze G1).

**Scope**

- **FR-005**: A `compileOnly` declaration MUST be optional, with C122 `gradle-compile-only` (A4). `testCompileOnly` stays test.

**Paths (#1843)**

- **FR-006**: Every path a Gradle record writes (source files, occurrences, `waybill:workspace-member`, `waybill:workspaces-detected`) MUST be relative to the scan root (A5).
- **FR-007**: An occurrence MUST NOT carry an empty hash.

**Kotlin DSL (#2092)**

- **FR-008**: When the Kotlin DSL reader runs, a dependency notation it sees but cannot evaluate MUST be a C341 `gradle-notation-unread` record, counted in `declarations-unread`. The log MUST name `--gradle-resolve` (A6).

**Merged annotations (#2064, #2098)**

- **FR-009**: A merge MUST NOT add a contradiction: after it, C151 (`waybill:unresolved-reason`) MUST be present only if a record that carried it had the merged tier. A design record's C151 goes when the merge is source tier (#2064). (Refined at implement time: the pip reader's unnamed VCS line is one source-tier record with C151, spec 1978, and two such lines merged keep it, as one does.)
- **FR-010**: After a merge, C122 (`waybill:optional-derivation`) MUST be present only if a record that carried it had the merged scope, which for C122 is optional.
- **FR-011**: The deduplicator's ranking of optional against build, development and test MUST follow A8.

**Shared**

- **FR-012**: Documents MUST change only as predicted, verified by a masked diff with controls. This covers the public-corpus goldens, the quality corpus's bands and the bench baseline.
- **FR-013**: A scan MUST write nothing into its tree, and this spec MUST add no read outside it.

### Key Entities

- **Gradle project**: a directory with a build file, the root or a subproject that `settings.gradle` includes. With this spec, a component (A1) that its declarations hang off.
- **Declaration**: one dependency in one configuration (`implementation`, `testImplementation`, `compileOnly`…) of one build file, with the scope its configuration gives.
- **Merged component**: one component the deduplicator makes from several records. Its tier and scope are merged, and its annotations must agree with both.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the #2089 fixture, with and without a root `package.json`, every Gradle component has an incoming edge from its project's component, or a recorded orphan reason. Today, without the `package.json` none has a project, and with it none has an edge.
- **SC-002**: On operatorfabric-core, the 42 Maven components each have an incoming edge from their project (0 today), and every Gradle component is either reachable from the subject or carries an orphan reason. C105's orphan count (547 today) is measured before and after, not promised: whether the projects become reachable depends on how the repository subject connects to them.
- **SC-003**: Two scans of the #2089 tree from different directories give identical documents, apart from the serial number and timestamp. No path in a Gradle record begins with the scan root's location. Today the root project's declaration does.
- **SC-004**: Across every committed document, no component carries C151 while not design tier, nor C122 while not optional. Today at least one does (`catalog_facts/gradle.cdx.json`).
- **SC-005**: In the #2089 fixture, `compileonly` is optional with C122 `gradle-compile-only`. Today it is runtime.
- **SC-006**: In the #2092 fixture, C341 holds 1 `gradle-notation-unread` record and C105 includes `declarations-unread: 1 gradle`. Today there are none.
- **SC-007**: Every committed document, corpus golden, quality-corpus band and bench number that changes was predicted before the change, from the base binary's output against the head's, and the masked diff shows no unpredicted change.

## Assumptions

Defaults for the input's questions, for clarify to confirm or change:

- **A1 (#2089, what stands for a Gradle project, confirmed in clarify):** a component per project and subproject, as a Maven module is one, but with no role (implement-time decision, `measurements/subject.md`). Its package URL names only what the build files give:
  - `pkg:maven/<group>/<name>@<version>` when the root or project `build.gradle` (or `gradle.properties`) sets `group` and `version`;
  - otherwise a versionless `pkg:generic/<name>`. purl-spec's `maven` type requires a namespace, and no version is invented.

  `<name>` is `rootProject.name` for the root (else the directory's name) and the last segment of the include path for a subproject. Kotlin DSL's existing workspace-root component (`pkg:generic/<rootProject.name>@0.0.0`) is measured at plan time, and the two are reconciled, not duplicated.
- **A2 (the root and its subprojects):** the root project depends on each subproject `settings.gradle` includes. The Maven reader's reactor root already depends on its modules.
- **A3 (another build system's subject, confirmed in clarify):** no edge from the subject to the Gradle root project. The root project gets the existing orphan reason `foreign-build-system` (spec 1218), which the conan reader's components already receive under a CMake subject. Its declarations hang off it, so nothing below it is an orphan without a reason.
- **A4 (`compileOnly`, confirmed in clarify):** optional, with C122 `gradle-compile-only`, as the Gradle lockfile reader already gives a compile-only dependency. Consistent within Gradle, it keeps the dependency off the runtime view.
- **A5 (paths, confirmed in clarify, refined at plan):** a declaration cites its build file (`build.gradle`, `svc/build.gradle`), as a Maven declaration cites its `pom.xml`. The project component cites its directory (the root as `.`) and its build file, which is what the orphan classifier reads (plan session). An occurrence's location is the build file. Where no hash is computed, the occurrence has none, never an empty one.
- **A6 (Kotlin DSL):** mirror the Groovy reader's rule (spec 1981). Any argument of a dependency configuration call that looks external and cannot be evaluated (concatenation, a call, an unresolved reference) is recorded. `project(…)`, `files(…)`, `platform(…)` and the like are ignored, as in Groovy. The log names `--gradle-resolve`. Records appear only when the Kotlin DSL reader runs (`--include-declared-deps`).
- **A7 (merged annotations):** C151 follows the merged tier and C122 the merged scope, as FR-009 and FR-010 state: each stays only from a record that had the merged tier or scope. Other annotations' merge rules are unchanged.
- **A8 (the deduplicator's optional ranking, confirmed in clarify):** for Maven coordinates (`pkg:maven`), optional ranks just below runtime, as the Maven reader ranks it since spec 1982. That covers Maven's `<optional>` and Gradle's compile-only, both used by production code. Every other ecosystem keeps today's rule (pip's optional, a CI or docs file, below test; spec 1613).

Other assumptions:
- Zero new Cargo dependencies.
- New fixtures use synthetic `waybill-fixture-*` names.
- The quality corpus's Gradle bands (edges) and the bench's `gradle-multi-project-medium` numbers may move. Any that moves is re-authored with its measurement in the same change.

## Out of Scope

- running Gradle (`--gradle-resolve`);
- transitive edges for static-tier components;
- version-catalog resolution changes;
- Maven's transitive managed scope (#2099) and its host local-repository read (#2100).
