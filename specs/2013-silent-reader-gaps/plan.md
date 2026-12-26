# Implementation Plan: Helm charts below the root, `.deps.json` targets and `maven_install.json` (#2108, #2123, #2124)

**Branch**: `2013-silent-reader-gaps` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

## Summary

All three readers fill `PackageDbEntry::depends` with exact package URLs, which `scan_fs/mod.rs` `resolve_exact_purl_dep` already turns into edges. The graph roots reach the subject as orphans do today, so no attachment code changes.

- **Helm** (`package_db/helm.rs`): `chart_dirs` finds every chart below the root (D1). `read` takes a chart directory and its scan-root-relative origin. Each chart's entry `depends` on its dependencies, subcharts and images (D2). A nested chart's error is a C255 `unreadable-entry` loss (D3), and the extraction mode becomes worst-wins over the charts.
- **`.deps.json`** (`package_db/nuget/deps_json.rs`): deserialize `targets`, choose the runtime target, and set each package's `depends` from it (D4). The `DependenciesUnread::List` mark is kept only where the target does not give the list.
- **`maven_install.json`** (new `package_db/maven_install.rs`, run by the Bazel cataloger): versions 1–4 (D6), found by a walker pattern `**/maven_install.json` (D5). It runs whether or not a Bazel file is at the root.

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only (`serde_json`). **Testing**: `cargo nextest run --workspace`. The new `waybill-cli/tests/silent_reader_gaps.rs` is a module of `it`. **Constraints**:
- documents change only as predicted (`measurements/predictions.md`);
- quality bands are checked against `[targets.expect]`;
- nothing outside the scan root is read, and excluded directories are not entered.

## Research (from the probe and the code)

- **R1, edges by package URL:** `depends` holds names resolved within an ecosystem, or an exact `pkg:` URL that was emitted (`resolve_exact_purl_dep`). Helm's edges cross ecosystems (chart to image), so all three readers use package URLs.
- **R2, Helm today:** `read(rootfs)` reads `<root>/Chart.yaml` only, through `read_chart_at(chart_dir, root, depth, origin, …)`. `origin` already names a chart's place below the root for subcharts (spec 1996). Each `HelmComponent` becomes an entry with `depends: Vec::new()`.
- **R3, image attribution:** an unrendered image's `source_path` starts with its chart's origin, so its chart is the one with the longest origin prefix. A rendered image (`RENDERED_SOURCE_PATH`) belongs to the chart that was rendered.
- **R4, `.deps.json`:** `targets` is `{<target>: {"<name>/<version>": {"dependencies": {<name>: <version>}}}}`, and `runtimeTarget.name` names the target, RID suffix included.
- **R5, `maven_install.json` shapes** (census, `measurements/maven-install-census.py`):
  - v1: `dependency_tree.dependencies[]` of `{coord, dependencies, sha256, url}`;
  - v2 and v3: `artifacts` map `<group>:<artifact>` → `{shasums: {jar|<classifier>: sha256}, version}`, `dependencies` map of versionless keys, `repositories` map URL → keys;
  - v4: `artifacts` list of `[<coordinate with version>, sha256, …]`.
- **R6, corpora:** one input. `cpp-mongo`'s `src/third_party/protobuf/dist/maven_install.json` (version 2) has 8 artifacts and 1 dependency list. No corpus target has a `Chart.yaml` or a `.deps.json`. 8 committed test-fixture directories hold a `Chart.yaml`.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: package URLs per purl-spec (maven qualifiers `type`, `classifier`, `repository_url`) |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic `waybill-fixture-*` trees, `--offline` |
| VIII. Completeness | Pass, strengthened: a chart below the root no longer leaves a document `complete`; `maven_install.json` is no longer silent |
| IX. Accuracy | Pass: edges only from what a file records; a dependency the file doesn't resolve keeps the claim `unknown` |
| X. Transparency | Pass: losses are C255 and C341 |

## Phases

Research is the probe (`measurements/`). Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
