# Feature Specification: A Maven dependency graph follows Maven's resolution rules, and a Maven document does not depend on the scanning host (#2099, #2100, #1776, #1235, #2028, #1777)

**Feature Branch**: `1985-maven-resolution-rules`
**Created**: 2026-12-21
**Status**: Draft
**Input**: User description: the transitive walk follows a dependency's test, provided and optional dependencies and ignores a managed scope (#2099); an edge goes to another version of a reactor module or of a merged project's dependency (#1235, #2028); a path scan reads the host's local repository (#2100), and without it an absent parent leaves its managed dependencies versionless (#1776); root-only drops a reactor's modules (#1777); a JAR in the tree's repository is listed twice.

## Measured starting point (main `2bf8432`, 2026-12-21, `--offline`, an empty `HOME` unless noted)

Each case was run on current `main` before this spec was written, on synthetic `waybill-fixture-*` trees (`measurements/maven2-probe.sh`; output in `measurements/specify-time.md`). Re-derive at plan time.

| Issue | Case | Today | Maven |
|---|---|---|---|
| found | `lib`'s POM, in a local repository inside the tree, declares `compiled`, `tested` (`test`), `provided` (`provided`) and `optional` (`<optional>true</optional>`) | all four, runtime, each with an edge from `lib` | `compiled` only |
| found | the real `junit:junit:4.13.2` POM and JAR from Maven Central in the tree's repository (`realjar-probe.sh`) | `hamcrest-library@1.3`, test scope in junit's POM, runtime with an edge from junit | `hamcrest-core` only |
| #2099 | the app manages `transitive` with `<scope>test</scope>`; `lib` depends on it at compile | `transitive@1.0.0` runtime: no scope, no `waybill:lifecycle-scope` | test |
| #2099 | the app manages `transitive` at `2.0.0`; `lib` depends on `1.0.0`; both versions' JARs in the tree's repository | `lib` → `transitive@2.0.0`, and the same with the management removed (plan time): the edge is the walk's artifactId-only key picking one of two `transitive` components, not management | `lib` → `transitive@2.0.0` when managed, `@1.0.0` when not |
| #1235 | `examples/demo`, not a reactor module, declares `core@5.1.0`; the reactor's module is `core@7.0.0` | `demo` → `core@7.0.0`; `core@5.1.0` reached by nothing | `demo` → `core@5.1.0` |
| #2028 | a Gradle and a Maven template, both `helloworld:HelloWorld:1.0`, declare `junit` `4.12` and `4.13.1` | one merged project; `junit@4.12` has its edge, `junit@4.13.1` has none | each declaration has its edge |
| #2100 | the `<parent>` is only in the host's repository, managing `managed` at `5.5.5`, `test` | empty `HOME`: versionless, design tier, C151 "managed versions beyond … are unknown". `$HOME/.m2` or `$M2_REPO` holding the parent: `@5.5.5`, `test`, graph `complete`. Nothing in the document says the host decided | — |
| #2100 | the same parent in the tree's repository (managing `1.1.1`) and the host's (`5.5.5`) | `@1.1.1` with or without the host's copy: the tree's own wins | — |
| #1776 | a module scanned alone, its parent at `../pom.xml` | versionless, design tier, C151 naming the parent | — (a scan never reads outside its root) |
| #1777 | `--project-discovery=root-only` on a reactor with one module | the module and its dependency are dropped; C104 `partial`, `project-discovery-scope: 1 project(s) dropped from maven` | `docs/reference/project-discovery.md`: "Modules under the root directory retained" |
| found | a JAR beside its POM in the tree's repository (synthetic with and without `pom.properties`, and the real junit JAR) | `pkg:maven/junit/junit@4.13.2`, citing only `app/pom.xml`, and `pkg:generic/junit-4.13.2.jar`, orphan reason `unowned-archive`, reached by nothing | one component |

Controls and context:
- **#1776, already done:** `@unknown` is versionless since spec 1984, with spec 1982's C151 naming the missing parent. Its suggestion to follow a `<relativePath>` outside the scanned path is declined: a scan never reads outside its root.
- **Direct dependencies with one artifactId in two groups** (`org.waybill.fixture.a:util`, `org.waybill.fixture.b:util`) each keep their edge. The walk keys a dependency's edges by artifactId alone (`bfs_transitive_poms`), and that does misdirect a transitive edge (plan time, the #2099 managed-version row): `lib`, declaring `transitive:1.0.0`, gets an edge to `@2.0.0`.
- **A test dependency's compile dependency** takes test scope (plan time: the walk tree with `lib` declared `test`; `compiled` is `excluded`, `waybill:lifecycle-scope` `test`). Scope already propagates through the graph; only a managed scope does not apply.
- **Without JARs** beside the POMs in the tree's repository, the walk emits no transitive dependency.
- **The corpus:** maven-guice's committed golden has 3 Maven components nothing reaches. `guice@5.1.0` and `guice-testlib@5.1.0` come from `examples/guice-demo`, which is not a reactor module (the root's `<modules>` are `bom`, `core` and `extensions`) and sets `guice.version` to `5.1.0`. `guice-servlet@7.0.1-SNAPSHOT` comes from `extensions/struts2`, whose parent is `7.0.1-SNAPSHOT` against the reactor's `7.0.0`. Maven components appear in 3 public-corpus goldens (maven-guice 46, pants-example-jvm 27, pants-clojure-polyglot 22), in the quality corpus's `maven-guice`, and in the bench's `maven-multi-module-medium`.
- **`include_dev`** is `true` for every reader since milestone 052, so the walk's own test-scope filter never runs.

