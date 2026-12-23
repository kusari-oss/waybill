# Research: offline cache reads (spec 1991)

All facts below were read from the code at `924b71e41` or measured on this machine (macOS arm64, go 1.27.5) on 2026-12-22. Measurements are in `measurements/specify-time.md` and `measurements/plan-time.md`.

## R1. The deps.dev gate: the disk cache is off for an offline scan without the flag

- **Today:**
  - `scan_cmd.rs` (line 437) builds the deps.dev source with `.with_disk_cache(!args.enrich_no_cache, args.enrich_cache_max_age)` on every scan.
  - `depsdev_source.rs::fetch_results` reads the disk cache before the network "even under `--offline`" (line 392), then counts the misses as unqueried.
  - `enrich_components` returns at once when `source.offline && !source.disk.is_enabled()` (line 903).
- **Decision:** a new flag, `--deps-dev-offline-cache`. The disk cache is enabled when `!args.enrich_no_cache && (!offline || args.deps_dev_offline_cache)`.
  - **Offline without the flag:** the source has no disk cache, so the existing early return applies: the phase does nothing.
  - **Online:** unchanged (FR-003).
  - **Offline with the flag:** today's behaviour, plus the record (R2).
- **Measured (plan-time.md):** offline scans of `cobra`, `flask` and `express` with the disk cache off (`WAYBILL_DEPS_DEV_NO_CACHE=1`) equal the scans with an enabled but empty cache, in all three formats. So the gate gives exactly the empty-cache document (FR-001).
- **The name:**
  - it says what it permits: reading deps.dev's cached answers offline;
  - `--enrich-cache-max-age` and `--enrich-no-cache` stay as they are;
  - ClearlyDefined is not affected (it returns before any lookup offline), so the flag is deps.dev's, not `--enrich-*`'s.
- **Alternatives:**
  - a check inside `fetch_results`: it would leave the source half-enabled offline, with the early return unreachable;
  - reusing `--enrich-cache-max-age`: it bounds freshness, it does not grant offline use.

## R2. The record: C340 `{"cache": "deps-dev", "fields": [...], "fetched": "<RFC 3339>"}`

- **Today:** a disk hit becomes `LookupResult::from_answer(record)`, inserted into the in-memory cache. `DepsDevDiskCache::get` returns the record only, though each entry stores `fetched_at` (Unix seconds) and `max_age_secs`.
- **Decision:**
  - `get` also returns `fetched_at`;
  - `fetch_results` returns, beside each result, the `fetched_at` of a disk hit when the source is offline;
  - the in-memory cache keeps it, so the second enrichment pass, which the in-memory cache serves, records it too;
  - after `apply_version_info`, `enrich_components` adds a C340 element to the component, naming the fields the answer changed: `licenses` when a licence was added, `external-references` when a reference was added, and `deps-dev-match` always, since the match is set from the answer.
- **`fetched`:** RFC 3339 UTC to the second (`chrono`, already a dependency), from the entry's `fetched_at`. It is a fact about the answer, not the scan, so `WAYBILL_FIXED_TIMESTAMP` does not apply to it.
- **Only offline under the flag:** online, a fresh cached answer is the answer deps.dev gives within its own `max-age`, which is out of scope (FR-003).
- **C340 becomes an array** (data-model): one component can now take facts from two host caches. For example, a crates.io crate scanned with both `--cargo-host-cache` and `--deps-dev-offline-cache`. C340 has been in no release (it arrived in spec 1977, after v0.22.0), as C345 was when spec 1986 made it an array. The spec 1988 writers (`git_checkout.rs`, `cargo/host_cache.rs::registry_src`) move to the shared helper.
- **Alternatives:**
  - C345 (rejected in clarify Q3);
  - a document-level summary: it would not say which components to discount.

## R3. Stack snapshots and nixpkgs package sets: unchanged

- **Decision (clarify Q1):** no code change. The probe's Stack and nixpkgs arms are the regression check (SC-003), and the corpus harness's pre-fetched caches keep the goldens as they are.

