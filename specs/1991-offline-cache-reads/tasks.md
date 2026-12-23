# Tasks: An offline scan's document depends only on the tree and on what the tree pins, unless the operator opts in to a cache whose answers the tree does not pin; what a cache contributes is recorded; and an offline scan writes nothing of Go's into the scanning user's home directory (spec 1991)

**Input**: `specs/1991-offline-cache-reads/`: spec, plan, research R1–R7, data-model, contracts/offline-cache-reads.md, quickstart, and measurements (`cache-probe.sh`, `cdxdiff.py`, `gocache-times.txt`, `specify-time.md`, `plan-time.md`).
**Tests**: included. Each story's tests come first, and fail before its change.

**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --lib --bins --test offline_cache_reads <touched test files>`, plus `cargo clippy --workspace --all-targets`.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. It is also the census of byte-compared baselines. Regenerate a failing baseline only by its test's name, explain it with `check.py`, and keep it until T029.
- **Predictions:** from the base binary's output against the head's.
- **The gate:** once, at the end.

**Working rules:**
- Research line numbers come from read-only surveys at `924b71e41`; re-read each site before changing it.
- Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`.
- Never pipe a check through `head`.
- Rebuild `target/debug/waybill` before scanning with it, and never while a suite runs.
- Unit-test modules that `.unwrap()` carry `#[cfg_attr(test, allow(clippy::unwrap_used))]`.
- **Every scan in a test or probe** sets `HOME` to a fresh directory, and sets or removes `WAYBILL_DEPS_DEV_CACHE_DIR`, `WAYBILL_DEPS_DEV_NO_CACHE`, `WAYBILL_STACK_SNAPSHOT_CACHE`, `WAYBILL_NIXPKGS_CACHE`, `WAYBILL_IDENTITY_CACHE_DIR`, `GOMODCACHE`, `GOPATH`, `GOCACHE`, `XDG_CACHE_HOME` and `XDG_CONFIG_HOME` (a fresh directory, checked afterwards; analyze U2).
- **A deps.dev arm** is compared within one hour of its warm-up: the cache's freshness bound (research R1).

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Keep main's binary (`924b71e41`, `<scratch>/m1991/waybill-main`) as `<scratch>/m1991/waybill-base`. Run `specs/1991-offline-cache-reads/measurements/cache-probe.sh` on it, with the nixpkgs arm on `moat` and `slack-web` (as `specify-time.md` records). Record the commit, the probe's output and each arm's `cdxdiff.py` summary in `specs/1991-offline-cache-reads/measurements/before.md`.
- [X] T002 [P] Copy `specs/1990-go-cargo-host-reads/measurements/check.py` to `specs/1991-offline-cache-reads/measurements/check.py` with `BASE = "924b71e41"`, and teach it this spec's change kinds. Each is reported as a note, never a failure:
  - a C340 element with `cache` `deps-dev`;
  - C340 going from one object to an array holding that same object.

  Add a control for each, plus a control that a changed `fields` or `fetched` inside an existing element still fails. Keep every control passing.
- [X] T003 [P] Measure which unit tests create the scratch root (research R6), as a reverted experiment:
  - in `waybill-cli/src/scan_fs/package_db/golang/scratch.rs::scratch_root`, under `#[cfg(test)]`, write the creating thread's name (the test's path) to `<root>/created-by`;
  - run `cargo nextest run -p waybill --no-fail-fast --color never --bins`;
  - list each new root's `created-by`, then revert with `cp`.

  Record the list, sorted, with counts, in `specs/1991-offline-cache-reads/measurements/plan-time.md` under "Tests that create a scratch root".
  - *As built:* thread names and backtraces left 17 of 27 roots unattributed: `run_go_mod_graph` creates them on a worker thread. nextest's per-process `NEXTEST_ATTEMPT_ID` attributed all 27, to 8 modules. Three of those modules are not Go: `repository::clean`, `repository::git` and `catalog::tag_consistency`, which reach the root through `scratch_subdir`. The list is in `plan-time.md`. The marker was reverted with `cp`, and `git diff` on `scratch.rs` is empty.
