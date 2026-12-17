# The four public repositories (T003 before, T014 after)

`public_repos.py` lays out each repository's manifests at their real paths, from files fetched at the pins (grafana `e555f0b2`: the root `go.mod`/`go.sum` and `.citools/src/{air,cue,golangci-lint,govulncheck,lefthook,swagger}`; newrelic/go-agent `ca833510`: its 63 `go.mod` files; argo-cd `d8e3800c`: root `go.mod`/`go.sum`; kubernetes `0a80eebe`: `staging/src/k8s.io/kms/internal/plugins/_mock/{go.mod,go.sum,go.work}`). Scans are offline, with no `go` on `PATH` and an empty module cache.

## Predicted from the manifests (before any source change)

| Repository | Prediction |
|---|---|
| grafana | the six `.citools` modules' `go.sum` files list 419 module versions (module lines, not `/go.mod`); 339 of them are not in the root `go.sum`; 80 are, and stay runtime |
| newrelic/go-agent | 63 `go.mod` files, 88 distinct requirements, 75 of them on modules outside the repository: each becomes a `design` component |
| argo-cd | one required `+incompatible` version beside its `/vN`: `github.com/evanphx/json-patch@v5.9.11+incompatible` |
| kubernetes `_mock` | 26 module versions in its `go.sum` |

#2030's "247 missing module versions" was counted against a full grafana scan, which includes grafana's other modules. The 339 are counted against the root `go.sum` only, so the two are not comparable. The full-tree figure is not re-measured (the tree is large).

## Before (main `073ff2c1f`)

| Repository | Go components | tiers | scopes | C104 |
|---|---|---|---|---|
| grafana | 746 | source 746 | required 746 | partial |
| newrelic/go-agent | 63 | source 63 | required 63 | complete |
| argo-cd | 378 | source 378 | required 378 | partial |
| kubernetes `_mock` | 0 | | | complete |