## R4. The identity corpus: unchanged

- **Decision (A3):** no code change. C332 names the commit. The probe's identity arm stays a control.

## R5. The `go` children's environment: a scan-scoped build cache, and a scan-scoped `HOME` for children that cannot reach the network

- **Measured at plan time (plan-time.md):**
  - **Telemetry follows `HOME`:** with go 1.27.5 on macOS, `go version` alone writes 3 files under `$HOME/Library/Application Support/go/telemetry` (`os.UserConfigDir()`). `GOTELEMETRY=off`, `GOTELEMETRYDIR=<dir>` and `XDG_CONFIG_HOME=<dir>` in the child's environment do not stop or move it, and `go env GOTELEMETRYDIR` follows `HOME`. On Linux `os.UserConfigDir()` honours `XDG_CONFIG_HOME`; that is inference, not measured here.
  - **The build cache:** 1,369 files after one `go-opentelemetry` scan, all user-writable, removed by `remove_dir_all` (a copy was removed cleanly). So a scan-scoped build cache needs nothing like `-modcacherw`.
  - **Cost:** +29% on `go-opentelemetry`'s offline scan (specify-time.md).
- **Decision (clarify Q5, revised by the plan-time question):** without `host_cache::allowed()`:
  - **every child** gets `GOCACHE=<scratch root>/gocache`;
  - **every child that cannot use the network** gets `HOME=<scratch root>/home`. That covers `go version`, `go env GOMODCACHE`, `go list` and `go mod why`, which run with `GOPROXY=off`, `GOFLAGS=-mod=mod` and a local module cache;
  - **the online fetchers** (`go mod graph`, `go mod download`) keep the user's `HOME`, for `~/.netrc` and git credentials.
  - **Not only `HOME` (analyze U1):** `os.UserConfigDir()` is `$XDG_CONFIG_HOME` when set on Unix, and `%AppData%` on Windows. So the isolation sets:
    - on Unix, `HOME` and `XDG_CONFIG_HOME=<scratch root>/home/.config`;
    - on Windows, `USERPROFILE`, `APPDATA` and `LOCALAPPDATA` under the scratch `home`.

    The Linux part is inference from Go's documentation, and a T011 case checks it on CI's Linux lane.

  With `allowed()`, everything stays as today.
- **Where:**
  - `golang/scratch.rs::GoScratch::apply` sets `GOCACHE`;
  - a new `GoScratch::isolate_home(cmd)` sets `HOME` for the offline children;
  - the `go version` probes and `host_cache::from_go_env` call the same helper;
  - children are classified by the call site, which knows whether it may reach the network: `mod_why.rs` and the probes are offline; `go_mod_graph.rs` and `warm_cache.rs` are online.
- **Inventory of `go` children** (`git grep 'Command::new("go")'` in `waybill-cli/src`, every hit read):

  | Site | Network | Change |
  |---|---|---|
  | `go_mod_graph.rs:90` (`go version`) | none | `HOME`, `GOCACHE` |
  | `go_mod_graph.rs:132` (`go mod graph`) | may | `GOCACHE` |
  | `mod_why.rs:813` (`go version`) | none | `HOME`, `GOCACHE` |
  | `mod_why.rs:906` (`go list`, `go mod why`) | none offline (`GOPROXY=off`); **may online** (corrected at implement time: `apply_offline_env` sets `GOPROXY=off` only offline) | `GOCACHE`; `HOME` offline only |
  | `warm_cache.rs:256` (`go version`) | none | `HOME`, `GOCACHE` |
  | `warm_cache.rs:429` (`go mod download`) | may | `GOCACHE` |
  | `host_cache.rs::from_go_env` (`go env GOMODCACHE`, spec 1990) | none | **runs only under the gate** (as built), with the user's `HOME`: `go env` reads the user's configuration file through it. Without the gate, `host_module_cache` uses the environment alone, so no child runs |

  `graph_resolver.rs:1820/1834` and `scratch.rs`'s are tests.
