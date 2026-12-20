# Feature Specification: A Maven dependency's version and scope are what the effective POM gives it, and only the project's own `<dependencies>` are its dependencies (#2087, #2095, #2088)

**Feature Branch**: `1982-maven-effective-pom`
**Created**: 2026-12-20
**Status**: Draft
**Input**: User description: the Maven reader builds only part of the effective POM, and it reads `<dependency>` elements Maven would not count (#2087, #2095, #2088). Measured on main `743cc95` with synthetic fixtures in the issues' shapes.

## Measured starting point (main `743cc95`, 2026-12-20, `--offline`)

Each case was run on current `main` before this spec was written. Re-derive at plan time.

| Issue | Input | Today |
|---|---|---|
| #2087, a version managed two parents up | Root `org.waybill.fixture:waybill-fixture-parent:7.6.0-SNAPSHOT` manages `waybill-fixture-core` at `${project.version}`. `waybill-fixture-mid` has the root as parent and inherits its group and version. `waybill-fixture-mid/waybill-fixture-leaf` has `mid` as parent and declares `waybill-fixture-core` with no `<version>`. | `pkg:maven/org.waybill.fixture/waybill-fixture-core@unknown`, citing the leaf's `pom.xml`, with unresolved reason "no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback". It sits beside the module's own `…/waybill-fixture-core@7.6.0-SNAPSHOT`. **Control:** with `mid` declaring its own `<groupId>` and `<version>`, there is one `waybill-fixture-core@7.6.0-SNAPSHOT`, citing its directory and the leaf's `pom.xml`. |
| #2095, a managed scope | The root manages `org.waybill.fixture.ext:waybill-fixture-testlib:4.13.2` with `<scope>test</scope>`, and declares it in `<dependencies>` with no scope. | Runtime: no `waybill:lifecycle-scope`, and CycloneDX scope absent. Maven puts it on the test classpath. |
| #2095, several declarations | Module `waybill-fixture-a` declares `waybill-fixture-shared:2.0.0` at test scope; module `waybill-fixture-b` declares it at compile. | `excluded`, `waybill:lifecycle-scope=test`. **Control:** with the two modules' declarations swapped, it is runtime. The order the files are read decides. |
| #2088, dependencies that are not the project's | One `pom.xml` declares:<br>- `waybill-fixture-runtime:1.0.0` in `<dependencies>`;<br>- `waybill-fixture-plugin-dep:3.0.0` in `<build><plugins><plugin><dependencies>`;<br>- `waybill-fixture-managed-plugin-dep:2.1.0` in `<build><pluginManagement><plugins><plugin><dependencies>`;<br>- `waybill-fixture-profile-dep:4.0.0` in `<profiles><profile><dependencies>`. | All four are runtime components, each with an edge from `waybill-fixture-app`. The plugins themselves are not emitted. |
| #2088, a profile's managed version | A dependency is declared without a version, and is managed only inside `<profiles><profile><dependencyManagement>`, at `9.9.9`. | `@9.9.9`: the profile's managed version, applied although no profile is active. |

Causes, by code:
- **#2087:** an in-tree POM is registered in the POM store only when it declares its own `<groupId>` (`maven.rs:3557`; an omitted `<version>` is filled from `<parent>`). The store is where `build_effective_pom` looks up a parent by coordinate. A module that inherits its group cannot be found as a parent, so its children's chain stops there (corrected at plan time, research R1).
- **#2095:**
  - `EffectivePom.dependency_management` (`maven.rs:1247`) maps a coordinate to a version only, and keeps no scope.
  - `pom_dep_to_entry` scopes from the declaration alone (`maven.rs:2708`).
  - The direct-entry loop keeps the first entry per purl (`maven.rs:3702`). Since #2094 it cites the other declarations' files, but not their scopes.
- **#2088:** `parse_pom_xml` (`maven.rs:1040`) routes a closing `<dependency>` to `dependency_management` when its grandparent element is `dependencyManagement`, and to `dependencies` otherwise. Nothing checks for `plugin` or `profile`, so a profile's `<dependencyManagement>` is applied unconditionally too.

The two scope gaps hide each other. Merging the scopes of several declarations as the deduplicator does (`merge_lifecycle_scope`, `deduplicator.rs:167`) was tried while fixing #2086, and it widened guice's `junit` to runtime. guice's root declares junit without a scope, under a managed test scope (corpus pin `b0e1d0fa`, #2095). The merge is only safe once a managed scope is applied.

Real trees named in the issues (older mains; re-measure at plan time):
- **#2087** (`be28cfd`): powsybl-core has 89 `@unknown` Maven components. 35 are `com.powsybl`, and 34 of those are also present at `7.6.0-SNAPSHOT`.
  - One is traced: `powsybl-cgmes-conformity`, managed by the root and declared two levels down.
  - The rest are untraced. Some may be managed by `powsybl-parent`, which is outside the tree.
- **#2095** (`9d81e86`): on powsybl-core, 17 main modules are `excluded`, and 10 with merged scopes. Each of the other 7 is a compile dependency of `distribution-core`.

## Clarifications

### Session 2026-12-20 (specify)

The input's questions have informed defaults, recorded under Assumptions (A1 to A7) for `/speckit-clarify` to confirm or change. A5 (plugin dependencies) and A6 (profile dependencies) decide what the document claims about a build, so clarify should take them first.

### Session 2026-12-20 (clarify)

- Q: A Maven plugin's own `<dependencies>` (under `<build><plugins>` and `<build><pluginManagement>`): emitted, and how? → A: Not emitted, and neither is the plugin. No edge from the project, and not counted as unread: they were read and are not the project's (FR-009, A5).
- Q: Dependencies declared in `<profiles><profile>`: what does the document contain? → A: A profile with `<activeByDefault>true</activeByDefault>` is active, so its `<dependencies>`, `<dependencyManagement>` and `<properties>` apply as the project's own. Any other profile's dependencies are emitted with optional scope, exactly as `<optional>true</optional>` is today, and its `<dependencyManagement>` and `<properties>` do not apply. No new field (FR-007, FR-008, FR-010, A6).
- Q: A versionless dependency on an in-tree module, whose managed version is set by a parent outside the tree: what version? → A: None inferred. It stays `@unknown`, design tier, as today, and is not merged with the module. Its unresolved reason names the first parent that could not be found (FR-003, A2).

### Session 2026-12-20 (plan)

Plan-time corrections (research R1, R2, R5):
- **#2087's cause narrowed.** Only a parent that omits its `<groupId>` breaks the chain: an omitted `<version>` is already filled from `<parent>`. Control: `chain-group-only` resolves.
- **A3 verified** against Maven's model-builder source, since the guide is silent on direct dependencies.
- **A6 refined.** A profile dependency gets its own C122 value, `maven-profile`, in the existing open enum, after the `cmake-conditional` precedent. Reusing `maven-optional-element` would state that an `<optional>` element was present.
- **The `<relativePath>` tie-break is not needed.** No duplicated in-tree coordinate is anyone's parent in the measured trees.

### Session 2026-12-20 (implement)

- Q (found on guice at T016): `core` declares `asm` `<optional>true</optional>` and `extensions/pom.xml` at test. The deduplicator's rule ranks optional below test, so `asm` would be test, though core needs it at run time. How does the Maven reader merge an optional declaration? → A: In the Maven reader's merge only, optional ranks just below runtime: runtime, then optional, then build, development, test. `<optional>` restricts transitivity, not scope. The winning declaration's C122 value comes with it. The deduplicator's rule, used by pip and others, is unchanged (A4, FR-006).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A managed version is found through every in-tree parent (Priority: P1)

A security engineer matches the SBOM's Maven components against advisories. A dependency whose version an ancestor POM manages must come out at that version, however many in-tree parents lie between. It must not come out as a second, versionless copy of a module the document already lists.

**Why this priority**: a `@unknown` copy is a false count and an identity nobody built. It matches no advisory, and it sits beside the real component. On powsybl-core, 34 modules appear twice this way.

**Independent Test**: scan the #2087 fixture. There is one `waybill-fixture-core`, at `7.6.0-SNAPSHOT`, and no `@unknown` component.

**Acceptance Scenarios**:

1. **Given** the #2087 three-level chain, where `mid` inherits its group and version, **When** scanned, **Then** the leaf's dependency is `pkg:maven/org.waybill.fixture/waybill-fixture-core@7.6.0-SNAPSHOT`, merged with the module's own component, citing the module's directory and the leaf's `pom.xml`.
2. **Given** the same chain with a fourth level, **When** scanned, **Then** the version still resolves.
3. **Given** a chain whose root parent is neither in the tree nor in the local repository, **When** scanned, **Then** the dependency stays `@unknown`, and its unresolved reason names that parent's coordinates (A2).
4. **Given** the control tree, where `mid` declares its own coordinates, **When** scanned, **Then** the result is unchanged.

---

### User Story 2 - A dependency's scope is the effective POM's, whatever order the files are read in (Priority: P1)

A reviewer filters the SBOM to what ships at runtime. A test library must not appear there because its scope came from `dependencyManagement`, and a runtime library must not drop out of it because a test-scoped declaration in another module happened to be read first.

**Why this priority**: scope decides what a consumer treats as shipped. Today it can be wrong in both directions, and which way can depend on file order. The two gaps must be fixed together: merging scopes alone widens guice's junit to runtime.

**Independent Test**: scan the #2095 fixture, then the same fixture with the two modules' declarations swapped.

**Acceptance Scenarios**:

1. **Given** a dependency declared without `<scope>`, whose managed entry says `test`, **When** scanned, **Then** it is test scope.
2. **Given** a declaration with its own `<scope>compile</scope>` and a managed `test`, **When** scanned, **Then** the declaration's own scope wins.
3. **Given** a managed scope that comes from a parent two levels up, or from an imported BOM, **When** scanned, **Then** it applies as in scenario 1 (A3).
4. **Given** one coordinate declared at test scope by one module and at compile scope by another, **When** scanned in either order, **Then** it is runtime (A4).
5. **Given** guice at the corpus pin, **When** scanned, **Then** `junit` is test scope (`excluded`), as it is today.

---

### User Story 3 - Only the project's own dependencies are its dependencies (Priority: P2)

A compliance reviewer reads the SBOM as the list of what the product depends on. A Maven plugin's own classpath, and the dependencies of a profile nobody activated, are not that list.

**Why this priority**: today they are counted as unconditional runtime dependencies, with edges from the project. That is a false claim about the product, but its reach on real trees has not yet been measured (plan time).

**Independent Test**: scan the #2088 fixture and the profile-managed fixture.

**Acceptance Scenarios**:

1. **Given** a dependency in `<build><plugins><plugin><dependencies>`, **When** scanned, **Then** it is not a component of the project and has no edge from it (A5).
2. **Given** a dependency in `<build><pluginManagement><plugins><plugin><dependencies>`, **When** scanned, **Then** the same as scenario 1.
3. **Given** a dependency in a profile that is not active by default, **When** scanned, **Then** it is a component with optional scope, citing its `pom.xml` (A6).
4. **Given** a profile with `<activeByDefault>true</activeByDefault>`, **When** scanned, **Then** its dependencies are the project's, scoped as if declared in `<dependencies>` (A6).
5. **Given** a dependency whose version is managed only inside a profile that is not active by default, **When** scanned, **Then** that version is not applied (A6).
6. **Given** `waybill-fixture-runtime` in `<dependencies>`, **When** scanned, **Then** it is unchanged.

---

### Edge Cases

- **Parent chain:** a module that inherits its version from a parent outside the tree (such as `powsybl-parent`). Its own coordinates are still known from its `<parent>` element, so it can be found as a parent itself.
- **Parent chain:** two POMs in the tree with the same effective coordinates (an archetype resource, or a copied example). Measured at plan time (research R1): powsybl-core has 4 such test-resource projects and the test fixtures 2, and none is any POM's parent. The existing first-registered rule stands.
- **Parent chain:** a cycle of parents. The existing guard ends it.
- **Parent chain:** a versionless dependency on an in-tree module, managed by a parent outside the tree. It is not given the module's version: Maven would use the managed one, which need not match. It stays `@unknown` (A2).
- **Scope:** a managed scope `import` is a BOM import, not a dependency's scope. It is never applied to a declaration.
- **Scope:** a managed scope of `provided` or `system` maps as a declared one does today: `provided` to build, `system` to runtime.
- **Scope:** one coordinate declared with `<optional>true</optional>` in one module and plain in another. This merges by the existing rule (spec 1613).
- **Profiles:** a coordinate declared both in a profile and in `<dependencies>`. The `<dependencies>` declaration's scope takes part in the merge, so it is runtime unless its own scope says otherwise.
- **Profiles:** a profile in a parent POM that is active by default. Maven applies only the effects of active profiles to children (profiles guide, research R4). Folding the profile into the parent's own POM gives children those effects through the parent chain.
- **Profiles:** a profile's `<build><plugins>` dependencies are not emitted (FR-009).
- **Plugins:** a coordinate that is both a plugin's dependency and a project dependency. The project's declaration stands, and the plugin's is ignored.

## Requirements *(mandatory)*

### Functional Requirements

**Parent chain (#2087)**

- **FR-001**: An in-tree POM MUST be findable as a parent by its effective coordinates: its own group, artifact and version, with the group and version inherited from its `<parent>` element when omitted (A1).
- **FR-002**: A dependency's managed version MUST be looked up through the whole parent chain, at every level: the parent POMs in the tree, the local repository as today, and the BOMs each level imports. The nearest declaration wins, as it does today for one level.
- **FR-003**: When a managed version is not found because a parent in the chain is neither in the tree nor in the local repository, the dependency's unresolved reason MUST name that parent's coordinates (A2).

**Scope (#2095)**

- **FR-004**: The effective POM MUST keep each managed entry's `<scope>` alongside its version, through the parent chain and imported BOMs, with the nearest declaration winning.
- **FR-005**: A declaration without `<scope>` MUST take its managed scope. A declaration's own `<scope>` MUST win over a managed one.
- **FR-006**: When several declarations in the tree give one component, its scope MUST be the merge of their scopes, by the rule that already merges any component declared twice (A4). The result MUST NOT depend on the order files are read. Each declaration's file stays cited, as since #2094.

**Which dependencies are the project's (#2088)**

- **FR-007**: The project's unconditional dependencies MUST be the `<dependency>` elements of its `<dependencies>`, and of the `<dependencies>` of a profile active by default. A dependency of any other profile is conditional (FR-008).
- **FR-008**: A dependency of a profile that is not active by default MUST be emitted with optional scope, citing its `pom.xml`, with C122 `waybill:optional-derivation` value `maven-profile` (A6).
- **FR-009**: A plugin's `<dependencies>` MUST NOT be emitted as the project's dependencies, nor give an edge from the project. This applies under `<build><plugins>`, `<build><pluginManagement>`, and a profile's `<build>` (A5).
- **FR-010**: A profile's `<dependencyManagement>` and `<properties>` MUST apply only when the profile is active by default (A6).

**Shared**

- **FR-011**: Documents MUST change only as predicted from inputs, verified by a masked diff with controls. This includes the public-corpus goldens, the quality corpus's bands and the bench baseline.
- **FR-012**: A scan MUST write nothing into its tree. This spec MUST add no read outside the scan root (A7).

### Key Entities

- **Effective POM**: a module's POM merged with every ancestor's `<properties>` and `<dependencyManagement>`, and with the BOMs they import. Child wins.
- **Managed entry**: a coordinate's version and scope, as the nearest `<dependencyManagement>` gives them.
- **Declaration**: one `<dependency>` element in one module's `pom.xml`, with its own scope (or none), and the file it is in.
- **Profile**: a named block of `<dependencies>`, `<dependencyManagement>`, `<properties>` and `<build>` that Maven applies only when the profile is active.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: The #2087 fixture yields one `waybill-fixture-core` component, at `7.6.0-SNAPSHOT`, and no `@unknown` component. Today it yields two, one of them `@unknown`.
- **SC-002**: In the #2095 fixture:
  - `waybill-fixture-testlib` is test scope. Today it is runtime.
  - `waybill-fixture-shared` is runtime in both module orders. Today it is test or runtime, by order.
- **SC-003**: In the #2088 fixture:
  - `waybill-fixture-plugin-dep` and `waybill-fixture-managed-plugin-dep` are absent, and `waybill-fixture-profile-dep` is optional scope. Today all three are runtime.
  - In the profile-managed fixture, the dependency is not `@9.9.9`.
- **SC-004**: On the real trees, re-measured before and after:
  - None of powsybl-core's own modules is present both as `@unknown` and at its own version (34 at `be28cfd`), except any whose managed version is outside the tree, each named.
  - Every powsybl-core `@unknown` Maven component that remains is explained by a named cause, such as a parent outside the tree (89 at `be28cfd`).
  - Every powsybl-core main module that is still `excluded` is declared only at test scope.
  - guice's `junit` stays test scope.
- **SC-005**: Every committed document, corpus golden, quality-corpus band and bench baseline number that changes was predicted from inputs before the change. The masked diff shows no unpredicted change.

## Assumptions

Defaults for the input's questions, for clarify to confirm or change:

- **A1 (#2087, finding an in-tree parent):** by its effective coordinates. Maven uses the POM at `<relativePath>` only when that POM's coordinates match the `<parent>` reference, so a coordinate lookup finds the same POM wherever Maven would. Two in-tree POMs with the same coordinates keep the existing first-registered rule; none measured is a parent (Edge Cases).
- **A2 (#2087, a chain that leaves the tree, confirmed in clarify):** the dependency stays `@unknown`, design tier, as today. Its unresolved reason names the first parent that could not be found. Nothing is fetched.
- **A3 (#2095, where a managed scope comes from, verified at plan time):** any managed entry the effective POM holds, including one from an imported BOM. Maven's model builder merges the managed entry into a declaration without a scope before it injects the default `compile` (research R2, from its source; the dependency-mechanism guide does not say this for direct dependencies).
- **A4 (#2095, several declarations, refined in implementation):** merged by `merge_lifecycle_scope`, the deduplicator's rule for any component declared twice, except that optional ranks just below runtime: runtime, then optional, then build, development, test. Maven's `<optional>` restricts transitivity, not scope, so the declaring module needs the dependency at run time; pip's optional (a CI or docs file) ranks lower, and its rule is unchanged. A coordinate any module needs at runtime is runtime.
- **A5 (#2088, a plugin's dependencies, confirmed in clarify):** not emitted, and neither is the plugin. A plugin's dependencies are the build tool's classpath, not the product's. Principle VIII is read as covering the product's dependencies, not the build's tooling (plan, Constitution Check). This follows the Gradle precedent: a plugin classpath is resolved only with `--gradle-resolve-buildscript`, which is off by default. They are not counted as unread declarations either, since they were read and are not the project's.
- **A6 (#2088, profiles, confirmed in clarify):**
  - A profile with `<activeByDefault>true</activeByDefault>` is active: its `<dependencies>`, `<dependencyManagement>` and `<properties>` apply as the project's own. A profile's property overrides a project property of the same name, as Maven's profile injection does.
  - Any other profile's dependencies are emitted with optional scope, as `<optional>true</optional>` is today, with no new field. Measured on `743cc95`, that is `waybill:lifecycle-scope=optional` with CycloneDX scope `excluded`. Their C122 value is `maven-profile`, not `maven-optional-element`, which would claim an `<optional>` element (plan, research R5). Its `<dependencyManagement>` and `<properties>` do not apply.
  - Activation by property, OS, JDK or file is not evaluated (Out of Scope), so such a profile is treated as not active.
- **A7 (reads outside the scan root):** the Maven reader already looks for parent POMs and BOMs in the host's local repository (`$HOME/.m2/repository`, `$M2_REPO`, `$MAVEN_HOME`; `maven.rs:347`). This spec keeps that lookup as it is, and adds no other read outside the scan root.

Other assumptions:
- Zero new Cargo dependencies.
- New fixtures use synthetic `waybill-fixture-*` names.
- The quality corpus's `maven-guice` band and the bench's `maven-multi-module-medium` numbers may move. Any that moves is re-authored with its measurement in the same change.

## Out of Scope

- running Maven, or fetching a parent or BOM that is neither in the tree nor in the local repository;
- profile activation by property, OS, JDK or file;
- `<exclusions>`, version ranges, and `<optional>` (unchanged);
- scope propagation to transitive dependencies read from the local repository;
- licences (#2071), and Gradle's Maven-type components.
