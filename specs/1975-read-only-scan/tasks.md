# Tasks: A scan does not write into the tree it scans (#2035)

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/scan-writes.md](contracts/scan-writes.md)

**Tests**: requested (FR-007, the constitution's gate).
- **Iteration:** a build-time subset per step (`cargo nextest run -p waybill --lib --bins --test <suite>`).
- **Full run:** only the gate (`scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`), plus T012's measured runs.

## Phase 1: Setup (before any source change)

- [X] T001 Write the suite `waybill-cli/tests/read_only_scan.rs`, modelled on `tests/go_module_losses.rs` (three formats, masks, `#![cfg(unix)]`).
  - **Environment:** the suite uses the host's `go` and `cargo`. When either is missing, its cases print `S1975-TOOLCHAIN-ABSENT: <tool>` and return.
    - The scans keep the tools' homes (`RUSTUP_HOME`, `CARGO_HOME`) and get an empty `HOME` and a per-test `GOMODCACHE`.
    - **Hermetic Go modules:** synthetic `example.com/waybill-fixture-*` modules are served from a `GOPROXY=file://…` directory the test writes: `<module>/@v/list`, `.info`, `.mod`, `.zip`, the zip built with the workspace `zip` crate. If the crate cannot write zips as configured, use `go mod` on a local copy instead, and say which in the suite's header.
    - **Filling the cache:** a setup step runs `GOFLAGS=-mod=mod GOSUMDB=off go mod download` into the test's `GOMODCACHE`, so `--offline` scans find the modules.
  - **Trees** (each a tagged git repository, built in code; each case also records the files the scan created, changed or removed, so the base's writes are part of the baseline):
    - **`go-workspace`:** a `go.work` using a member that requires `-dep v1.0.0`, whose `go.sum` lacks a line the workspace needs. A `go.sum` entry the graph does not reach gives the classifier a module to analyze. Scanned online and with `--offline`.
    - **`go-module-offline`:** the same module without `go.work`, with one needed `h1:` line removed from `go.sum`, scanned with `--offline` (research R0's `go.sum` writer). Also scanned online, as the control: the preflight fails there and nothing is written.
    - **`go-above-root`:** a `go.work` one directory above the scan root, the scan rooted at a member. The record covers the parent too.
    - **`go-gowork-off`:** `go-workspace` scanned with `GOWORK=off` in the environment.
    - **`cargo-stale`:** a crate with an optional `path` dependency and a `Cargo.lock` made stale by bumping the package version after locking. Scanned online.
    - **`cargo-fresh`:** the same crate with an up-to-date lock (the control).
  - **Baselines:** every case's three documents and its tree record, saved at the base commit under `waybill-cli/tests/fixtures/read_only_scan/` (`WAYBILL_UPDATE_READ_ONLY_SCAN=1`).
  - **Before changing code:** confirm with main's binary that each writer case writes what research R0 measured (`go.work.sum`; `go.sum`; `Cargo.lock`), that the log shows `preflight_invocations=1` where the classifier should run, and that the controls write nothing. Adjust a tree until it does; a tree that does not reproduce the write tests nothing.
- [X] T002 Predictions (`specs/1975-read-only-scan/measurements/goldens.md`).
  - **Committed documents:**
    - find every committed baseline from a scan that ran a `go` child (a classifier summary line with `preflight_invocations` > 0 in the suites that keep logs, and the suites that run with `go` on `PATH`);
    - find every online scan of a crate with a `Cargo.lock` (`git grep` the suites for scans without `--offline`);
    - find every plugin test whose plugin writes under the scan root.

    Predict each one's change; research R7 expects none.
  - **The check:** copy spec 1974's `measurements/check.py`, with its controls.
  - **Coverage of the debug check:** list the integration tests whose `waybill` child does not inherit the environment (`git grep -l 'env_clear()' -- waybill-cli/tests`: 2 files at plan). T011 makes each set the variable itself, so the check has no gaps (SC-005).
- [X] T003 The opt-ins not yet measured (`specs/1975-read-only-scan/measurements/optin.md`, extending `optin_probe.sh`):
  - **Nix:** a flake with a local `path:` input and no `flake.lock`, then a stale one, scanned with `--nix-closure` (and `--nix-eval` where it applies). Record whether `flake.lock` is written.
  - **Gradle:** in a container with a JDK and Gradle (`docker run --rm -v …`), a minimal Gradle project with a wrapper, scanned with `--gradle-resolve`. Record every file created under the tree. Repeat with the scan's Gradle invocation given `--project-cache-dir <scratch>` (by hand, `./gradlew dependencies --project-cache-dir …`) and record whether the tree is then unchanged.
  - **Decide R4's open rows:** Nix gets `--no-write-lock-file` if it writes. Gradle is prevented if `--project-cache-dir` suffices, else recorded. Update `research.md` R4 and the contract's table.

## Phase 2: Foundational (blocks US3 and US4)

- [X] T004 `waybill-cli/src/scan_fs/root_writes.rs` (new, declared in `scan_fs/mod.rs`):
  - `ScanRootFingerprint::take(root) -> ScanRootFingerprint`: a stat walk that does not follow symlinks, keyed by root-relative `/` path, holding `(kind, len, mtime_ns)`. An unreadable entry is listed with its error kind.
  - `diff(&before, &after) -> Vec<RootChange { path, change: Created | Changed | Removed }>`, sorted by path.
  - **Unit tests:** created, changed (length, then mtime only), removed, a directory created, a symlink not followed, an unreadable entry.

## Phase 3: User Story 1, a Go workspace scan leaves the tree unchanged (P1)

**Goal**: FR-001, FR-002. **Independent test**: `go-workspace` and `go-module-offline` are byte-identical after their scans, and their documents equal the base baselines.

- [X] T005 [US1] `waybill-cli/src/scan_fs/package_db/golang/scratch.rs` (new): `GoScratch::prepare(cwd) -> io::Result<GoScratch>` (data-model.md).
  - **Locate the workspace:** `GOWORK=off` → module mode; `GOWORK=<path>` → that file; otherwise the nearest `go.work` at or above `cwd`.
  - **Rewrite `go.work` textually:** local paths (`.`, `..`, `./…`, `../…`, quoted or bare) in `use` directives, single-line or block, and on the right of `replace … =>`, are made absolute against the `go.work`'s directory. Everything else is kept byte for byte. Copy `go.work.sum` when present.
  - **Module mode:** copy `go.mod`, and `go.sum` when present. Expose `apply(&mut Command, subcommand_len)`: it sets `GOWORK`, or inserts `-modfile=<dir>/go.mod` after the subcommand words.
  - **Where scratch lives:** every scratch is a subdirectory of one per-scan directory, `<temp>/waybill-scratch-<pid>-<nonce>/`, created on first use. Expose `ScratchRootGuard`, which removes that directory when dropped; `scan_cmd::execute` holds one for the whole scan (plan, "Lifetime").
  - **Unit tests:** block and single-line `use`; a quoted path; a comment; a module-path `replace` left alone; `GOWORK=off`; `GOWORK=<path>`; the upward search stopping at the first `go.work`; a child's subdirectory removed on drop; the per-scan directory removed by the guard while a subdirectory is still held.
- [X] T006 [US1] Use it at every `go` call site:
  - `golang/mod_why.rs::build_go_command` (the preflight and `go mod why`), holding the scratch until the child exits. A failure to prepare is the new `SkipReason::ScratchUnavailable` (`scratch-unavailable`), with a unit test.
  - `golang/go_mod_graph.rs` (`go mod graph`): a failure to prepare falls through the resolver ladder, as a missing `go` does.
  - `golang/warm_cache.rs` (`go mod download`): a failure to prepare is a failure class.
  - `git grep -n 'Command::new("go")' -- waybill-cli/src` lists no production call site without a scratch.
- [X] T007 [US1] In `read_only_scan.rs`, assert for `go-workspace` (online, offline), `go-module-offline`, `go-above-root` and `go-gowork-off`:
  - the tree record is empty;
  - the documents equal the base baselines;
  - the classifier summary line (analyzed, prod, test, not_needed, skipped) equals the base log's;
  - `go-module-offline` online still skips with `unresolvable-packages`;
  - **A read-only tree:** `go-workspace` copied and made read-only (`chmod -R a-w`, restored after) gives the same classifier summary line as the writable tree (spec edge case);
  - **A timed-out child:** a fake `go` on `PATH` sleeps 2 s, with `WAYBILL_GO_MOD_WHY_BUDGET_MS=200` and `TMPDIR` pointing at a test-owned directory. After the scan exits and the fake child ends (the test waits on a marker file it writes, so no process outlives the test), no `waybill-scratch-*` directory remains in that `TMPDIR` (FR-008).

## Phase 4: User Story 2, a stale Cargo.lock is not rewritten (P1)

**Goal**: FR-003, FR-004. **Independent test**: `cargo-stale` is byte-identical after an online scan, with C199 `absent-lockfile-stale`.

- [X] T008 [P] [US2] `waybill-cli/src/scan_fs/package_db/cargo.rs`:
  - `resolve_activated_deps_via_cargo_metadata` passes `--locked`;
  - a refusal (exit 101, stderr naming `--locked`) is `NoEvidenceReason::LockfileStale` (`absent-lockfile-stale`), with one WARN naming the workspace and the lock;
  - **unit tests:** the refusal parser on cargo 1.98's two messages ("cannot update the lock file", "cannot create the lock file"); another failure stays `CargoMetadataFailed`.
- [X] T009 [US2] In `read_only_scan.rs`, assert:
  - **`cargo-stale`:** the tree record is empty, and the optional dependency carries C199 `absent-lockfile-stale` in all three formats;
  - **`cargo-fresh`:** the tree record is empty, and the documents equal the base baselines.

## Phase 5: User Story 3, the test suite catches a scan that writes (P2)

**Goal**: FR-007. **Independent test**: a fake `go` that writes into its working directory makes a scan fail, naming the file.

- [X] T010 [US3] `waybill-cli/src/cli/scan_cmd.rs` and `.cargo/config.toml`:
  - **Debug builds only** (`#[cfg(debug_assertions)]`): with `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED` set, `sbom scan` takes a `ScanRootFingerprint` before the first reader and plugin, and again after every output is written.
  - **The comparison:** exclude the output paths (`--output`, the `--dump-catalogers` directory) and the files C337 records (US4). On any other difference, print `error: the scan changed files under the scan root: <path> (<change>), …` and exit 4 (`EXIT_SCAN_ROOT_CHANGED`), after the outputs are written.
  - **Enable it:** add `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED = "1"` to `.cargo/config.toml` `[env]`, with a comment naming this spec.
- [X] T011 [US3] In `read_only_scan.rs`:
  - **Control:** a fake `go` on `PATH` that writes `marker` into its working directory, then fails. A default scan of `go-workspace` exits 4 and names `marker`.
  - **The check's exclusions:** an `--output` inside the scan root does not trip the check.
  - **Absence:** a scan with the variable removed (`env_remove`) and the same fake `go` exits 0, so the check is what fails the control.
  - **No gaps:** each test T002 listed as clearing its child's environment sets `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED=1` on the child explicitly.
- [X] T012 [US3] Cost (SC-005, `specs/1975-read-only-scan/measurements/net_cost.md`):
  - run `cargo nextest run -p waybill --tests --no-fail-fast` 3 times with the variable and 3 times without, alternating;
  - record wall time min, median and max of each, and the ratio of medians;
  - record beside it that T011 left no test without the check (T002's list).

## Phase 6: User Story 4, an opt-in subprocess's writes are known (P3)

**Goal**: FR-006. **Independent test**: a plugin that writes into the scan root gives C337 in all three formats, and the debug check passes.

- [X] T013 [US4] Act on T003's decisions:
  - **Nix:** `--no-write-lock-file` on the project-flake calls (`nix/closure/`, `nix/eval/`) if T003 found a write.
  - **Gradle:** `--project-cache-dir <scratch>` in `gradle/subprocess.rs` if it suffices; otherwise Gradle joins the recorded writers.
- [X] T014 [US4] C337 `waybill:scan-root-writes`:
  - **When:** in `cli/scan_cmd.rs`, when a recorded writer will run (any `--plugin`; `--gradle-resolve` if T003 left Gradle writing), fingerprint the root before the plugins run and after the scan's last subprocess.
  - **The record:** a `DocumentFact` constant (as `catalog/import.rs`'s `IMPORTED_DOCUMENTS_DOC` is: `ParentOnly`, listed in `DECLARED_DOCUMENT_FACTS`) of `{files, by}`, emitted in the three formats, absent when empty.
  - **The catalog:** add the row to `docs/reference/sbom-format-mapping.md` with document scope, and the three `*_anno!` extractors.
  - **The debug check:** pass the recorded files to T010's comparison as exclusions.
- [X] T015 [US4] In `read_only_scan.rs`:
  - **A plugin that writes:** one creates `waybill-fixture-plugin-output.txt` under the scan root. C337 lists it with `by: ["plugin:<id>"]` in all three formats, and the debug check does not fail.
  - **A plugin that writes nothing:** no C337.
  - **`--warm-go-cache=per-workspace` on `go-workspace`:** the tree record is empty.

## Phase 7: Polish & cross-cutting

- [X] T016 Docs:
  - `docs/reference/sbom-format-mapping.md`: C199's `absent-lockfile-stale`, C196 `waybill:go-mod-why-reason`'s `scratch-unavailable`, and the C337 row;
  - a user-guide section "What a scan writes" (the contract's table, R4's measured opt-ins);
  - `--plugin` help (and `--gradle-resolve` if it writes);
  - `CHANGELOG.md` `[Unreleased]`;
  - CLAUDE.md "Recent Changes".
- [X] T017 Regenerate every committed baseline (each suite's `WAYBILL_UPDATE_*`, with `${=ENVS}`, excluding `WAYBILL_UPDATE_C249_BASELINE`).
  - **Check the changes:** run `check.py` over every changed document against T002's predictions. Gate: no unpredicted difference, and the controls fire.
  - **The debug check during the run:** any test it fails is a writer the prediction missed. Investigate it and record it as a miss, not a flake.
  - Record in `measurements/goldens.md`.
- [X] T018 After (`specs/1975-read-only-scan/measurements/after.md`):
  - run `measurements/scan_probe.sh` and `optin_probe.sh` with the branch's binary, and compare with research R0 and R4;
  - time the kubernetes reproduction's scan, 3 runs each with main's and the branch's binary, alternating, for the plan's performance goal.
- [X] T019 The gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest summary>' prepr -- ./scripts/pre-pr.sh`.
- [X] T020 Open the PR ("Closes #2035") and dispatch `public-corpus.yml` with `regen_goldens`.
  - Check every corpus golden change against the prediction (none expected).
  - The corpus job builds and tests with `--release`, so the debug-build check does not run there (corrected at T020: the first wording said it did).
  - Commit goldens only if any change.
- [X] T021 After the PR opens, run mutations on the decision points only (`measurements/mutations.py`, spec 1974's runner):
  - the scratch `GOWORK`;
  - the `-modfile` argument;
  - the upward `go.work` search;
  - the `use` rewrite, and the `replace` rewrite;
  - `GOWORK=off`;
  - the scratch-failure skip;
  - `--locked`, and the refusal parser;
  - the debug check's comparison, and its output exclusion;
  - C337's record.
- [X] T022 Final read-only corpus run on the PR head. Record it in the PR description (no commit after). Its result is in PR #2048's description, not here.

## Dependencies & Execution Order

- **T001–T003** run before any source change; they record the base.
- **T004** blocks **US3** and **US4**. **US1** (T005–T007) and **US2** (T008–T009) depend only on Setup.
- **US1:** T005 before T006, and T006 before T007.
- **US3** after US1, because its control uses `go-workspace`. **US4** after US3, because C337's files are exclusions of the debug check.
- **T016–T018** after all stories; **T019** after T017; **T020–T022** after the gate.

## Parallel opportunities

- **T008 (US2) alongside T005–T006 (US1):** different files.
- **T002 and T003:** different measurements.
- **T004 alongside T005:** different files.

## Implementation Strategy

- **MVP:** US1 closes #2035 and the `go.sum` writer, the two default-scan Go cases. US2 adds the `Cargo.lock` case (#1303).
- **US3** keeps them fixed: the debug check runs across the whole suite from then on.
- **US4** documents and records what cannot be prevented.
