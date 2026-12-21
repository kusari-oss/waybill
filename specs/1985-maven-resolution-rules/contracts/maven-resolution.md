# Contract: Maven resolution rules (spec 1985)

What a consumer or an operator can observe. Everything else is internal.

## CLI

| Flag | Env | Default | Effect |
|---|---|---|---|
| `--maven-host-repository` | `WAYBILL_MAVEN_HOST_REPOSITORY` | off | Read the host's local Maven repository (`$M2_REPO`, `$MAVEN_HOME/repository`, `$HOME/.m2/repository`) for parents, BOMs and the walk. Off: a scan reads only its tree. |
| `--offline` | `WAYBILL_OFFLINE` | (existing) | Also disables the deps.dev parent lookup. |
| `--no-deps-dev` | (existing) | (existing) | Also disables the deps.dev parent lookup. |

Test seam, not documented as a user setting: `WAYBILL_DEPS_DEV_URL` overrides `https://api.deps.dev/v3` for the parent lookup.

## The deps.dev request

- `GET {base}/systems/maven/packages/{group}%3A{artifact}/versions/{version}:requirements`, once per distinct absent parent or imported BOM per scan.
- 5 s total timeout, no retry. A 404 means "unknown": no managed versions from it, `missing_parent` as today.
- Any other status or error: the same, and the lookup is off for the rest of the scan (later absent parents are not asked). One scan-level warning names the number of parents left unresolved.
- `--no-deps-dev-graph` and `--no-deps-dev-license` do not affect it.
- Sent: the parent's or BOM's coordinate only.

## The graph

- **A dependency's dependencies:** a child is in the graph only when its scope is absent, `compile` or `runtime`, and it is not optional.
- **Managed values:** a version or scope the project manages applies to its transitive dependencies.
- **Edges:** every Maven edge goes to the component of the coordinate declared or managed, version included. A reactor module is reached only at its own version. An edge whose coordinate nothing emitted is recorded on its requirer as `waybill:unresolved-declared-dep`, as an unmatched name is today.

## C151 for a versionless managed dependency (changed, FR-013)

`no <version> in pom.xml; managed versions beyond {g}:{a}:{v} are unknown (the parent POM is not in the scan root{H}; {D})`, where:

- `{H}` is empty, or `, nor in the host's local repository` when `--maven-host-repository` was given;
- `{D}` is `deps.dev was not asked` (`--offline`, `--no-deps-dev`), `deps.dev does not know it` (404), or `the deps.dev lookup failed` (any other status or error, or the lookup was off after an earlier failure).

Spec 1982's text (`the parent POM is neither in the scan root nor in the local repository`) is replaced; `tests/maven_effective_pom.rs` asserts the new one.

## C345 `waybill:management-source` (new)

| Format | Carrier |
|---|---|
| CycloneDX 1.6 | component `properties[]` `waybill:management-source`. When the managed **version** came from outside the tree, also an `evidence.identity[]` entry: `{"field":"version","concludedValue":"<version>","methods":[{"technique":"manifest-analysis","confidence":1.0,"value":"<source> <from>"}]}` (when `decided` holds `version`) |
| SPDX 2.3 | package annotation (`MikebomAnnotationCommentV1`), field `waybill:management-source` |
| SPDX 3.0.1 | component Annotation, same envelope |

- **Value:** a JSON object string, `{"source":"deps.dev","from":"org.springframework.boot:spring-boot-starter-parent:4.0.10","decided":["version"]}` or `{"source":"host-repository","from":"org/waybill/fixture/waybill-fixture-corp-parent/3.0.0/waybill-fixture-corp-parent-3.0.0.pom","decided":["version","scope"]}`. `decided` lists which of the version and the scope that source decided (implement: a consumer needs to know which).
- **Present** only when a managed version or scope of the component came from outside the tree. Absent otherwise.
- **Never** an absolute path.
- **Mapping row:** KEEP-PARITY-BRIDGE (native in CycloneDX for the version; no native carrier for a scope's source, nor in SPDX).

## project discovery

- **`--project-discovery=root-only`:** retains every module the scan-root `pom.xml`'s `<modules>` reaches, modules of modules included, with their dependencies. No `project-discovery-scope` drop is recorded for them.
- **`strict`:** ignores `<modules>`, as today.

## File components

- A JAR the Maven reader identifies is one `pkg:maven` component, which cites the JAR in `waybill:source-files`.
- No `pkg:generic/…jar?file-sha256=` component exists for it.
