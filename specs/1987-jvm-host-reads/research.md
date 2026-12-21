# Research: JVM host reads (#2120, #2121, #2122)

All code references are to main `07be8bf`. Measurements are in `measurements/`.

## R1. The gate: `--gradle-host-cache`

- **Decision (as built):** `--gradle-host-cache` is one of `GradleCliFlags`. `export_env` writes `WAYBILL_GRADLE_HOST_CACHE` (`1`/`0`) on every scan, as it does the other five Gradle variables; `catalog/context.rs::gradle_options_from_env` reads it into `GradleOptions.host_cache`; `gradle/mod.rs` copies it into `GradleLadderConfig.gradle_host_cache`; `ladder::cache_root(config)` passes it to `cache_reader::discover_cache(requested)`, which returns `NotRequested` when it is off, before looking at any location. `WAYBILL_TEST_GRADLE_CACHE` stays a location override for tests and does not open the gate. The tests that set it pass `--gradle-host-cache`.
- **Corrected at implementation:** the plan bridged the flag to a variable the cache reader read, as `--maven-host-repository` does for Maven. The suite's `cataloger_reachability::the_gradle_reader_names_no_flag_set_variable` (spec 1690, FR-014) forbids that: the Gradle reader takes its options from the catalog context, and no Gradle file names a flag-set variable. So, unlike Maven's, the Gradle flag has no environment equivalent: a hand-set `WAYBILL_GRADLE_HOST_CACHE` is overwritten, as a hand-set `WAYBILL_GRADLE_RESOLVE` is (`specs/1690-catalog-document-facts/measurements/gradle-options.md`).
- **C147:** `NotRequested` maps to `operator-opt-out`, which C147 omits, as for the subprocess tier without `--gradle-resolve`. Measured first (`before.md`): on solr and bitwarden the warm cache changed only C147, `cache:missing-tool` to `cache:cache-miss`; `missing-tool` would be false on a host that has a cache. With the flag, `missing-tool` and `cache-miss` remain.
- **Alternatives:** the variable bridge (above, rejected by spec 1690); letting the override open the gate (hides the gate from every existing cache test).

## R2. The ladder under the opt-in: the cache adds to the static tier (A5)

- **Found:**
  - `ladder::resolve` returns the first tier that succeeds: subprocess, then cache, then static. A cache hit therefore replaces the static graph wholesale.
  - `gradle/mod.rs` builds the Gradle project component only when `graph.tier == Static`, with `depends` set to every graph component's package URL. So under the cache tier the project component is never built (the measured disappearance).
  - The cache tier seeds from its own `static_parser::extract_direct_coords`, not the static tier's output. Its graph has no `unnamed` declarations (spec 1978's C341 records), so it also drops those.
- **Decision:** `resolve` returns the subprocess graph when that tier succeeds, as today. Otherwise it always runs the static tier. With the gate set, it then augments the static graph from the cache:
  - **Seeds:** the static graph's components whose version is exact (spec 1984's `version_requirement::exact`).
  - **For each seed whose POM is cached:** the seed takes the cached POM's dependencies as its edges, by package URL at the walked version. It gains a C345 `gradle-cache` record (R3) and `waybill:cache-freshness`. Its tier, scope, version and `waybill:gradle-subproject-tier` (`static`) are unchanged.
  - **Each coordinate the walk reaches that the static graph lacks:** added as a component, as the cache tier builds it today. That is source tier, `waybill:gradle-subproject-tier` `cache` and `waybill:cache-freshness`, plus `waybill:source-type` `transitive` and its own C345 record when its POM is cached (R3). When its POM is not cached, it keeps spec 1986's `DependenciesUnread::List` mark, as today.
  - **The project component** is built whenever the static tier ran, with its direct declarations as `depends`, as without the opt-in.
  - **The C146/C148 tier records:** a project whose graph the cache augmented reports `cache` as its effective tier; otherwise `static`.
