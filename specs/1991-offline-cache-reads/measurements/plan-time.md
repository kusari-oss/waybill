# Plan time (2026-12-22, main `924b71e41`, macOS arm64, go 1.27.5)

## Go telemetry ignores the environment (R5)

`env -i HOME=<empty> PATH=$PATH <setting> go version`, then count files. `<home>` is the empty `HOME`, `<dir>` a second empty directory:

| Setting | Files under `HOME` | Files in `<dir>` |
|---|---|---|
| none | 3 | — |
| `GOTELEMETRY=off` | 3 | — |
| `GOTELEMETRYDIR=<dir>` | 3 | 0 |
| `XDG_CONFIG_HOME=<dir>` | 3 | 0 |
| `GOTELEMETRY=off GOTELEMETRYDIR=<dir>` | 3 | 0 |

The 3 files are `Library/Application Support/go/telemetry/local/{upload.token, go@go1.27.5-…-<date>.v1.count, weekends}`. `go env GOMODCACHE` writes the same 3. `go env GOTELEMETRY` prints `local`, and `go env GOTELEMETRYDIR` prints `<home>/Library/Application Support/go/telemetry`, even with `GOTELEMETRYDIR=/x` set. On macOS only the child's `HOME` decides. That `XDG_CONFIG_HOME` works on Linux (`os.UserConfigDir`) is inference: it was not measured here.

## The build cache is removable (R5)

After one `go-opentelemetry` offline scan with its own `GOCACHE`: 1,369 files, 0 without user write permission, 0 directories without it. A copy was removed with `rm -rf` without error.

## The deps.dev gate gives the empty-cache document (R1)

`--offline`, the disk cache off (`WAYBILL_DEPS_DEV_NO_CACHE=1`), against the probe's `depsdev-*-cold-1` (disk cache on, empty directory), `check.py --pair`:

| Tree | CycloneDX | SPDX 2.3 | SPDX 3 |
|---|---|---|---|
| `spf13/cobra` | equal | equal | equal |
| `pallets/flask` | equal | equal | equal |
| `expressjs/express` | equal | equal | equal |

## C340 has been in no release

The row was added by `8eab5d732` (spec 1977, #2058). `git merge-base --is-ancestor 8eab5d732 v0.22.0` is false, and v0.22.0 is the latest release (`daf77d681`, 2026-12-16); later tags are nightlies. So C340 can change shape, as C345 did in spec 1986.

## Tests that read what changes

- **`git grep -l host-cache-facts -- waybill-cli/tests`:** `cargo_host_reads.rs`, `repository_document.rs`.
- **`WAYBILL_DEPS_DEV_CACHE_DIR` in tests:** `closure_ecosystem_identity.rs` only, a `--nix-closure` scan (which refuses `--offline`), online through a dead proxy. Unaffected.
- **`go` children in `waybill-cli/src`** (`git grep 'Command::new("go")'`, every hit read): `go_mod_graph.rs:90,132`, `mod_why.rs:813,906`, `warm_cache.rs:256,429`; `graph_resolver.rs:1820,1834` and `scratch.rs` are tests; `host_cache.rs::from_go_env` uses `run_bounded_program_in`.

## Tests that create a scratch root (T003, 2026-12-23)

A reverted experiment: under `#[cfg(test)]`, `scratch.rs::scratch_root` wrote the creating process's `NEXTEST_ATTEMPT_ID` (nextest runs one test per process) into the new root. `cargo nextest run -p waybill --no-fail-fast --color never --lib --bins` ran 6,664 tests: 6,664 passed, 8 skipped. It left 27 new roots, every one attributed:

```text
scan_fs::catalog::tag_consistency::s1703_every_emission_is_within_its_catalogers_tags
scan_fs::package_db::golang::graph_resolver::wiremock_integration::ladder_fall_through_with_404_proxy
scan_fs::package_db::golang::graph_resolver::wiremock_integration::ladder_step3_only_argo_fixture
scan_fs::package_db::golang::graph_resolver::wiremock_integration::step1_real_go_mod_graph_parity_simple_module
scan_fs::package_db::golang::graph_resolver::wiremock_integration::t031_gosum_fallback_triggers_on_step3_failure
scan_fs::package_db::golang::legacy::m774_tests::m774_determinism_across_runs
scan_fs::package_db::golang::legacy::m774_tests::m774_multi_workspace_merge_correctness
scan_fs::package_db::golang::legacy::m774_tests::m774_single_workspace_no_thread_spawn
scan_fs::package_db::golang::legacy::m774_tests::m774_summary_log_fires_once_per_read
scan_fs::package_db::golang::legacy::m774_tests::m774_worker_panic_fails_fast
scan_fs::package_db::golang::legacy::tests::read_finds_nested_go_project
scan_fs::package_db::golang::legacy::tests::read_links_every_main_module_to_a_shared_stdlib
scan_fs::package_db::golang::legacy::tests::read_links_tool_directive_to_main_module_end_to_end
scan_fs::package_db::golang::legacy::tests::read_records_every_go_sum_that_declares_a_shared_module
scan_fs::package_db::golang::legacy::tests::s1974_a_workspace_member_requirement_is_not_an_entry
scan_fs::package_db::golang::legacy::tests::walker_reads_underscore_and_dot_modules_but_not_testdata_caches_or_tool_homes
scan_fs::package_db::golang::legacy::tests::walker_skips_testdata_subtree
scan_fs::package_db::golang::legacy::tests::walker_still_finds_legitimate_project_roots
scan_fs::package_db::golang::mod_why::m1154_gomemlimit_tests::m1154_a_resolved_limit_reaches_the_go_child_env
scan_fs::package_db::golang::mod_why::m1154_gomemlimit_tests::m1154_no_resolved_limit_leaves_the_child_env_untouched
scan_fs::package_db::golang::scratch::tests::module_mode_inserts_modfile_after_the_subcommand_and_copies_go_sum
scan_fs::package_db::golang::scratch::tests::s1990_a_go_childs_environment_follows_the_gate
scan_fs::package_db::golang::scratch::tests::workspace_mode_sets_gowork_and_copies_go_work_sum
scan_fs::repository::clean::tests::s1977_a_repository_filter_program_is_not_run
scan_fs::repository::clean::tests::s1977_mode_and_symlink_changes
scan_fs::repository::clean::tests::s1977_the_controls_agree_with_git_status
scan_fs::repository::git::tests::s1977_an_allowed_call_runs_with_its_input
```

By module: `golang::legacy::tests` 8, `golang::legacy::m774_tests` 5, `golang::graph_resolver::wiremock_integration` 4, `repository::clean::tests` 3, `golang::scratch::tests` 3, `golang::mod_why::m1154_gomemlimit_tests` 2, `repository::git::tests` 1, `catalog::tag_consistency` 1.

- **Thread names would not do:** a first run recorded them, and 17 of the 27 were created on unnamed worker threads.
- **Backtraces would not do either:** a second run recorded them; those 17 came from `go_mod_graph::run_go_mod_graph`'s worker thread, whose backtrace has no test frame.
- **Not only Go:** the `repository` and `catalog` tests reach the scratch root through `scratch_subdir` (spec 1977's filter programs).

## Go's telemetry mode file (implement time, T015)

`go telemetry off` with an empty `HOME` writes one file, `Library/Application Support/go/telemetry/mode` (`off 2026-12-23`). After it, `go version`, `go env GOMODCACHE` and `go list all` (`GOPROXY=off`) write nothing more: 1 file before, 1 after, 2 s later. A hand-written mode file reading just `off` behaves the same (`go env GOTELEMETRY` prints `off`; 1 file after the same three commands).