- [X] T004 [P] Create `waybill-cli/tests/offline_cache_reads.rs` (`#![cfg(unix)]`). Tests needing `go` skip with `skipped: no go on PATH`.
  - **`seed_deps_dev(dir, system, name, version, record, fetched_at)`:** writes one disk-cache entry in `enrich/deps_dev_disk_cache.rs`'s format:
    - the file name: the first 16 bytes of `sha256("<system>\u{1f}<name>\u{1f}<version>")` in hex, plus `.json`;
    - the content: `{"v":1,"key":…,"fetched_at":…,"max_age_secs":3600,"record":{"licenses":[…],"links":[…]}}`;
    - `fetched_at` is now, minus a given offset.
  - **A tree with two crates.io packages** (a `Cargo.lock` naming `waybill-fixture-*` versions), which the seeded entries answer.
  - **`scan(tree, env, args)`** in all three formats, with a fresh `HOME` and `XDG_CONFIG_HOME`, `WAYBILL_DEPS_DEV_NO_CACHE` removed and every other cache variable set.
  - **Readers:** C340, licences, external references, `waybill:deps-dev-match`.
  - **Go:** spec 1990's synthetic module proxy and tree (copy its builders from `tests/go_cargo_host_reads.rs`).
  - *As built:* T006's tests are written in the same file. On the base code all 5 fail as they should. The seeded-cache test fails because base reads the hand-written entries, which confirms the format; the others fail on the unknown flag. The Go helpers are added at T011.

---

## Phase 2: Foundational (blocking prerequisites)

- [X] T005 C340 as an array, through one helper (research R2), in a new `waybill-cli/src/scan_fs/package_db/host_cache_facts.rs`:
  - `KEY` (moved from `cargo/git_checkout.rs::HOST_CACHE_FACTS_KEY`);
  - `add(annotations, cache, fields, fetched: Option<String>)`: merges into the component's C340 array, one element per `cache`, sorted by `cache`, `fields` sorted and deduplicated, keeping the earliest `fetched`;
  - `git_checkout.rs` and `cargo/host_cache.rs::registry_src` call it.

  **Unit tests:** the merge, the sort, the earliest `fetched`, and an element without `fetched`. Then run `cargo_host_reads` and `repository_document`, regenerate their baselines by name, and confirm with `check.py` that only the brackets changed (the T002 note).

  - *As built:* `cargo/git_checkout.rs::HOST_CACHE_FACTS_KEY` is removed; both writers call `host_cache_facts::add`. Neither suite has byte-compared baselines (no fixture names C340); the change is three `assert_eq!` values gaining brackets (`cargo_host_reads.rs` 2, `repository_document.rs` 1). The suites and the helper's 3 unit tests: 36/36.
**Checkpoint:** the subset, and those two suites. No other baseline may change.

---

## Phase 3: User Story 1 — an offline scan does not depend on answers the tree does not pin (P1)

**Goal:** FR-001, FR-002, FR-003. **Independent test:** the probe's deps.dev arms, and T006's tests.

- [X] T006 [US1] Write the tests (red) in `waybill-cli/tests/offline_cache_reads.rs`:
  - **Without the flag (FR-001):** the tree scanned `--offline` with a seeded cache equals it scanned with an empty cache, in all three formats.
  - **With `--deps-dev-offline-cache` (FR-002):**
    - each seeded component carries its licence, its references, `waybill:deps-dev-match`, and C340 `{"cache":"deps-dev","fields":["deps-dev-match","external-references","licenses"],"fetched":"<the seeded time, RFC 3339>"}`;
    - a component the cache did not answer carries no C340;
    - the parity extractors agree across the three formats.
  - **An expired entry** (`fetched_at` more than an hour ago) is a miss, with or without the flag.
  - **`--enrich-no-cache`** with the flag reads nothing.
  - **An image scan (analyze C1):** the tree as a `docker save` image (as `tests/go_cargo_host_reads.rs` builds one), scanned `--offline` without the flag, gives the same document with a seeded cache and an empty one.
  - **Online (FR-003):** unchanged. A unit test in `depsdev_source.rs` checks that an online disk hit records no C340.

  Run them on the base binary first, where the first test fails.
- [X] T007 [US1] The gate (research R1), in `waybill-cli/src/cli/scan_cmd.rs`:
  - `#[arg(long)] pub deps_dev_offline_cache: bool`, with the contract's help text;
  - `.with_disk_cache(!args.enrich_no_cache && (!offline || args.deps_dev_offline_cache), args.enrich_cache_max_age)`, where `offline` is the scan's own offline decision (re-read how `scan_cmd` derives it);
  - `deps_dev_offline_cache: false` in the test literals.

  **Unit test:** the enable decision for each combination.
