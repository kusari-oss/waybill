# Contract: Stack snapshot retrieval (FR-007, research R4–R6)

| Step | Rule | On failure |
|---|---|---|
| Input | `completed.url`, `completed.sha256`, `completed.size` of the lock's first snapshot. | No URL or no sha256: `snapshot-unreachable` (detail `lock-incomplete`). |
| Cache read | `<root>/<sha256>.yaml`; `root` = `$WAYBILL_STACK_SNAPSHOT_CACHE` or `~/.cache/waybill/stack-snapshots`. Digest re-verified on read. | A mismatching entry is deleted and treated as a miss. |
| `--offline` | Cache read only. | Miss: `offline`. |
| Scheme | `https` only. | `snapshot-unreachable` (detail `scheme`). |
| Request | One blocking GET, timeout `--nixpkgs-timeout-secs`. | `snapshot-unreachable`. |
| Size | Body ≤ `size` (≤ 16 MiB when no size is recorded); aborted when exceeded. | `snapshot-unreachable` (detail `size`). |
| Verify | sha256(body) == lock sha256, and length == size. | `snapshot-sha256-mismatch`; nothing is parsed or cached. |
| Cache write | Atomic (temp + rename). A write failure is logged, not fatal. | — |
| Parse | `serde_yaml`, reading only `resolver.compiler`, then top-level `compiler`. | `snapshot-names-no-compiler`. |
| Release | `ghc-X.Y.Z` → `GhcRelease`. | `release-unparseable`. |

At most one request per distinct sha256 per scan. Nothing from the snapshot is executed, and only the compiler key is read (non-boot package lists are out of scope).

Tests: a `SnapshotSource` stub, which counts calls, serves the good body, a wrong-digest body, a wrong-length body, an oversized body, and a failure. The real `HttpSnapshotSource` refuses `http://` without a request; this is why a local HTTP server cannot serve the tests. `--offline` makes zero calls, and so does a cache hit. The capped body reader is unit-tested over an in-memory `Read`. Integration tests use a seeded cache under an `https://waybill-fixture.invalid/` URL, so any request would fail.
