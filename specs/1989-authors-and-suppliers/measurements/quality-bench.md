# Quality corpus and bench, base against head (T033; the bench is T030, in `after.md`)

## Quality corpus

The local harness (`cargo run -p xtask -- quality --waybill-bin <bin> --no-gate --output <json>`) on every target, with the base binary (`09ebaea86`) and the head's.

- **No violations in either run**, so no band is re-authored.
- **17 targets measured, 1 unmeasurable in both runs:** `cmake-nlohmann-json`'s local clone fails to fetch (`remote origin already exists`), a cache problem on this machine, as in spec 1988.
- **Identical** (every metric except wall time): `go-cobra`, `go-kubernetes`, `gradle-apache-solr`, `gradle-bitwarden-android`, `maven-guice`, `uv-meilisearch-python`.
- **Changed, `sbom_bytes` and `sbomqs` only** (pkgs, files, edges, depth, flat and graph completeness identical):

| Target | `sbom_bytes` base → head | `sbomqs` (CycloneDX) base → head |
|---|---|---|
| `cpp-mongo` | 1,248,572 → 1,248,741 | 6.1071 → 6.1049 |
| `npm-express` | 70,081 → 70,148 | 6.1890 → 6.1842 |
| `pants-backend-ai` | 771,821 → 771,769 | 7.2380 → 7.2374 |
| `pnpm-vue-core` | 1,426,618 → 1,427,314 | 7.2793 → 7.2780 |
| `python-ansible` | 631,588 → 631,568 | 5.6762 → 5.6750 |
| `python-flask` | 328,897 → 328,689 | 7.4850 → 7.4771 |
| `python-pytorch` | 731,876 → 731,988 | 6.1340 → 6.1311 |
| `ruby-rails` | 1,262,327 → 1,263,489 | 6.4010 → 6.3967 |
| `rust-ripgrep` | 126,166 → 127,396 | unchanged |
| `rust-zizmor` | 925,759 → 925,707 | 7.6633 → 7.6628 |
| `yarn-guac-visualizer` | 1,557,329 → 1,557,272 | unchanged |

- **Against the prediction** (plan, T033): the npm, pnpm, yarn, pip, pants+uv and gem targets moved, as predicted. Also moved:
  - **the cargo targets** (`rust-ripgrep`, `rust-zizmor`): their workspace crates gained their `Cargo.toml` authors (FR-006). This is the misprediction recorded in `corpus-local.md`;
  - **`cpp-mongo`** (bazel/polyglot): it holds own packages of these ecosystems. Same cause; its ecosystem label kept it off the predicted list.
- **The direction:** `sbomqs` falls by at most 0.008, because own packages lose a supplier. That is the intended change (#2065), and inside every band.

## CI on the branch (T036, T038)

Both dispatched on `d290f9db7` (the PR's first commit).

- **Quality corpus** (run 51100193545): success, no violations. On the 17 targets measured both in CI and locally, every metric equals the local head run's (sbomqs excluded: CI's v2.0.6 against local v2.1.1). `cmake-nlohmann-json` is measured in CI only.
- **Bench** (run 51100200041), against the baseline (`07be8bf`): "threshold not breached in the worse direction" (25%). The changed rows' output bytes equal the local head's (`after.md`): `npm-monorepo-medium` 101,930 (Default), `pip-poetry-medium` 90,436 (Default). The baseline predates spec 1986 and is not refreshed by this PR.
