# Feature Specification: A component's identity is what its input resolves, and a declaration waybill could not read is recorded, not dropped (#2070, #2079, #2047, #2072, #2069)

**Feature Branch**: `1981-truthful-identities-2`
**Created**: 2026-12-19
**Status**: Draft
**Input**: User description: five readers state a coordinate the input never resolved, or silently miss declarations it holds (#2070, #2079, #2047, #2072, #2069); measured on main `37f369e` with synthetic fixtures in the issues' shapes.

## Measured starting point (main `37f369e`, 2026-12-19, `--offline`)

Each case was run on current `main` before this spec was written. Re-derive at plan time.

| Issue | Input | Today |
|---|---|---|
| #2070 Maven | Module `waybill-fixture-core` inherits its group from its parent (`org.waybill.fixture`). Sibling `waybill-fixture-app` depends on `${project.groupId}:waybill-fixture-core:${project.version}`. | `pkg:maven/${project.groupId}/waybill-fixture-core@1.4.0-SNAPSHOT`, role `main-module`: the module's own component merged with the dependency and kept its placeholder group. The version expanded. |
| #2079 vcpkg | `{"name": "waybill-fixture-zlib", "version>=": "1.3"}`, and an `overrides` pin for `waybill-fixture-png` at `1.6.43` | `pkg:vcpkg/waybill-fixture-zlib@1.3`: the floor is the version. png is correct at `@1.6.43`. |
| #2047 conan | `conanfile.txt` requires `waybill-fixture-ranged/[>=1.2 <2]`. A `conan.lock` (format `0.5`) pins it at `1.3.1` and adds `waybill-fixture-transitive/0.2.0`. | `pkg:conan/waybill-fixture-ranged@[>=1.2 <2]`. No transitive package. The lock is never cited. Graph completeness `complete`. |
| #2072 Gradle | The root `ext` block defines maps `boot = [starterWeb: "g:a:$v", …]` and `testing_deps = [assertJ: "g:a:v"]`. A subproject declares `implementation boot.starterWeb` and two more, plus one literal. | Only the literal is emitted. Graph completeness is `partial` for another reason only (`transitive-edges-unresolvable: maven`). Nothing records the three declarations. |
| #2069 Pants | A `python-default` resolve locks `waybill-fixture-ranged` at `1.2.0` and `waybill-fixture-gitpkg` at `0.4.0` (a `git+…@master` artifact). `requirements.txt` declares both. | Four components for two packages: ranged unversioned and `@1.2.0`; gitpkg as `pkg:pypi/…?vcs_url=…` (versionless) and as `pkg:generic/…@0.4.0`. |

Causes, by code:
- **#2070:** `pom_dep_to_entry` interpolates only a dependency's `<version>`. `resolve_maven_property` already expands `${project.groupId}`, including from `<parent>`, but `<groupId>` and `<artifactId>` never pass through it.
- **#2079:** the vcpkg reader takes `version>=` as the version, and a unit test asserts it.
- **#2047:** the conan reader registers `conanfile.txt` and `conanfile.py` only.
- **#2072:** `gradle/variables.rs` reads literal `ext` assignments only.
- **#2069:** the requirements fallback knows only `uv.lock` and `poetry.lock`, and the Pants lockfile reader types a `git+` artifact as `pkg:generic` (#901). `uv.lock` types a git source `pkg:generic` too (m674), so a `uv.lock` project with a git requirement probably doubles the same way (inference from the code, not measured).

Real trees named in the issues (older mains, re-measure at plan time):
- **#2070:** powsybl-core, 113 of 191 Maven components with the placeholder, and 79 deps.dev lookups sent with it.
- **#2072:** operatorfabric-core, 1 component from 48 declarations.
- **#2069:** 11 corpus repositories with 136 package names emitted twice. pantsbuild/example-django has 12, StackStorm/st2 41, and st2's three git requirements are each doubled.
- **#2047:** waybill-test-fixtures `conan-project-medium`, where the lock adds three packages the recipe does not name.

## Clarifications

### Session 2026-12-19 (specify)

The input's questions have informed defaults, recorded under Assumptions (A1 to A8) for `/speckit-clarify` to confirm or change. A7, the purl type of a locked git requirement, reverses an earlier decision (#901), so clarify should take it first.

### Session 2026-12-19 (clarify)

- Q: A named Python package installed from git: `requirements.txt` gives `pkg:pypi/<name>?vcs_url=…` (spec 1978), while the Pants lock (#901) and `uv.lock` (m674) give `pkg:generic/<name>@<ver>`. Which identity does the merged component carry? → A: `pkg:pypi/<name>@<locked>?vcs_url=…` in all three readers, `uv.lock` included. One rule for a named package from git: advisory matching works on its name, and `vcs_url` says it was not a release (FR-011, A7).
- Q: A Maven dependency whose group or artifact still holds `${…}` after expansion: what does the document contain? → A: No component. It is counted as an unread declaration for maven, and graph completeness drops with a reason naming maven, the same mechanism as an unreadable Gradle notation (FR-002, FR-014, A1).
- Q: Where does the count of unread declarations go? → A: A new C105 graph-completeness reason with counts, `declarations-unread: <n> <ecosystem>[, <n> <ecosystem>]`, beside the existing reasons; no new field. The log lists each unread declaration by file and line (FR-014, A6).
- Q: How is a conan lock entry's recipe revision recorded? → A: As the purl `rrev` qualifier, which purl-spec's conan type defines ("If omitted, the purl refers to the latest recipe revision"), e.g. `pkg:conan/waybill-fixture-ranged@1.3.1?rrev=1111…`. The `%timestamp` suffix is dropped (FR-008, A3).
- Q: Which `conan.lock` formats are read? → A: Conan 2's `0.5` only. A lock in another format (Conan 1's `0.4` `graph_lock`) is not read. The recipe is read alone, and the skipped lock is logged with its path and format and counted as one unread declaration for conan, so it is not silent (FR-004a, A4).

### Session 2026-12-19 (plan)

- Q (found while planning, confirmed on main `37f369e`): the deduplicator merges Maven components on (ecosystem, artifactId, version), with no group. `org.waybill.fixture.alpha:waybill-fixture-common:2.0.0` and `org.waybill.fixture.beta:waybill-fixture-common:2.0.0` in one pom yield one component; beta disappears. Fold in or file separately? → A: Fold in. Components whose package URLs differ in namespace never merge (FR-003a). This is also why #2070's placeholder purl merged with the module.

**Plan-time corrections** (research R4, R6, R8):
- **A2 revised.** A versionless conan range or vcpkg floor is design tier, as other readers record versionless declarations. The existing classifier then makes its ecosystem `transitive-edges-unresolvable`, so graph completeness is `partial` without a new mechanism. A2 said a versionless component would not lower completeness; that did not match how completeness is computed.
- **FR-015 scoped.** composer and dart also put a constraint into the purl's version (`composer.rs`, `dart.rs`). They are outside this spec's five readers, so they are recorded as a follow-up, not fixed here.
- **FR-014 per declaration.** Each unread declaration is also a record in C341 `waybill:unnamed-declarations`, the existing per-declaration field that Gradle already writes for an unresolved variable, with a reason naming what was not read.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A Maven coordinate is never a placeholder (Priority: P1)

A security engineer matches the SBOM's Maven components against advisories. Every package URL must name a real group and artifact. A module inheriting its group from its parent, referenced by a sibling as `${project.groupId}`, is that group.

**Why this priority**: a placeholder purl matches nothing, so advisories are silently missed. It is also sent to deps.dev. In the reported tree, more than half the Maven components carried it.

**Independent Test**: scan the #2070 fixture. No purl contains `${`, the module and the dependency are one component under the parent's group, and no lookup names a placeholder.

**Acceptance Scenarios**:

1. **Given** a dependency `${project.groupId}:waybill-fixture-core:${project.version}` in a module whose group is inherited, **When** scanned, **Then** the dependency is `pkg:maven/org.waybill.fixture/waybill-fixture-core@1.4.0-SNAPSHOT`, merged with the module's own component.
2. **Given** `${project.artifactId}` or a property from `<properties>` in a dependency's group or artifact, **When** scanned, **Then** it expands as the same reference does in `<version>` today.
3. **Given** a group or artifact that still holds `${…}` after expansion, **When** scanned, **Then** no component carries it in a package URL, no lookup is sent for it, and the document records the declaration as not read (A1).
4. **Given** two dependencies `org.waybill.fixture.alpha:waybill-fixture-common:2.0.0` and `org.waybill.fixture.beta:waybill-fixture-common:2.0.0`, **When** scanned, **Then** both are components (FR-003a). Today only alpha is.

---

### User Story 2 - A conan lock gives the versions it pins (Priority: P1)

A compliance reviewer reads a conan project's SBOM. Where a `conan.lock` sits beside the recipe, the packages and versions are the lock's. Where there is no lock, a range is a range, not a version.

**Why this priority**: today a range sits inside the purl, and every lock-only package is missing, while the document says its graph is complete. That is a false identity and a false count together.

**Independent Test**: scan the #2047 fixture with and without its lock.

**Acceptance Scenarios**:

1. **Given** the recipe and the lock, **When** scanned, **Then**:
   - `waybill-fixture-ranged` is `@1.3.1`;
   - `waybill-fixture-transitive@0.2.0` is present;
   - the lock is among each locked package's source files;
   - `waybill-fixture-tool` keeps build scope.
2. **Given** the recipe alone, **When** scanned, **Then** `waybill-fixture-ranged` is versionless, its range is recorded as a requirement range, no purl contains `[` or `]`, and graph completeness is not `complete` (A2).
3. **Given** a lock entry `waybill-fixture-ranged/1.3.1#1111…`, **When** scanned, **Then** its purl is `pkg:conan/waybill-fixture-ranged@1.3.1?rrev=1111…` (A3).

---

### User Story 3 - A vcpkg floor is a requirement, not a version (Priority: P2)

A vcpkg dependency given only as `version>=` is versionless, and keeps the floor as a requirement range. A pin (`overrides`) or an overlay port's own version still gives the version.

**Why this priority**: the same false identity as conan's range, but the floor's value at least looks like a real version, so it is harder to spot.

**Independent Test**: scan the #2079 fixture.

**Acceptance Scenarios**:

1. **Given** `{"name": "waybill-fixture-zlib", "version>=": "1.3"}`, **When** scanned, **Then** `pkg:vcpkg/waybill-fixture-zlib` is versionless, with requirement range `>=1.3`.
2. **Given** the same dependency with an `overrides` entry at `1.6.43`, **When** scanned, **Then** it is `@1.6.43`.
3. **Given** a dependency an overlay port provides (spec 1979), **When** scanned, **Then** it keeps the port's version.

---

### User Story 4 - A Pants requirement and its lock entry are one component (Priority: P2)

In a Pants repository, a requirement in a resolve's `requirements.txt` and the entry in that resolve's lockfile are the same package. The SBOM lists it once, at the locked version, citing both files. A git requirement has one purl type in both readers.

**Why this priority**: doubled components inflate counts and split a package's evidence across two entries. One of the two copies is versionless and design tier, so it looks like a gap.

**Independent Test**: scan the #2069 fixture; count components per package.

**Acceptance Scenarios**:

1. **Given** `waybill-fixture-ranged>=1.0` in the resolve's requirements and `1.2.0` in its lock, **When** scanned, **Then** one component, `pkg:pypi/waybill-fixture-ranged@1.2.0`, cites both files.
2. **Given** `waybill-fixture-gitpkg @ git+https://…@master`, locked at `0.4.0`, **When** scanned, **Then** one component, `pkg:pypi/waybill-fixture-gitpkg@0.4.0?vcs_url=…`, cites both files.
5. **Given** a `uv.lock` project whose `requirements.txt` names the same git package, **When** scanned, **Then** one component, `pkg:pypi/<name>@<locked>?vcs_url=…`, where today `uv.lock` gives `pkg:generic`.
3. **Given** the same git requirement with no lock, **When** scanned, **Then** it is versionless with its ref in `vcs_url`, as today.
4. **Given** two resolves that both list the same name as a direct requirement, **When** scanned, **Then** the requirement never merges into either resolve's entry, both locked components are present, and the skip is logged. The scan cannot tell which resolve a `requirements.txt` belongs to: `python_requirements` BUILD targets are not read (research R7).

---

### User Story 5 - A Gradle declaration through an `ext` map is read, or recorded (Priority: P3)

A Gradle build that keeps coordinates in `ext` maps (`boot.starterWeb`) yields those dependencies. Where a declaration's notation still cannot be read, the document says how many were seen and not read, so a near-empty result is not taken for a near-empty project.

**Why this priority**: today the result is silent. Reading maps fixes the common idiom; recording the rest fixes the silence for idioms the static parser will never read.

**Independent Test**: scan the #2072 fixture, then the same fixture with a declaration through a closure the parser cannot evaluate.

**Acceptance Scenarios**:

1. **Given** `implementation boot.starterWeb`, where the root's `ext` defines `boot = [starterWeb: "org.waybill.fixture:waybill-fixture-web:$fixtureWeb"]` and `gradle.properties` sets `fixtureWeb`, **When** scanned, **Then** `pkg:maven/org.waybill.fixture/waybill-fixture-web@3.2.1` is present.
2. **Given** `testImplementation boot.starterTest, testing_deps.assertJ`, **When** scanned, **Then** both are present, with test scope as today's literal declarations get.
3. **Given** a declaration whose notation is not a string, a known variable or a known map entry, **When** scanned, **Then** the document records it as a declaration not read, and the log names `--gradle-resolve` (A6).

---

### Edge Cases

- **Maven:** a `${project.groupId}` in a module whose parent is outside the scan root. The parent coordinate is still known from `<parent>`, so it expands. Nothing outside the root is read.
- **Maven:** a dependency group from `<properties>` defined only in a parent POM outside the root. Unresolved, so not read (A1), never a placeholder purl.
- **Maven:** the same artifact also declared without a version elsewhere (`@unknown`, design tier). Measure whether it merges once the group expands (plan time). It must not reappear as a placeholder.
- **conan:** a lock whose package is absent from the recipe (transitive). Emitted from the lock alone.
- **conan:** a recipe requirement absent from a present lock. The lock is stale. Keep the recipe's entry, as the recipe says (range rule if ranged), and log that the two disagree.
- **conan:** a Conan 1 lock (`"version": "0.4"`, `graph_lock.nodes`). Not read: the recipe alone gives the components, and the lock is counted as unread (FR-004a).
- **conan:** a lock with no recipe beside it (A5).
- **vcpkg:** `version>=` together with an `overrides` pin for the same name. The pin wins.
- **Pants:** a requirement in `requirements.txt` that its resolve's lock does not list. Unchanged: versionless, design tier. Its reason no longer claims that only `uv.lock` and `poetry.lock` were looked for.
- **Pants:** requirements outside any resolve (A8).
- **Pants:** a name that is a direct requirement of two or more resolves. Not reconciled, and logged (US4 scenario 4).
- **uv:** a git source in `uv.lock` with no requirement naming it (a transitive git dependency). It is `pkg:pypi/<name>@<version>?vcs_url=…` too (FR-011); today `pkg:generic`.
- **Poetry and Pipfile:** their lock readers already type these packages `pkg:pypi`, so the type agrees. Whether they record `vcs_url` is measured at plan time and not changed here.
- **Gradle:** a map defined in a subproject's own `ext` that shadows the root's. The nearest definition wins, as for plain variables.
- **Gradle:** `boot.starterWeb` where `boot` is a map but `starterWeb` is absent. Not read; recorded.

## Requirements *(mandatory)*

### Functional Requirements

**Maven (#2070)**

- **FR-001**: A Maven dependency's group and artifact MUST be expanded by the same rules as its version: `${project.*}` from the declaring module (its group and version inherited from `<parent>` when omitted), and `${name}` from the module's properties.
- **FR-002**: A dependency whose group or artifact still holds `${` after expansion MUST NOT be emitted with a package URL, and MUST NOT be sent to any enrichment lookup. It MUST be recorded in the document as a declaration not read (FR-014).
- **FR-003**: When a module's own component and a dependency on it resolve to the same coordinate, they MUST be one component.
- **FR-003a**: Two components whose package URLs differ in namespace (a Maven group, or any ecosystem's namespace) MUST NOT be merged, in deduplication or in design/source reconciliation.

**conan (#2047)**

- **FR-004**: A `conan.lock` MUST be read when present. Each `requires`, `build_requires` and `python_requires` entry becomes a component at the version the lock names, citing the lock. Entries the recipe also names cite both files.
- **FR-004a**: A `conan.lock` in a format other than `0.5` MUST NOT be read. The recipe is read alone, and the skipped lock is logged with its path and format and counted as one unread declaration for conan (FR-014; A4).
- **FR-005**: Build requirements from the lock MUST keep build scope, as the recipe's `tool_requires` do today.
- **FR-006**: A recipe requirement given as a version range, with no lock entry for it, MUST be versionless, with the range recorded as a requirement range, and no range characters in its package URL.
- **FR-007**: A recipe read without a lock MUST NOT report graph completeness `complete`, since its transitive packages are unknown.
- **FR-008**: The recipe revision of a locked package MUST be its package URL's `rrev` qualifier (A3). The lock's `%timestamp` suffix is not recorded.

**vcpkg (#2079)**

- **FR-009**: A dependency given only by `version>=` MUST be versionless, with the floor recorded as a requirement range (`>=<floor>`). An `overrides` pin or an overlay port's version MUST still give the version.

**Pants (#2069)**

- **FR-010**: A requirement read from a resolve's `python_requirements` source MUST be reconciled with that resolve's lockfile by normalized name. Where the lock pins it, there MUST be one component, at the locked version, citing both files.
- **FR-011**: A named Python package from a git source MUST be `pkg:pypi/<name>@<version>?vcs_url=<git source>` in every reader that sees it: `requirements.txt`, a Pants resolve lockfile and `uv.lock` (A7). The version is the one a lock pins. Without a lock, it stays versionless with its ref in `vcs_url`.
- **FR-011a**: A git requirement in `requirements.txt` MUST be reconciled with the lock entry that pins it, `uv.lock` as well as a Pants resolve lockfile, so it is one component citing both files.
- **FR-012**: The unresolved reason of an unpinned requirement MUST NOT claim that only `uv.lock` and `poetry.lock` were consulted when a resolve lockfile was also consulted.

**Gradle (#2072)**

- **FR-013**: A dependency notation that names an entry of a map literal defined in an `ext` block MUST resolve to that entry's string. This covers the same build file and the root project's build files, with `$name` values from the existing variable layers.

**Shared**

- **FR-014**: A dependency declaration a reader saw but could not turn into a coordinate MUST be recorded in the document: as a record in C341 `waybill:unnamed-declarations` (file, declaration, reason), and in a count. Graph completeness is `partial`, with the reason `declarations-unread: <n> <ecosystem>[, <n> <ecosystem>]` beside any existing reasons (C104, C105; A6). The log lists each one by file and line. This covers a Gradle notation it cannot evaluate, a Maven coordinate with an unexpandable placeholder, and a conan lock in an unread format.
- **FR-015**: In the Maven, conan, vcpkg, Gradle and Python readers this spec changes, a package URL MUST NOT contain a `${…}` placeholder or a version range, and a component's version MUST NOT be a vcpkg `version>=` floor. (composer and dart are a recorded follow-up.)
- **FR-016**: Documents MUST change only as predicted from inputs, verified by a masked diff with controls.

### Key Entities

- **Coordinate**: a package's identity (type, group or namespace, name, version, qualifiers) as the input resolves it. A part the input does not resolve is absent, never a placeholder or a range.
- **Requirement range**: what a manifest allows (a conan range, a vcpkg floor), recorded beside a versionless component.
- **Lock entry**: what a lockfile pins (conan, Pants). Where present, it wins over the manifest's range.
- **Unread declaration**: a dependency declaration seen but not turned into a coordinate, counted per ecosystem in the document's graph-completeness reason.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the five fixtures, no package URL contains `${`, `[` or `]`, and no component's version is a vcpkg floor. Today 3 components fail this: the Maven placeholder (`${project.groupId}`), the conan range (`[>=1.2 <2]`) and the vcpkg floor (`@1.3`).
- **SC-002**: The #2069 fixture yields 2 components for its 2 packages; today 4.
- **SC-003**: The #2047 fixture with its lock yields `waybill-fixture-transitive@0.2.0` and `waybill-fixture-ranged@1.3.1`; today neither.
- **SC-004**: The #2072 fixture yields 4 Maven components; today 1. Each declaration the parser still cannot read appears in the document's count.
- **SC-005**: On the real trees, re-measured before and after:
  - powsybl-core has 0 placeholder purls and 0 placeholder lookups;
  - example-django and st2 have 0 package names emitted both unversioned and versioned within one resolve;
  - operatorfabric-core's read and unread declarations sum to the declarations in its build files.
- **SC-006**: Every committed document and corpus golden that changes was predicted from inputs before the change, and the masked diff shows no unpredicted change.

## Assumptions

Defaults for the input's questions. Clarify confirmed A1, A3, A4, A6 and A7; A2, A5 and A8 stand as written:

- **A1 (#2070, unexpandable coordinate, confirmed in clarify):** not emitted as a component. It is counted as an unread declaration (FR-014), and its version handling (`@unknown`, design tier, when only the version is unresolved) is unchanged. A component with a placeholder group identifies nothing, and a count keeps the declaration visible without a false identity.
- **A2 (ranges without a pin, revised at plan time):** versionless and design tier, with the range in `waybill:requirement-ranges`, as other readers record an unresolved declaration. The existing `transitive-edges-unresolvable` classifier then makes graph completeness `partial` for that ecosystem. A conan recipe read without its lock is design tier throughout (FR-007).
- **A3 (conan recipe revision, confirmed in clarify):** the purl `rrev` qualifier. purl-spec's `types/conan-definition.json` defines it (read 2026-12-19): "If omitted, the purl refers to the latest recipe revision available for the given version." The lock's `%timestamp` suffix is not recorded.
- **A4 (conan lock formats, confirmed in clarify):** Conan 2's `0.5` format only. A lock in another format is not read: the recipe is read alone, and the skipped lock is logged and counted as one unread declaration for conan. Conan 1 support can follow when a real tree needs it. The repo has no `conan.lock` fixture and the public corpus no conan target, so there is no measured split between the two.
- **A5 (a lock without a recipe):** read on its own. The lock is the more complete record.
- **A6 (unread declarations, confirmed in clarify):** a C105 reason with counts, `declarations-unread: 3 gradle, 1 maven`, following the precedent of `orphaned-components-detected: <n> component(s) …`. No new field. Graph completeness is `partial`. The log lists each unread declaration by file and line, and the Gradle log names `--gradle-resolve`.
- **A7 (a named package from git, confirmed in clarify):** `pkg:pypi/<name>@<locked>?vcs_url=…` from `requirements.txt`, the Pants lockfile and `uv.lock`. This reverses #901's and m674's `pkg:generic` for git sources in the two lock readers, as spec 1978 already did for the requirements reader. It matches the Haskell override precedent (`pkg:hackage/…?vcs_url=…`), and keeps advisory matching on the project's name. Changing `uv.lock` widens the corpus changes to its git entries; predict them from inputs.
- **A8 (requirements outside any resolve):** unchanged.

Other assumptions:
- Zero new Cargo dependencies.
- Nothing outside the scan root is read, and nothing is written into it.
- The quality corpus's bands may move. Any band that moves is re-authored with its measurement in the same change.

## Out of Scope

- running Gradle (`--gradle-resolve`) or Maven to resolve;
- Maven version ranges in `<version>`;
- Conan lockfile generation, or reading the Conan cache;
- vcpkg baseline resolution against a registry;
- the licence fields of any of these readers (spec 1979).
