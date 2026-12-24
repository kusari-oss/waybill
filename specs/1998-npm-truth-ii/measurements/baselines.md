# Baselines (T001–T004)

Main `a1e1f7d`, debug build, macOS arm64, 2026-12-23.

- **T001:** the suite on main's tree: spec 1997's gate ran on its head before the mutation-results commit, which added only `specs/` files and a test case in `tests/beam_readers.rs`: `Summary [ 155.123s] 12047 tests run: 12047 passed, 63 skipped`; names in `tests-base.txt` (the added test case is the one name not listed). Main's CI at `a1e1f7d`: checked at T017.
- **T002:** `specify-time.md` is the probe on `$B`.
- **T003, census:**
  - directories with two or more npm-family lockfiles: **none** in `waybill-cli/tests/fixtures` or the fixtures cache;
  - documents with the `workspace member; no lockfile-resolved version` reason: 36 committed (`cataloger_errors/v1-lockfile.*` and eleven `post_move_reader_fixes/npm-*` cases, three formats each) and the `npm-express` corpus golden (3 files). In each the project has no lockfile that was read (a v1 lockfile is not read; express commits none), so its role is standalone;
  - corpus and quality npm targets: `npm-express`, `pants-example-javascript` (corpus); `npm-express`, `pnpm-vue-core`, `yarn-guac-visualizer` (quality).
- **T004, tests:** `unresolved_reason_universal.rs` and `walk.rs` unit tests pin the member string; `js_lock_truth.rs`, `scan_npm.rs`, `optional_dep_error_paths.rs` use aliases; the `include_dev` unit tests in `package_lock.rs`, `pnpm_lock.rs`, `walk.rs` and `scan_fs/mod.rs`.
