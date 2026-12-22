# Tasks: A Go or cargo project's document depends only on its tree unless the operator opts in to the host's module or cargo caches; what a host cache contributes is recorded; an image's modules are never described from the scanning host (spec 1990)

**Input**: `specs/1990-go-cargo-host-reads/`: spec, plan, research R1–R8, data-model, contracts/go-cargo-host-reads.md, quickstart, and measurements (`go-host-probe.sh`, `check.py`, `census.sh`, `census-diff.py`, `specify-time.md`, `plan-time.md`).
**Tests**: included. Each story's tests come first, and fail before its change.

**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --lib --bins --test go_cargo_host_reads <touched test files>`, plus `cargo clippy --workspace --all-targets`.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. It is also the census of byte-compared baselines. Regenerate a failing baseline only by its test's name, explain it with `check.py`, and keep it until T030.
- **Predictions:** from the base binary's output against the head's.
- **The gate:** once, at the end.

**Working rules:**
- Research line numbers come from read-only surveys at `fd362827d`; re-read each site before changing it.
- Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`.
- Never pipe a check through `head`.
- Rebuild `target/debug/waybill` before scanning with it, and never while a suite runs.
- Unit-test modules that `.unwrap()` carry `#[cfg_attr(test, allow(clippy::unwrap_used))]`.
- Every scan in a test or probe sets `HOME` to a fresh directory, and removes or sets `GOMODCACHE`, `GOPATH`, `CARGO_HOME` and `XDG_CACHE_HOME`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Keep main's binary (`fd362827d`, `<scratch>/m1990/waybill-main`) as `<scratch>/m1990/waybill-base`. Record the commit and the probe's base output (`specify-time.md`) in `specs/1990-go-cargo-host-reads/measurements/before.md`.
- [X] T002 [P] Teach `specs/1990-go-cargo-host-reads/measurements/check.py` (copied from spec 1989, `BASE = "fd362827d"`) this spec's change kinds. Each is reported as a note, never a failure:
  - a C345 element with `source` `go-module-cache` or `cargo-home`;
  - a C199 value of `absent-no-cargo-host-cache`;
  - a Go module's `waybill:go-transitive-source` and edges changing between `module-cache` / `go-mod-graph` and `go-sum-fallback`;
  - `waybill:build-inclusion` changing.

  Add a control for each kind, and keep the controls passing.
- [X] T003 [P] Extend `specs/1990-go-cargo-host-reads/measurements/go-host-probe.sh`:
  - rows with `--go-host-cache` (warm `HOME`, warm `$GOMODCACHE`, warm `$GOPATH`, image with warm `HOME`);
  - cargo rows for `optional_dep/cargo` online: empty and warm `HOME`, each with and without `--cargo-host-cache`;
  - per row, the C345 and C199 values, and the stderr warning's presence.
- [X] T004 [P] Create `waybill-cli/tests/go_cargo_host_reads.rs`. Tests needing `go` skip with `skipped: no go on PATH` (analyze C1). It builds the probe's module proxy, tree and warm cache at run time (in Rust or by running `go`, as the probe does), and the `docker save` image as `tests/cargo_host_reads.rs` does.
  - **Helpers:** `scan(source, env, args)` in all three formats, with a fresh `HOME` and the Go and cargo variables removed or set; `go_available()`, which skips with a message when false.
  - **Readers:** C104, `waybill:go-transitive-source`, `waybill:build-inclusion`, edges, C345 and C199.

---

## Phase 2: Foundational (blocks every story)