- **Consequence:**
  - **Without the gate:** the document is today's empty-`HOME` document, byte for byte (SC-001).
  - **With it:** that document plus components, edges and properties, and C146's tier value. No component or edge is removed.
  - **C104:** the static tier's directs stay design tier, so spec 1986's design-tier cause still names `maven` under `transitive-edges-unresolvable`, and C104 stays `partial`. That is honest. Gradle's conflict resolution, which the cache does not reproduce, can pick other versions than the declared ones.
- **Alternatives:**
  - **Keep the cache's graph and add the project component back:** would still lose the static tier's unnamed declarations and version-catalog handling, and keep two direct-coordinate extractors.
  - **Promote cached directs to source tier:** a modification of the tree's facts, not an addition.

## R3. The record (A2): one C345 helper for both readers

- **Found:** `add_management_records` and `ManagementRecord` are private to `maven.rs`. They rank `decided` as `version`, `scope`, `hashes`.
- **Decision:**
  - **Move:** the helper goes to `scan_fs/package_db/mod.rs` as `pub(crate)`, ranking `version`, `scope`, `hashes`, `dependencies`.
  - **Gradle:** records `{"source":"gradle-cache","from":"<group>/<artifact>/<version>/<sha1>/<artifact>-<version>.pom","decided":["dependencies"]}`, with `from` relative to `files-2.1`.
  - **Maven:** records `{"source":"host-repository","from":"<the POM's repository-relative path>","decided":["dependencies"]}`. This is the same relative path spec 1985 uses for `version`.
  - **No new annotation key.** C345's mapping row gains `gradle-cache` and `dependencies`.
- **A coordinate only the host holds (spec A2, deferred to here):**
  - **Found:** the Maven walk's transitive entries cite the `pom.xml` that led to them in `waybill:source-files`, with `waybill:source-type` `transitive` (measured: `edges-probe.sh` `tree-with-jar`'s `child`). The cache tier's `build_entry` sets no source type.
  - **Decision:** cache-added coordinates follow Maven's convention. `source_type` is `transitive`, `source_path` is the declaring build file, and C345 names the POM the host supplied.
  - **Alternative:** an empty `waybill:source-files`. No other reader emits a component without one, and it would make a host-only Gradle coordinate look different from a tree-only Maven one.

## R4. #2122: a declarer takes its edges from any POM the walk read (A4)

- **Found:**
  - `bfs_transitive_poms` returns only the entries it emits. It emits a coordinate when its POM came from the tree and its JAR is on disk.
  - A declared dependency takes its edges from that list (`bfs_index`, `maven.rs` near line 4337), so a POM read without its JAR gives no edges.
  - **The JAR gate is deliberate:** it keeps parent POMs and BOM aggregators in an image's `.m2` from becoming components (the comment cites 141 false positives on one builder image). Those are reached through `build_effective_pom`, not the walk's queue.
- **Decision:** `bfs_transitive_poms` also returns a walked index, keyed by package URL. For every coordinate whose POM it read, the index holds its edge list and the POM's source (tree, or host with the repository-relative path).
  - Declared entries take their edges from the index whether or not the walk emitted the coordinate.
  - Emission is unchanged, so no parent, BOM or no-JAR POM becomes a component (A4: "the children are emitted as the walk already emits them").
- **Alternatives:**
  - **Drop the JAR gate:** reintroduces the image false positives.
  - **Exempt only `<type>pom</type>`:** rejected in clarify.

## R5. #2121: host POMs under `--maven-host-repository` (A3)

- **Decision:**
  - **The declarer:** a declared dependency whose POM came from the host takes its edges from the walked index (R4) and gains a `host-repository` record with `decided: ["dependencies"]`.
  - **The walked coordinates:** a walked coordinate whose POM came from the host is emitted in manifest scope (`include_declared_deps`: directory scans, or `--include-declared-deps`), with the same record for its own POM.
  - **In artifact scope** (image and archive scans) it is not emitted, as a coordinate with no bytes in the image is not emitted today.
  - **Without the flag:** nothing changes, because no host POM is read.