**Online parent resolution (#1776; `measurements/parent-probe.sh`).** waybill fetches no POM over the network today; when not `--offline` it already calls deps.dev v3 `:dependencies` and v3alpha `versionbatch`.
- **deps.dev v3 `:requirements`** for `org.springframework.boot:spring-boot-starter-parent:3.2.2`: HTTP 200, 432,395 bytes. The effective `dependencyManagement` comes already flattened through the parent chain and imported BOMs: 1,496 entries (1,456 `origin: management`, 40 `import`), each with `resolvedName` and `resolvedVersion`; `spring-boot-starter-web` is `3.2.2`. One call per parent: 0.137, 0.142 and 0.240 s.
- **A parent deps.dev does not know** (`org.waybill.fixture:waybill-fixture-corp-parent:3.0.0`): HTTP 404, `requirements not found`, in 0.091, 0.096 and 0.099 s.
- **Maven Central** serves only the raw POMs (starter-parent 12,834 bytes, its parent 110,774 bytes); the chain and every imported BOM would be fetched and merged by waybill.

## Clarifications

### Session 2026-12-21 (specify)

The input's questions have informed defaults, recorded under Assumptions (A1 to A8) for `/speckit-clarify` to confirm or change. A1 (the host's repository) and A2 (online parents) decide the scope of User Stories 3 and 4, so clarify should take them first.

### Session 2026-12-21 (clarify)

