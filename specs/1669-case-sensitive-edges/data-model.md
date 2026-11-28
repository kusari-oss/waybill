# Data Model

- **CaseRule** (enum): `Exact` | `Fold` | `Pep503`. `case_rule(ecosystem: &str) -> CaseRule`, an exhaustive `match` with R2's table; the default arm is `Fold`: an ecosystem with no recorded rule keeps the behaviour it has on `main` (FR-005).
- **Resolution key**: `(ecosystem, normalize_dep_name(ecosystem, name))`. For `Exact`, the name as written; `Fold`, lowercased; `Pep503`, unchanged.
- **Folded index**: `HashMap<(String, String), String>` (and its scoped twin), keyed by the lowercased name, populated only for `Exact` ecosystems, read only after an exact miss.
No emitted field changes; only which `DependsOn` edges exist.
