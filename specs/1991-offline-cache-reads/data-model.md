# Data model: offline cache reads (spec 1991)

Nothing new is stored. One flag, one wire-row change (C340 becomes an array and gains a cache value and a key), and two environment settings for `go` children.

## Flags

| Flag | Default | Effect |
|---|---|---|
| `--deps-dev-offline-cache` | off | an `--offline` scan reads the deps.dev disk cache, and records each answer it uses in C340 (R1, R2). No effect online, nor with `--enrich-no-cache` |
| `--go-host-cache` | off (spec 1990) | now also: the `go` children use the user's build cache and `HOME` (R5) |

## C340 `waybill:host-cache-facts` (changed)

**A JSON array** of elements, one per cache, sorted by `cache`, with `fields` sorted and deduplicated:

```json
[{"cache": "cargo-registry-src", "fields": ["authors"]},
 {"cache": "deps-dev", "fields": ["deps-dev-match", "external-references", "licenses"], "fetched": "2026-12-22T22:56:13Z"}]
```

| `cache` | `fields` | `fetched` | Since |
|---|---|---|---|
| `cargo-git-checkout` | `licenses` | absent | spec 1977 |
| `cargo-registry-src` | `authors` | absent | spec 1988 |
| `deps-dev` | `deps-dev-match` always; `licenses` when the answer added a licence; `external-references` when it added a reference | the answer's `fetched_at`, RFC 3339 UTC, to the second | spec 1991 |

**Rules:**
- **Validation:** `deps-dev` appears only on an `--offline` scan under `--deps-dev-offline-cache`, and only on a component that took an answer from the disk cache.
- **Several answers on one component:** one element, with the union of its fields and the earliest `fetched`.
- **Formats:** CycloneDX `properties[]`; SPDX 2.3 and 3 annotations, the same JSON value.

C340 has been in no release; the object form existed on nightlies only.

## The `go` children's environment (R5)

| Variable | Without the gate | With the gate (`--go-host-cache` on a directory scan) |
|---|---|---|
| `GOMODCACHE`, `GOPATH`, `GOENV=off`, `-modcacherw` | scan-scoped (spec 1990) | the user's |
| `GOCACHE` | `<scratch root>/gocache`, every child | the user's |
| `HOME`, and `XDG_CONFIG_HOME` (Unix) or `USERPROFILE`, `APPDATA`, `LOCALAPPDATA` (Windows) | under `<scratch root>/home` for each child that cannot use the network: `go version`, and on an `--offline` scan `go list` and `go mod why` | the user's |
| `HOME` for `go mod graph`, `go mod download`, and online `go list`, `go mod why` | the user's (credentials) | the user's |
| `go env GOMODCACHE` | not run (the warning reads the environment) | run, with the user's `HOME` |
| Go's telemetry mode | `off`, in the scan's home (`<home>/{Library/Application Support,.config,AppData/Roaming}/go/telemetry/mode`) | the user's |

## Unchanged

- **Stack snapshots and nixpkgs package sets,** read offline when pinned and verified (A1).
- **The identity corpus,** recorded by C332 (A3).
- **The deps.dev disk cache's freshness bound** (`max_age_secs` per entry).
