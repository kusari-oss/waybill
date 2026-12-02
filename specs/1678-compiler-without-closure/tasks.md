# Tasks: The project's GHC without the closure, from Nix evaluation and from the Stack snapshot

**Input**: `specs/1678-compiler-without-closure/`: spec.md, plan.md, research.md (R1–R12), data-model.md, contracts/ (c219-project-compiler.md, stack-snapshot-retrieval.md, reasons.md), quickstart.md.

**Tests**: the spec requires them (fixtures in all three formats, parity, mutation-testing every compiler source, SC-005).
- Test functions are named `s1678_*`.
- Each new test must fail before the implementation task it guards.
- Fixtures are synthetic `waybill-fixture-*` only. No real coordinates, and nothing from any private repository.

**Order**: User Story 1 (measure) is P1 and blocks every behaviour change (FR-001), so it comes before the foundational phase.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: US1, US2 or US3, from spec.md

---

## Phase 1: Setup

- [X] T001 On branch `1678-compiler-without-closure`, do two things:
  - Record the base commit (`git merge-base HEAD main`) and the `waybill` binary built from it (`cargo build -p waybill`, `shasum -a 256 target/debug/waybill`) at the top of `specs/1678-compiler-without-closure/measurements/README.md`.
  - Create the `measurements/` directory.

  Every US1 measurement runs against that base, not against this branch's later code.

---

## Phase 2: User Story 1 — the gap is measured before it is closed (P1, blocks all behaviour changes)

**Goal**: a committed record of every project-compiler consumer, per-golden counts, the eval cost and Stack's rules (FR-001, US1).

**Independent test**: `python3 -I -B specs/1678-compiler-without-closure/measurements/probe.py` on the recorded inputs reproduces `probe-before.md` byte-for-byte, except the date line.

- [X] T002 [P] [US1] Write `specs/1678-compiler-without-closure/measurements/consumers.md`. List every consumer of the project compiler and every place the boot set is decided, with file:line and what each needs (release, series or store path). Start from research R1's table.
  - Re-verify each row by grepping `waybill-cli/src` for `compilers`, `ClosureCompilers`, `project_in_table`, `boot_set`, `candidate_series`, `boot_table::table` and `ANN_GHC_BOOT_LIBRARIES`.
  - Pipe the grep to a file or `wc -l`, never `head`, and record the hit count for each symbol so the list is shown to be complete.
- [X] T003 [P] [US1] Write `specs/1678-compiler-without-closure/measurements/stack-rules.md` from Stack's own documentation, citing the URL and the date read. Cover:
  - the `compiler:` key;
  - a compiler-only `resolver:`/`snapshot:` (`ghc-X.Y.Z`) and the `snapshot:` synonym;
  - a local custom snapshot file and whether its `compiler:` overrides its parent's (research R5 marks this as an inference to verify);
  - which `stack*.yaml` governs by default (`STACK_YAML` / `--stack-yaml`).

  If the documentation contradicts R5, stop and report before T004.
- [X] T004 [US1] Write `specs/1678-compiler-without-closure/measurements/probe.py`: Python 3 stdlib only, run as `python3 -I -B`, inputs passed as arguments, and nothing run from inside a downloaded tree. For every public-corpus Haskell golden (targets from `waybill-cli/tests/corpus_harness_195/manifest.rs`; the `nix-closure-*` ones are controls), it reports:
  1. the versionless components carrying C170 `compiler-supplied`, by name;
  2. the compiler each available source names:
     - Nix: `nix eval --json --expr` on `legacyPackages.<system>.haskellPackages.ghc.version`, or on `haskell.packages.<name>.ghc.version` with `? <name>` existence, at the `flake.lock`'s pinned nixpkgs revision. Which set to use is decided by the same textual rule as research R3 decision 1.
     - The `flake.nix` text: the series names.
     - Stack: the `stack.yaml` `compiler:`/resolver, the custom snapshot's `compiler:`, and the locked snapshot. The snapshot is retrieved with `urllib`, verified against the lock's sha256 and size, and its `resolver.compiler` read.
  3. per golden:
     - how many of (1) are in `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/ghc_boot_libraries.tsv` for that compiler;
     - how many are only in the union because of another series, with the nixpkgs package-set version each would take;
  4. `with-compiler:` occurrences in any `cabal.project*` (research R12);
  5. the predicted per-component change list under contracts/c219-project-compiler.md and contracts/reasons.md. This prediction is what T043 compares against.

  It records the run date and the sha256 of every input file: goldens, TSV, locks, snapshots, `flake.lock`s.