- [X] T005 The gate's plumbing (research R1).
  - **`waybill-cli/src/cli/scan_cmd.rs`:** `--go-host-cache` (`#[arg(long)]`, with help in the form of `--cargo-host-cache`'s). Write `WAYBILL_GO_HOST_CACHE` on every scan: `1` iff the flag is given **and** the scan is a directory scan.
  - **`waybill-cli/src/scan_fs/catalog/context.rs`:** `GoOptions.host_cache` from `env_flag("WAYBILL_GO_HOST_CACHE")`, and `GO_OPTIONS_OFF` false (`golang/legacy.rs` near line 1664).
  - **The new `waybill-cli/src/scan_fs/package_db/golang/host_cache.rs`:**
    - `allowed() -> bool`, from the variable;
    - `host_module_cache() -> Option<PathBuf>`: `go env GOMODCACHE` when `go` is on PATH (one bounded call, cached for the scan; analyze U1); otherwise `$GOMODCACHE` if non-empty, else the first `std::env::split_paths($GOPATH)` entry's `pkg/mod`, else `$HOME/go/pkg/mod`.
  - **Unit tests:** `host_module_cache` for each source, a two-entry `GOPATH`, an empty `GOMODCACHE`, and (`go`-gated) a `GOMODCACHE` set only in a Go configuration file named by `GOENV`; `scan_cmd`'s exported value for a path scan and an image scan, with and without the flag.
  - **Checkpoint:** the subset. Nothing reads the gate yet, so no baseline may change.
  - *As built:* the Go-configuration-file case (a `GOMODCACHE` set only in a `GOENV` file) is tested end to end in T006 and by the probe (`flag-goenv-file`, `goenv-file`), not as a unit test: `host_module_cache`'s `go env` result is cached per process.

---

## Phase 3: User Story 1 — a default Go scan gives one document per commit (P1) 🎯 MVP

**Goal:** FR-001–FR-004, FR-009. **Independent test:** the probe's directory and online rows without the flag.

- [X] T006 [US1] Write the tests (red) in `waybill-cli/tests/go_cargo_host_reads.rs` (spec US1 scenarios 1–3).
  - **Offline and online:** the tree scanned with an empty `HOME` and with a warm `HOME`, `$GOMODCACHE` or `$GOPATH`, each with and without `go` on PATH, gives the empty-`HOME` document (normalized, all three formats). The same holds for the online rows (`GOPROXY=off`).
  - **`--warm-go-cache=per-workspace`, online, `GOPROXY=file://<proxy>`, without the flag:** the host's `$GOMODCACHE` is byte-unchanged after the scan (a listing and the content of every file), and the scan's scratch directory is gone.
  - **The warning:** stderr names `--go-host-cache` for the warm rows, and not for the empty row.
  - **Go's configuration file:** a `GOENV` file that sets `GOFLAGS=-mod=vendor` and `GOMODCACHE` to the warm cache gives the empty-`HOME` document without the flag (analyze U1).
  - **The document carries nothing host-dependent:** each warm row equals the empty row, the warning row included.
  - *As built:* the empty-`HOME` document differs with and without `go` on PATH, in C196 `waybill:go-mod-why-reason` only (`unresolvable-packages` / `no-toolchain`), on main too. It records the host's toolchain, not its module cache, so each warm row is compared with the empty row of the same toolchain state, and SC-001 and US1 scenario 1 say so. `--warm-go-cache`'s test checks the host cache byte for byte; the scratch root's removal of a read-only module cache is covered by `-modcacherw` and the per-scan guard, and by the full-suite run leaving no `waybill-scratch-*` directory behind (checked at T011).
- [X] T007 [US1] waybill's walk (research R2), in `waybill-cli/src/scan_fs/package_db/golang/legacy.rs`.
  - `GoModCache::discover(rootfs, host: bool)`: in-root caches always; the host's only when `host`, through `host_cache::host_module_cache()`.
  - `read_with_options` passes `options.host_cache` (the cataloger passes it with `ctx.scan_mode == ScanMode::Path`).
  - `WorkspaceContext.gomodcache` (`graph_resolver.rs` near line 1227) is resolved the same way, behind the same condition.
  - **Unit tests:** an in-root cache found without `host`; the host's only with it.
- [X] T008 [US1] The `go` children (research R3), in `waybill-cli/src/scan_fs/package_db/golang/scratch.rs`. `GoScratch::apply`, when `!host_cache::allowed()`, sets:
  - `GOMODCACHE=<scratch root>/gomodcache` and `GOPATH=<scratch root>/gopath`, created once per scan;
  - `-modcacherw` appended to `GOFLAGS` (through `add_goflag`);
  - `GOENV=off`, so the host's Go configuration file is not read (analyze U1).

  **Unit tests:** the child's environment with and without the gate. The scratch root's removal succeeds after a `go mod download` into it (`go`-gated).
  - *As built:* spec 1975's `buildvcs_is_off_and_goflags_already_set_are_kept` now holds the environment guard with the gate set, so it checks spec 1975's flag alone.
- [X] T009 [US1] The warning (research R6, FR-009). After the Go reader runs, `host_cache.rs` emits one `tracing::warn!` naming `--go-host-cache` and the cache's path. It fires when all of these hold:
  - the gate does not hold;
  - the scan is a directory scan;
  - at least one Go module was read;
  - `host_module_cache()` is an existing directory.

  Nothing is added to the document.
- [X] T010 [US1] `waybill-cli/src/cli/scan_cmd.rs`: the `--warm-go-cache` help says that, without `--go-host-cache`, it fills the scan's own module cache, removed with the scan.
- [X] T011 [US1] **Checkpoint:** T006 passes. Run the full suite, and record each change in `measurements/baselines.md`.
  - **Predicted:** no committed baseline changes.
  - **The exceptions:** tests that warm a module cache on purpose (25 test files name one, `plan-time.md`) and now need `--go-host-cache`. Add the flag to each such test, with a one-line comment, and record the list counted with `wc -l`.

  - *As built (2026-12-22):* the full suite ran 11,917 tests: 11,913 passed, 4 failed, 63 skipped. All 4 warm a module cache on purpose and now pass `--go-host-cache`: `go_build_inclusion`'s `scan_three_formats` and `scan_raw`, `scan_go_source_tree_emits_transitive_edges_when_cache_present` (it observes the developer's cache), and `read_only_scan`'s Go cases, whose `GoEnv` cache stands in for the host's. Regenerating `read_only_scan`'s baselines without the flag moved its four offline Go cases to the empty profile (`go mod why` stops at its preflight, `unresolvable-packages`). That is the predicted host-cache effect, and the opt-in keeps the cases exercising `go mod why`; the baselines are unchanged. The four suites rerun: 57/57.
  - *Scratch roots:* real scans (offline, online, `--warm-go-cache`) leave no `waybill-scratch-*` directory. In-process unit tests that run a `go` child never hold `ScratchRootGuard`, so each leaves its root in `$TMPDIR`: 313 empty ones were there before this run, from main. This spec puts the scan's module cache in that root, so 13 of the 29 roots this run left hold one. That's a follow-up, not in scope.
  - *Not the module cache:* a `go` child writes Go's build cache and telemetry under `HOME` (`Library/Caches/go-build`, `Library/Application Support/go/telemetry` on macOS), on main too. That's out of this spec's scope (FR-001 names the module cache); recorded for a follow-up.
