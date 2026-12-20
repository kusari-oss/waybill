# Research: Maven effective POM (spec 1982)

Measured 2026-12-20 on main `743cc95` (`ce6aa7f` changes no reader), `--offline`, a fresh `HOME`. Fixtures are in `measurements/fixtures/`; `measurements/scan.sh DIR` prints what each one yields.

## Decisions

### R1. An in-tree parent is found by its effective coordinates

- **Decision:** the loop that registers in-tree POMs in the POM store (`maven.rs:3557`) registers each one under `effective_self_coord` (`maven.rs:1199`), not `doc.self_coord`. `effective_self_coord` already takes an omitted group and version from `<parent>`.
- **Rationale:**
  - `parse_pom_xml` sets `self_coord` only when the POM has its own `<groupId>`. An omitted `<version>` is already filled from `<parent>` (`maven.rs:1098`).
  - So the chain breaks at exactly one shape: a parent that omits its `<groupId>`. The spec's cause said "its group or version"; that is corrected here.
  - **Control** (`chain-group-only`): `mid` declares only its `<groupId>`, and inherits its version. It resolves, `waybill-fixture-core@7.6.0-SNAPSHOT`.
- **Tie-break:** today the first POM registered under a coordinate wins (`or_insert_with`). Measured: two in-tree POMs share effective coordinates in powsybl-core (4 test-resource projects under `itools-packager/src/test/resources`) and in the test fixtures (2, in separate fixture trees). None of them is any POM's parent. So no `<relativePath>` tie-break is built; the first-registered rule stands (spec Edge Cases, corrected at plan time).
- **Alternatives:** resolving a parent by `<relativePath>` first, as Maven does. Maven uses that POM only when its coordinates match the `<parent>` reference, so it finds the same POM as a coordinate lookup, except for duplicates, which no measured tree has.

### R2. The effective POM keeps a managed scope beside the managed version

- **Decision:**
  - `EffectivePom` gains `managed_scopes: HashMap<(String, String), String>`, built by the same rules as `dependency_management`: own entries first, then the parent chain (child wins), then imported BOMs. The key is the expanded coordinate (`resolved_dep_coord`). A managed `import` scope is a BOM import, and is never stored.
  - A managed entry with a scope but no version still records its scope. Today a versionless managed entry is skipped (`if let Some(ref v) = entry.version`, `maven.rs:1365`).
  - The effective scope of a declaration is its own `<scope>`, or else its managed scope. It is used where a direct declaration is scoped: `pom_dep_to_entry` (the scope and its `include_dev` filter, `maven.rs:2655`, `:2708`) and the source-tree loop's filter (`:3616`).
- **Rationale:** Maven's model builder merges the managed entry into the project's dependency with `sourceDominant = false`, before default values are injected:
  - `ModelMerger.mergeDependency_Scope`: `if (sourceDominant || target.getScope() == null) { target.setScope(src); }`.
  - `DefaultModelNormalizer.injectDependencyDefaults`: `if (StringUtils.isEmpty(dependency.getScope())) { … dependency.setScope("compile"); }`, with the comment "we cannot set this directly in the MDO due to the interactions with dependency management".
  - The phase-2 order on the model-builder page lists "dependency management import", then "dependency management injection", then "model normalization - inject default values".
  - So a direct declaration without `<scope>` takes the managed scope, including from an imported BOM (A3).
  - Sources (read 2026-12-20): `maven-3.9.x` `DefaultDependencyManagementInjector.java`, `ModelMerger.java`, `DefaultModelNormalizer.java`; https://maven.apache.org/ref/3.9.9/maven-model-builder/.
  - The dependency-mechanism guide does not state this for direct dependencies. It describes management of transitive scope, and of direct versions only.
- **Also from the source:** `// optional flag is not managed`. A managed `<optional>` never applies, so the reader does not apply one either.
- **Not changed:** the scope of transitive dependencies read from the local repository (`bfs_transitive_poms`, `maven.rs:2908`, `:2987`). That is out of scope.

### R3. Several declarations of one coordinate merge their scopes