- [X] T005 [US1] Run T004 against the corpus checkouts in `~/.cache/waybill/corpus/` and write `specs/1678-compiler-without-closure/measurements/probe-before.md`.
  - Re-run it once more and diff the two outputs. Any difference other than the date line means the probe is not reproducible: fix it before going on.
  - Confirm the spec's figures: 27 / 24 / 3 for `haskell-security-advisories` and `lts-24.35 → ghc-9.10.3`. If any figure differs, correct the spec's Context and SC-001 first (CLAUDE.md "measure first").
- [X] T006 [P] [US1] Write `specs/1678-compiler-without-closure/measurements/eval-cost.md`. Time `nix eval` of today's `versions_expr` against the same expression with the compiler attribute added. This is one variable (the added attribute), compared at the same revision.
  - N ≥ 3 each, as min/median/max.
  - Warm store, and cold store: a fresh `--store <tmpdir>` per run.
  - Use the `haskell-security-advisories` pinned revision and its declared names.
- [X] T007 [US1] Commit `measurements/` (README.md, consumers.md, stack-rules.md, probe.py, probe-before.md, eval-cost.md).
  - If T004 found any `with-compiler:`, draft an issue body (synthetic example only) into `measurements/README.md` and ask the user before filing.
  - **Checkpoint**: no file under `waybill-cli/src` changes before this commit.

---

## Phase 3: Foundational (blocks US2 and US3)

- [X] T008 [P] Add `GhcRelease::from_version("9.10.3")` and `GhcRelease::from_label("ghc-9.10.3")` in `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/closure_compilers.rs`, sharing `from_store_path`'s `X.Y.Z` rule (one parser, not two).
  - Unit tests `s1678_release_parsing`: `9.10.3` is accepted; `9.10`, `9.13.20250101` (ghcHEAD), `ghc-binary-9.8.4` (for `from_label`: non-bootstrap only) and the empty string are refused.
- [X] T009 Create `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/project_compiler.rs` and register it in `mod.rs`. Contents:
  - `ProjectCompiler { release, source, system, evidence }`.
  - `CompilerSource` (`NixEval`, `StackSnapshot`, `StackCompilerKey`, `StackCompilerResolver`, each with `as_str`).
  - `NoCompilerReason` (the 11 values of data-model.md, each with `as_str`).
  - `NonClosureCompilers { eval: Option<Result<ProjectCompiler, (NoCompilerReason, Vec<String>)>>, stack: Vec<Result<ProjectCompiler, NoCompilerReason>> }`, the `Vec<String>` holding `sets` for the eval reasons.
  - `NonClosureCompilers::document_value(table_date) -> Option<serde_json::Value>`, producing exactly the four shapes in contracts/c219-project-compiler.md (established eval, established Stack with `evidence`, not established with `reason`/`sets`, several established with `projects`). Keys are sorted; exactly one of `project`, `projects` or `reason` carries the outcome, and `projects` is sorted by `(source, evidence)`.

  Unit tests `s1678_c219_*` cover one test per shape, plus:
  - the "absent-from-table" compiler, which has `project` set and no `reason`;
  - `None` when there is nothing to report.
- [X] T010 [P] Add `host_system()` to `project_compiler.rs`, mapping `std::env::consts::{ARCH, OS}` to a Nix double (`x86_64-linux`, `aarch64-darwin`, `x86_64-windows`) per research R7. Unit test `s1678_host_system_is_a_nix_double` checks the shape `^[a-z0-9_]+-(linux|darwin|windows)$`.
- [X] T011 Change `apply_compiler_version` in `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/mod.rs` (~line 1918) to take whether the release came from the closure.
  - Off the closure it sets `c.sbom_tier = Some("source")`; on the closure it leaves the tier as today.
  - Update both existing callers (`mod.rs` enrich, and `closure_identity.rs` if it calls it) to pass `closure = true`.
  - Unit test `s1678_off_closure_compiler_version_is_source`.
