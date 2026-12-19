# Contract: licence rules (spec 1979)

## Same meaning (FR-001)

| a | b | equal |
|---|---|---|
| `(MPL-2.0 OR Apache-2.0)` | `Apache-2.0 OR MPL-2.0` | yes |
| `(MIT AND BSD-3-Clause) OR Apache-2.0` | `Apache-2.0 OR (BSD-3-Clause AND MIT)` | yes |
| `MIT AND Apache-2.0` | `MIT OR Apache-2.0` | no |
| `GPL-2.0-only WITH Classpath-exception-2.0` | `GPL-2.0-only` | no |
| `GPL-2.0` | `GPL-2.0-only` | no (no licence-list aliases) |
| `SEE LICENSE IN LICENSE.md` | anything else | no (does not parse) |

## Own data and a lookup (FR-003)

| own | deps.dev | declared | C343 | C294 |
|---|---|---|---|---|
| `(MPL-2.0 OR Apache-2.0)` | `Apache-2.0 OR MPL-2.0` | `(MPL-2.0 OR Apache-2.0)` | absent | unchanged |
| `MIT` | `Apache-2.0` | `MIT` | `[{"source":"deps-dev","value":"Apache-2.0"}]` | unchanged |
| `The Apache Software License, Version 2.0` | `Apache-2.0` | `Apache-2.0` | `[{"source":"package","value":"The Apache Software License, Version 2.0"}]` | `deps-dev` |
| none | `MIT` | `MIT` | absent | `deps-dev` |
| `SEE LICENSE IN LICENSE.md` | none | `SEE LICENSE IN LICENSE.md` (as today) | absent | unchanged |

- **Every ecosystem:** the rule is the same in all of them; the decision lives in the one place deps.dev licences are applied.
- **ClearlyDefined:** it writes concluded licences only, de-duplicated by meaning.
- **CycloneDX:** a single declared expression is `{"expression": …}`; SPDX writes it as is.

## Go module licence files (FR-008 to FR-010)

| Module directory | Licence |
|---|---|
| `LICENSE` with the exact Apache-2.0 text | `Apache-2.0`, declared; C263 `["<dir>/LICENSE"]` |
| `LICENSE.txt`, unrecognised text | `LicenseRef-<hash>` with the text |
| `LICENSE` with `SPDX-License-Identifier: MIT` | `MIT` (unchanged) |
| `LICENSE` and `LICENSE-3rdparty.csv` | the `LICENSE` result |
| `LICENSE-APACHE` and `LICENSE-MIT` | none |
| `LICENSE` and `LICENSE.md` | none |
| no licence file | none (nothing inherited from a parent directory) |

## Composer (FR-006, FR-007) and vcpkg (FR-011 to FR-014)

See `data-model.md`. The vcpkg reader reads configuration and ports only within the scan root.
