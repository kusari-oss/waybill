# Data model: ecosystem coverage

Spec: [spec.md](spec.md). Decisions: [research.md](research.md).

## Inputs

| Name | From | Meaning |
|---|---|---|
| `inventory_evidence: Vec<String>` | `scan_fs/mod.rs` (renamed from `complete_ecosystems`) | Ecosystems with an entry that enumerates the whole ecosystem, by the per-ecosystem rules (R3). Main-module entries never count. |
| `GraphCompletenessResult` | `graph_completeness::compute_graph_completeness` | Reason codes, and the reachable set. `TransitiveEdgesUnresolvable` gains `inventory: Vec<String>`, the ecosystems it names through a design-tier component; its wire string is unchanged. |
| components | the resolved component list | Tier (`sbom_tier`), role (`waybill:component-role`), file-tier marker, PURL ecosystem. |

## `Coverage` (one per document)

```text
Coverage {
    ecosystems: BTreeMap<String /* PURL type, or "file-tier" */, EcosystemCoverage>,
    root_complete: bool,          // unchanged: root_claim_complete
}

EcosystemCoverage {
    refs: Vec<String>,            // every non-root component of the ecosystem, sorted
    assemblies: Aggregate,        // Complete | Incomplete | Unknown (R3)
    dependencies_complete: bool,  // milestone 866 rule: all reached && !degraded && no closure read gap (R4)
}
```

**Derived views** (each computed from `Coverage` and nothing else):
- `complete_ecosystems()`: the keys whose `assemblies == Complete`, sorted. This is the E1 payload.
- `has_complete_record()`: `complete_ecosystems()` is non-empty, or any `dependencies_complete`, or `root_complete`.
- `dependency_claims()`: `complete` is the refs of ecosystems with `dependencies_complete`, and `unknown` is every other covered ref. SPDX 3 reads this.

## `assemblies` (R3)

```text
project(c)  = c is the root, or c has waybill:component-role = main-module
resolved(c) = sbom_tier ∈ {source, deployed, build, analyzed}
others(E)   = components of E that are not project(c)

inventory_degraded(E) = E ∈ TransitiveEdgesUnresolvable.inventory
                     || ManifestUnread names E
                     || ProjectDiscoveryScope names E
                     || ClosureDeclarationsUnconsulted is present   // names no ecosystem: every E
                     || ClosureContentsUnread is present            // same

assemblies(E) =
    Complete   if !inventory_degraded(E) && (others(E) is empty || E ∈ inventory_evidence)
    Incomplete if any c in others(E) is resolved(c)
    Unknown    otherwise
```

The file-tier group is `Unknown` in both halves (R2).

## CycloneDX records per ecosystem (R4)

| `assemblies` | `dependencies_complete` | Records |
|---|---|---|
| Complete | true | `{complete, assemblies: refs, dependencies: refs}` (today's shape) |
| Complete | false | `{complete, assemblies: refs}`, and refs join the shared `{unknown, dependencies}` record (today's shape) |
| Incomplete / Unknown | true | `{incomplete or unknown, assemblies: refs}` and `{complete, dependencies: refs}` |
| Incomplete / Unknown | false | `{incomplete or unknown, assemblies: refs}`, and refs join the shared `{unknown, dependencies}` record |

Ecosystems' records are emitted in key order, then the shared `unknown` dependencies record, then the target record and the root claim record, both unchanged. Every ref appears in exactly one `assemblies` list and in exactly one `dependencies` list.