- [X] T012 [P] Add unit test `s1678_source_boot_library_is_not_lifted` to `waybill-cli/src/resolve/closure_resolved_tier.rs`. A component with C218, tier `source` and no C203 goes through `retier` unchanged, and the `RetierSummary` is all zero (research R8). This must pass with no code change; it pins the interaction.
- [X] T013 In `waybill-cli/src/cli/scan_cmd.rs`, render C219 for non-closure documents.
  - Keep the closure branch at ~line 6197 byte-identical.
  - Add an `else` branch that renders `NonClosureCompilers::document_value` under the applicability rule (contract: the nixpkgs-Haskell pass ran, or a lock governs a Haskell component).
  - C249 stays closure-only.
  - At this point nothing fills `NonClosureCompilers` yet. T022 and T036 do.

**Checkpoint**: `cargo clippy --workspace --all-targets` is clean. Existing goldens and tests are unchanged, because nothing populates the new record yet.

---

## Phase 4: User Story 2 — a Nix-built project's boot libraries carry versions without the closure (P1)

**Goal**: under `--nix-eval` with no `--nix-closure`, the evaluated package set's GHC narrows the boot set and versions the boot libraries (FR-003–FR-006).

**Independent test**: the `waybill-fixture` flake on `pkgs.haskellPackages` declaring `base, process, file-io`, scanned with `--nix-eval` against a stub `nix`, emits:
- `base` and `process` at the stub release's table versions, C218, tier `source`;
- `file-io` at the package-set version;
- C219 `source: nix-eval`;

all in three formats, with parity.

### Tests for User Story 2 (write first; each must fail before T019–T022)

- [X] T014 [P] [US2] In `waybill-cli/src/scan_fs/package_db/nix/eval/invoke.rs` `expr_tests`, add `s1678_expr_*`:
  - the expression for `HaskellPackages` contains `hp.ghc.version` under `tryEval`;
  - for `Named("ghc96")` it contains `pkgs.haskell.packages ? ghc96` and `pkgs.haskell.packages.ghc96.ghc.version`;
  - it stays pinned (`github:NixOS/nixpkgs/<rev>`) and literal in the system;
  - an unsafe set name (`a"b`, `${x}`) is refused before interpolation;
  - `resolving_argv` still passes `argv_is_safe`.
- [X] T015 [P] [US2] In `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/mod.rs` `enrich_tests`, add `s1678_package_set_ref_*` for the textual reader:
  - `pkgs.haskellPackages` gives `HaskellPackages`;
  - one `haskell.packages.ghc96` gives `Named("ghc96")`, even when `haskellPackages` also appears;
  - two distinct names give `Several`;
  - `haskell.packages.${compiler}` and `haskell.packages."${c}"` give `NotLiteral`;
  - neither gives `None`;
  - a name like `ghc9122-patched` is read as one literal name, not as `ghc912`.
