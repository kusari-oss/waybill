# Contract: dependency-edge resolution

1. A declared name in an `Exact` ecosystem resolves to the component whose name equals it exactly, when one exists.
2. Otherwise it resolves to the component its lowercased name matched on `main` (unchanged).
3. `Fold` ecosystems and pypi resolve exactly as on `main`.
4. CycloneDX `dependencies`, SPDX 2.3 `DEPENDS_ON` and SPDX 3 relationships carry the same edges (parity).
No annotation is added or changed.