- [X] T008 [US1] The record (research R2):
  - `enrich/deps_dev_disk_cache.rs::get` returns `(record, fetched_at)`. Update its callers, including the tests at `depsdev_source.rs` lines 2224–2699.
  - **`enrich/depsdev_source.rs`:**
    - `fetch_results` returns each result's `Option<u64>` fetched time: the entry's `fetched_at` for a disk hit on an offline source, `None` otherwise;
    - the in-memory cache stores it beside the result, so the second pass sees it;
    - in `enrich_components`, after `apply_version_info`, a `Some(fetched)` adds C340 through `host_cache_facts::add` with the fields that changed: `licenses` if a licence was added, `external-references` if a reference was added, and `deps-dev-match` always. `fetched` is `chrono` RFC 3339, `SecondsFormat::Secs`, UTC.

  **Unit tests:** the field list; the second pass keeping `fetched`; online hits recording nothing.
  - *As built:*
    - **`get` is kept** as a wrapper over a new `get_with_fetched`, so its 10 test callers are unchanged.
    - **Fetch times are not threaded through `fetch_results`' return or the in-memory cache.** The source keeps `disk_fetched` (key → `fetched_at`), filled only when it is offline and the disk serves an answer. It lives on the source, so the `PostGraph` pass, served from memory, still finds it.
    - **The fields** are taken by comparing the component's licences and external references before and after `apply_version_info`.
    - **Tests:** the unit test `s1991_an_offline_disk_answer_is_recorded` covers both passes, offline and online. The six integration tests and the existing deps.dev tests: 70/70.
- [X] T009 [US1] **Checkpoint:** T006 passes. Run the full suite, and record each change in `specs/1991-offline-cache-reads/measurements/baselines.md`.
  - **Predicted:** none beyond T005's brackets, since tests run with `WAYBILL_DEPS_DEV_NO_CACHE=1`.
  - **Then the probe's deps.dev arms on the head,** within the hour:
    - warm without the flag equals cold;
    - warm with the flag equals base's warm plus C340, through `check.py`'s T002 note.
  - *As built (2026-12-23):* the full suite ran 11,942 tests: 11,939 passed, 3 failed, 63 skipped. All 3 are in `truthful_licences.rs`, which seeds a deps.dev cache and scans `--offline`: the predicted kind of exception, which research R7's census had missed (corrected there). Its seeded scans now pass `--deps-dev-offline-cache`; 16/16. No baseline file changed. The probe's deps.dev arms on the head are in `after.md`.

---

## Phase 4: User Story 2 — what the tree pins is read offline, as an online scan reads it (P1)

**Goal:** FR-004, FR-005 (no code change; clarify Q1, A3). **Independent test:** the probe's Stack, nixpkgs and identity arms.

- [X] T010 [US2] The probe's `stack`, `nixpkgs-moat`, `nixpkgs-slackweb` and `identity` arms on the head, cold and warm, against T001's base output, in all three formats.
  - **Predicted:** equal, apart from T005's C340 brackets, which these trees do not carry.
  - **Also:** a `stack.yaml.lock` pinning a snapshot the cache lacks still records `offline`.

  Record in `specs/1991-offline-cache-reads/measurements/after.md`.

---

## Phase 5: User Story 3 — an offline Go scan writes nothing of Go's into the user's home directory (P2)

**Goal:** FR-006, FR-007. **Independent test:** T011's tests.

- [X] T011 [US3] Write the tests (red) in `waybill-cli/tests/offline_cache_reads.rs`, on spec 1990's synthetic module tree, with a fresh `HOME`:
  - **`--offline`, no `--go-host-cache`:** `HOME` holds no file afterwards.
  - **Online, against the `file://` proxy:** `HOME` holds no build cache (`Library/Caches/go-build`, `.cache/go-build`).
  - **The document:** the same with these changes as without them. Compare against T001's base binary, by running the test executable with the base binary copied over `target/debug/waybill`, as spec 1990's T012 did.
  - **`XDG_CONFIG_HOME` (analyze U1):** with it set to a watched directory, an `--offline` scan leaves that directory empty too.
  - **A fake `go` that records `$HOME`, `$XDG_CONFIG_HOME` and `$GOCACHE` per invocation:**
    - an offline child sees the scratch `HOME`;
    - `go mod graph` and `go mod download` see the user's `HOME`;
    - under `--go-host-cache`, every child sees the user's `HOME` and has no `GOCACHE` set by waybill.

  Run them on the base binary first.
  - *As built:* red on the base code: all 3 fail. The document comparison against base is done in T018 on the probe tree, `go-cobra` and `go-opentelemetry`, not inside the test.
