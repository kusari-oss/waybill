# Data model: Maven effective POM (spec 1982)

All types are in `waybill-cli/src/scan_fs/package_db/maven.rs`. No type in `waybill-common` changes.

## `PomDependency` (one `<dependency>` element)

| Field | Change | Meaning |
|---|---|---|
| `group_id`, `artifact_id`, `version`, `scope`, `dep_type`, `optional` | unchanged | as declared |
| `profile: Option<String>` | **new** | `Some(id)` when declared in a profile that is not active by default (R4). Such a dependency is scoped as `<optional>true</optional>` is, with C122 `maven-profile` (R5). An active-by-default profile's dependencies have `None`: they are the project's own. |

## `PomXmlDocument` (one parsed `pom.xml`)

| Field | Change |
|---|---|
| `dependencies` | Plugin dependencies are no longer included. An active-by-default profile's dependencies are appended, and another profile's are appended with `profile` set (R4). |
| `dependency_management` | A profile's managed entries are included only when the profile is active by default. Plugin dependencies are never included. |
| `properties` | An active-by-default profile's `<properties>` are merged in, overriding the project's own (R4). |
| `self_coord`, `parent_coord`, `self_artifact_id`, `self_version` | unchanged. `effective_self_coord` derives the inherited coordinates (R1). |

Parse-time only, not stored: a profile's id, its `activeByDefault` flag, and its dependencies, managed entries and properties, held until `</profile>` decides where they go.

## `EffectivePom` (a POM merged with its parent chain and BOM imports)

| Field | Change | Rule |
|---|---|---|
| `properties` | unchanged | child wins |
| `dependency_management: (group, artifact) → version` | unchanged | child wins; BOM imports flattened |
| `managed_scopes: (group, artifact) → scope` | **new** | Same order and precedence as versions (R2). A managed entry with a scope and no version still records its scope. `import` is never stored. |
| `missing_parent: Option<(group, artifact, version)>` | **new** | The first parent in the chain that is neither in the POM store nor in the local repository, for FR-003's reason. `None` when the chain completes. |

## Derived values

- **A declaration's effective scope:** its own `<scope>` when present, else `managed_scopes[(group, artifact)]` with the coordinate expanded, else none (compile). It is mapped by `lifecycle_scope_from_maven`, then the `<optional>`/profile matrix. A profile dependency is treated like `optional = true`.
- **A component's scope when several declarations give it:** `merge_lifecycle_scope` over the declarations' lifecycle scopes, except that `Optional` beats `Build`, `Development` and `Test` (R3, refined). C122 is kept only when the result is `Optional`, and comes from the declaration that made it so.
- **The POM store's keys:** `effective_self_coord` of each in-tree POM (R1). The first registered wins on a duplicate.
