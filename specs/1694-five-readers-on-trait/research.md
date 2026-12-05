# Research: five readers on the interface

Read from `main` at `9eddd9d5`. Items that need a run are phase 1 tasks and are marked.

## R1. Entries produced during the walk

rpm_file and ipk_file call `ctx.push(reader, entry)` from their file callbacks (`rpm_file.rs:274`, `ipk_file.rs:85`, `:100`). The walk collects them per reader and `SharedWalker::finish` returns the map; the pilot removes the two vectors by hand (`package_db/mod.rs:3054`).

**Decision**: `finalize_all` takes that map. For each cataloger it removes the cataloger's vector and, after a successful `finalize`, puts it in front of the entries `finalize` returned. The two catalogers' `finalize` return an empty output.

**Rationale**: the reader code is untouched, so entry order within a reader cannot change. The sink is also where `repo report`'s census counts emitted entries (`walk_registry/walker.rs:358`); moving the entries into reader state would zero those counts.

**Consequences**: a cataloger that fails loses its walk-time entries too, which is the rule for everything else it returns. A reader not on the interface that pushes (none after this slice) keeps its vector in the map, which the pilot still returns for such a caller.

**Alternatives**: push into registration state and return from `finalize` (census counts lost; two readers edited); a new trait method (24 implementations gain a default they never use).

## R2. The distribution version

`read_all` reads it from the scanned tree's `os-release` (`package_db/mod.rs:1731`), records a missing-field diagnostic when absent, and passes it to dpkg, apk, alpm, rpm and to `rpm_file::registration`.

**Decision**: `CatalogContext` gains `distro_version: Option<&str>`. Callers set `None`. `read_all` runs the pilot with `CatalogContext { distro_version, ..*ctx }`. The comment on the field says who fills it.

**Alternatives**: rpm_file reads `os-release` itself (a second read of the same file, and a second place to keep in step with the diagnostic); computing it where the context is built (three call sites, and `read_all`'s own use would then need the context's value too: a larger change than this slice).

## R3. The fallback walk

yocto and golang are given `None` instead of an empty list, and then walk the tree themselves (`package_db/mod.rs:1917`–`1930`, `:2032`).

**Decision**: keep it exactly. Each cataloger's `finalize` builds the same `Option` from its paths. FR-011 allows removal only on evidence, and this slice does not need it.

**Phase 1 task**: `measurements/fallback-walk.md` states when the second walk finds something the shared walk did not (candidates: depth beyond the shared walk's limit of 16; directories the shared walk skips and the reader's own walk does not), with one tree where it runs.

## R4. Configuration and the environment

| Variable | Read at | Set by | This slice |
|---|---|---|---|
| `WAYBILL_MAX_RPM_BYTES`, `WAYBILL_RPM_DISTRO` | `package_db/mod.rs:1888`, `:1893` | `scan_path` from its own arguments (`scan_fs/mod.rs:580`–`585`), every scan | read in `context.rs` into `ctx.rpm` |
| `WAYBILL_NO_GO_PROXY_FETCH`, `WAYBILL_WARM_GO_CACHE_MODE`, `WAYBILL_WARM_GO_CACHE_CONCURRENCY` | `golang/legacy.rs:1850`, `:1870`, `:1884` | the scan command, from flags | read in `context.rs` into `ctx.go` |
| `WAYBILL_OFFLINE` | `golang/graph_resolver.rs:1174` | `--offline` | stays: measured in phase 1 to be a deliberate safety net ORed with a parameter (`measurements/environment.md`); the cargo reader does the same |
| `WAYBILL_GO_MOD_WHY_BUDGET_MS`, `WAYBILL_GO_PROXY_FETCH_BUDGET_MS`, `WAYBILL_NO_GO_MOD_WHY` | golang | nothing in the tree; set by hand | stay: tuning knobs with no flag |
| `GOPROXY`, `GOPRIVATE`, `GOWORK`, `GOMODCACHE`, `GOPATH`, `GOMEMLIMIT`, `HOME` | golang | the user's Go environment | stay: they are Go's |
| `WAYBILL_TEST_EXPECT_CGROUP_LIMIT` | golang tests | tests | stay |

**Decision**: the rule is spec 1690's: a cataloger does not read a variable that a flag or `scan_path` sets. `GoOptions { no_proxy_fetch, warm_cache_mode, warm_cache_concurrency }` and `RpmReaderConfig` join the context. FR-009 is reworded to say this.

yocto, pants_go and ipk_file read no environment variable (`IpkReaderConfig::default()` is passed today).

**Phase 1 task**: `measurements/environment.md` records each moved variable's accepted spellings from the code and one run each, including whether a hand-set value survives `scan_path` (spec 1690 measured that gradle's does not).

## R5. Values later steps read

| Fact | Type | Kind | Taken by |
|---|---|---|---|
| `golang-scan-signals` | `GoScanSignals` | internal | `read_all` at the line `golang::read` returns today; it distributes the fields as now (`:2051`–`:2092`, `:2405`, `:2473`) |
| `pants-go-build-files` | `Vec<PathBuf>` | internal | `read_all` → `DbScanResult.pants_go_build_files` |

Both are always returned. Splitting the signals into document facts (each already has a row) is left for the per-cataloger document work (#1485).

## R6. pants_go's two halves

The walk collects BUILD paths for the later enrichment step; `pants_go::read(root, exclusions)` is a separate call that emits the toolchain-pin entry from `pants.toml` (`package_db/mod.rs:1995`).

**Decision**: one cataloger. `finalize` returns `read`'s entries and the paths fact; `read_all` takes the entries on the line it calls `read` today. `pants_go::enrich` stays a later pass, as `installed_lib::resolve` did in spec 1693.

## R7. Order

Finalize order: appended to `BUILTIN_CATALOGERS` after cmake as yocto, pants_go, golang, rpm_file, ipk_file, the order `read_all` runs or takes them today (`:1932`, `:1995`, `:2037`, `:2157`, `:2158`). None declares an input.

Output order: all five join `PINNED_CATALOGERS`; registrations stay at their positions in `build_pilot_registry`.

What changes: yocto, pants_go and golang now run inside the pilot, before the readers `read_all` runs between the pilot and their old positions. **Phase 1 task** (FR-001): list those readers and confirm none writes anything the three read.

## R8. `covers()`

Read from the baseline documents in phase 1. Expected from the code: yocto `generic`; pants_go `generic`; golang `golang`; rpm_file `rpm`; ipk_file `opkg`.

## R9. Timing (SC-007)

**Phase 1 task**: median of three scans of the largest Go corpus target at the base commit, with the Go caches warm and `--offline`, recorded in `measurements/timing.md` with min and max; repeated on the branch. The criterion is that the branch median lies within the base runs' min–max range, or the difference is explained.