- [X] T016 [US2] A stub `nix` in `waybill-cli/tests/haskell_compiler_without_closure.rs` answers the resolving evaluation with the versions plus `_waybill_compiler: {defined, version}`, configurable as a version, an absent set, or a failure. The compiler answer is a reserved key in the same map, not a wrapper, so every existing stub's plain `{name: version}` answer still parses (as "no compiler answer").
- [X] T017 [US2] Create `waybill-cli/tests/haskell_compiler_without_closure.rs` (`#![cfg(unix)]`, `#![allow(clippy::unwrap_used)]`). Build the fixtures in tempdirs with a seeded `WAYBILL_NIXPKGS_CACHE`, following `nix_haskell_overlay_pins.rs` `seed_cache`/`project`/`scan`. Scan all three formats, then `common::parity::assert_parity`. Tests:
  - `s1678_eval_versions_boot_libraries`: stub release `9.10.3`. `base@4.20.2.0` and `process@1.6.26.1` carry C218 `ghc-9.10.3`, tier `source`, and no C170/C171/C151. C219 is `{"source":"nix-eval","project":"ghc-9.10.3",…}`.
  - `s1678_eval_drops_other_series_boot_names`: `file-io` (in the seeded configuration of another series only) takes the seeded package-set version (acceptance 2).
  - `s1678_eval_named_set_is_used`: the flake names `haskell.packages.ghc96`, and the stub answers `9.6.6` for that set and `9.10.3` for `haskellPackages`. Versions are 9.6.6's (acceptance 3).
  - `s1678_eval_non_stock_set_establishes_nothing`: the stub answers `"absent"`. Boot libraries are versionless, C170 `compiler-supplied`, and C219 has `reason: non-stock-package-set`, `sets: [name]` (FR-006).
  - `s1678_eval_degrades_with_a_reason`: three cases, each giving today's versionless output plus the matching C219 `reason`:
    - no `--nix-eval` → `not-requested`;
    - `--offline` → `offline`;
    - stub failure → `evaluation-failed`.
  - `s1678_eval_absent_from_table`: stub `9.99.1`. Boot libraries stay `compiler-supplied`, and C219 has `compilers: {"ghc-9.99.1":"absent-from-table"}`, `project: "ghc-9.99.1"`, no `reason`.
  - `s1678_eval_win32_only_on_windows`: `Win32` declared, eval system `x86_64-linux`, so `Win32` is not versioned.

  Confirm every test fails now, and record which assertion fails.
- [X] T018 [US2] Add `s1678_closure_wins_over_eval` to `waybill-cli/tests/closure_resolved_tier.rs` (whose closure-stub helpers it reuses), using `common::nix_stub` with `--nix-closure --nix-eval`.
  - The emitted CDX equals the same scan without `--nix-eval` after normalization (`common::normalize`).
  - C219 has no `source` key.
  - The boot libraries' tier is `build`.

### Implementation for User Story 2

- [X] T019 [US2] In `waybill-cli/src/scan_fs/package_db/nix/eval/mod.rs` and `result.rs`:
  - Add `SetCompiler { Version(String), Absent { set: String }, Failed }` and `EvaluatedSet { versions, compiler: Option<SetCompiler> }`.
  - Change `Evaluator::evaluate_versions` to take `set: Option<&PackageSetRef>` and return `EvaluatedSet`.
  - Thread `compiler` into `EvaluationOutcome`.
  - Update `SpyEvaluator` and the `names.is_empty()` early return (no names means no compiler query).
- [X] T020 [US2] In `waybill-cli/src/scan_fs/package_db/nix/eval/invoke.rs`, extend `versions_expr`. The output is `{ versions = <today's attrset>; compiler = <query or null>; }`, and `NixEvaluator::evaluate_versions` parses it.
  - A set name failing `is_safe_attribute_name` gives `compiler: None` with a `tracing::warn!`.
  - T014 now passes.
- [X] T021 [US2] In `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/mod.rs`, add `PackageSetRef` and `package_set_ref(scan_root)` beside `candidate_series` (research R3 decision 1), reading `flake.nix` only. Pass it to both `super::eval::run` calls (~lines 999 and 1479). T015 now passes.
- [X] T022 [US2] In `enrich` (`mod.rs` ~lines 1117–1128), set `project_compiler` as follows:
  1. `opts.compilers.project_in_table()` (the closure), unchanged;
  2. otherwise the eval outcome's `SetCompiler::Version` parsed by `GhcRelease::from_version`, when it is in the table, with `system = outcome.system`.

  Then pass `closure = opts.compilers.is_some()` to `apply_compiler_version`, so off-closure versions get tier `source`.
  - Record a `NonClosureCompilers.eval` outcome on `EnrichmentSummary` (new field `project_compiler`), with reasons per research R3 decision 5.
  - In `scan_cmd.rs`, feed it to T013's renderer. Leave it `None` whenever the closure tier ran, so closure documents are untouched.
  - T017 and T018 now pass.
