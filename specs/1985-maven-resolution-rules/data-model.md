# Data model: Maven resolution rules (spec 1985)

Internal shapes in `waybill-cli/src/scan_fs/package_db/maven.rs` unless named otherwise. Only C345 and the CycloneDX evidence entry are visible in a document.

## ManagementSource (new, R6)

Where a managed version or scope came from.

| Variant | Meaning | Recorded |
|---|---|---|
| `Tree` | a `pom.xml` in the scanned tree, or a POM in a local repository inside it | nothing (as today) |
| `HostRepository { pom: String }` | a POM in the host's repository, read with `--maven-host-repository`; `pom` is `<group path>/<artifact>/<version>/<artifact>-<version>.pom` | C345 `{"source":"host-repository","from":pom}` |
| `DepsDev { parent: String }` | deps.dev's `:requirements` for an absent parent or BOM; `parent` is `group:artifact:version` | C345 `{"source":"deps.dev","from":parent}` |

## EffectivePom (extended)

- `dependency_management: HashMap<(g, a), String>` (unchanged)
- `managed_scopes: HashMap<(g, a), String>` (unchanged)
- **`management_sources: HashMap<(g, a), ManagementSource>`** (new): one per key present in either map above, merged with the same precedence (`or_insert`: child over parent, parent over its imports).
- `missing_parent: Option<(g, a, v)>` (unchanged): still set when the parent is absent from the tree, the opted-in host repository and deps.dev (or the lookup is off or failed).

## ParentLookup (new, R5)

The online fallback, one per scan.

- `enabled: bool`: `!ctx.offline && !no_deps_dev`.
- `base_url: String`: `WAYBILL_DEPS_DEV_URL` or `https://api.deps.dev/v3`.
- `memo: HashMap<(g, a, v), Option<RequirementsAnswer>>`: `None` for a 404 or a failure.
- `tripped: bool`: set by the first transport failure or non-404 error; no request after it.
- `failures: usize`: parents left unresolved by a failure, logged once at the end of the scan.
- **Outcome per absent parent:** `NotAsked`, `Unknown` (404), `Failed`, or answered. It selects C151's text (contract, FR-013).

`RequirementsAnswer`:
- `managed: Vec<((g, a), version, Option<scope>)>`: from `maven.dependencyManagement[]` entries with `resolvedName`, `resolvedVersion`, and `resolvedScope` other than `import`;
- `properties: Vec<(name, value)>`: `maven.properties[]`.

## Walk inputs (extended, R1, R2)

`bfs_transitive_poms` gains the seeding project's management:
- `project_management: Option<&EffectivePom>`. `None` for the cache-seeded walk.

Following a child (`PomDependency`): only when its effective scope is absent, `compile` or `runtime`, and `optional` is false.

## Depends naming (changed, R3)

Every Maven `PackageDbEntry.depends` string is a package URL:
- **main module:** the purls of the entries its own `pom.xml` declared (`HashMap<PathBuf, Vec<String>>`, filled in the pom loop);
- **declared and transitive entries:** their children's purls at the declared or managed version;
- **JAR entries:** the purls `coord_index` resolves.

## Root modules fact (new, R7)

`maven::ROOT_MODULE_DIRS` / `ROOT_MODULE_DIRS_DOC`: `Vec<String>`, scan-root-relative module directories the root `pom.xml`'s `<modules>` reaches, recursively. A directory is kept only where a `pom.xml` was found. Never rendered. Read by `PROJECT_DISCOVERY` with Haskell's `root_declared_member_dirs`.

## Claims (new, R8)

`MavenCataloger::claims()` → `ClaimKind::Other`. Its `CatalogOutput` carries `PathClaims { paths, inodes }` for:
- every JAR in `jar_meta`;
- every in-tree repository JAR whose coordinate it emits (`MavenRepoCache::rootfs_jar_path`).

That JAR's scan-root-relative path joins the component's `extra_source_paths`.