- Q: Does a path scan read the host's local repository (#2100)? → A: Only with an opt-in flag. By default a path scan reads only the tree; a document from a scan that used the host's repository records which host files decided a version or scope (A1 confirmed).
- Q: Is a parent or BOM absent from the tree resolved online (#1776)? → A: Yes. When not `--offline`, through deps.dev `:requirements`, after the tree and the opted-in host repository; the document records that deps.dev supplied the version, and an unknown parent or a failed call leaves the dependencies versionless with their C151 (A2 confirmed).
- Q: How does a document record a version or scope that came from outside the tree? → A: Per component: a property on each component whose managed version or scope came from outside the tree, naming the source: `host-repository` with the POM's path relative to the repository root, or `deps.dev` with the parent's coordinate. In all three formats; never an absolute host path.
- Q: Are a dependency's `test`, `provided`, `system` and optional dependencies kept, tagged, or not followed? → A: Not followed at all, as Maven does; the project's own dependencies keep their scopes (A3 confirmed).
- Q: Under `--project-discovery=root-only`, which Maven modules are retained (#1777)? → A: Every module the root `pom.xml`'s `<modules>` reaches, modules of modules included, with their dependencies; the documentation is unchanged (A5 confirmed).

### Session 2026-12-21 (plan)

- **The managed version does not reach a transitive dependency either (measured, falsifying the specify-time row).** With the app's `<dependencyManagement>` removed, `lib` still has its edge to `transitive@2.0.0`: the walk keys a dependency's edges by artifactId alone, and with both versions' JARs in the tree's repository the key picks `@2.0.0`. So the walk applies neither the managed version nor the managed scope, and A8's artifactId-only keys misdirect an edge. FR-003 now requires both, and A8 is in scope.
- **Scope already propagates** from a `test` direct dependency to its compile dependency (measured); this spec adds only the managed scope.
- **Every JAR the Maven reader identifies is listed twice, not only one in a repository inside the tree (read and confirmed).** The Maven cataloger claims no file, so the binary tier lists each JAR as an archive too. The committed golden `os_readers_on_trait/maven-unowned.cdx.json` has `pkg:maven/invalid.example.waybill/waybill-fixture-free@1.0.0` and `pkg:generic/waybill-fixture-free.jar`, both citing `opt/waybill-fixture-app/waybill-fixture-free.jar`. Spec 1683 (research R2a) assumed Maven JARs were claimed. User Story 6, FR-011 and SC-008 now cover every JAR the reader identifies.
- **An imported BOM absent from the tree leaves no record** (`build_effective_pom`: only a debug log; `missing_parent` is set for a parent only). Online, FR-008 resolves it as a parent; offline, it stays unrecorded, out of scope here.

### Session 2026-12-21 (analyze)

- **A failed lookup is recorded in the document (C1, Principle XII constraint 3):** C151 says why a managed version is unknown, including a failed deps.dev call (FR-013), not only a log line.
- **C151's text changes (H1):** spec 1982's "neither in the scan root nor in the local repository" would name a repository the scan no longer reads by default; FR-013 gives one text per case, and spec 1982's test changes with it.
- **`system` scope is tested (M1); lookups stop after the first failure (M2); the opt-outs are named (M3):** `--offline` and `--no-deps-dev` stop the lookup, the graph and licence switches do not.

### Session 2026-12-21 (implement)

- **A package URL nothing emitted falls back to a name (R3, T005):** a Maven `depends` entry whose package URL nothing in the reader's output emitted becomes `group:artifact`, so it resolves as it did before (for example an image scan's declaration skipped for having no JAR). Where the declared version is emitted the edge is exact. The 33 committed trees are unchanged (census).
- **A walked dependency whose group is a placeholder has no edge (T005):** named by its artifactId alone it reached any component of that name; a coordinate with a placeholder is never looked up (spec 1981).
- **The managed version and scope reach a transitive dependency only from the project's own management (R2):** the walk takes the seeding project's effective POM; the cache-seeded walk over a repository inside the tree has none.
- **C345 says which values it decided (T014):** the value gained `decided` (`version`, `scope`), since one source can decide one and not the other; the CycloneDX evidence entry is written only when `decided` holds `version`.
- **The Maven reader's whole output was discarded by an undeclared fact (T019):** a cataloger's fact must be listed in `catalog/facts.rs`; the first run of `maven-root-module-dirs` emptied the Maven output. Declared, and the facts audit lists it.
- **Claiming JARs makes Maven a claims producer (T022):**
  - When a producer Maven reads is lost or deselected, Maven runs degraded, and `binary`, `go_binary` and `licence_files` now record that in C255, as Maven already recorded its own input. 13 committed trees change for this, all failure or deselection cases.
  - `maven` moves ahead of `go_binary` in the catalogue order, since no claimer may follow a reader of claims.
- **A repository walk's component cited the scan root's absolute path (T022, on main too):** a coordinate only the walk over a repository inside the tree emitted had the scan root itself as its source path, which reached the document as the root's absolute path minus its leading slash. It now cites its JAR there. Found when US1 left the test-scoped `library` to that walk alone.

### Session 2026-12-21 (close-out)

- **Q: maven-guice's Maven dependencies are now claimed `complete`, falsely for externals whose POM was never read (guava). How does this spec handle it? → A: ship, with a follow-up (#2115).** With no Maven component left unreached, milestone 866's rule claims the ecosystem's dependencies complete: 46 Maven components move from `unknown` to `complete` in CycloneDX `compositions[]`, and SPDX 3 drops 33 `NoAssertionElement` leaves. Main already makes this claim for every orphan-free Maven tree (`collide`) and for pinned pip requirements; #2115 is its fix. SC-009 is not met in this respect: the corpus diff read chosen fields and missed it (`measurements/corpus-local.md`).
- **maven-guice's I7 declaration (#1235) is removed:** its three unreferenced coordinates are reached, so the cell holds, and the corpus harness reports a declaration that holds as stale. The local corpus run showed it (`corpus_maven_guice` failed on the branch only) and was not read.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A dependency's dependencies follow Maven's scope rules (Priority: P1)

A team scans an image or a tree that holds a local Maven repository. The document lists, under each dependency, only what Maven would put on the consumer's classpath, with the scope the project manages.

**Why this priority**: A dependency's test, provided or optional dependency listed as runtime is a component that is not there. It is matched against advisories and counted in licence and inventory reports. One real JAR (junit 4.13.2) is enough to show it.

**Independent Test**: Scan the walk tree, the junit tree and the managed-scope tree; compare the components and edges under each dependency with Maven's rules.

**Acceptance Scenarios**:

1. **Given** a dependency whose POM declares a compile, a `test`, a `provided` and an `optional` dependency, **When** the tree is scanned, **Then** only the compile dependency appears under it.
2. **Given** junit 4.13.2's real POM and JAR in the tree's repository, **When** the tree is scanned, **Then** `hamcrest-core` appears under junit and `hamcrest-library` does not.
3. **Given** a project that manages a transitive dependency's scope as `test`, **When** the tree is scanned, **Then** that transitive dependency has test scope.
4. **Given** a project that manages a transitive dependency's version, **When** the tree is scanned, **Then** the dependency's edge goes to the managed version; without the management, to the version the dependency's POM declares, even when another version's JAR is in the repository.

---

### User Story 2 - An edge goes to the version that was declared (Priority: P1)

A project declares a dependency at a version. Its edge goes to that version's component, not to another version of the same artifact that a reactor module or a merged project happens to have.

**Why this priority**: An edge to the wrong version leaves the declared one unreachable, which the completeness signals then report. It is in a committed corpus golden today (maven-guice, 3 components).

**Independent Test**: Scan the demo-outside-the-reactor tree and the two-templates tree; each declared coordinate has an edge from its declarer.

**Acceptance Scenarios**:

1. **Given** a project outside the reactor that declares `core@5.1.0` while the reactor builds `core@7.0.0`, **When** the tree is scanned, **Then** the project's edge goes to `core@5.1.0`.
2. **Given** a reactor module that declares another module at the module's own version, **When** the tree is scanned, **Then** the edge goes to the module (unchanged).
3. **Given** a Gradle and a Maven project with one coordinate that declare `junit` at `4.12` and `4.13.1`, **When** the tree is scanned, **Then** both `junit` components have an edge from the merged project.

---

### User Story 3 - A path scan's document does not depend on the host (Priority: P2)

A team scans one commit on a laptop with a populated `~/.m2` and in CI with none. Both documents are the same, or the one that used the host's repository says which versions and scopes it decided (A1).

**Why this priority**: A document that changes with the scanning host's cache is not reproducible, and today does not say why. It also reads files outside the scan root.

**Independent Test**: Scan the parent-in-host tree with an empty `HOME` and with `HOME/.m2` holding the parent, with and without the opt-in (A1).

**Acceptance Scenarios**:

1. **Given** a tree whose parent POM is only in the host's repository, **When** it is scanned without the opt-in, **Then** the document is byte-identical to a scan with an empty `HOME`.
2. **Given** the same tree, **When** it is scanned with the opt-in, **Then** the parent's managed version and scope apply, and the component records `host-repository` and the POM's path relative to the repository root.
3. **Given** a parent in the tree's own repository, **When** the tree is scanned, **Then** the tree's copy decides, as today.

---

### User Story 4 - An absent parent is resolved online (Priority: P2)

A team scans a Spring Boot project in CI with no local repository and without `--offline`. Its starters get the versions the parent manages, as they would on a developer's machine (A2).

**Why this priority**: With User Story 3, a path scan without a populated repository is the common case. A Spring Boot project with no versions on its starters is nearly empty (#1776 measured 2 components against 119, on v0.18.0).

**Independent Test**: Scan a project whose parent is a public parent POM, online and offline; and one whose parent deps.dev does not know.

**Acceptance Scenarios**:

1. **Given** a project whose parent is not in the tree, **When** it is scanned without `--offline`, **Then** each dependency the parent manages has the managed version, and records `deps.dev` and the parent's coordinate as its source.
2. **Given** the same project, **When** it is scanned with `--offline`, **Then** the output is as today: versionless, with the C151 naming the parent.
3. **Given** a parent deps.dev does not know, **When** it is scanned online, **Then** its managed dependencies stay versionless with their C151, and the scan does not fail.

---

### User Story 5 - root-only keeps a reactor's modules (Priority: P3)

A team scans a Maven reactor with `--project-discovery=root-only`. Every module the root `pom.xml`'s `<modules>` reaches, modules of modules included, stays in the document with its dependencies, as the documentation says (A5).

**Why this priority**: The behaviour contradicts the reference documentation; the drop is recorded, so nothing is silent.

**Independent Test**: Scan a reactor with one module under `root-only`.

**Acceptance Scenarios**:

1. **Given** a reactor whose root `pom.xml` lists module `app`, **When** it is scanned with `root-only`, **Then** `app` and its dependencies are in the document, and no `project-discovery-scope` drop is recorded for it.
2. **Given** module `app` that lists its own module `app/core`, **When** the reactor is scanned with `root-only`, **Then** `app/core` and its dependencies are retained too.
3. **Given** a `pom.xml` under the root that no `<modules>` reaches, **When** it is scanned with `root-only`, **Then** it is dropped and recorded, as today.

---

### User Story 6 - A JAR in the tree's repository is one component (Priority: P3)

A team scans an image with a populated `/root/.m2`, or an application directory of JARs. Each JAR the Maven reader identifies is one component, which cites the JAR (A6).

**Why this priority**: The duplicate is an unreachable component per JAR, which inflates counts and lowers completeness.

**Independent Test**: Scan the junit tree and the synthetic repository trees.

**Acceptance Scenarios**:

1. **Given** junit's JAR beside its POM in the tree's repository, **When** the tree is scanned, **Then** `pkg:maven/junit/junit@4.13.2` cites the JAR, and no `pkg:generic/junit-4.13.2.jar` component exists.
2. **Given** a JAR outside any repository that the reader identifies from its `pom.properties` (`opt/waybill-fixture-app/waybill-fixture-free.jar`), **When** the tree is scanned, **Then** it is one `pkg:maven` component and no `pkg:generic` file component.
3. **Given** a JAR in the repository that no Maven component identifies, **When** the tree is scanned, **Then** it is listed as a file, as today.

---

### Edge Cases

- **A dependency's `runtime` dependency** propagates, as Maven's scope table says; `compile` and `runtime` are followed, `test`, `provided` and `system` are not, nor an `<optional>` one.
- **The project's own `test` and `provided` dependencies** are still listed, with their scopes; only a dependency's are not followed.
- **A test dependency's compile dependency** is test scope (measured; unchanged).
- **A managed scope that widens** (a transitive `test` dependency managed as `compile`) is not reached: the walk does not follow `test`, so there is nothing to widen.
- **`${project.version}`** resolves to the declaring module's own version, so `struts2`'s `guice-servlet` is `7.0.1-SNAPSHOT`, not the reactor's `7.0.0` module.
- **A host repository read with the opt-in** and a tree copy of the same parent: the tree's copy decides, as today.
- **deps.dev unreachable** online: versionless, and the C151 says the lookup failed (FR-013). After the first failure no further parent is asked for the rest of the scan; each later one's C151 says the same (Principle XI).
- **A version that is a `${…}` property defined further up the chain** than deps.dev's answer covers (its `properties` hold only the POM's own, measured) stays versionless with its C151.
- **An imported BOM** (`<scope>import</scope>`) absent from the tree is resolved as a parent is.
- **A JAR in the repository whose POM is absent** is a file component, as today.

## Requirements *(mandatory)*

### Functional Requirements

**The walk (User Story 1)**
- **FR-001**: The transitive walk MUST NOT follow a dependency's `test`, `provided` or `system` dependencies, nor one marked `<optional>true</optional>` (A3).
- **FR-002**: A transitive dependency whose scope the project manages MUST take the managed scope (#2099).
- **FR-003**: A version the project manages MUST apply to a transitive dependency, and a dependency's edge MUST go to the version its POM declares or the project manages, never to another version that shares the artifactId (A8).

**Edges (User Story 2)**
- **FR-004**: A declaration's edge MUST go to the component of the declared coordinate. It goes to a reactor module only when the declared version is the module's version (A4).
- **FR-005**: When two projects with one coordinate merge, each one's declarations MUST keep their edges (#2028).

**The host's repository (User Story 3)**
- **FR-006**: A path scan MUST NOT read the host's local repository (`$HOME/.m2/repository`, `$M2_REPO`, `$MAVEN_HOME/repository`) unless the user opts in (A1).
- **FR-007**: A component whose managed version or scope a host repository file decided MUST carry a property naming the source `host-repository` and the POM's path relative to the repository root, in all three formats. No absolute host path appears in the document.

**Online parents (User Story 4)**
- **FR-008**: When neither `--offline` nor `--no-deps-dev` is given, a parent or imported BOM absent from the tree (and from the host's repository, if read) MUST be resolved through deps.dev. A component whose managed version or scope deps.dev supplied MUST carry the same property, naming `deps.dev` and the parent's or BOM's coordinate (A2). `--no-deps-dev-graph` and `--no-deps-dev-license` do not affect the lookup.
- **FR-009**: A parent deps.dev does not know, or a failed call, MUST leave the dependencies versionless with their C151, and MUST NOT fail the scan. After the first failed call, no further parent is asked in that scan.
- **FR-013**: A versionless dependency's C151 MUST say why its managed version is unknown: that the parent is not in the scan root (and not in the host's repository, when it was read), and whether deps.dev was not asked, does not know the parent, or failed. This is how a failed lookup is noted in the document (Principle XII, constraint 3). It replaces spec 1982's single text, which names a local repository the scan no longer reads by default.

**root-only (User Story 5)**
- **FR-010**: Under `--project-discovery=root-only`, every module the root `pom.xml`'s `<modules>` reaches, modules of modules included, MUST be retained with its dependencies (A5).

**The JAR (User Story 6)**
- **FR-011**: A JAR the Maven reader identifies, from its embedded `pom.properties` or as a Maven component's artifact in a local repository inside the tree, MUST be cited by that component and MUST NOT also be a file component (A6).

**Predictions**
- **FR-012**: Every committed document, corpus golden, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's.

### Key Entities

- **A dependency's dependency**: an entry in a dependency's POM; followed when its scope is `compile` or `runtime` and it is not optional.
- **A managed entry**: the project's `dependencyManagement` (with its parents' and imported BOMs') version and scope for a coordinate; applies to direct and transitive dependencies.
- **A parent source**: where a parent or BOM POM came from: the tree, the host's repository (opt-in), or deps.dev (online). When it is not the tree, each component whose managed version or scope it decided carries it: `host-repository` with the POM's path relative to the repository root, or `deps.dev` with the parent's coordinate.
- **A reactor module**: a project the root `pom.xml`'s `<modules>` reaches, with its own version.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the walk tree, the dependencies under `lib` go from 4 to 1 (`compiled`); in the junit tree, `hamcrest-library` is gone and `hamcrest-core` stays.
- **SC-002**: In the managed-scope tree, `transitive` has test scope. In the managed-version tree, `lib` → `transitive@2.0.0`; with the management removed, `lib` → `transitive@1.0.0` (today `@2.0.0` both times).
- **SC-003**: In the demo tree, `core@5.1.0` has an edge from `demo`; in maven-guice, the 3 Maven components nothing reaches today each have an edge from their declarer.
- **SC-004**: In the two-templates tree, `junit@4.12` and `junit@4.13.1` each have an edge.
- **SC-005**: Without the opt-in, the parent-in-host tree's document is byte-identical with an empty `HOME` and with `HOME/.m2` holding the parent. With the opt-in, the managed version and scope apply, and the component names `host-repository` and the POM's path relative to the repository root; the document holds no absolute host path.
- **SC-006**: Online, a project whose parent is a public parent POM gets the managed versions, recorded as from deps.dev; offline and with an unknown parent, the output equals today's.
- **SC-007**: Under `root-only`, the reactor's module and its dependency are present, and no `project-discovery-scope` drop is recorded for them.
- **SC-008**: In the junit tree, one component for junit, citing the JAR, and no `unowned-archive` file component for it. In `os_readers_on_trait`'s `maven-unowned` tree, no `pkg:generic/waybill-fixture-free.jar` component.
- **SC-009**: Every committed document, corpus golden, quality-corpus band and bench number that changes was predicted before the change, and the masked diff shows no unpredicted change.

## Assumptions

Defaults for the input's questions, for clarify to confirm or change:

- **A1 (the host's repository, #2100; confirmed in clarify):** a path scan reads only the tree. The host's repository is opt-in (a flag), and a document that used it records which host files decided a version or scope. A scan never reads outside its root by default.
- **A2 (online parents, #1776; confirmed in clarify):** in scope. When not `--offline`, a parent or imported BOM absent from the tree, and from the host's repository if opted in, is resolved through deps.dev `:requirements`, which returns its effective `dependencyManagement` in one call (measured). This sends the parent's coordinate to deps.dev, as online scans already send dependencies'. Precedence: the tree, then the opted-in host repository, then deps.dev.
- **A3 (non-transitive scopes; confirmed in clarify):** a dependency's `test`, `provided`, `system` and optional dependencies are not followed at all, as Maven does; they are not kept tagged. The project's own dependencies keep their scopes.
- **A4 (#1235):** an edge goes to a reactor module only when the declared version is the module's version, as Maven's reactor resolves. `${project.version}` is the declaring module's own version.
- **A5 (#1777; confirmed in clarify):** under `root-only`, every module the root `pom.xml`'s `<modules>` reaches (modules of modules included) is retained, as the documentation says and as npm and Go workspaces' members are. The documentation is not changed.
- **A6 (the JAR; widened at plan time):** the Maven reader claims every JAR it identifies, and a component identified from a local repository inside the tree cites its JAR (`waybill:source-files`), so no archive is a separate file component.
- **A7 (#2028):** a merged project's declarations name their dependencies by coordinate and version, as spec 1983 did for Gradle projects.
- **A8 (the walk's artifactId-only edge keys; resolved at plan time):** in scope. Plan-time measurement found a misdirected edge (`lib` → `transitive@2.0.0` while `lib` declares `1.0.0`), so FR-003 requires a dependency's edge to name its declared or managed version.

## Out of Scope

- reading outside the scan root (#1776's `<relativePath>` suggestion);
- fetching POMs from Maven Central or configured repositories (A2 uses deps.dev);
- #1862 (`waybill:co-owned-by` from the claim), #2071 (Maven licences), and the Gradle issues (#2102, #2104, #2105);
