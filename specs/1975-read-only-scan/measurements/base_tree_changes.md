# What the base binary wrote into each test tree (T001)

`tests/read_only_scan.rs`'s `baselines` test, run with the base code (branch at `b2ed8f1a9`, source identical to main `2b5f7874e`), with the host's Go 1.27.3 and cargo 1.98.1, Go modules from the test's file proxy. Each line is a file under the case's top directory that the scan created, changed or removed.

| Case | Scan root | Written | Classifier line |
|---|---|---|---|
| `go-workspace-online` | `tree` | `tree/go.work.sum` (created) | analyzed=1, workspace_modules=1, preflight_invocations=1 |
| `go-workspace-offline` | `tree` | `tree/go.work.sum` (created) | same |
| `go-module-offline` | `tree` | `tree/go.sum` (changed: `leaf`'s `h1:` line added) | analyzed=1, preflight_invocations=1 |
| `go-module-online` (control) | `tree` | nothing | `skipped=unresolvable-packages`: the preflight fails on the missing line |
| `go-above-root-offline` | `tree/a` | `tree/go.work.sum` (created), above the scan root | analyzed=1, workspace_modules=1 |
| `go-gowork-off-offline` | `tree` | nothing | analyzed=1, skipped=none (see below) |
| `cargo-stale` | `tree` | `tree/Cargo.lock` (changed) | none |
| `cargo-fresh` (control) | `tree` | nothing | none |

Every writer research R0 measured on the kubernetes files reproduces on synthetic modules.

**Found, not changed: `GOWORK=off` and the preflight's scope.** `mod_why.rs::detect_go_work_scopes` groups a module under the nearest `go.work` directory without consulting `GOWORK`, so with `GOWORK=off` the preflight runs `go list all` in `tree/`, which has no `go.mod`. Run there by hand with `GOWORK=off`, it exits 0 with `go: warning: "all" matched no packages`: the preflight passes without checking anything, and writes nothing. The same command in `tree/a` adds `leaf`'s line to `a/go.sum`. This spec does not change the scope rule; the case is kept as the control that `GOWORK=off` reaches the Go children.
