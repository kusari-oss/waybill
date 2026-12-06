# Which inputs make the Helm reader fail (FR-002)

Base-commit debug binary (`18f4e022`), one tree per row, `--offline`, no `helm` on `PATH`, a named root. "Reaches the caller" means `read_all` logs `helm reader failed; continuing without helm components`.

| # | Tree | Error kind | Reaches the caller | Document (CycloneDX) |
|---|---|---|---|---|
| 1 | `Chart.yaml` is not valid for a chart (`name` is a list) | `ChartYamlParse` | **yes** | no Helm component, no C255, `complete` |
| 2 | `Chart.yaml` lacks `name` | `ChartYamlParse` | **yes** | the same |
| 3 | `Chart.yaml` is not UTF-8 text | `ChartYamlRead` | **yes** | the same |
| 4 | `Chart.yaml` is mode 000 (not root) | `ChartYamlRead` | **yes** | the same |
| 5 | `Chart.yaml` is a directory | none: not a file, so no chart | no | nothing from Helm, no warning |
| 6 | `Chart.lock` does not parse | `ChartLockParse` | no: WARN in the reader, versions from `Chart.yaml` | chart present, `partial` |
| 7 | `charts/x.tgz` is not a gzip tar | `SubchartTarballFailed` | no: WARN `…parent chart continues` | chart present |
| 8 | `charts/x.tgz` holds a `Chart.yaml` that does not parse | `SubchartTarballFailed` (wrapping the inner error, whose path is in the temporary directory) | no | chart present |
| 9 | `charts/x.tgz` holds no `Chart.yaml` | `SubchartTarballFailed` | no | chart present |
| 10 | `--helm-chart <tgz>` that is not a valid chart archive | `HelmChartTarballInvalid` | raised by the scan command before any reader runs; the scan exits non-zero (existing test `us1_helm_chart_flag_with_invalid_tarball_exits_nonzero`, not re-run here) | no document |
| 11 | `--helm-render`, no `helm` | `HelmRenderError::BinaryNotFound` | no: WARN `helm-render failed; falling back to unrendered extraction` | chart present, extraction `partial` (baseline `helm-chart-render`) |

So exactly two kinds reach the caller, both about the root `Chart.yaml`, and the path each carries is `<root>/Chart.yaml`. No error that reaches the caller carries a path outside the scan root, so the question of which file to name for a subchart (analysis U2) does not arise.

Not run: a render that times out or exits non-zero (they need a `helm` program; the existing tests `m203_us2_2` and `m203_us2_3` cover them with a stub and are unchanged by this work).
