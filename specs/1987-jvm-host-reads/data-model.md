# Data model: JVM host reads

Nothing new is stored. Two readers change what they produce, and one existing record gains two values.

## The Gradle gate

| Name | Where | Values |
|---|---|---|
| `--gradle-host-cache` | `sbom scan` flag, `cli/scan_cmd.rs` | off by default |
| `WAYBILL_GRADLE_HOST_CACHE` | written by `GradleCliFlags::export_env` on every scan, read once into `GradleOptions.host_cache` by `catalog/context.rs` (spec 1690), then `GradleLadderConfig.gradle_host_cache` | `1` / `0` |
| `WAYBILL_TEST_GRADLE_CACHE` | test override | a `files-2.1` directory; only where the cache is, never whether it is read |

`discover_cache(requested)` checks the gate first: off gives `NotRequested`, which C147 records as `operator-opt-out` (omitted).

## The Gradle ladder's result (R2)

`ladder::resolve(project_dir, config)`:

| Case | Tier reported | Components |
|---|---|---|
| `--gradle-resolve` and the subprocess succeeds | `subprocess` | as today |
| otherwise, gate off or nothing cached | `static` | the static tier's graph, as today |
| otherwise, gate on and at least one seed cached | `cache` | the static graph, augmented (below) |

**The augmentation**, with seeds being the static components whose version is exact:

| Component | Change |
|---|---|
| a seed whose POM is cached | `depends` += its cached POM's dependencies, by package URL. Adds a C345 `gradle-cache` record and `waybill:cache-freshness`. Keeps its tier (`design`), scope, version and `waybill:gradle-subproject-tier` `static` |
| a seed whose POM is not cached | unchanged |
| a coordinate the walk reaches that no static component is | new: source tier, `source_type` `transitive`, `source_path` the declaring build file, `waybill:gradle-subproject-tier` `cache`, `waybill:cache-freshness`, and a C345 `gradle-cache` record when its POM is cached. Otherwise spec 1986's `DependenciesUnread::List` mark |
| the Gradle project component (spec 1983) | built whenever the static tier ran, as without the gate |

`waybill:gradle-subproject-tier` is set per component by the ladder, not stamped from the graph's tier in `gradle/mod.rs`.

## The Maven walk's result (R4, R5)

`bfs_transitive_poms` returns `(entries, walked)`:

- **`entries`:** the components it emits. The rule is today's, plus one case.
  - **Today's rule:** tree POM with its JAR; or, in manifest scope, a coordinate with no POM, emitted with no edges.
  - **New:** in manifest scope with `--maven-host-repository`, a coordinate whose POM came from the host. It is emitted with that POM's edges and a `host-repository` record, `decided: ["dependencies"]`.
- **`walked`:** a map from package URL to `{ edges: Vec<String>, from: PomFrom }`, for every coordinate whose POM the walk read. `PomFrom` is `Tree` or `Host { pom: String }`, the repository-relative path.

A declared entry whose package URL is in `walked` takes `edges`. When `from` is `Host`, it also gains the `host-repository` / `dependencies` record.

## The read mark (R6)

Decided after emission, for each entry whose edges came from `walked`:

```text
read  ⇔  its POM was read (walked contains it)  ∧  every target in its edges is an emitted package URL
```

Not read → `DependenciesUnread::List`, as spec 1986 defines it.

## C345 `waybill:management-source` (R3)

A JSON array of `{source, from, decided}`, one per distinct `(source, from)`, sorted by `source` then `from`.

| `source` | `from` | `decided` values |
|---|---|---|
| `deps.dev` | `group:artifact:version` of the absent parent or BOM | `version`, `scope` |
| `gradle-cache` (new) | `<group>/<artifact>/<version>/<sha1>/<file>.pom`, relative to `files-2.1` | `dependencies` |
| `host-repository` | the POM's path, or for `hashes` the JAR's, relative to the host's repository | `version`, `scope`, `hashes`, `dependencies` (new) |

`decided` is ordered `version`, `scope`, `hashes`, `dependencies`. The shared helper moves from `maven.rs` to `scan_fs/package_db/mod.rs`.
