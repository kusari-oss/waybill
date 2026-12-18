# After (T018)

Branch binary at `35a3abf94` (debug), against main `2b5f7874e` (debug), on the same machine, Go 1.27.3, cargo 1.98.1, Nix 2.34.6.

## Trees (research R0, R4: the same probes)

`scan_probe.sh` with the branch: every tree is unchanged, `.git` included.
- **Main's writers:** `go.work.sum` (workspace, online and offline), `go.sum` (module with a missing line, offline), `Cargo.lock` (stale).
- **Main's controls:** every tree that main left unchanged.

`optin_probe.sh` with the branch: every tree is unchanged.
- **Main's writers:** `flake.lock` and `.git/index` (flake with an input and no lock, and with a stale lock), `go.work.sum` (`--warm-go-cache` in a workspace).
- **Main's controls:** Helm, and a flake with no inputs.

## Documents (SC-002)

Component sets, scopes, properties other than paths, dependencies and document properties were compared, main's probe output against the branch's:
- **Identical:** every Go case (workspace online and offline; the kubernetes module, complete and with a missing `go.sum` line, online and offline), both Nix flakes, Helm, and cache warming.
- **`cargo-stale-online`** (a lock staled by bumping the root package's version), differs:
  - **Main:** `cargo metadata` rewrote the lock during the scan, and the document came from the rewritten lock.
  - **Branch:** the lock is read as it is. That adds `waybill-fixture-stale@0.1.0`, the lock's own entry for the root at its old version, unreached, with graph completeness `partial`.
  - **Same as main offline:** a `--offline` scan of the same tree with main gives exactly the branch's components and completeness (`partial`, `orphaned-components-detected: 1 component(s) not reachable from root`), because `--offline` never runs `cargo metadata`.
  - **A lock missing a dependency** (the suite's `cargo-stale` case): its declared-optional dependency gets C199 `absent-lockfile-stale` (`read_only_scan.rs`, US2).

## Timing (`timing.sh`)

A default scan of the #2035 reproduction (kubernetes `hack/tools/golangci-lint`), with `go` on `PATH`, a fresh copy each run, alternating:

| | run 1 | run 2 | run 3 | median |
|---|---|---|---|---|
| main | 0.830 s (first, cold) | 0.420 s | 0.430 s | 0.430 s |
| branch | 0.437 s | 0.431 s | 0.451 s | 0.437 s |

The difference in medians, 7 ms, is within the runs' spread, so the scratch copies cost nothing measurable here.
