# Research: Go and cargo host reads (spec 1990)

Read-only surveys at main `fd362827d`. Line numbers are from that commit; re-read each site before changing it. Measurements: `measurements/specify-time.md`, `measurements/plan-time.md`.

## R1. The gate's plumbing

- **Today:** Go's options reach the reader explicitly. `scan_cmd` exports each flag to the environment, `catalog::context::go_options_from_env()` reads them once into `GoOptions` (`golang/legacy.rs` line 1653), and the cataloger passes `ctx.go` to `read_with_options` (line 3378). The `go mod why` classification (`package_db/mod.rs::apply_go_mod_why_classification`) and every `go` child's environment (`golang/scratch.rs::GoScratch::apply`) receive no context; they read `WAYBILL_OFFLINE` and `WAYBILL_NO_GO_MOD_WHY` from the environment.
- **Decision:**
  - **The flag:** `--go-host-cache` (`#[arg(long)]`, off). `scan_cmd` writes `WAYBILL_GO_HOST_CACHE` on every scan, as spec 1987 did for `WAYBILL_GRADLE_HOST_CACHE` (`scan_cmd.rs` line 401). The value is `1` only when the flag is given **and** the scan is a directory scan, so an image scan can never opt in (FR-005), however a reader reads it.
  - **`GoOptions.host_cache`:** read by `go_options_from_env`, with `GO_OPTIONS_OFF` false.
  - **The cataloger:** also checks `ctx.scan_mode == ScanMode::Path`, as spec 1988's cargo gate does.
  - **One helper,** `golang::host_cache::allowed()`, reads the variable for the two context-free sites (the classification and `GoScratch`).
- **Rationale:** the subprocess sites have no context, and Go already bridges its options through the environment (spec 1690). The directory-only condition lives where the scan mode is known, `scan_cmd`, so it holds everywhere.
- **Alternatives:**
  - threading the context into `apply_go_mod_why_classification` and `GoScratch` (dozens of call sites, including tests);
  - a process-wide `OnceLock` (a second channel beside the environment the Go code already reads).

## R2. waybill's own walk

- **Today:** `GoModCache::discover(rootfs)` (`golang/legacy.rs` line 91) adds `$GOMODCACHE` and `$HOME/go/pkg/mod`, then the caches inside `rootfs` (`root/go/pkg/mod`, `go/pkg/mod`, `home/*/go/pkg/mod`, `usr/local/go/pkg/mod`). It is called once per scan (line 2018).
- **Decision:** `discover(rootfs, host: bool)`. The in-root caches are always added; the host's only when `host`, found as `go` does (FR-004, A4). The caller passes `options.host_cache && scan_mode == Path`. The cache is found as follows:
  - **`go env GOMODCACHE`** when `go` is on PATH, which honours Go's configuration file (`go env -w`, `$GOENV`; analyze U1). It runs once per scan, bounded by a short timeout, and only under the gate;
  - **otherwise:** `$GOMODCACHE` if set and non-empty, else the first entry of `$GOPATH` (split by the OS path-list separator, `std::env::split_paths`) joined with `pkg/mod`, else `$HOME/go/pkg/mod`.
- **`WorkspaceContext.gomodcache`** (`graph_resolver.rs` line 1227) is informational and unused by the orchestrator (its own comment). It takes the same resolution, for consistency, behind the same condition.

## R3. The `go` subprocesses: a scan-scoped module cache

- **Today:** every `go` child that resolves modules goes through `GoScratch::apply` (`golang/scratch.rs` line 142): `go mod graph` (`go_mod_graph.rs` line 134), `go mod why` and `go list` (`mod_why.rs` line 910), and `go mod download` (`warm_cache.rs` line 431). `apply` already appends `-buildvcs=false` to `GOFLAGS`. Each child is a subdirectory of the per-scan `waybill-scratch-<pid>-<nonce>/`, which `ScratchRootGuard` removes when the scan ends.
- **Decision:** when `host_cache::allowed()` is false, `apply` sets:
  - **`GOMODCACHE`** to one scan-scoped directory, `<scratch root>/gomodcache`, shared by every child of the scan, so `--warm-go-cache` fills the cache `go mod graph` then reads (A1);
  - **`GOPATH`** to `<scratch root>/gopath`, so nothing under the host's `GOPATH` is read either: its `pkg/sumdb` lookup cache, for example;
  - **`-modcacherw`** appended to `GOFLAGS`: Go writes module-cache files read-only, and `ScratchRootGuard`'s removal would otherwise fail on them;
  - **`GOENV=off`:** no host Go configuration file reaches the child (analyze U1). Such a file can set `GOMODCACHE`, `GOPROXY`, `GOFLAGS` (for example `-mod=vendor`) or `GONOSUMDB`, any of which changes what `go` answers. The variables the scan itself sets (`GOFLAGS`, `GOPROXY=off` offline, `GOWORK`) still apply, since `GOENV=off` disables only the file.

  With the flag, `apply` sets none of these, and the children use the host's cache, as today.