- [X] T023 [US2] Mutation-test the eval source and record each run in `specs/1678-compiler-without-closure/measurements/mutations.md`:
  - (a) force the eval compiler to `None`;
  - (b) ignore `Named` and always query `haskellPackages`;
  - (c) drop the off-closure tier change;
  - (d) emit `source` on closure documents.

  Each mutation must fail at least one named `s1678_*` test.
  - Back up with `cp` and restore with plain `cp` (no `-p`, no `touch -r`), then `touch` the file and `cargo build -p waybill`.
  - Never `git checkout` an uncommitted file.

**Checkpoint**: US2 is complete and independently testable. Commit.

---

## Phase 5: User Story 3 — a Stack project's boot libraries carry the snapshot compiler's versions (P2)

**Goal**: for packages a `stack.yaml.lock` governs, the compiler comes from `compiler:`, a compiler-only resolver, a custom snapshot's `compiler:`, or the verified locked snapshot (FR-007), and the reason texts are corrected (FR-009).

**Independent test**: a `waybill-fixture` Stack project pinned to `lts-24.35`, with the snapshot seeded in `WAYBILL_STACK_SNAPSHOT_CACHE`, emits:
- online, `base@4.20.2.0` and `process@1.6.26.1`, tier `source`, C219 `source: stack-snapshot`, and no "no stack.yaml.lock fallback" anywhere;
- offline with an empty cache, the boot libraries versionless with C219 `reason: offline`.

### Tests for User Story 3 (write first; each must fail before T031–T036)

- [X] T024 [P] [US3] Add unit tests `s1678_snapshot_*` in the new `waybill-cli/src/scan_fs/package_db/haskell/stack_compiler.rs` test module, against a `SnapshotSource` trait stub (contracts/stack-snapshot-retrieval.md):
  - a verified body is cached and parsed;
  - a wrong digest gives `snapshot-sha256-mismatch`, with nothing cached;
  - a wrong length gives the same reason;
  - a body over `size` is aborted (`snapshot-unreachable`, detail `size`);
  - an `http://` URL is refused by the real `HttpSnapshotSource` without a request;
  - a cache hit makes zero source calls;
  - a corrupt cache entry is discarded and re-fetched;
  - `--offline` with a miss gives `offline` with zero calls;
  - a lock with no URL or sha256 gives `snapshot-unreachable` (`lock-incomplete`).

  Route env vars through `crate::testing::EnvGuard`. There is no local HTTP server: the https-only rule refuses `http://127.0.0.1`. The real `HttpSnapshotSource` is covered by the https refusal and by unit tests of its capped body reader over an in-memory `Read`; its GET, timeout and redirect handling are `reqwest`'s, exercised once by T039's corpus hydration against the real snapshot host.
- [X] T025 [P] [US3] Add unit tests `s1678_stack_order_*` in `stack_compiler.rs`:
  - `compiler:` wins over everything;
  - `resolver: ghc-9.8.4` and `snapshot: ghc-9.8.4` give `stack-compiler-resolver` with no fetch;
  - a local `resolver: snapshot.yaml` whose file has `compiler: ghc-9.6.6` gives `stack-compiler-key` with `evidence` = that file;
  - a local file without `compiler:` falls through to the locked snapshot;
  - the snapshot YAML's `resolver.compiler`, then top-level `compiler`, is read; neither gives `snapshot-names-no-compiler`;
  - `ghc-9.13.20250101` gives `release-unparseable`;
  - `stack-ghc96.yaml` beside `stack.yaml` is ignored.
- [X] T026 [P] [US3] In `waybill-cli/src/scan_fs/package_db/haskell.rs` tests, add `s1678_reason_*` (contracts/reasons.md):
  - With a lock governing the manifest, a dependency not pinned by the lock carries the new snapshot string, never `no stack.yaml.lock fallback`.
  - Without a lock, the old string is unchanged.
  - A cabal-only project is unchanged.

  Update the existing assertion near line 3761 if its premise changes.
