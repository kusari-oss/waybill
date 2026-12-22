# Data model: Go and cargo host reads

Nothing new is stored. One flag, one environment variable carrying its decision, one scan-scoped directory, one new C199 value, and new C345 values.

## The gate

| Name | Where | Value |
|---|---|---|
| `--go-host-cache` | `sbom scan` flag | off by default |
| `WAYBILL_GO_HOST_CACHE` | written by `scan_cmd` on every scan | `1` iff the flag is given and the scan is a directory scan; else `0` |
| `GoOptions.host_cache` | `golang/legacy.rs`, from `go_options_from_env` | `bool`; `GO_OPTIONS_OFF` false |
| `golang::host_cache::allowed()` | for the context-free sites | reads the variable |
| `--cargo-host-cache` | existing (spec 1988) | now also gates online `cargo metadata` |

## The host's module cache, under the flag

`go env GOMODCACHE` when `go` is on PATH (honours Go's configuration file); otherwise `$GOMODCACHE` (set, non-empty), else the first `$GOPATH` entry's `pkg/mod`, else `$HOME/go/pkg/mod`. Caches inside the scanned root are always read.

## A `go` child's environment

| | With `--go-host-cache` | Without |
|---|---|---|
| `GOMODCACHE` | inherited | `<scratch root>/gomodcache`, one per scan |
| `GOPATH` | inherited | `<scratch root>/gopath` |
| `GOFLAGS` | `… -buildvcs=false` | `… -buildvcs=false -modcacherw` |
| `GOENV` | inherited | `off`: Go's configuration file is not read |

## `cargo metadata`

| Scan | `--cargo-host-cache` | Runs | Activation without it |
|---|---|---|---|
| online | given | yes, as today | — |
| online | not given | no | manifest closure, or C199 `absent-no-cargo-host-cache` |
| offline | either | no | manifest closure, or C199 `absent-offline` |

## C345 `waybill:management-source`, new values

| `source` | `from` | `decided` | On |
|---|---|---|---|
| `go-module-cache` | `cache/download/<escaped path>/@v/<version>.mod` | `["dependencies"]` | a module whose requires came from the host's cache (step 2) |
| `go-module-cache` | `go mod graph` | `["dependencies"]` | a module whose requires came from `go mod graph` under the flag |
| `go-module-cache` | `go mod why` | `["build-inclusion"]` | a module whose build inclusion was set from a `go mod why` verdict under the flag |
| `cargo-home` | `cargo metadata` | `["scope"]` | a crate whose lifecycle scope or activation came from `cargo metadata` |

The order of `decided` becomes `version`, `scope`, `hashes`, `dependencies`, `build-inclusion`.

## C199 `waybill:cargo-activation-evidence`

New value: `absent-no-cargo-host-cache`. The scan was online, `--cargo-host-cache` was not given, and the manifest closure did not settle activation.
