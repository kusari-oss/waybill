# The slice (spec 1689, FR-001)

**Read from the code at `main` `5afd75d2` (v0.20.0), 2026-12-04, before any change.** Line numbers are `waybill-cli/src/scan_fs/package_db/mod.rs` at that commit.

## The 24 readers that finalize inside `run_shared_walker_pilot`

**In the slice (15).** For every one of them:
- its sole output is `Vec<PackageDbEntry>`;
- its `registration`, `extract_*` and `finalize` each have exactly one caller outside its own module, all three in the pilot (`grep -rnE '\b<reader>::(finalize|read|registration|extract_paths|extract_marker)\(' waybill-cli/src waybill-cli/tests`);
- no `std::env` read anywhere in its module (`grep -rn 'env::var\|std::env::'`: 0 hits in each; for nix, in `nix/mod.rs` and `nix/lockfile.rs`, the flake.lock reader's two files);
- no `static`, `thread_local!` or shared `Mutex` other than its own walker state and `OnceLock` regex caches;
- its splice in `read_all` is a bare `out.extend(std::mem::take(&mut shared_pilot.<reader>))`, with nothing between the pilot and the splice touching its entries;
- on unreadable input it logs and skips inside `finalize`, and returns what it could read (it cannot fail: the return type is not a `Result`).

| Reader | `finalize` takes, besides walker state | Registration position (of 31) | Splice line |
|---|---|---|---|
| erlang | `include_dev`, `exclude_set` (both ignored) | 2 | 2327 |
| scala | `rootfs`, `include_dev`, `exclude_set` (last two ignored) | 3 | 2342 |
| kotlin_dsl | `include_dev`, `exclude_set` (ignored) | 8 | 2217 |
| gem | `rootfs`, `include_dev`, `exclude_set` (`rootfs`, `exclude_set` ignored) | 10 | 2251 |
| nuget | `rootfs`, `exclude_set` (ignored) | 13 | 2232 |
| pants_shell | `rootfs`, `exclude_set` (ignored) | 15 | 1959 |
| cocoapods | `rootfs` | 17 | 2279 |
| composer | `rootfs`, `exclude_set` | 18 | 2287 |
| dart | `rootfs`, `include_dev` | 19 | 2295 |
| nix (flake.lock) | nothing | 20 | 2300 |
| elixir | `rootfs` | 21 | 2311 |
| swift | nothing | 22 | 2224 |
| vcpkg | `rootfs` | 23 | 2263 |
| conan | `rootfs` | 24 | 2265 |
| bazel | `rootfs` | 27 | 2258 |

**Out of the slice (9), and why:**

| Reader | Reason |
|---|---|
| haskell | returns `(entries, Option<HaskellParseSummary>)` |
| pip | followed by `collect_record_owners`; its `RecordOwners` feed the Go binary reader |
| cargo | returns `Result<CargoReadOutput, CargoError>`; the error is fatal; reads `WAYBILL_OFFLINE`, `WAYBILL_DEEP_HASH`, `WAYBILL_CARGO_METADATA_TIMEOUT_SECS` |
| gradle | takes `&mut ScanDiagnostics`; reads six `WAYBILL_GRADLE_*` variables |
| npm | returns `Result<_, NpmError>` |
| pants_jvm | returns a resolve-summary part |
| git_submodule | returns coverage and directories; runs `git` |
| installed_lib | returns records, not entries |
| cmake | takes the submodule reader's directories and `include_vendored` (from the environment) |

None of the expected 15 left the slice, so the stop rule (more than 5 removed) did not apply.

## Is registration order observable? (T002)

- `SharedWalker` iterates `registry.registrations()` for each file and directory (`walk_registry/walker.rs:98`, `:220`) and calls every matching callback. Each callback writes only its own reader's state, so the order of callbacks for one path has no effect on any reader's result.
- Nothing in `report/` reads the registration order; the census records paths and skips, not readers.

**Finding:** not observable in any output. It is kept exactly anyway: each migrated reader is registered at the position above, through `pinned(..)`.

## Finalize order

Before: each reader finalized at its own point in the pilot, interleaved with readers outside the slice. Now the 15 finalize together, in their previous relative order, right after the walk and before haskell. Their entries reach the output at the same lines as before. The order of log lines from different readers can differ (spec, Edge Cases); their content and level do not (the malformed-manifest baseline compares sorted warnings).

## What a new reader needs (FR-015, SC-005)

The synthetic cataloger in `scan_fs/catalog/testing.rs` reaches `read_all`'s result (entries, a resolved component with a relationship, and path claims) with **no production file edited**: tests pass it to `read_all_with` after the built-in list. A real new reader of this kind needs its own module and one line in `scan_fs/catalog/builtin.rs`.

## `SharedPilotOutput` (SC-006)

38 fields before; 15 removed and 1 added (`catalog`): 24 now.

## Follow-ups recorded (SC-010)

- #1483: https://github.com/kusari-oss/waybill/issues/1483#issuecomment-7418416352
- #1833: https://github.com/kusari-oss/waybill/issues/1833#issuecomment-7418416847
- #1834: https://github.com/kusari-oss/waybill/issues/1834#issuecomment-7418417289
- #1484: https://github.com/kusari-oss/waybill/issues/1484#issuecomment-7418417667
- #1485: https://github.com/kusari-oss/waybill/issues/1485#issuecomment-7418418160
