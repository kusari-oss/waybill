# Wire contract

## CycloneDX `compositions[]`

- Every non-root component is in exactly one record's `assemblies`, and in exactly one record's `dependencies` (FR-003).
- A per-ecosystem `assemblies` aggregate is one of `complete`, `incomplete` or `unknown` (data-model.md). The file-tier group is `unknown`.
- `dependencies` is `complete` per ecosystem under milestone 866's rule, and otherwise in the single `{aggregate: unknown, dependencies}` record.
- The target record (`target_aggregate`) and the root claim record are unchanged.
- The CycloneDX 1.6 schema validates (FR-009). Every aggregate used is in its enum.

## SPDX 2.3 and SPDX 3: E1 `compositions` annotation

- Payload shape unchanged: `{complete_ecosystems: [...], target_aggregate}`.
- `complete_ecosystems` lists the ecosystems whose CycloneDX `assemblies` is `complete`, sorted.
- Emitted exactly when CycloneDX emits an `aggregate: complete` record (`has_complete_record`, #1001), now derived from the same `Coverage`.

## SPDX 3 dependency-claims (milestone 1069)

- Read from `Coverage::dependency_claims()`. Components of newly covered ecosystems gain the claim the rule gives them (FR-010).

## Unchanged

- Components, PURLs, versions, edges, every `waybill:*` annotation and its value. The `transitive-edges-unresolvable` reason string is byte-identical.
- SPDX 2.3 relationships and packages.
