# Predictions, written before the suite and the corpus run

Inference from the code and the census, not yet measured. Each is checked in `after.md`.

## Probe (`probe.py`, 21 trees)

- Every `helm-*` tree below the root gains its charts. Each chart depends on its own dependencies and images, and the subject depends only on the charts. `helm-root` keeps its six components, and its edges move under the root chart and its subchart.
- `helm-broken-nested`: C255 `unreadable-entry` at `bad/Chart.yaml`, and `good` is read. `helm-same-name`: one chart with both dependencies. `helm-excluded`: no `node_modules` chart.
- `nuget-*`: A depends on B where the target gives it. B's dependencies stay `unknown` in `nuget-missing-lib`, and both packages' stay `unknown` in `nuget-no-runtime-two-targets`.
- `maven-v1` to `maven-v4` and `maven-nested-no-bazel-root`: the lock's artifacts, its edges, and its graph roots under the subject. `maven-under-dist`: unchanged (the `dist` default skip). `maven-unknown-version`: C255 `unsupported-lockfile-version`. `maven-unparsable`: C255 `unreadable-entry`. `maven-bad-key`: C341 `name-not-a-purl` for the bad key, with the rest read.
- `bazel-lock`: unchanged.

## Committed fixtures (`fixture-diff.py`, 685 directories)

- The 6 chart directories with a dependency, a subchart or a literal image (`component_names/helm-literal`, `helm-nover`, `helm-withver`; `declared_ranges/helm`; `dependency_claims/flat-chart-lock`; `truthful_claims/helm-lock-bad`, `helm-subchart-bad`): `dependencies` only, as the edges move from the subject to the chart. `helm-placeholder` (only a templated image, so no component under the chart) does not change. That is 7 directories, or 6 if `helm-literal`'s image is templated.
- Their 4 parents (`component_names`, `declared_ranges`, `dependency_claims`, `truthful_claims`), which hold the charts one level down: newly read charts, so `components`, `dependencies`, `compositions` and the metadata properties change.
- No other directory changes: no fixture holds a `.deps.json` or a `maven_install.json`.

## Quality corpus (18 targets) and public corpus

- No target holds a `Chart.yaml` or a `.deps.json`. cpp-mongo's only `maven_install.json` is under `dist`, so it is not read. **Every quality target is unchanged, its bands included, and no public corpus golden changes.**