- [X] T012 [US3] The environment (research R5):
  - **`golang/scratch.rs`:**
    - `scan_go_dirs` also creates `gocache` and `home`;
    - `GoScratch::apply` sets `GOCACHE` unless `allowed()`;
    - a new `pub(crate) fn isolate_home(cmd)` sets, unless `allowed()`:
      - on Unix, `HOME` to the scratch `home` and `XDG_CONFIG_HOME` to `home/.config`;
      - on Windows, `USERPROFILE` to `home`, and `APPDATA` and `LOCALAPPDATA` beneath it (analyze U1).
  - **Call `isolate_home`** at the offline children:
    - `mod_why.rs` (the `go list` / `go mod why` command, and the `go version` probe);
    - the `go version` probes in `go_mod_graph.rs` and `warm_cache.rs`;
    - `golang/host_cache.rs::from_go_env` without the gate. Under the gate it keeps the user's `HOME`, since `go env` reads the user's configuration through it.
  - **Not** at `go mod graph` or `go mod download`.

  **Unit tests:** the environment with and without the gate, as spec 1990's `s1990_a_go_childs_environment_follows_the_gate`.
  - *As built:*
    - **The test tree** needs a module requirement and `go.sum` lines. With an empty `go.sum` waybill runs no `go` child, and with no requirement `go` writes no build cache. So the first tree made the online check vacuous; it passed on base until the tree was fixed (measured, `plan-time.md`).
    - **Online `go list` and `go mod why` keep the user's `HOME`:** `apply_offline_env` sets `GOPROXY=off` only offline, so they may fetch. `mod_why` calls `isolate_home` only offline.
    - **`go env` runs only under the gate:** with a scratch `HOME` it reported a cache under the scratch root and silenced spec 1990's warning (`go_cargo_host_reads::us1_an_offline_go_scan_reads_no_host_cache` failed). Spec A4, research R5 and the data model are corrected.
    - **The three `go version` probes** go through `scratch::go_version()`.
    - **`DepsDevDiskCache::get`** is `#[cfg(test)]`, since production uses `get_with_fetched`.
    - **Tests:** the 3 US3 tests and `s1991_the_build_cache_and_home_follow_the_gate`, with spec 1990's suite: 99/99.
- [X] T013 [US3] **Checkpoint:** T011 passes. Run the full suite, and record changes in `baselines.md`. Predicted: none.

  **Then time it:** `go-opentelemetry` `--offline`, base against head, 3 runs each, interleaved. Record min / median / max in `after.md` against plan-time's +29%.

---

## Phase 6: User Story 4 — the test suite leaves nothing behind (P3)

**Goal:** FR-008. **Independent test:** SC-005's count.

- [X] T014 [US4] Add `let _guard = ScratchRootGuard::new();` to each test T003 listed, or to the shared helper they call. Where a module's tests all need it, put it in that module's helper. File paths are from T003's list; expected: `golang/mod_why.rs`, `golang/graph_resolver.rs`, `golang/go_mod_graph.rs`, `golang/warm_cache.rs`, `golang/scratch.rs`, `golang/host_cache.rs`.
- [X] T015 [US4] **Checkpoint:** list `$TMPDIR/waybill-scratch-*` before and after one full `cargo nextest run --workspace --no-fail-fast --color never`. Predicted: no new directory. Record both counts in `baselines.md`.
  - *As built:* `baselines.md`. The per-test guards cut the leftovers from 29 to 4, and those 4 were production.
    - **`repo report`** ran `go` children without any guard. The guard now lives in `main` around command dispatch; regression test `us4_repo_report_leaves_no_scratch_directory`, red on base.
    - **Two more** were roots recreated after removal by Go's telemetry uploader. The scan's home now carries Go's telemetry mode file set to `off` (`scratch.rs::telemetry_off`), after which Go writes nothing there (measured).
    - **Then 0 new roots in each of 3 consecutive full runs.** Spec FR-008, A4 and research R6 are updated.

---

## Phase 7: Polish, verification and the PR

- [X] T016 [P] Mapping row C340 in `docs/reference/sbom-format-mapping.md`:
  - the array form, sorted by `cache`;
  - the `deps-dev` value with its fields and `fetched`;
  - that C340 changed shape before any release.

  Run the mapping gate (in the lib target) and the parity suite.
