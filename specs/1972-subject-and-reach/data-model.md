# Data Model: The subject of a document and what it reaches

In-process values only. Nothing persists beyond the emitted documents.

## DocumentGraph (extended)

`generate/graph_completeness/document.rs`. It is computed once per document by `for_document` and read by every consumer.

| Field | Change | Meaning |
|---|---|---|
| `root_main_modules: Vec<String>` | new | Package URLs the root gets an edge to. With an override, the retained main modules. Otherwise every component with `waybill:component-role = main-module` except the selected subject. Component order. |
| `attaches_graph_tops: bool` | new | The root reaches every top-level component nothing else reaches. True for an explicit-image scan, or when no input component is a main module. |
| `workspace_peer_edges` | removed | Superseded by `root_main_modules`. |
| `retained_main_module_purls` | unchanged | Still set with an override. |
| `target_ref` | changed for `MavenCoord` | The coordinate's package URL, was `<target_name>@0.0.0`. |

**Invariants**:
- `root_main_modules` and `attaches_graph_tops` do not depend on `RootComponentOverride::is_active()`. For the same scan, a named and an unnamed root differ only in which main module, if any, is the subject; the subject is reached either as the root or by an edge.
- `attaches_graph_tops` does not depend on any relationship.

## ScanTargetCoord (unchanged type; new rule)

`scan_fs/package_db/maven.rs:295`. It is set only in a `ScanMode::Path` scan, by the first primary coordinate that matches the target name or is `<root>/target/<a>-<v>.jar`. That JAR's primary coordinate is the only one removed from the entries.

## Root edge (emitted)

The root's edges, from its reference in the format being written, are the union of:
1. relationships whose `from` is the root (a subject main module's own dependencies);
2. `root_main_modules`;
3. anchors (spec 1537), unchanged;
4. graph-tops, only when `attaches_graph_tops`;
5. lockfile-resolve components (milestone 868), unchanged.

## Orphan reason (C45) decisions changed

| Component | Today | After |
|---|---|---|
| reachable, reader stamped a reason | keeps it | none (FR-013) |
| unreachable, sourced from `flake.lock`, marked root input or targeted by a node of the same lock | `unreferenced-lock-node` | `reachable-only-through-unemitted-package` |
| unreachable, sourced from `flake.lock`, not referenced | `unreferenced-lock-node` | unchanged |
| unreachable Go module marked `waybill:go-indirect-require` | `stale-go-sum-entry` (sibling reachable) or `unresolved-indirect-require` | `unresolved-indirect-require` |

## Internal annotation (new)

`waybill:go-indirect-require` = `true`: this Go component's path and version are a `// indirect` requirement of a `go.mod` in the scan. It is registered `Internal` in `annotation_keys.rs`, never emitted, and read only by the orphan classifier.
