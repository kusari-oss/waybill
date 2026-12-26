# After: spec 2013, measured

Head binary built from this branch; `base.txt` is main at `2ff74fa`, `head.txt` this branch. Both use `probe.py`, `--offline`.

## Probe (21 trees)

Counts include the subject's own edges. A dependency claim is its `compositions[]` `dependencies` record.

| tree | components (main → head) | edges | dependencies `unknown` | completeness (main → head) |
|---|---|---|---|---|
| `helm-nested` | 0 → 6 | 0 → 6 | 0 → 6 | complete → partial |
| `helm-root` | 6 → 6 | 6 → 6 | 6 → 6 | partial → partial |
| `helm-images` | 0 → 4 | 0 → 4 | 0 → 4 | complete → partial |
| `helm-broken-nested` | 0 → 2 | 0 → 2 | 0 → 2 | complete → partial |
| `helm-same-name` | 0 → 3 | 0 → 3 | 0 → 3 | complete → partial |
| `helm-excluded` | 0 → 1 | 0 → 1 | 0 → 1 | complete → partial |
| `nuget-deps` | 2 → 2 | 2 → 2 | 2 → 0 | partial → complete |
| `nuget-missing-lib` | 2 → 2 | 2 → 2 | 2 → 1 | partial → partial |
| `nuget-project-dep` | 2 → 2 | 2 → 2 | 2 → 0 | partial → complete |
| `nuget-no-runtime-two-targets` | 2 → 2 | 2 → 2 | 2 → 2 | partial → partial |
| `nuget-no-runtime-one-target` | 2 → 2 | 2 → 2 | 2 → 0 | partial → complete |
| `maven-v2` | 1 → 4 | 1 → 4 | 1 → 1 | partial → partial |
| `maven-v3` | 1 → 4 | 1 → 4 | 1 → 1 | partial → partial |
| `maven-v1` | 0 → 2 | 0 → 2 | 0 → 0 | complete → complete |
| `maven-v4` | 1 → 3 | 1 → 3 | 1 → 1 | partial → partial |
| `maven-nested-no-bazel-root` | 0 → 3 | 0 → 3 | 0 → 0 | complete → complete |
| `maven-under-dist` | 0 → 0 | 0 → 0 | 0 → 0 | complete → complete |
| `maven-unknown-version` | 0 → 0 | 0 → 0 | 0 → 0 | complete → partial |
| `maven-unparsable` | 0 → 0 | 0 → 0 | 0 → 0 | complete → partial |
| `maven-bad-key` | 0 → 3 | 0 → 3 | 0 → 0 | complete → partial |
| `bazel-lock` | 1 → 1 | 1 → 1 | 1 → 1 | partial → partial |

- **Helm** entries are design tier, so their dependency claims stay `unknown` whatever their edges (milestone 177). What changes is the shape: each chart depends on its own dependencies and images (`head.txt`). `helm-root` keeps its 6 edges, which move from the subject to the root chart and its subchart.
- **`helm-broken-nested`:** C255 `unreadable-entry` at `bad/Chart.yaml`, and `good` is read. **`helm-same-name`:** one chart with both dependencies. **`helm-excluded`:** no `node_modules` chart.
- **NuGet:** A → B wherever a target is read. In `nuget-missing-lib`, B's list names a library that isn't there, and only B stays `unknown`.
- **`maven-v2` and `maven-v3`:** a, b and p. b's `linux-x86_64` jar is b, p has its `repository_url`, and the remaining `unknown` is the `bazel_dep`. **`maven-under-dist`:** not read (`dist` is a default skip). **`maven-unknown-version`:** C255 `unsupported-lockfile-version`. **`maven-unparsable`:** C255 `unreadable-entry`. **`maven-bad-key`:** C341 `name-not-a-purl`.
- **`bazel-lock`:** unchanged (FR-006).
- **No dangling reference:** every `dependsOn` target in the 21 head documents is a component or the subject.

## Against the predictions (`predictions.md`)

- **Probe:** as predicted.
- **Fixtures:** 12 directories changed against a prediction of 11 or 12. `component_names/helm-placeholder` was predicted unchanged. Its template also names a literal image (`docker.io/waybill-fixture/literal:3.0.0`), which moved under its chart; the prediction had counted templates without reading them. The other 11 changed as predicted: `dependencies` only in the 7 chart directories, and in the 4 parents `components`, `compositions`, `dependencies` and metadata.
- **A finding the fixture diff made, before the fix:** in the 4 parents, the newly read charts were orphans (`orphaned-components-detected` rose by 2 to 4). A scan with main modules reaches only main modules, anchors and installed packages (`generate/root_edges.rs`). Charts are now root anchors, as top-level git submodules are, rather than main modules, which would make them subject candidates. After the fix, each parent's orphan count is main's.
- **The parents' other changes:**
  - C121 `waybill:workspaces-detected` lists the charts' directories and their `templates`. A root chart's scan on main already lists `templates` (`[".","templates"]`).
  - C123 is now present, as `partial`.
  - `cpe-coverage` counts the new design-tier components as `unaddressable`.
  - `truthful_claims` gains the two C255 records its charts already carry when each is scanned at its own root.
- **Quality corpus:** all 18 targets byte-identical to main (`quality.md`), as predicted. cpp-mongo's `maven_install.json` is under `dist`.

## Saved baselines the change rewrote (first gate: 6 failures)

- `scan_fs::catalog::builtin::tests::s1703_a_readers_ecosystem_tags_are_what_it_covers`: the Bazel cataloger now covers `maven`, so it carries the `maven` ecosystem tag too.
- `last_four_readers` (4 tests, 15 files: `helm-chart`, `-flag`, `-in-tar`, `-render`, `-subcharts`, each in three formats): only edges changed, the same number removed as added. The subject's edges to a chart's dependencies and images became the chart's (D2).
- `declared_document_rows::s1723_archive_members_combine_as_today` (`archive-members`, three formats): one edge added, from the subject to `pkg:helm/local/waybill-fixture-chart@0.1.0`. That chart sits at top level, read from inside `waybill-fixture-member.tar`, and was an unreached root on main (C105 `multi-ecosystem-partial-root: helm`). That reason is gone, and nothing else changed.

- Second gate, 1 failure: `cataloger_selection::s1703_the_listing_names_every_cataloger_once_with_its_measured_tags` checks the listing against spec 1703's measured table. Bazel's row in `specs/1703-cataloger-selection/measurements/tags.tsv` now reads `bazel,maven`, with a comment naming this spec's measurement.

Each baseline was regenerated by its own test's update variable, filtered to the failing tests only, and the diff was checked as above.
