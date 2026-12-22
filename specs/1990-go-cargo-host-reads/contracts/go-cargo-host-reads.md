# Contract: Go and cargo host reads

What a second component can observe: the CLI, the stderr warning, and the documents in all three formats.

## CLI

```text
waybill sbom scan --go-host-cache      # new
waybill sbom scan --cargo-host-cache   # spec 1988; now also gates online `cargo metadata`
```

- **`--go-host-cache`:** off by default.
  - **With it,** a directory scan uses the host's Go module cache, in waybill's own walk and in the `go` subprocesses. The cache is `go env GOMODCACHE` when `go` is on PATH, otherwise `$GOMODCACHE`, else `$GOPATH/pkg/mod`, else `~/go/pkg/mod`.
  - **Without it,** neither waybill nor any `go` child the scan runs reads or writes the host's module cache, and no `go` child reads Go's configuration file (`GOENV=off`).
  - **An image scan** ignores the flag.
- **`--warm-go-cache=per-workspace`:** without `--go-host-cache`, it fills the scan's own module cache, which is removed with the scan, not the host's.
- **`--cargo-host-cache`:** besides spec 1988's reads, an online scan runs `cargo metadata` only with it.

## Invariants

1. **One document per commit (FR-001, FR-002, FR-006).** Without the opt-ins, two scans of one tree, offline or online, with different `HOME`, `GOMODCACHE`, `GOPATH` or `CARGO_HOME`, give equal documents after masking serial numbers and timestamps.
2. **Images (FR-005).** An image scan's document does not depend on the scanning host's module cache or cargo home, with or without the opt-ins. A module cache inside the image is the image's own and is read.
3. **Recorded (FR-007).** Under an opt-in, every component that took a fact from the host carries C345 naming `go-module-cache` or `cargo-home`, a cache-relative `from` or the command, and what it decided. No absolute host path appears.
4. **Told, not recorded (FR-009).** Without `--go-host-cache`, when a host module cache exists and a Go module was read, stderr carries one warning naming the flag. The document is the same whether or not the cache exists.

## Documents

**A module whose requires came from the host's cache, under `--go-host-cache`:**

```json
{"name": "waybill:management-source",
 "value": "[{\"decided\":[\"dependencies\"],\"from\":\"cache/download/example.invalid/waybill-fixture-dep/@v/v1.0.0.mod\",\"source\":\"go-module-cache\"}]"}
```

**A module `go mod why` found not needed, under `--go-host-cache`:** `waybill:build-inclusion` `not-needed`, with C345 `{"source": "go-module-cache", "from": "go mod why", "decided": ["build-inclusion"]}`.

**The same tree without the flag:** today's empty-host document (`waybill:go-transitive-source` `go-sum-fallback`, C104 `partial`), and no C345.

**An online cargo scan without `--cargo-host-cache`:** no `cargo metadata`. A declared-optional dependency that the manifest closure does not settle carries C199 `absent-no-cargo-host-cache`.

SPDX 2.3 and SPDX 3 carry C345 and C199 as annotations, as today.