---

## Phase 4: User Story 2 — an image's modules are never described from the scanning host (P1)

**Goal:** FR-005. **Independent test:** the probe's image rows.

- [X] T012 [US2] Write the tests in `waybill-cli/tests/go_cargo_host_reads.rs`:
  - **The host's cache is never read:** the image scanned with a warm host `HOME`, with and without `--go-host-cache`, equals the image scanned with an empty `HOME` (normalized, all three formats).
  - **The image's own cache is read:** an image that holds its own module cache at `/root/go/pkg/mod`, warm for the tree's modules, gives `module-cache` edges in both cases (spec US2 scenario 2).
  - **Run them on the base binary first,** where the first test fails.
- [X] T013 [US2] **Checkpoint:** T012 passes on the head (T005's exported value and T007's scan-mode condition). Subset only.
  - *As built:* on the base binary (`fd362827d`, run against the same test executable), `us2_an_images_modules_never_come_from_the_host` fails at the warm-`HOME` image's C104 (`complete`, read from the host). `us2_an_images_own_cache_is_read` fails only where it passes `--go-host-cache`, which base doesn't know; its scan without the flag already reads the image's own `/root/go/pkg/mod` (`module-cache`), as US2 scenario 2 says it should. On the head: 2/2.

---

## Phase 5: User Story 3 — an online cargo scan gives one document per commit (P1)

**Goal:** FR-006. **Independent test:** `optional_dep/cargo`, online, empty and warm `HOME`, without the flag.

- [X] T014 [US3] Write the tests (red) in `waybill-cli/tests/go_cargo_host_reads.rs`:
  - **Without `--cargo-host-cache`:** `optional_dep/cargo` copied out and scanned online (`--no-deps-dev --no-clearly-defined --enrich-no-cache`) with an empty `HOME`, and with `CARGO_HOME` set to a directory. The documents are equal, and `cargo metadata` did not run (its log line is absent).
  - **The positive case** (research R7): with `--cargo-host-cache` and `CARGO_HOME=$WAYBILL_TEST_CARGO_HOME`, the five proc-macro crates are `build`-scoped. It is skipped with a message when the variable is unset. It is **local only**: no CI lane sets the variable (analyze A1), so it is run locally with a populated cargo home, and the run is recorded in `measurements/baselines.md`.