- [X] T017 [P] Docs:
  - **`docs/ecosystems.md`:** deps.dev offline (the flag, the freshness bound, C340); the Go section's build cache and `HOME` (the telemetry finding);
  - **`CHANGELOG.md`:** under "Changed", an offline scan no longer uses cached deps.dev answers unless asked (#2132), an offline Go scan writes nothing under `HOME` (#2141), and C340 is an array;
  - **`docs/development/spec-notes.md`:** the spec's note, at the top of "Recent Changes".
- [X] T018 Head against base, in `after.md`:
  - **the probe:** every arm;
  - **`check.py --pair`:** each pair in all three formats;
  - **the Go home checks** (quickstart US3) on the probe tree, `go-cobra` and `go-opentelemetry`;
  - **every check in quickstart.md.**
- [X] T019 Run `scripts/corpus-diff-local.sh 924b71e41`. Record whole documents and both logs' `FAILED` lists in `specs/1991-offline-cache-reads/measurements/corpus-local.md`.
  - **Predicted:** no golden differs, since the corpus runs with `WAYBILL_DEPS_DEV_NO_CACHE=1` and its own Stack and nixpkgs caches.
  - **Explain any difference** by a whole-document diff before going on.
- [X] T020 Run the local quality-corpus harness on **every** target, and the bench fixtures, base against head. Record them in `specs/1991-offline-cache-reads/measurements/quality-bench.md`. Predicted: no metric change, and identical bench bytes.
- [X] T021 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
  - *As built (2026-12-23):* exit 0, `GATE_RESULT=pass`, both `--expect`s found; `Summary [ 117.579s] 11947 tests run: 11947 passed, 63 skipped`; every doctest suite `ok. … 0 failed`.
- [X] T022 Commit (`Assisted-by: Claude:claude-opus-5-5`) and push.
  - **Before the PR:** dispatch `quality-corpus.yml` and `bench.yml` on the branch. #2142: `debian-slim` already fails the bench on main; compare it with a control on main if it fails.
  - **The PR:** "Spec 1991: offline cache reads (#2132, #2141, #2140)". Its body gives the predictions and their measurements, and closes #2132, #2141 and #2140.
  - **Then:** dispatch `public-corpus.yml` with `regen_goldens` and `-f branch=1991-offline-cache-reads`. Predicted: no golden changes.
  - **Tell Mike the PR is not ready to land** until T025.
  - *As built:* `ee3c09b40` pushed; PR #2144. Quality (51218686563), bench (51218690472) and the regeneration (51218781832) were dispatched on the branch.
- [X] T023 Mutations, on plan.md's decision points, while the regeneration runs, in `specs/1991-offline-cache-reads/measurements/mutations/` (spec 1990's `run.py`, unchanged).
  - Run the test filter alone first, as a positive control.
  - Revert each mutation with `cp`.
  - Record them in `measurements/mutations.md`, and add a test for any survivor that is not equivalent.
  - *As built:* `measurements/mutations.md`: 19/19 killed, no survivors.
- [X] T024 Close-out, before the final run:
  - verify the regenerated goldens (predicted: none) with a byte comparison of the artifact against the committed tree;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - compare the CI quality and bench results with T020's predictions, and record the comparison;
  - confirm from the CI logs, by test duration, that `offline_cache_reads`' `go` tests ran on the Linux lanes, the `XDG_CONFIG_HOME` case included (analyze U1);
  - commit the close-out as the branch's last commit.
  - *As built:* `after.md` § T024. The regeneration changed no golden (88/88 byte-identical); CI's quality and bench passed; the `go` tests ran on Linux (0.26–0.31 s) and skipped on macOS; SC-001–SC-006 were checked against their evidence.
- [ ] T025 Dispatch the final read-only corpus run, and check its log's scanned commit against the branch head. Record the result in the PR description, not in a commit.

---

## Dependencies

- **Setup:** T001 first. T002, T003 and T004 run in parallel.
- **Foundational:** T005 blocks US1 (its record uses the helper).
- **US1:** T006 → T007 → T008 → T009.
- **US2:** after US1 (its checkpoint compares against a stable head). T010.
- **US3:** independent of US1 and US2. T011 → T012 → T013.
- **US4:** after T003 (its list) and after US3 (US3 adds scratch-root users). T014 → T015.
- **Polish:** after all stories, T016 → T025 in order. T016 and T017 may start earlier.

## Parallel example

```text
Setup:        T002 check.py | T003 marker run | T004 suite
After T005:   US1 (deps.dev) | US3 (Go environment)
After US3:    US4 (guards)
Polish:       T016 mapping | T017 docs
```

## Implementation Strategy

- **MVP = US1:** an offline document no longer carries cached deps.dev answers by default, and records them when asked.
- **Then US3:** an offline Go scan writes nothing into `HOME`.
- **Then US4:** the suite stops leaking scratch directories.
- **US2 is a verification story:** it confirms the pinned caches are untouched.
- **One PR.** The corpus regeneration is predicted to change nothing.