- **Rationale:** artifact scope lists what is in the image, and a laptop's repository is not in it. That rule is what stops a cache miss, or a tree POM without a JAR, from being emitted there today. Manifest scope already emits cache misses with no edges, so a coordinate the host's POM names is at least as well known.
- **Spec impact:** recorded as an edge case. A3, confirmed in clarify, applies to manifest scope.

## R6. When an edge list counts as read

- **Decision:** spec 1986's mark is decided once, after emission (just before `name_unemitted_depends`, `maven.rs` near line 4889), for every entry whose edges came from the walked index. The entry is read when its POM was read (tree, or host with the flag) **and** every edge's target was emitted. Otherwise it is marked `DependenciesUnread::List`.
  - **Today's rule** marks a declared entry unless the walk emitted it unmarked. A list with a dropped target then claims `complete`.
- **Rationale:** FR-008. One rule for every source of a POM. A dropped target leaves the list incomplete in the document, whatever the reason it was dropped.
- **Risk:** a declared dependency with its POM and JAR in the tree, whose child was dropped in artifact scope, moves from `complete` to `unknown`. That is a spec 1986 false claim this rule removes. The census predicts it; if it moves a committed document beyond the probes, it is reported before being kept.

## R7. What CI's Gradle scans read today

- **Found:**
  - **The quality harness** (`xtask/src/quality/measure.rs`) sets `HOME`, `GOMODCACHE` and `GOPATH` to an empty directory, but not `GRADLE_USER_HOME`.
  - **The bench** scans with the runner's `HOME` (`gradle-multi-project-medium`, `maven-multi-module-medium`).
  - **The public corpus** has no Gradle target, and none of its goldens carries `waybill:cache-freshness`.
  - **Neither workflow uploads documents**, only metrics.
- **Method:**
  - **Quality:** compare CI's last quality metrics for `gradle-apache-solr` and `gradle-bitwarden-android` with a local empty-`HOME` measurement at the same pins. Equal metrics mean CI read no cache.
  - **Bench:** predicted unchanged locally (no cache here). A CI bench delta at the Gradle fixture beyond the local prediction would mean the runner's cache was warm.
- **Real trees warm (SC-004):** this machine has no JDK and no `~/.gradle`, so no cache Gradle wrote can be built. Instead, a synthetic cache (`measurements/synthetic-cache.sh`, a task) writes one POM per exact coordinate that the empty-`HOME` scan of solr or bitwarden declares, each depending on one synthetic `waybill-fixture-*` leaf.
  - **What it shows:** on the base, the cache path fires on the real trees; on the head without the flag, it does not; with it, the cache only adds.
  - **What it does not show:** that a cache Gradle wrote has the same layout. `cache_reader`'s own layout tests and the committed `no_wrapper_warm_cache` fixture cover that.

## R8. The inventory (FR-009)

`measurements/host-reads.md`: every read outside the scan root, by reader and class.

- **New finding:** `cargo.rs::registry_cache_authors` reads `$HOME/.cargo/registry/src`, and a warm registry changes a crates.io dependency's `supplier` (measured). #2130 covers only cargo's git checkouts, so this is to be filed (with Mike's approval) or folded into #2130.
- **Class B:** waybill's own caches of network answers, read offline (stack snapshots, nixpkgs files, the binary identity cache). Listed, out of scope, for Mike to decide whether to track.

## R9. Documentation and the CHANGELOG

- **`docs/reference/sbom-format-mapping.md`:** C345's row gains `gradle-cache` and `dependencies`. The C148/C149 rows note the gate.
- **`docs/ecosystems.md` (Gradle, Maven):** the cache tier needs `--gradle-host-cache`; host POMs give edges under `--maven-host-repository`; no-JAR POMs give edges.
- **CLI help:** `--gradle-host-cache`'s help mirrors `--maven-host-repository`'s.
- **`CLAUDE.md`:** its m235 "Gradle transitive resolution" section still says the US2 cache reader has "stubs". Correct it to name the gate; this is a one-line edit.
- **Other files:** `CHANGELOG.md` (a changed default, under "Changed"), and `docs/development/spec-notes.md`.
