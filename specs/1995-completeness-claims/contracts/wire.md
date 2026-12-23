# Wire contract: spec 1995

| Row | Change |
|---|---|
| **C105** `waybill:graph-completeness-reason` | `declared-dependencies-unresolved` now counts gem names (`<n> gem`) beside npm. New code `file-components-unattached: <n>`: file-tier components with no edge. Either lowers C104 `complete` to `partial` |
| **C104** `waybill:graph-completeness` | `partial` where the codes above apply; `unknown` unchanged |
| **CycloneDX `compositions`** | a counted gem C115 removes gem's `complete` claims, as npm's since spec 1992. `file-components-unattached` lowers no ecosystem record |
| **Dependency edges** (all formats) | a vcpkg port or Conan package declared in a project's directory is a direct dependency of that project |

No new `waybill:*` field (Principle V: the lowered claim is carried by `compositions` and the SPDX 3 completeness fields).