- **`go version` probes** (`go_mod_graph.rs` line 90, `mod_why.rs` line 813): they read no module cache, so they are unchanged.
- **The result without the flag:**
  - **offline:** `go mod why`'s preflight (`go list all`) cannot resolve with an empty cache and `GOPROXY=off`, so the scan takes today's empty-host path (the probe's empty rows);
  - **online:** `go mod graph` and `go mod download` fetch from the network into the scan's cache. That is network, not host (Out of Scope), and costs time on a large graph. The time is measured at implement time on the probe, `go-cobra` and `go-opentelemetry` (analyze U2), and recorded with whether each finished within `go_mod_graph_timeout`.
  - **past the timeout:** `go mod graph` falls back to the next step (the module proxy, then `go.sum`), as it does today on any failure. C104's reason already names the degraded coverage, and the fallback is recorded there, not hidden. Whether the default timeout should change is decided from the measurement, and recorded here before the PR.
- **Alternatives:**
  - skipping the children without the flag (rejected in clarify, Q1);
  - one `GOMODCACHE` per child (`--warm-go-cache` would fill a cache `go mod graph` never sees).
- **Measured at implement time (T024, `measurements/after.md`):** online without the flag, whole scans took 2.3× (`go-cobra`) and 5.8× (`go-opentelemetry`) longer at the median than base with a warm host cache. The slowest was 17.7 s, within `go_mod_graph_timeout`'s 30 s, so the default timeout stays. No run fell back, and the graphs are base's.

## R4. `cargo metadata`

- **Today:** `cargo.rs` (around line 2334) skips `resolve_activated_deps_via_cargo_metadata` only when `WAYBILL_OFFLINE` is set:
  - a single-package workspace whose manifest closure is complete gets its activation from the manifest (#1302);
  - otherwise the activation is `Unknown(NoEvidenceReason::Offline)`.
- **Decision:** the subprocess runs only when the scan is online **and** `ctx.cargo.host_cache` holds; the branch reads the context it already has. Otherwise it takes the same two branches the offline skip takes.
  - **A new C199 value:** an online skip for want of the flag is `Unknown(NoEvidenceReason::NoHostCache)`, written `absent-no-cargo-host-cache`. Saying `absent-offline` on an online scan would be false. C199 is a closed wire vocabulary (`cargo.rs` line 177), so this is a format change: mapping row C199 gains the value.
  - **What the documents show:** with this, the default online and offline documents agree, except for C199's value where it is emitted (only for declared-optional dependencies without evidence; `optional_dep/cargo` emits none, because its manifest closure is complete). The spec's A2 and FR-006 state this exception, settled at analyze (I1).
- **Rationale:** A2. The flag already means "trust this host's cargo home".

## R5. The record (C345)

- **Today:** `package_db/mod.rs::add_management_records` (line 436) merges `(source, from, decided)` triples into C345. `decided` is ordered `version`, `scope`, `hashes`, `dependencies`.
- **Decision:**
  - **Go module-cache edges:** a module whose requires came from the host's cache (`waybill:go-transitive-source` `module-cache`) gets `{"source": "go-module-cache", "from": "cache/download/<escaped module path>/@v/<version>.mod", "decided": ["dependencies"]}`. `from` is relative to the cache root, and uses Go's case-escaping (`!x` for uppercase), as the file is named on disk.
    - **`dependencies`, not `edges`:** C345's existing word for "the component's dependency list, and so its outgoing edges" (spec 1987). Clarify's A3 said `edges`; the spec text takes `dependencies`, so one concept keeps one name.
  - **`go mod graph` edges, under the flag online:** `{"source": "go-module-cache", "from": "go mod graph", "decided": ["dependencies"]}`. The answer is the toolchain's, from the host's cache and the network together, so `from` names the command.
  - **`go mod why` verdicts under the flag:** a component whose `waybill:build-inclusion` was set from a verdict (`not-needed`, `test-only`) gets `{"source": "go-module-cache", "from": "go mod why", "decided": ["build-inclusion"]}`. `ProdNeeded` sets no state (FR-011 of milestone 112), so it records nothing.
  - **`cargo metadata` under `--cargo-host-cache`:** a crate whose lifecycle scope or activation came from it gets `{"source": "cargo-home", "from": "cargo metadata", "decided": ["scope"]}`.
  - **The helper:** `decided` gains `build-inclusion`, ordered after `dependencies`. The C345 mapping row lists the two new `source` values and the new `decided` value. Its parity extractor (SymmetricEqual over the JSON value) needs no change.
- **Alternatives:**
  - C340 (rejected in clarify, Q3);
  - an absolute cache path (Constraints: no host path in a document).

## R6. The warning (FR-009)

- **Decision:** after the Go reader runs, when `host_cache::allowed()` is false, the scan is a directory scan, at least one Go module was read, and the host's module cache (resolved as in R2) exists as a directory, waybill emits one `tracing::warn!`:

  > the host's Go module cache at `<path>` was not read; pass --go-host-cache to use it (the document then records what it contributed)

  It goes to stderr only. The document carries nothing about it (FR-009). For cargo the same applies to `--cargo-host-cache`, when an online scan skipped `cargo metadata` and a cargo home exists.
- **Rationale:** A5. The operator learns why the default document is thinner, and the document stays host-independent.

## R7. Tests and fixtures

- **New suite:** `tests/go_cargo_host_reads.rs`. It builds the probe's proxy, tree and warm cache at run time (git keeps no module zips), and the `docker save` image as `cargo_host_reads.rs` does. Each scan gets a fresh `HOME`, and `GOMODCACHE`, `GOPATH`, `GOENV` and `CARGO_HOME` are removed or set by the test.
- **Tests needing `go`** are skipped with the message `skipped: no go on PATH` when it is absent, as `go_build_inclusion.rs` does. A skipped test exercises nothing (analyze C1), so the close-out confirms from CI logs that they ran, not skipped, on at least the Linux lane, and records which lanes have `go`.
- **The cargo stories:** `optional_dep/cargo` copied out, scanned online with an empty `HOME` and with a `CARGO_HOME` holding the crates. The default case (no flag means no subprocess) needs no cargo home.
  - **The positive case is local only** (analyze A1): building a populated cargo home needs the network once, so it runs only when one is supplied (`WAYBILL_TEST_CARGO_HOME`), and is skipped with a message otherwise. No CI lane sets the variable.
  - **So its mutations** (C345 `cargo-home`, the gate run without the flag) are run locally with the variable set, which `mutations.md` records.
- **Existing tests that warm a module cache:** 25 test files name one (`plan-time.md`). The full-suite census finds the ones that depend on it, and they get `--go-host-cache`, as spec 1988 did for its cargo tests. `apply_fake_home_env` already isolates `GOPATH`, `GOMODCACHE` and `CARGO_HOME`.

## R8. What changes, and where (`measurements/plan-time.md`)

- **Committed baselines:** predicted unchanged. The census's three host-dependent trees (`cbom_go/source`, `project_discovery/polyglot_nested_independent`, `split_modes/two_dir_polyglot/services/worker`) had their baselines made with a fake `HOME`. Tests that warm a cache on purpose change only by needing the flag.
- **Public corpus:** the Go goldens hold the empty-cache profile, so they are predicted unchanged. No cargo target scans online.
- **Quality corpus:** isolated, so predicted unchanged on every target.
- **Bench:** `go-module-medium` and `cargo-workspace-medium` are byte-identical with an empty and a warm `HOME`, so predicted unchanged.
- **Docs:** `docs/ecosystems.md` (Go and cargo), `sbom-format-mapping.md` (C345, C199), `CHANGELOG.md`, `docs/development/spec-notes.md`, and the `--warm-go-cache` help text (it fills the scan's cache unless `--go-host-cache`).