- [X] T015 [US3] `waybill-cli/src/scan_fs/package_db/cargo.rs` (research R4, near line 2334):
  - `cargo metadata` runs only when the scan is online **and** `ctx.cargo.host_cache` holds;
  - otherwise the offline skip's two branches apply, with `NoEvidenceReason::NoHostCache` (`absent-no-cargo-host-cache`) for an online scan;
  - the `--cargo-host-cache` help text (`scan_cmd.rs`) names the online `cargo metadata`.

  **Unit tests:** the C199 value, and the wire-value list near line 5102.
  - *As built:* the gate sits in the cataloger, `ctx.scan_mode == ScanMode::Path && ctx.cargo.host_cache`, the condition spec 1988's host reads use, so an online image scan no longer runs `cargo metadata` either. The legacy `read` and `build_and_run`, which have no production caller, keep the old behaviour (`true`), so the unit tests that call `read` are unchanged. The skip's log line names its cause (`--offline` or `the absence of --cargo-host-cache`). T014 on base: the default test fails (`cargo metadata` ran); the positive test passes on both, as it should. On head: 2/2, the positive case run locally with `WAYBILL_TEST_CARGO_HOME=$HOME/.cargo`.
- [X] T016 [US3] **Checkpoint:** T014 passes. Run the full suite, and record changes in `measurements/baselines.md`. Predicted: none, unless a committed test scans cargo online and expects `cargo metadata`'s answer; such a test gets `--cargo-host-cache`.
  - *As built (2026-12-22):* the full suite ran 11,921 tests: 11,916 passed, 5 failed, 63 skipped. All 5 scan cargo online for `cargo metadata`'s answer and now pass `--cargo-host-cache`: `cargo_activated_dep_identity`'s `scan`, `cargo_optional_feature_resolve`'s `scan_workspace_with_offline` (its offline tests still skip, `--offline` deciding), and `read_only_scan`'s cargo cases (`baselines`' `cargo-stale`, and `us2_a_stale_cargo_lock_is_not_rewritten`, which got `absent-no-cargo-host-cache` where it expects `absent-lockfile-stale`: stale-lock detection is `cargo metadata --locked`, so it needs the flag too). Baselines unchanged. Those four suites plus `optional_dep_cargo_e2e` rerun: 33/33.

---

## Phase 6: User Story 4 — under the opt-in, the host's contribution is recorded (P2)

**Goal:** FR-004, FR-007. **Independent test:** the probe's warm rows with the flags.

- [X] T017 [US4] Write the tests (red) in `waybill-cli/tests/go_cargo_host_reads.rs` (spec US4 scenarios 1–2). With `--go-host-cache`, the warm `HOME`, `$GOMODCACHE` and `$GOPATH` rows:
  - **The graph:** C104 `complete`, the edge `dep → indirect`, and `unused` `not-needed` (the `$GOPATH` row too, FR-004).
  - **The edges' record:** each `module-cache` module carries C345 `{"source":"go-module-cache","from":"cache/download/example.invalid/waybill-fixture-<m>/@v/v1.0.0.mod","decided":["dependencies"]}`.
  - **The verdict's record:** `unused` carries `{"source":"go-module-cache","from":"go mod why","decided":["build-inclusion"]}`.
  - **The flag with an empty cache:** the document equals the no-flag one.
  - **No absolute host path** in any format.
  - **The parity extractors** for C345 agree across the three formats.
  - *As built:* red before T018 (the graph assertions passed; the records were missing). The verdict record is on `unused` only: `dep` and `indirect` are needed, but the cache resolved them, so the `unknown` marker would not apply either way and the verdict decided nothing. The cargo test (`us4_cargo_metadatas_scopes_are_recorded`) is local only, like US3's positive test.
- [X] T018 [US4] The C345 records (research R5):
  - **`waybill-cli/src/scan_fs/package_db/golang/legacy.rs`:** module-cache edges. Escape uppercase in `from` as Go names the file (`!x`); a unit test covers a module path with uppercase.
  - **`golang/graph_resolver.rs`:** `go mod graph` edges under the flag.
  - **`waybill-cli/src/scan_fs/package_db/mod.rs`:** `go mod why` verdicts, only when `host_cache::allowed()`.
  - **`cargo.rs`:** `cargo metadata` scopes, under the flag.
  - **`add_management_records`:** its order gains `build-inclusion` after `dependencies`, with a unit test.
  - *As built:*
    - **`go mod why`:** a verdict records only what it decided. `not-needed` always records `build-inclusion`. A needed or test-only verdict records `build-inclusion` only on a module the flat fallback found (`go_fallback_discovered`, shared with the marker pass), because that is the only case where the verdict is why `unknown` is not set. A test-only verdict also records `scope` when it sets one. R5's "`ProdNeeded` records nothing" holds except on a fallback-found module.
    - **`cargo metadata`:** the scope is derived per document by `resolve/cargo_scope.rs`, not by the reader, so the record is written there. The reader tags what `cargo metadata` told it in a new internal key, `waybill:cargo-metadata-facts`: `proc-macro` and `build` from `MetadataFacts::apply`, and `activation` for crates whose parse differs without it. The scope pass derives a second time without those facts, then writes C345 on each crate whose scope differs or whose activation came from it, replacing a record another document's derivation left. Lockfile entries are registry or git crates only, so those facts have no other source.
    - **The warning for cargo (research R6):** one line on an online directory scan without the flag when a cargo home exists.
    - **Unit tests:** `s1990_management_records_rank_build_inclusion_last`, `s1990_a_module_cache_record_names_the_escaped_file`, `s1990_discover_reads_the_host_only_when_asked`, `s1990_verdicts_record_what_they_decided` and `s1990_scopes_cargo_metadata_decided_are_recorded`.
- [X] T019 [US4] Mapping (research R5, R4):
  - **`docs/reference/sbom-format-mapping.md`:** row C345 gains `go-module-cache` and `cargo-home`, the `from` forms and `build-inclusion`; row C199 gains `absent-no-cargo-host-cache`.
  - **Checks:** run the mapping gate (in the lib target) and the parity suite.
  - *As built:* the mapping and parity unit tests pass (92); the parity integration suites run in T020's full suite. `read_only_scan`'s baselines regenerated with additions only (21 files, 126 lines, no deletions), all C345: `module-cache` on the four offline Go cases, `go mod graph` on the two online ones, and `cargo metadata` `scope` on one cargo case. That's T020's prediction.
- [X] T020 [US4] **Checkpoint:** T017 passes. Run the full suite, and record changes in `measurements/baselines.md`. Predicted: only the tests that T011 and T016 gave a flag, now also carrying C345.
  - *As built (2026-12-22):* full suite: 11,929 run, 11,929 passed, 63 skipped. Its only baseline change is `read_only_scan`'s C345 additions (T019).

---

## Phase 7: Polish, verification and the PR

- [X] T021 Docs:
  - **`docs/ecosystems.md`:** the Go section gets the flag, the host cache's resolution, the scan's own cache for `go` children, images and the warning; the cargo section gets online `cargo metadata` under `--cargo-host-cache`;
  - **`CHANGELOG.md`:** under "Changed", a Go scan no longer reads the host's module cache unless asked (#2129), and an online cargo scan no longer runs `cargo metadata` against the host's cargo home unless asked (#2134);
  - **`docs/development/spec-notes.md`:** the spec's note at the top of "Recent Changes".
- [X] T022 Head against base, in `measurements/after.md`:
  - **the probe:** all rows, including T003's;
  - **`check.py --pair`:** each warm row against the empty row without the flags, all three formats, with a positive control (the warm row with the flag);
  - **every check in quickstart.md.**
- [X] T023 [P] The census (60 trees) with an empty and a host `HOME`, head against base, in `measurements/after.md`. Predicted: the head's empty and host runs are equal on every tree, so the 3 host-dependent trees no longer change; and the head's empty run equals the base's.
  - *As built:* both in `measurements/after.md`. Probe: every no-flag row equals its empty row in all three formats, both image rows included; the flag rows differ (positive control); head's empty rows equal base's. Census: base 57/60 host-independent, head 60/60; head empty = base empty on all 60. The probe's warning detection now matches the warning's own text (`--… to use it`), not any mention of the flag, since the cargo skip's INFO line names the flag too.
- [X] T024 [P] The online cost (research R3, analyze U2): time `go mod graph` without the flag, 3 runs each, head against base with a warm `HOME`:
  - on the probe's tree, against its `file://` proxy;
  - on `go-cobra`'s and `go-opentelemetry`'s clones, online, with the default `GOPROXY`.

  Record min / median / max in `measurements/after.md`, and whether each finished within `go_mod_graph_timeout` or fell back (C104's reason). Record in research R3 whether the default timeout stays.
- [X] T025 Run `scripts/corpus-diff-local.sh fd362827d`, and record whole documents and both logs' `FAILED` lists in `measurements/corpus-local.md`.
  - **Predicted on this machine:** the base run reads the warm `~/go/pkg/mod`, so `go-cobra`, `go-opentelemetry` and `pants-example-golang` move from the warm profile to the empty one. That is the profile of the committed goldens.
  - **Predicted for CI:** unchanged.
- [X] T026 Run the local quality-corpus harness on **every** target, and the bench fixtures, base against head. Record the results in `measurements/quality-bench.md`. Predicted: no metric change and identical bench bytes.
- [X] T027 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
  - *As built (2026-12-22):* exit 0, `GATE_RESULT=pass`, both `--expect`s found. `>>> all pre-PR checks passed.`; `Summary [ 100.622s] 11929 tests run: 11929 passed, 63 skipped`; every doctest suite `ok. … 0 failed`.
- [X] T028 Commit (`Assisted-by: Claude:claude-opus-5-5`) and push.
  - **Before the PR:** dispatch `quality-corpus.yml` (`-f branch`) and `bench.yml` on the branch.
  - **The PR:** "Spec 1990: Go and cargo host reads (#2129, #2134)". Its body gives the predictions and their verification, and "Closes #2129", "Closes #2134".
  - **Then:** dispatch `public-corpus.yml` with `regen_goldens` and `-f branch=1990-go-cargo-host-reads`. Predicted: no golden changes.
  - **Tell Mike the PR is not ready to land** until T031.
  - *As built:* `fa4f22944` pushed; PR #2139. Quality (51158188305) success; bench (51158194834) failed on `debian-slim` wall clock, and a control on main (51162323037) fails the same way (`after.md`, T030). Regeneration 51158381070: no golden changes. Mike told the PR waits for T031.
- [X] T029 Mutations, on plan.md's decision points, while the regeneration runs, in `specs/1990-go-cargo-host-reads/measurements/mutations/` with spec 1989's runner.
  - Run the test filter alone first, as a positive control.
  - Revert each mutation with `cp`.
  - Record them in `measurements/mutations.md`, and add a test for any survivor.
  - Run the `cargo-home` mutations with `WAYBILL_TEST_CARGO_HOME` set, since their test is local only (analyze A1).
  - *As built:* `measurements/mutations.md`. 19/23 killed at first; 3 survivors got tests (K02, R03, N01); 22/23 after. G03 (the cataloger's own scan-mode check) is equivalent, because `scan_cmd` never exports the gate on an image scan.
- [X] T030 Close-out, before the final run:
  - verify the regenerated goldens (predicted: none) with a masked whole-document diff, and commit any that changed;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - compare T028's CI quality and bench results with T026's local predictions, and record the comparison;
  - confirm from the CI logs that `go_cargo_host_reads`' `go` tests ran, not skipped, on at least the Linux lane, and record which lanes have `go` (analyze C1);
  - commit the close-out as the branch's last commit.
  - *As built:* `after.md` § T030. The regeneration changed no golden; CI quality equals local head; the bench's `debian-slim` failure reproduces on main; the `go` tests ran on Linux (0.47–2.2 s) and skipped on macOS CI (no usable `go`); SC-001–SC-005 checked against their evidence.
- [ ] T031 Dispatch the final read-only corpus run, and check its log's scanned commit against the branch head. Record the result in the PR description. No commits after it.

---

## Dependencies

- **Setup:** T001 first. T002, T003 and T004 run in parallel.
- **Foundational:** T005 blocks every story.
- **US1:** T006 → T007 → T008 → T009 → T010 → T011.
- **US2:** after T007 (the walk's condition). T012 → T013. It may run before T008.
- **US3:** after T005; independent of US1 and US2. T014 → T015 → T016.
- **US4:** after US1 and US3 (it records what they gate). T017 → T018 → T019 → T020.
- **Polish:** after all stories, T021 → T031 in order. T021, T023 and T024 may start earlier.

## Parallel example

```text
Setup:        T002 check.py | T003 probe | T004 suite
After T005:   US1 (Go gate) | US3 (cargo gate)
After T007:   US2 (images)
Polish:       T023 census | T024 timing | T021 docs
```

## Implementation Strategy

- **MVP = US1 with US2:** the default Go document is host-independent, and an image's modules never come from the scanning host (#2129).
- **Then US3:** the online cargo document is host-independent (#2134).
- **Then US4:** under the opt-ins, every host fact is recorded.
- **One PR.** The corpus regeneration is predicted to change nothing.
