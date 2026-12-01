# Wire contract: lock-scoped edges

There is no new annotation, row or field.

## What changes

- **DEPENDS_ON edges.** In all three formats (CycloneDX `dependencies`, SPDX 2.3 `DEPENDS_ON`, SPDX 3 `dependsOn`), an edge from a lock entry, or from a main module with a lock scope, points at the version the declaring lockfile pins whenever that lockfile pins one. Before this change it pointed at whichever version was indexed last.
- **Orphan reasons.** A version that gains its incoming edge loses `dead-lockfile-entry`, or loses its attachment to the root, under `waybill:graph-completeness-reason` and the per-component orphan reason, as `generate/orphan_reason.rs` already computes them.
- **Source files.** A component merged from several lockfiles lists each of them in `waybill:source-files` (US3; research R4).

## What does not change

- PURLs and versions.
- Edges that resolve within a single lockfile today.
- Pants resolve-scoped edges (#910).
- Cross-ecosystem edges (m218).
- Documents built from one lockfile per ecosystem, which stay byte-identical.

## Parity

Edges and `waybill:source-files` are already compared across the three formats by `waybill sbom parity-check`. Every fixture runs `assert_parity`.