- **Decision:**
  - In the direct-entry loop (`maven.rs:3702`), when a coordinate is already emitted, its `lifecycle_scope` becomes `merge_lifecycle_scope(existing, new)` (`deduplicator.rs:167`), beside #2094's `cite_source_paths`.
  - If the merged scope is not `Optional`, the merged entry's `waybill:optional-derivation` (C122) is removed. An optional declaration merged with a runtime one is runtime, and C122 says why a component is optional.
- **Rationale:** the deduplicator's rule for any component declared twice (A4), and `merge_lifecycle_scope` is commutative, so the result no longer depends on the order files are read (FR-006). The deduplicator keeps a merged-away component's annotations (`deduplicator.rs:479`) and does not reconcile C122 with the merged scope. The reader's merge does, so the C122 rule holds for Maven.
- **Refined in implementation (guice's `asm`, Mike's decision):** in the Maven reader's merge, optional ranks just below runtime: runtime, then optional, then build, development, test. `<optional>` restricts transitivity, not scope, and `merge_lifecycle_scope` ranks optional below test because pip's optional is a CI or docs file (spec 1613). When an optional declaration wins, its C122 value comes with it. The deduplicator is unchanged.
- **Why only now:** with R2, a declaration without `<scope>` takes its managed scope. Merging without R2 widened guice's `junit` to runtime (#2095). On powsybl-core, R2 keeps 8 scope-less declarations of 4 test libraries at test (M3).

### R4. Only the project's `<dependencies>` are its dependencies

- **Decision** (`parse_pom_xml`, on closing a `<dependency>`, `maven.rs:1035`):
  - **Inside a `<plugin>`** (under `<build><plugins>` or `<build><pluginManagement>`, in the project or a profile): dropped. It is neither a dependency nor managed (A5).
  - **Inside a `<profile>`:** routed to that profile's dependencies or `<dependencyManagement>`. A profile's `<properties>` (`profile/properties/<key>`) and its `<activation><activeByDefault>` are read too.
  - **On closing a `<profile>` with `activeByDefault` `true`:** its dependencies, managed entries and properties are folded into the document's own. A profile's property overrides the project's, as Maven's profile injection does.
  - **On closing any other profile:** its dependencies are kept with the profile's id (`PomDependency.profile: Option<String>`). Its managed entries and properties are dropped.
  - **A dependency with a profile id** is scoped as `<optional>true</optional>` is: runtime becomes `Optional`, while test and build stay. Its C122 value is `maven-profile`, not `maven-optional-element` (R5).
  - **Upstream POMs** (local repository, JAR-embedded): the transitive walk does not follow a dependency with a profile id (`maven.rs:2908`, `:2987`). Maven does not activate a dependency POM's non-default profiles for its consumers.
