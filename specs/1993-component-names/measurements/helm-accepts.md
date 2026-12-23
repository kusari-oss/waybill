# Does Helm accept a chart dependency without `version`? (plan time)

Helm `v4.3.2`, macOS arm64, 2026-12-23, an empty `HOME` and XDG directories. The chart is `trees/helm-nover`, with `trees/helm-withver` as the control.

| Command | `helm-nover` | `helm-withver` (control) |
|---|---|---|
| `helm show chart` | loads; prints both dependencies, `waybill-fixture-nover` with no `version` key | loads |
| `helm dependency list` | `waybill-fixture-nover` with an empty VERSION column, status `missing`; `waybill-fixture-withver` `2.0.0`, `missing` | `waybill-fixture-withver` `2.0.0`, `missing` |
| `helm lint` | exit 1, for the same two reasons as the control (the template's Deployment has no `matchLabels`; the dependencies are not downloaded); nothing about a missing version | exit 1, the same two reasons |

So Helm reads such a chart, and the dependency has no version. Whether `helm dependency update` resolves it against a repository was not measured (`example.invalid` has none).
