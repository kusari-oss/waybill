# Data model: dependency claims (spec 1986)

## The mark: `waybill:dependencies-unread` (internal)

| Field | Values | Set by | Read by |
|---|---|---|---|
| `extra_annotations["waybill:dependencies-unread"]` | `"list"`: this component's own dependency list was not read. `"declarations"`: this project declared dependencies the scan did not emit | readers, per research R2 | `coverage()`, `classify_transitive_edges_unresolvable` |

- `KeyKind::Internal` in `waybill-common/src/types/annotation_keys.rs`; never serialized, and refused on deserialization.
- **Merge rule (deduplicator, and readers that merge internally):** the merged component carries the key only if every member did. When members carry different values, `"list"` wins.
- **Cleared by:** `enrich_dep_graph`, for each seed with an answer and each node of an answered graph.
- **Not set on:** design-tier components (their cause already exists) and `golang` `go.sum` fallback components (`go-transitive-coverage-degraded`).

## `EcosystemCoverage` (`generate/cyclonedx/compositions.rs`)

| Field | Change |
|---|---|
| `refs`, `assemblies`, `dependencies_complete` | unchanged (milestone 866 / spec 1677) |
| `unread: Vec<String>` | **new**: the refs whose component carries the mark, in `refs` order |

`Coverage.root_complete` is additionally false when the document's subject component carries the mark.

**Projection rules:**
- **The ecosystem's `complete` dependencies record** lists `refs − unread`. When nothing is left, the record is not emitted; if the record also carried `assemblies`, the `{complete, assemblies}` record is still emitted.
- **The shared `{unknown, dependencies}` record** is the union of what it holds today and every `unread`, sorted and deduplicated.
- **`dependency_claims()`:** `complete` gets `refs − unread` of each ecosystem whose `dependencies_complete` holds; `unknown` gets everything else.
- **`has_complete_record()`** is true only if a `complete` record is emitted.

## `ReasonCode::TransitiveEdgesUnresolvable` (`generate/graph_completeness/reason_codes.rs`)

| Field | Meaning |
|---|---|
| `ecosystems` | unchanged meaning, now also naming the ecosystems of `"list"`-marked components; sorted, deduplicated; this is the rendered detail |
| `inventory` | unchanged (spec 1677): named through a design-tier component |
| `unread_only` | **new**, not rendered: named only through `"list"`-marked components; `degraded_ecosystems` skips these |

The rendered string is unchanged: `transitive-edges-unresolvable: <ecosystems joined by ", ">`.

## `UnnamedReason` (`scan_fs/package_db/identity_records.rs`)

| Variant | `as_str` | `unread_reader` |
|---|---|---|
| `CargoLockAbsent` | `cargo-lock-absent` | `cargo` |
| `GemLockAbsent` | `gem-lock-absent` | `gem` |
| `SwiftResolvedAbsent` | `swift-resolved-absent` | `swift` |

`UnnamedDeclaration { file, declaration, reason }` is unchanged. Each new record's `declaration` is the dependency as written (contract §3).

## `EffectivePom` (`scan_fs/package_db/maven.rs`)

| Field | Change |
|---|---|
| `missing_parent`, `missing_parent_lookup` | unchanged (spec 1985) |
| `missing_boms: Vec<((String, String, String), LookupOutcome)>` | **new**: imported BOMs that neither the tree nor deps.dev supplied, in declaration order, including those inherited from the parent chain and from imported BOMs |

## `ArtifactHashes` (`scan_fs/package_db/maven.rs`, new)

| Field | Meaning |
|---|---|
| `hashes: Vec<ContentHash>` | as today, but the sidecar and the JAR's SHA-256 come from one root |
| `root: RootKind` | `Tree` or `Host` |
| `path: String` | the JAR's repository-relative path, `g/a/v/a-v.jar` |

## C345 record (`waybill:management-source`, component scope)

The value is now an **array**, sorted by `source`, then `from`; one element per distinct `(source, from)`:

```json
[{"source": "host-repository" | "deps.dev", "from": "<repository-relative path or g:a:v>", "decided": ["version" | "scope" | "hashes", ...]}]
```

`decided` is sorted in the order `version`, `scope`, `hashes`. The property is absent when no record exists.