- **`from_go_env` (corrected at implement time):** with a scratch `HOME`, `go env GOMODCACHE` succeeds and reports `<scratch home>/go/pkg/mod`, which doesn't exist. That silenced spec 1990's warning: `go_cargo_host_reads`' `us1_an_offline_go_scan_reads_no_host_cache` failed. So without the gate, `host_module_cache` skips `go env` and uses the environment alone. The warning no longer sees a cache named only in Go's configuration file; the document never saw it.
- **Alternatives:**
  - `GOTELEMETRY=off` alone: measured, it does nothing;
  - running `go telemetry off`: it writes the user's own Go settings, the opposite of the goal;
  - a scratch `HOME` for every child: it breaks private-module fetches online (rejected at plan time).

## R6. Test hygiene: a per-test guard, placed where the measurement says (and a command-wide one)

- **Today:** `ScratchRootGuard` is held only by `scan_cmd::execute`. The roots left by a suite run hold no record of which test made them.
- **Decision:**
  - first measure which tests create the root: a `#[cfg(test)]` marker that `scratch_root()` writes into a new root, holding the creating thread's name, which is the test's path;
  - then add `let _guard = ScratchRootGuard::new();` to each test, or to the shared helper those tests already call;
  - after the change, a full suite run adds no root (SC-005).
- **Found at implement time (T015):**
  - **The guards cut the leftovers from 29 to 4 per full run,** and all 4 were production: `waybill repo report`, which runs the readers and so `go` children, holds no guard. The guard moved to `main`, around command dispatch, so every command has one. `scan_cmd`'s is kept and is harmless; a regression test, `us4_repo_report_leaves_no_scratch_directory`, fails on base.
  - **That left 2:** each was a removed root recreated by Go's telemetry uploader. Go starts it as a separate process; it outlives the `go` command and finds a fresh home every time. R5's scan home now carries Go's telemetry mode file set to `off`, which stops all of Go's writes there (measured, `plan-time.md`).
  - **Then 0** new roots in a full run (repeated, `baselines.md`).
- **Alternatives:**
  - an `atexit` hook: `libc` is a dependency only with `ebpf-tracing`;
  - putting the guard inside `EnvGuard::acquire`: it would remove a root that another test in the same process still uses, if tests ever share a process.

## R7. Predictions

- **Test documents and the corpus:** unchanged, because tests set `WAYBILL_DEPS_DEV_NO_CACHE=1` (`.cargo/config.toml`), so their deps.dev source never had a disk cache. The Stack, nixpkgs and identity code does not change. The `go` children's documents do not depend on the build cache or `HOME` (measured for the build cache; `HOME` is checked at implement time with the probe tree and `go-opentelemetry`).
- **Tests that change:**
  - tests asserting C340's object form: `waybill-cli/tests/cargo_host_reads.rs` and `repository_document.rs`, the two test files naming `host-cache-facts` (`git grep -l`). Each becomes an array of one element; their baselines gain the brackets only;
  - tests that warm a deps.dev disk cache and scan offline need the new flag. **Corrected at implement time:** two test files set `WAYBILL_DEPS_DEV_CACHE_DIR` (`git grep -l`, the whole output), not one. The plan-time census cut its output at 30 lines and missed the second.
    - **`closure_ecosystem_identity.rs`** runs a `--nix-closure` scan, which `--offline` refuses, online through a dead proxy. It is unaffected.
    - **`truthful_licences.rs`** (spec 1979) seeds a cache and scans `--offline`. Its three cached-licence tests failed until its seeded scans passed the flag (T009).
- **The quality corpus** (`HOME` isolated, `--offline`) **and the bench** (fresh runner, `--offline`): unchanged.
- **Timing:** the Go-heavy targets' offline scans are about 0.4 s slower on `go-opentelemetry`'s scale (R5). The bench's `go-module-medium` runs no `go` child offline, as `go-cobra` does not; checked at implement time.
