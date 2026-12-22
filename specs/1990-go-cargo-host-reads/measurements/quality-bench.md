# T026: the quality corpus and the bench, base against head

Base `fd362827d`, head the branch's working tree, 2026-12-22, macOS (arm64), this machine's `HOME`.

## Quality corpus

The local harness (`cargo run -p xtask -- quality --waybill-bin <bin> --no-gate --output <json>`) on every target with each binary.

- **17 targets measured, 1 unmeasurable in both runs:** `cmake-nlohmann-json`'s local clone fails to fetch (`remote origin already exists`), a cache problem on this machine, as in specs 1988 and 1989.
- **Identical on every target, every metric except `wall_ms`:** `pkgs`, `files`, `edges`, `nodes_with_out_edges`, `max_depth`, `flat`, `graph_completeness`, `sbom_bytes`, `sbomqs`. As predicted: the harness isolates `HOME`, `GOMODCACHE` and `GOPATH` and scans `--offline`, so no host cache was read by either binary. That includes `go-cobra`, `go-kubernetes`, `rust-ripgrep` and `rust-zizmor`.
- **No violations,** so no band is re-authored.

## Bench fixtures

`891f634` `benchmark/source-tier`, `--offline`, CycloneDX, fixed timestamp, this machine's warm `HOME`, `check.py --pair` (serial number masked):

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

As predicted (specify-time measured `go-module-medium` and `cargo-workspace-medium` identical with an empty and a warm `HOME`): no fixture changes. The raw files differ only in the random serial number.
