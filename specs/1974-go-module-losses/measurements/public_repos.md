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

## After (branch, `c9147b03c` plus the `replace => ..` fix)

| Repository | Go components | tiers | scopes | C62 | C104 |
|---|---|---|---|---|---|
| grafana | 1092 (+346) | source 1092 | excluded 345, required 747 | `hidden-directory` 345 | partial |
| newrelic/go-agent | 136 (+73) | source 63, design 73 | required 136 | | partial |
| argo-cd | 379 (+1) | source 379 | required 379 | | partial |
| kubernetes `_mock` | 27 (+27) | source 27 | excluded 27 | `hidden-directory` 27 | partial |

Against the predictions, by package URL (`public.before.json` and `public.after.json` in the scratch directory hold each scan's list):

- **grafana:** all 339 predicted module versions are added, all `excluded` with `hidden-directory`, plus the six tool main modules (`air`, `cue`, `golangci-lint`, `govulncheck`, `lefthook`, `swagger`: their `go.mod` files name bare module paths). Not predicted: `github.com/blang/semver@v3.5.1+incompatible`, runtime. grafana's root `go.mod` requires it `// indirect` beside `blang/semver/v4`, so FR-004 keeps it. The prediction looked for `+incompatible` pairs in argo-cd only. The 80 `.citools` versions also in the root `go.sum` stay runtime.
- **#2030's "247 missing":** not reproduced in that form. Against the root `go.sum`, the `.citools` modules add 339 module versions. The issue's figure was counted against a full grafana tree, which is not fetched here.
- **newrelic/go-agent:** 73 predicted, 73 added. The one difference: `github.com/gocql/gocql v1.7.0` is replaced by `github.com/scylladb/gocql v1.16.0`, which is what is emitted. The first count, 75, included two `retract` lines my predictor misread as requirements; fixed in `public_repos.py`.
- **Found by this scan, fixed:** the first branch scan also emitted `pkg:golang/..@v0.0.0`. `v3/integrations/nrconnect/example/go.mod` has `replace github.com/newrelic/go-agent/v3/integrations/nrconnect => ..`, and waybill took a bare `..` for a module path. Go 1.27.3's `go mod edit -json` reads `.`, `..`, `./x`, `../x`, `/x` and `c:/x` as directories and refuses `.x`, `..x` and a module path with no version (the control). `looks_like_local_path` now follows that. Before this spec the rule mattered only for `go.sum` entries, and a directory replacement has none.
- **argo-cd:** the one predicted addition, `pkg:golang/github.com/evanphx/json-patch@v5.9.11%2Bincompatible`.
- **kubernetes `_mock`:** its 26 `go.sum` module versions and its main module, 27 components, all `excluded` with `hidden-directory`. The spot check's scan of the same files under `mock/` gave 27.

## FR-007: with and without `go` on `PATH`

kubernetes' `_mock` layout (it has its own `go.work`), offline, empty module cache, `PATH=/usr/bin:/bin` against `PATH=/opt/homebrew/bin:/usr/bin:/bin` (Go 1.27.3):

- the same 27 package URLs, with the same scope, C62, tier and build-inclusion values;
- the same `waybill:graph-completeness` value and reason;
- only the `go mod why` record differs, as it should: `skipped: no-toolchain` without `go`, `partial: unresolved-modules` with it.
