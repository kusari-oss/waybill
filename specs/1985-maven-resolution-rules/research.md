# Research: Maven resolution rules (spec 1985)

Code locations are at main `2bf8432`. Each was read, and the deciding lines spot-checked, at plan time; measurements are in `measurements/`.

## R1. The walk's non-transitive scopes (FR-001, A3)

- **Today:** `bfs_transitive_poms` (`maven.rs` ~2977) follows a dependency's child unless `!include_dev && scope == test`, both for the edge list and the queue. `include_dev` is `true` for every reader (milestone 052, `scan_cmd.rs` ~3774), so nothing is filtered: `test`, `provided` and `optional` children are walked and emitted as runtime (measured, `twalk`; the real junit 4.13.2 POM gives `hamcrest-library@1.3`).
- **Decision:** a child is followed, as an edge and in the queue, only when its effective scope (its own `<scope>`, else the dependency POM's own managed scope, `effective_scope`) is absent, `compile` or `runtime`, and `PomDependency.optional` is false. The same rule applies to a JAR's embedded-POM edges (`coord_index`, ~3969-3980). The `include_dev` parameter no longer gates the walk.
- **Rationale:** Maven's scope table: a dependency's `test`, `provided` and `system` dependencies are not transitive, nor an optional one. The project's own dependencies are not children of anything, so they keep their scopes; a `test` seed's compile children already take test scope by propagation (measured, `twalkt`).
- **Alternatives:** keep them tagged (rejected in clarify Q4).

## R2. Managed version and scope on a transitive dependency (FR-002, FR-003)

- **Today:** the walk resolves each node from its own POM only ("NOT the scanned root's properties", the walk's doc comment). The project's `<dependencyManagement>` reaches neither the version nor the scope of a transitive dependency. The plan-time control (`t2099vn`) showed the edge to `@2.0.0` comes from R3's name key, not from management.
- **Decision:** the per-project walk (seeded at ~3814 for each `pom.xml`) receives that project's effective management (`EffectivePom.dependency_management` and `managed_scopes`). When the walk queues a child `(g, a)` the project manages, it uses the managed version, and the child's entry carries the managed scope (`LifecycleScope` as a direct dependency's `<scope>` does). Management of intermediate dependencies does not apply to the consumer. The cache-seeded walk (~3906, no project) has no management.
- **Rationale:** Maven: "dependency management takes precedence over dependency mediation for transitive dependencies", for version and scope.
- **Edge case:** a coordinate reached from two projects with different management is one entry (the walk's `seen` set is per walk); each project's walk is separate, so each emits its own. Merging is the deduplicator's (scope merge `merge_scope_for`).

## R3. Edges by package URL (FR-003, FR-004, FR-005; #1235, #2028, A8)

- **Today:** Maven `depends` strings carry no version: a main module names `group:artifact` (`maven.rs` 4731-4735), declared and transitive entries name the artifactId (3043-3059, 3840-3848, 3969-3980). `scan_fs/mod.rs` resolves them through a flat index keyed `(ecosystem, name)` and `(ecosystem, group:artifact)` (913-917), last write wins (`flat_insert`, 894-897); Maven is not in the `name version` set (940-948). Main modules are appended after declared entries, and Gradle entries after Maven's, so `core@7.0.0` (the module) wins #1235 and Gradle's `junit@4.12` wins #2028.
- **Decision:** every Maven `depends` entry is a package URL, as spec 1983 made Gradle's (`gradle/mod.rs` 357-366). The exact-purl match (`resolve_exact_purl_dep`, `scan_fs/mod.rs` 256-261) runs first for every dependency.
  - A main module names the purls of the entries its own `pom.xml` declared, at the versions `pom_dep_to_entry` resolved, versionless ones included (spec 1984's `pkg:maven/g/a`). Recorded per pom path in the pom loop, read by the main-module pass.
  - A declared or transitive entry names its children's purls at the declared or managed version (R2).
  - A JAR entry names the purls `coord_index` resolves.
- **Consequence:** #1235's rule falls out. An edge reaches a reactor module only when the purl, version included, is the module's (A4); `${project.version}` is already the declaring module's own version. #2028's merged project keeps both edges, because edges are emitted per entry before deduplication.
- **A purl nothing emitted** (a walked child with no JAR, so not emitted) falls through to the name indexes, which hold no `pkg:` keys, and is recorded as `waybill:unresolved-declared-dep` on its requirer, as an unmatched name is today. Predicted to change documents wherever a name key used to land on another version; measured by the census.
- **Alternatives:** add Maven to the `name version` key set (rejected: needs versioned name strings anyway, and the purl match is exact and already first).

## R4. The host's repository, opt-in (FR-006, FR-007, clarify Q1 and Q3)

- **Today:** `MavenRepoCache::discover` (`maven.rs` 363-424) always adds host roots: `$M2_REPO`, `$MAVEN_HOME/repository`, `$HOME/.m2/repository`. `read_pom` tries rootfs roots first (493-518, measured: the tree's parent wins); `read_artifact_hash` iterates `all_roots()`, host first (531-560, 472-477).
- **Decision:**
  - Host roots are added only with the new flag `--maven-host-repository` (env `WAYBILL_MAVEN_HOST_REPOSITORY`), for path and image scans alike. The CLI exports the env var, as `WAYBILL_PROJECT_DISCOVERY` and `WAYBILL_NO_GO_PROXY_FETCH` are exported (`scan_cmd.rs` ~3720, ~3765).
  - `read_artifact_hash` tries rootfs roots first, as `read_pom` does.
  - When a host POM decides a managed version or scope (R6), the component records it: `host-repository` and the POM's path relative to the repository root (`<group path>/<artifact>/<version>/<artifact>-<version>.pom`). No absolute host path.
- **Tests that set `M2_REPO` or `HOME/.m2`** (`scan_split_basic.rs`, `gemfile_main_module.rs`, `goroot_skip.rs`, `split_manifest_schema.rs`) point it at an empty temp directory for isolation; unaffected. The spec 1982 tests scan with an empty `HOME`.
- **Harnesses:** the quality corpus (`xtask/src/quality/measure.rs` 71-73) and the public-corpus tests (`identity_corpus.rs`) isolate `HOME`. **The bench does not** (`xtask/src/bench/run.rs` 135-160: `--offline`, the runner's `HOME`), so its Maven row is predicted against a run without a host repository.

## R5. Online parents through deps.dev (FR-008, FR-009, clarify Q2)

- **Today:** waybill fetches no POM. The deps.dev clients are async `reqwest` and run in post-scan pre-join passes (`enrich/deps_dev_client.rs`, `cli/pre_join_passes.rs`); no reader gets a client. The Maven reader is sync and ignores `CatalogContext.offline` (`catalog/mod.rs` 68-69).
- **Measured** (`parent-probe.sh`): `GET https://api.deps.dev/v3/systems/maven/packages/{g}%3A{a}/versions/{v}:requirements` returns the effective `dependencyManagement`, flattened through the parent chain and imports. spring-boot-starter-parent 3.2.2: 1,496 entries, 0.137/0.142/0.240 s. 4.0.10: 1,851 entries, `spring-boot-starter-webmvc` `4.0.10`, 0.26 s. An unknown parent: 404 `requirements not found`, 0.09 s. Its `properties` holds only the POM's own (5 for starter-parent), not inherited ones.
- **Decision:**
  - At the two absence points in `build_effective_pom`, the parent (1489-1497) and an imported BOM (1549-1556), after the tree and the opted-in host repository: when the lookup is enabled, ask deps.dev for the absent POM's `:requirements`.
    - Each `dependencyManagement` entry with a non-empty `resolvedName` and `resolvedVersion` and a scope other than `import` becomes a managed version, plus its `resolvedScope` when non-empty, with source `deps.dev`.
    - The answer's `properties` merge as the parent's.
    - The chain stops there, since the answer is already flattened.
    - A 404 leaves `missing_parent` set, as today. A transport error or other status does too, and turns the lookup off for the rest of the scan (a breaker, as the Go proxy fetch's bounds); one scan-level warning counts what was left unresolved.
    - Each case reaches the document through C151's text (FR-013, contract): not asked, unknown, or failed. That is the transparency annotation Principle XII constraint 3 requires; a log line alone is not.
  - **Enabled** when neither `--offline` nor `--no-deps-dev` is given: `ctx.offline`, plus a bridge env var the CLI sets for `--no-deps-dev`.
  - **The call:** sync `reqwest::blocking` on a dedicated OS thread, as the Go proxy fetch (`golang/graph_resolver.rs` ~899-923) and Hackage (`nix/haskell_packages/hackage.rs` 75-103) do, because the scan runs on a runtime worker thread. 5 s total timeout, `DepsDevClient`'s. One request per distinct parent per scan, memoized; no disk cache (answers are 0.4-0.5 MB, and the graph pass keeps none either).
  - **Test seam:** env `WAYBILL_DEPS_DEV_URL`, the base URL, set on the spawned command, as `WAYBILL_HACKAGE_URL` is. Integration tests use wiremock 0.6.
- **Limit:** a child's `${…}` reference to a property the parent inherited is not resolved by the answer. Recorded in `docs/ecosystems.md`.
- **Alternatives:** fetch raw POMs from Maven Central (rejected: waybill would walk the chain and each import, many requests, and no repository configuration); the async client in a pre-join pass (rejected: the effective POM is built in the reader, and a later pass cannot rebuild what versions decided).

## R6. Recording where a version or scope came from (FR-007, FR-008; Principle V audit)

- **Audit:**
  - CycloneDX 1.6 `evidence.identity[]` (field `version`, `methods[].technique`/`value`) says how a version was established. Waybill already emits `evidence.identity`, and `generate/cpe_source.rs` adds an entry per CPE source. So it is the native carrier for a version's source in CycloneDX.
  - Nothing native in CycloneDX says where a scope came from. SPDX 2.3 and 3.0.1 have neither, as C333's audit found (research R10 of spec 1962).
- **Decision:**
  - New property **C345 `waybill:management-source`**, per component, in all three formats: a JSON object `{"source":"deps.dev","from":"<group>:<artifact>:<version>"}` or `{"source":"host-repository","from":"<repository-relative POM path>"}`. Present only when a managed version or scope of the component came from outside the tree.
  - In CycloneDX, when the managed version came from outside, the component also gets an `evidence.identity[]` entry: `field` `version`, method `manifest-analysis`, confidence `1.0`, value naming the source. This makes it a **KEEP-PARITY-BRIDGE**, as C333 is.
  - `docs/reference/sbom-format-mapping.md` gains the C345 row; the parity extractors gain it (a mapping row without extractors fails the lib-target gate).
- **Plumbing:** `EffectivePom` gains `management_sources: HashMap<(g, a), ManagementSource>` beside `dependency_management` and `managed_scopes`, merged with the same precedence. `pom_dep_to_entry` and the walk copy it to the entry's `extra_annotations` when they use a managed value.

## R7. root-only keeps Maven modules (FR-010, clarify Q5)

- **Today:** the filter (`generate/project_discovery/filter.rs` 59-352) keeps roots at the scan root, what their edges reach, and components whose directory tag is in scope. Only Haskell feeds declared member directories (`filter.rs` 91-105, through `PARSE_SUMMARY_DOC`, `pre_join_passes.rs` 965-976). A Maven module is neither root-level nor reached (`<parent>` makes no edge), so it is dropped. `PomXmlDocument.modules` is parsed (`maven.rs` 1045-1052) and never read.
- **Decision:** the Maven reader computes the module directories the scan-root `pom.xml`'s `<modules>` reaches, following each module's own `<modules>` through `MavenInheritanceContext.by_path` (~4460-4495). They are scan-root-relative, `/`-separated, kept only where a `pom.xml` was found. It publishes them as a document fact, as `maven::SCAN_TARGET_COORD` is published (76-95, 155-157). `PROJECT_DISCOVERY` passes the union of Haskell's and Maven's directories to the unchanged filter. `strict` ignores both (`follows_workspace_members`).
- **Tests to extend:** `project_discovery_scope.rs` (a Maven reactor, and a nested reactor `chain4`-shaped); filter unit tests unchanged.

## R8. The Maven reader claims its JARs (FR-011, A6)

- **Today:** `MavenCataloger` reads claims (`reads_claims`, for `co_owned_by`) and declares none. So the binary tier's archive loop (`binary/mod.rs` 466-483) lists every JAR as `pkg:generic/…jar?file-sha256=`, and `orphan_reason.rs` marks it `unowned-archive`. The walker skips `.m2` (`project_roots.rs` 38-41), so repository JARs reach Maven only through `has_rootfs_jar` and `read_artifact_hash`; their paths are never returned.
- **Decision:**
  - `MavenCataloger::claims()` is `ClaimKind::Other`. Its output claims the path and inode of each JAR it identifies: JARs from `jar_meta`, and repository JARs of the coordinates it emits.
  - A new `MavenRepoCache::rootfs_jar_path(g, a, v)` returns the latter's path. The component cites it in `extra_source_paths`, made relative to the scan root.
  - Catalog order (`catalog/builtin.rs` ~100-111): `maven` moves above `go_binary`, so every claimer precedes every *other* claims reader (`catalog/inputs.rs` 177-188 skips the cataloger itself). The pinned test (~176-186) is updated: `maven` joins `ClaimKind::Other`, and the readers' order becomes `["maven", "go_binary"]`.
- **Risk, measured before the change (task):** a claimed path is neither listed nor opened by binary discovery (`binary/discover.rs` skips claimed paths). The task measures what the binary tier emits from inside JARs today, on the executable-JAR fixtures (`scan_maven_executable_jar.rs`) and the junit tree. Anything it finds there that the Maven reader does not must survive; if something would be lost, the claim narrows to listing only, through an exclusion predicate like Helm's (spec 1683 R2a).
- **Goldens:** `os_readers_on_trait/maven-unowned` loses its `pkg:generic/waybill-fixture-free.jar`. `maven-owned` is OS-claimed already; predicted unchanged.

## R9. Predictions

- **Public corpus** (28 goldens; Maven components in maven-guice 46, pants-example-jvm 27, pants-clojure-polyglot 22):
  - maven-guice changes for R3: `guice-demo` → `guice@5.1.0` and `guice-testlib@5.1.0`, `struts2` → `guice-servlet@7.0.1-SNAPSHOT`, 3 fewer unreached components, edge count unchanged.
  - The pants targets' Maven components come from the Pants reader, not this one; predicted unchanged, and checked.
  - No golden holds a `pkg:generic` JAR (census), so R8 changes none.
  - The corpus scans with an isolated `HOME`, so R4 changes none.
- **Quality corpus** `maven-guice`: edge and component counts unchanged (3 edges redirected); checked with the local harness.
- **Bench** `maven-multi-module-medium`: predicted with a local run of main's binary and the head's, without a host repository, against the committed row.
- **Committed baselines:** no committed fixture holds an in-tree repository. Repositories are written in code in `scan_maven.rs` and `cdx_regression.rs`. Reactors are in 24 committed POMs. `os_readers_on_trait` changes for R8. The full suite is the census, per story.
- **Real trees:**
  - spring-guides/gs-rest-service `complete/` (`331517b`): 3 Maven components offline and online today; online, the starters resolve to `4.0.10`, then deps.dev's graph enrichment adds their dependencies.
  - maven-guice's 3 unreached components.
  - The junit tree.

## R10. Out of scope, found here

- An imported BOM absent from the tree, offline, leaves no record (R5's second absence point logs only). Follow-up.
- `read_artifact_hash` with the opt-in on hashes the host's JAR when the tree has none; acceptable under the opt-in, recorded by C345 only for management, not for hashes. Follow-up if wanted.
- The walk keys host-cache-resolved POMs as non-emitting (`PomSource::Host`), unchanged.
