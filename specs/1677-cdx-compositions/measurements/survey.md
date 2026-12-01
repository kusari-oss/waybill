# Code survey (US1-1, T002)

On `281428cd`. Line numbers are as of that commit.

## Where the covered list is built

`waybill-cli/src/scan_fs/mod.rs`:
- **:105:** `ScanResult.complete_ecosystems: Vec<String>`.
- **:466:** declared empty.
- **:776-849:** one `saw_*` flag per ecosystem, set from `db_entries`. Each rule is listed below.
- **:851-877:** the nine pushes.
- **:1889:** returned in `ScanResult`.

| Ecosystem | Line | Set when an entry… | Can a main module set it? |
|---|---|---|---|
| deb | :778 | has `source_path` containing `dpkg/status` | No (never a main module) |
| apk | :781 | has `source_path` containing `apk/db/installed` | No |
| pypi | :790 | is pypi at tier `deployed` or `source` | **Yes**: a pyproject main module is `source` (#1766) |
| npm | :803 | is npm at tier `deployed` or `source` | **Yes**: a `package.json` main module is `source` |
| golang | :817 | is golang at tier `analyzed` or `source` | **Yes** |
| cargo | :826 | is cargo at tier `source` | **Yes** |
| gem | :832 | is gem at tier `source` | **Yes** |
| maven | :842 | is maven at tier `source` | **Yes**: a `pom.xml` main module |
| rpm | :848 | is any rpm entry | No |

Every other PURL type is never pushed: hackage, composer, pub, cocoapods, hex, nuget, swift, conan, generic, nix, github, and the rest.

## Where each aggregate is set

`waybill-cli/src/generate/cyclonedx/compositions.rs`:
- **:249-323** `build_compositions`: one `{aggregate: complete, assemblies: <whole ecosystem>}` per pushed ecosystem (:297). `dependencies: refs` is added only when `dependency_claims` says so (:303); otherwise the refs go to one `{aggregate: unknown, dependencies}` record (:318). **`assemblies` reads no signal but membership of the list.**
- **:86** `dependency_claims`: iterates `complete_ecosystems` only. An ecosystem's refs are `complete` iff every component is in the BFS reachable set and `degraded_ecosystems` does not name it (:124).
- **:137** `degraded_ecosystems`: the reason codes below that carry an ecosystem.
- **:43** `has_complete_record`: `!complete_ecosystems.is_empty()` or the root claim (:49).
- **:326-360**: the target record (`target_aggregate`, from trace integrity) and the root claim record. Neither reads ecosystems.

## Every reader of `complete_ecosystems`

`grep -rn complete_ecosystems waybill-cli/src`: 49 lines in 18 files, whole output read.

| Site | Role |
|---|---|
| `cli/scan_cmd.rs:3953`, `:6284` | destructured from `ScanResult`; passed into `ScanArtifacts` |
| `generate/mod.rs:65` | `ScanArtifacts.complete_ecosystems` |
| `generate/cyclonedx/mod.rs:250` → `builder.rs:885`, `:1121` | into `build_compositions` |
| `generate/spdx/v3_document.rs:701` | into `dependency_claims` (SPDX 3 dependency-claims, m1069) |
| `generate/spdx/annotations.rs:1271`, `:1279` | SPDX 2.3 E1 annotation: condition and payload |
| `generate/spdx/v3_annotations.rs:1212`, `:1220` | SPDX 3 E1 annotation: condition and payload |
| `generate/openvex/mod.rs:640`, `spdx/mod.rs:400`, `spdx/document.rs:1177`, `spdx/packages.rs:891`, `spdx/relationships.rs:664` | `&[]` in test or auxiliary `ScanArtifacts` constructions |
| `generate/spdx/mod.rs:651` | a test setting `["cargo","npm"]` |
| `parity/extractors/{mod.rs:860, common.rs:62, cdx.rs:1259}` | comments: E1 is presence-only |
| `scan_fs/package_db/pip/requirements_txt.rs:488`, `:1063` | comments on why tiers are set as they are |
| `compositions.rs` (13), `scan_fs/mod.rs` (12) | the definitions above |

## Reason codes

`waybill-cli/src/generate/graph_completeness/reason_codes.rs:26`, classified for research R3. "Names" means the ecosystem or ecosystems the code carries.

| Variant | Names an ecosystem? | Class | Why |
|---|---|---|---|
| `WorkspacePeerDetectionDegraded` | no | edges-only | root links to peers; inventory unaffected |
| `RootSelectionAmbiguous` | no | edges-only | about which root, not which packages |
| `RootSelectionFailed` | no | edges-only | same |
| `EdgeResolutionDegraded` | no | edges-only | declared edges dropped; their targets are components |
| `GoTransitiveCoverageDegraded` | golang (in `degraded_ecosystems`) | edges-only | `go.sum`/BuildInfo still enumerates modules; edges missing |
| `GoWorkspaceModeAnomaly` | no | edges-only | false edges |
| `OrphanedComponentsDetected` | no | edges-only | the components exist; they are unreached |
| `MultiEcosystemPartialRoot` | yes (list) | edges-only | per-ecosystem root missing; members present |
| `TransitiveEdgesUnresolvable` | yes (list) | **mixed** | the design-tier cause is inventory-affecting (an unresolved declaration's dependencies are absent); the analyzed-tier cause is edges-only where the artifact is whole (D5) |
| `ManifestUnread` | yes | **inventory** | an unread manifest's declarations are absent |
| `ProjectDiscoveryScope` | yes (list) | **inventory** | dropped projects are absent |
| `BootLibraryEdgesIncomplete` | hackage (in `degraded_ecosystems`) | edges-only | the boot libraries are components; their edges are not |
| `ClosureDeclarationsUnconsulted` | no | **inventory, every ecosystem** (decided at T006) | an unconsulted declaration may hide a member of any ecosystem; milestone 1278 withholds the root claim for the same reason. Also withholds every per-ecosystem `dependencies` claim (decided at T006) |
| `ClosureContentsUnread` | no | **inventory, every ecosystem** (decided at T006) | same (milestone 1378) |

`degraded_ecosystems` today collects `TransitiveEdgesUnresolvable`, `GoTransitiveCoverageDegraded`, `ManifestUnread`, `ProjectDiscoveryScope` and `BootLibraryEdgesIncomplete`. It is unchanged; it keeps feeding `dependencies`.

`MultiEcosystemPartialRoot` names ecosystems and is not in `degraded_ecosystems`. It is classified edges-only here as well, so it changes neither half, as today.

## `TransitiveEdgesUnresolvable`'s two causes

`waybill-cli/src/generate/graph_completeness/mod.rs:670`. Pass 1 marks a `(ecosystem, versionless PURL)` safe if any component with it is `source`, `deployed` or `build`. Pass 2 names the ecosystem of every `design` **or** `analyzed` component without a safe twin (:691-702). The variant keeps only the union (:708), so a reader of the reason code cannot tell the causes apart. Hence T007.

## Disagreement cases (research R1), confirmed

- **D1** confirmed: pypi is pushed through a main module (:790), and the `TransitiveEdgesUnresolvable` design cause names pypi.
- **D2** confirmed in code: nothing stops a pushed ecosystem being named by `ManifestUnread` or `ProjectDiscoveryScope`. `assemblies` reads neither.
- **D3** confirmed: only nine PURL types can be covered.
- **D4** confirmed: both E1 annotations emit the list verbatim (`annotations.rs:1279`, `v3_annotations.rs:1220`).
- **D5** confirmed: golang is pushed on an analyzed entry (:817), and pass 2 names golang for the same analyzed entry when no source twin exists.

**Added:** a main module also pushes npm, golang, cargo, gem and maven, not only pypi. For any of them, a project with a manifest and no lockfile or installed tree gets `complete` from the main module alone. D1 is therefore not pypi-specific, and the probe counts it per ecosystem.