- [X] T027 [US3] Add integration tests to `waybill-cli/tests/haskell_compiler_without_closure.rs`:
  - The fixture is built in a tempdir: `stack.yaml` (`resolver: lts-24.35`), a `.cabal` or `package.yaml` declaring `base, process, waybill-fixture-dep`, and a `stack.yaml.lock`.
  - The lock's `completed.url` is `https://waybill-fixture.invalid/lts/24/35.yaml`, with the sha256 and size of a synthetic snapshot body whose `resolver.compiler` is `ghc-9.10.3`.
  - That body is seeded into `WAYBILL_STACK_SNAPSHOT_CACHE` as `<sha256>.yaml`, so no network is used; the `.invalid` host guarantees that a request would fail.

  Tests (all three formats, `assert_parity`):
  - `s1678_stack_snapshot_versions_boot_libraries` (SC-003);
  - `s1678_stack_offline_empty_cache_gives_reason`;
  - `s1678_stack_offline_seeded_cache_matches_online`;
  - `s1678_stack_compiler_key_wins` (`compiler: ghc-9.6.6` gives 9.6.6's versions, even with an unusable cache);
  - `s1678_stack_compiler_only_resolver`;
  - `s1678_stack_mismatched_cache_entry_is_not_trusted` (a wrong body under the right name gives no versions and `reason`);
  - `s1678_stack_no_lock_is_unchanged` (no C219, today's reason text);
  - `s1678_stack_never_says_no_lock_when_locked`. This one walks every component's C151 in every format.

  Confirm each fails now.
- [X] T028 [US3] Add `s1678_stack_and_eval_disagree` to `waybill-cli/tests/haskell_compiler_without_closure.rs`.
  - The project has `flake.nix`/`flake.lock` (stub `nix` answering `9.10.3`) and a Stack lock whose snapshot names `ghc-9.6.6`, with `--nix-eval`.
  - Boot libraries governed by the lock carry 9.6.6's versions.
  - C219 has `project: null`, `projects` listing both releases with their sources, and no `reason` (FR-007, contracts/c219-project-compiler.md).
  - Boot libraries not governed by the lock carry 9.10.3's versions.
- [X] T029 [US3] Add `s1678_two_locks_two_compilers` to `waybill-cli/tests/haskell_compiler_without_closure.rs`. Two Stack projects in one scan both declare `base`; their locks name different releases. `base` is versionless with C170 `compiler-supplied`, and C219 lists both releases in `projects`, with no `reason` (research R11).
- [X] T030 [US3] Add `s1678_closure_wins_over_stack` to `waybill-cli/tests/closure_resolved_tier.rs` (closure-stub helpers). A `--nix-closure` stub scan of a project that also has a Stack lock is identical to the same scan with the lock removed, apart from the lock's own components. No new C219 keys appear.

### Implementation for User Story 3

- [X] T031 [US3] In `waybill-cli/src/scan_fs/package_db/haskell.rs`:
  - `StackSnapshot` gains `url` and `size` from `completed`.
  - Expose `pub(crate) fn stack_projects(root, exclusions) -> Vec<StackProjectView>`, giving the `stack.yaml`, the lock beside it, `compiler:`, `resolver:`/`snapshot:`, the snapshot entries, and `lock_governed_dirs`. Reuse the reader's existing parsers; do not add a second YAML model.
  - Reader output stays byte-identical.
- [X] T032 [US3] In `haskell.rs` `build_design_tier_components` (~line 2938):
  - Choose the new C151 string when a `stack.yaml.lock` governs the manifest's directory (via `lock_governed_dirs`). Add the constants per contracts/reasons.md.
  - T026 now passes.
  - Add the two strings to C151's locked string list in `docs/reference/sbom-format-mapping.md` in the same commit (`feedback_sbom_format_mapping_extractor_gate`: the doc gate is in the lib target).
- [X] T033 [US3] Create `waybill-cli/src/scan_fs/package_db/haskell/stack_compiler.rs` (register the module beside `hpack`/`nix_refs`) with:
  - `SnapshotSource` trait;
  - `HttpSnapshotSource`: `reqwest` blocking, https only, timeout from `--nixpkgs-timeout-secs`, and the body read through a capped reader;
  - the cache: root `WAYBILL_STACK_SNAPSHOT_CACHE` or `~/.cache/waybill/stack-snapshots`, entries `<sha256>.yaml`, atomic temp+rename write, digest re-verified on read;
  - verification through `waybill_common::types::hash::ContentHash` (SHA-256).

  T024's retrieval tests now pass.
- [X] T034 [US3] In `stack_compiler.rs`, add `resolve(project, source, offline) -> Result<ProjectCompiler, NoCompilerReason>` with the research R5 order and the snapshot YAML read (`resolver.compiler`, then `compiler`; `serde_yaml` into a struct with only those keys). The system is `host_system()`. T025 now passes.
- [X] T035 [US3] In `stack_compiler.rs`, add `apply(components, projects, source, offline) -> Vec<Result<ProjectCompiler, NoCompilerReason>>`:
  - Govern each component through `waybill:source-files` under the lock's governed dirs.
  - Boot membership: with a release, `boot_table::table().names(release)`; without one, the union over `releases()`.
  - Version through `boot_table::version_of(…, system)` and `apply_compiler_version(closure = false)`.
  - A library governed by locks that disagree stays versionless.
  - A boot library left unversioned gets C170 `compiler-supplied` and the boot C151 string.
  - Record the renames, so edges are rewritten (#980).
- [X] T036 [US3] In `waybill-cli/src/cli/scan_cmd.rs`:
  - Call `stack_compiler::apply` before `nhp::enrich` (~line 4838) only when the closure tier did not produce a closure.
  - Pass `offline` and `args.nixpkgs_timeout_secs`.
  - Apply its renames to `relationships` (as `apply_renames` does after `enrich`).
  - Put its results into `NonClosureCompilers.stack`.
  - Merge with the eval outcome for C219 (several established releases → `projects`, no `reason`).

  T027–T030 now pass.
- [X] T037 [P] [US3] Widen `--nixpkgs-timeout-secs`'s help text in the scan args (`waybill-cli/src/cli/scan_cmd.rs` ~line 1436) to say it also bounds the Stack snapshot retrieval. Update any CLI help golden or doc that quotes it (grep for the old text first).
- [X] T038 [US3] Mutation-test each Stack source (research R5 steps 1–4), the sha256 comparison, the size cap and the reader's lock-governed reason branch, appending to `measurements/mutations.md`. Each mutation must fail a named `s1678_*` test. Use the same `cp`/`touch`/rebuild discipline as T023.

**Checkpoint**: US3 is complete. Commit.

---

## Phase 6: Corpus goldens (SC-001, SC-002, SC-004, FR-010)

- [X] T039 Add `hydrate_stack_snapshots` to `waybill-cli/tests/corpus_harness_195/cache.rs`, beside `hydrate_nixpkgs`.
  - For each `stack.yaml.lock` in the checkout, `curl -fsSL` its `completed.url`.
  - Verify the sha256 and size, and write `<corpus cache>/stack-snapshots/<sha256>.yaml`. A failure is a loud `CorpusInfraError`.
  - Call it wherever `hydrate_nixpkgs` is called (~lines 311, 368).
  - Set `WAYBILL_STACK_SNAPSHOT_CACHE` to that directory where `harness.rs` sets `WAYBILL_NIXPKGS_CACHE`.
- [X] T040 Grep `waybill-cli/tests/corpus_harness_195/expectations.rs` and `invariant-declarations.toml` for assertions on Stack boot libraries' `compiler-supplied`, C151 text or C219 presence. Update each with a comment citing this spec, or record "none found" with the grep's count in `measurements/after.md`.
- [X] T041 Run the full gate with no `+toolchain`:

  `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`

  Record the Summary line and the doctest result lines. Enumerate the `s1678_*` tests that ran (`grep -oE 's1678_[a-z0-9_]+' <gate log> | sort -u`) and compare them with the list in this file. Every one must appear.
- [ ] T042 Commit, push the branch, and dispatch: `gh workflow run public-corpus.yml -f branch=1678-compiler-without-closure -f regen_goldens=true`.
  - Confirm the run checked out this branch's HEAD SHA (`feedback_a_green_run_can_report_an_untested_sha`).
  - Download the artifact and verify its file count against the corpus target count × 3.
- [ ] T043 Compare each regenerated golden with the committed one, normalized and sorted (`feedback_verify_golden_churn_normalized`), then:
  - Every `nix-closure-*` golden is byte-identical (FR-010).
  - Every changed component matches a predicted line in `probe-before.md`, and every predicted line is present.

  Write `specs/1678-compiler-without-closure/measurements/after.md` with predicted vs actual and 0 mismatches. Any mismatch is explained or fixed before the goldens are committed.
- [ ] T044 Measure SC-001 and SC-002 locally (research R10). Scan the `haskell-security-advisories` corpus checkout with `--nix-eval` (online, no `--offline`) and run osv-scanner 2.7.1 offline (`osv-scanner scan source --offline --download-offline-databases --format json -L bom.cdx.json`) on main's output and on this branch's. Record in `after.md`:
  - the 24 versioned boot libraries;
  - the three nixpkgs-versioned packages;
  - HSEC-2023-0007 on `base`;
  - no HSEC on a boot library whose range excludes the emitted version.
- [ ] T045 Commit the verified goldens (from the dispatch artifact only, every file checked in T043) with a message naming the dispatch run id.

---

## Phase 7: Polish & cross-cutting

- [ ] T046 [P] Update `docs/reference/sbom-format-mapping.md`. Read the C219 extractors (`waybill-cli/src/parity/extractors/{cdx.rs:988,spdx2.rs:721}`) first to confirm they compare the whole string; no extractor change is expected.
  - C219: `source`, `reason`, `evidence`, `sets`, `projects`, applicability for non-closure documents, and "absent `source` means the closure".
  - C218: tier `build` under `--nix-closure`, `source` otherwise.
  - C170: Stack boot libraries can carry `compiler-supplied`.
- [ ] T047 [P] Add `CHANGELOG.md` `[Unreleased]` and the `CLAUDE.md` "Recent Changes" entry for `1678-compiler-without-closure`: measured figures from `after.md`, "Zero new Cargo dependencies".
- [ ] T048 Run the close-out verification (`feedback_a_task_can_be_unimplemented_not_unticked`):
  - For every ticked task, confirm its claim in the diff.
  - Confirm `git diff main -- Cargo.lock '**/Cargo.toml'` is empty (FR-012).
  - Run the private-identifier grep (the pattern is kept outside the repository, never written into it) over `git diff main`, every commit message and the PR body: it must give 0 hits.
- [ ] T049 Open the PR (title `Spec 1678: the project's GHC without the closure, from Nix evaluation and the Stack snapshot (#1789, #1790)`). The body:
  - covers summary, measurements and golden churn;
  - uses `Refs #1789, #1790, #1707`;
  - makes no tool comparisons;
  - ends with `---` and the AI-assistance line.

  Report CI per job to the user; landing is theirs.

---

## Dependencies & Execution Order

- **Phase 1 → Phase 2 (US1)**: US1 must be committed (T007) before any `waybill-cli/src` change (FR-001).
- **Phase 3 (Foundational)**: T008–T013. T009 depends on T008; T011 is independent of T009; T013 depends on T009.
- **US2 (Phase 4)**: depends on Phase 3. Tests T014–T018 before T019–T022, then T023.
- **US3 (Phase 5)**: depends on Phase 3. T028 needs US2's eval source (T022), so it runs after US2. Everything else in US3 is independent of US2.
- **Phase 6**: after US2 and US3. T043 depends on T005's predictions.
- **Phase 7**: after Phase 6.

## Parallel Examples

- US1: T002, T003 and T006 together, then T004 → T005.
- Phase 3: T008, T010 and T012 together, then T009 → T013, and T011.
- US2 tests: T014 and T015 together; T016 → T017 → T018.
- US3 tests: T024, T025 and T026 together; then T027 → T028–T030.
- Polish: T046 and T047 together.

## Implementation Strategy

1. **MVP = US1 + Phase 3 + US2.** This closes #1789 for `--nix-eval` users, and the corpus is unaffected apart from C219 `not-requested`. It can be gated and reviewed alone if US3 stalls.
2. **Then US3**, which closes #1790 and is the part that changes the Stack corpus goldens.
3. One PR, one gate (spec: "One gate, one PR"). The increments above are commits, not PRs.