- **Rationale** (Maven's profiles guide, read 2026-12-20):
  - "This profile will automatically be active for all builds unless another profile in the same POM is activated using one of the previously described methods." The scan evaluates no other activation, so `activeByDefault` means active (A6).
  - "The profiles are not inherited by child POMs. Instead, they are resolved very early by the Maven Model Builder and only the effects of active profiles are inherited." Folding an active-by-default profile into its own POM at parse time gives children exactly those effects, through the existing parent-chain merge.
- **Already true:** a profile's `<properties>` never applied. `parse_pom_xml` reads only `project/properties` (`maven.rs:992`). Profile `<dependencies>` and `<dependencyManagement>` did apply (`profile-mgmt`: `@9.9.9`).

### R5. A profile dependency's C122 value is `maven-profile`

- **Decision:** a new value in C122 `waybill:optional-derivation`, an open enum: `maven-profile`, "declared in a Maven profile that is not active by default". No new field.
- **Rationale:** today an `<optional>true</optional>` dependency is `waybill:lifecycle-scope=optional`, CycloneDX `excluded`, C122 `maven-optional-element` (`optional` fixture). Reusing that value would state that an `<optional>` element was present. The precedent is `cmake-conditional`: a dependency that applies only under a condition is optional, with a value naming the condition's mechanism.
- **Refines clarify's A6** ("exactly as `<optional>true</optional>` is today, no new field"): the same scope and the same field, with a value of its own.

## Measurements

### M1. The fixtures, today

| Fixture | Today (`743cc95`) |
|---|---|
| `chain` | `waybill-fixture-core@unknown`, design, citing the leaf's `pom.xml`, beside `@7.6.0-SNAPSHOT`. The leaf's edge already points at `@7.6.0-SNAPSHOT`, so the copy is a stray component, not a wrong edge. |
| `chain-explicit`, `chain-group-only` | One `waybill-fixture-core@7.6.0-SNAPSHOT` (controls) |
| `scope` | `waybill-fixture-testlib` runtime; `waybill-fixture-shared` `excluded`, test |
| `scope-swapped` | `waybill-fixture-shared` runtime |
| `plugin` | runtime, plugin-dep, managed-plugin-dep and profile-dep all runtime, each with an edge from the app |
| `profile-mgmt` | `waybill-fixture-managed@9.9.9` |
| `optional` | `excluded`, lifecycle `optional`, C122 `maven-optional-element` |

### M2. Inputs: which POMs have each shape

Counted with `xmllint` XPath over every `pom.xml`. Positive controls: the census gives the known counts on `plugin` (2 plugin dependencies, 1 profile dependency), `profile-mgmt` (1 profile-managed entry), `scope` (1 managed scope) and `chain/waybill-fixture-mid` (inherits).

| Tree | POMs | Plugin deps | Profile deps | Profile-managed | Managed scopes | Parents omitting `<groupId>` |
|---|---|---|---|---|---|---|
| guice `b0e1d0fa` (public and quality corpus) | 16 | 0 | 0 | 0 | 3 | 0 |
| powsybl-core `c2a3c5e` | 99 | 0 | 0 | 0 | 10 | 16 |
| bench fixtures `891f6342` | 7 | 0 | 0 | 0 | 0 | 0 |
| `waybill-cli/tests/fixtures` | 15 | 0 | 0 | 0 | 0 | 0 |

- **Other POMs:** the 4 JAR-embedded POMs and the 2 repository `.pom` files in the fixtures have no plugin or profile dependencies.
- **#2088's reach:** no tree the corpus, bench or tests read has the shape. The change is proved by the new fixtures alone.
- **guice's two inheriting parents** (`extensions/`, `bom/`) declare their own `<groupId>`, so R1 changes nothing in guice.

### M3. powsybl-core (`c2a3c5e`), main today and predicted

- **Today:** 185 Maven components; 89 `@unknown`, 35 of them `com.powsybl`; 43 `excluded`, 28 of them `com.powsybl` (19 names).
- **R1:** 82 of the 89 `@unknown` coordinates are managed by some in-tree POM, all 35 `com.powsybl` ones among them. **Predicted:** they resolve, and each `com.powsybl` copy merges with its module. 7 are managed only outside the tree and stay `@unknown` (A2).
- **R2/R3:**
  - Of the 19 `excluded` `com.powsybl` names, 10 have a compile, runtime or scope-less declaration somewhere (no `com.powsybl` coordinate has a managed scope), so they are predicted runtime. The other 9 are declared only at test scope and stay `excluded`.
  - The managed test scopes keep 4 libraries `excluded` that merging alone would have widened: `junit-jupiter`, `assertj-core`, `mockito-core` and `slf4j-simple`, with 8 scope-less declarations between them.
- **To verify at implement time** with the binary, each remaining `@unknown` and `excluded` named.

### M4. guice (`b0e1d0fa`), predicted golden change

- **`com.google.truth:truth`** goes from `excluded`/test to runtime.
  - Its declarations: `core` test; `dagger-adapter` test; `testlib` compile; `assistedinject` and `throwingproviders` with no scope.
  - The root manages it at `test`, so the scope-less two are test, and `testlib`'s compile makes the merge runtime.
  - Today it is test only because `core/pom.xml` is read first.
- **Unchanged:** `junit:junit` (`guice-demo` test, and the root scope-less under a managed test) and `truth-java8-extension` (`core` test only) stay `excluded`.
- **Nothing else** in R1, R4 or R5 applies to guice (M2).
- **Quality corpus:** its band counts packages, files and edges, and none changes, so `maven-guice` is unaffected.
- **Bench:** `maven-multi-module-medium` has none of the shapes (M2), so it is unchanged.

### M5. Test fixtures, predicted

- Across all test fixtures, one coordinate is declared with different scopes: `waybill-fixture-ext` in `maven_declaring_files` (#2094): `app` test, `app2` compile. It becomes runtime. That suite asserts citations only.
- No committed test golden is predicted to change.
