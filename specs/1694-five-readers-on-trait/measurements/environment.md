# Environment variables the five read (FR-004)

Derived with `grep -rhoE 'env::var(_os)?\("[A-Z0-9_]+"'` over the five readers' files and `package_db/mod.rs`, at `9eddd9d5`.

| Variable | Read at | Set by | Accepted | This slice |
|---|---|---|---|---|
| `WAYBILL_MAX_RPM_BYTES` | `package_db/mod.rs:1888` | `scan_path`, from `--max-rpm-bytes`, set or removed on every scan (`scan_fs/mod.rs:579`–`:582`) | an integer above 0; anything else means the default | moves to the context |
| `WAYBILL_RPM_DISTRO` | `package_db/mod.rs:1893` | `scan_path`, from `--rpm-distro`, set or removed on every scan (`scan_fs/mod.rs:583`–`:586`) | any non-empty string | moves to the context |
| `WAYBILL_NO_GO_PROXY_FETCH` | `golang/legacy.rs:1850` | the scan command, from a flag (`cli/scan_cmd.rs:3561`) | any value that is not empty and not `0` | moves to the context |
| `WAYBILL_WARM_GO_CACHE_MODE` | `golang/legacy.rs:1870` | the scan command (`cli/scan_cmd.rs:3549`) | `per-workspace`, `offline-inhibited`; anything else is off | moves to the context |
| `WAYBILL_WARM_GO_CACHE_CONCURRENCY` | `golang/legacy.rs:1884` | the scan command (`cli/scan_cmd.rs:3553`) | an unsigned integer; anything else means 4 | moves to the context |
| `WAYBILL_OFFLINE` | `golang/graph_resolver.rs:1174` | `main.rs:383` from `--offline`; `report/mod.rs:75` | set at all | **stays** (below) |
| `WAYBILL_GO_MOD_WHY_BUDGET_MS`, `WAYBILL_GO_PROXY_FETCH_BUDGET_MS`, `WAYBILL_NO_GO_MOD_WHY` | golang | nothing in the tree | | stay: no flag sets them |
| `GOPROXY`, `GOPRIVATE`, `GOWORK`, `GOMODCACHE`, `GOPATH`, `GOMEMLIMIT`, `HOME` | golang | the user's Go environment | | stay |
| `WAYBILL_TEST_EXPECT_CGROUP_LIMIT` | golang tests | tests | | stays |

yocto, pants_go and ipk_file read none.

## `WAYBILL_OFFLINE` stays in the graph resolver

The plan (research R4) had it move. The read is `offline || env::var("WAYBILL_OFFLINE").is_ok()`, and the comment above it says why: it is a safety net "so any call site that hard-codes `false` still respects the user's intent". Removing it would make `--offline` depend on every caller passing the value, which is the failure the net exists for. The cargo reader, already on the interface, reads the same variable the same way (`cargo.rs:2276`). So five variables move, not six, and FR-009 and research R4 are corrected. Threading `--offline` through both readers is one change for a later slice.

## A hand-set rpm variable

`sbom scan` sets or removes both rpm variables from its own arguments on every scan, so a value set by hand has no effect there (as spec 1690 measured for gradle's). `repo report` builds its context without setting them, so a hand-set value does take effect there. Reading both in `catalog/context.rs`, after `scan_path` has set them, keeps both behaviours.

## Checks

`tests/five_readers.rs::the_rpm_settings_are_unchanged` scans the package-files tree with `--max-rpm-bytes 64` (the `.rpm` is skipped, one WARN) and with `--rpm-distro waybillfixture` (the PURL's namespace and `distro` qualifier change); `package_files_inside_an_archive_are_unchanged` does the cap for the inner scan. All are saved baselines.
