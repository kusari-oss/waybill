# T020: the quality corpus and the bench, base against head

Base `924b71e41`, head the branch's working tree (the T018 binary), 2026-12-23, macOS arm64.

## Quality corpus

The local harness (`cargo run -p xtask -- quality --waybill-bin <bin> --no-gate --output <json>`) on every target with each binary.

- **17 targets measured, all identical** on `pkgs`, `files`, `edges`, `nodes_with_out_edges`, `max_depth`, `flat`, `graph_completeness`, `sbom_bytes` and `sbomqs` (`wall_ms` excluded).
- **`cmake-nlohmann-json` was unmeasurable in both runs** (its local clone fails to fetch: `remote origin already exists`), as in specs 1988–1990.
- **No violations**, as predicted: the harness isolates `HOME` and scans `--offline`.

## Bench fixtures

`891f634` `benchmark/source-tier`, `--offline`, CycloneDX, fixed timestamp, `check.py --pair`:

| Fixture | Base bytes | Head bytes | Pair |
|---|---|---|---|
| `bazel-monorepo-medium` | 52134 | 52134 | equal |
| `cargo-workspace-medium` | 89516 | 89516 | equal |
| `cmake-project-medium` | 136476 | 136476 | equal |
| `conan-project-medium` | 82980 | 82980 | equal |
| `gem-bundler-small` | 59682 | 59682 | equal |
| `go-module-medium` | 103023 | 103023 | equal |
| `gradle-multi-project-medium` | 134797 | 134797 | equal |
| `maven-multi-module-medium` | 127386 | 127386 | equal |
| `npm-monorepo-medium` | 101930 | 101930 | equal |
| `nuget-solution-medium` | 85671 | 85671 | equal |
| `pip-poetry-medium` | 90436 | 90436 | equal |
| `vcpkg-project-medium` | 128421 | 128421 | equal |

As predicted: no fixture changes.
