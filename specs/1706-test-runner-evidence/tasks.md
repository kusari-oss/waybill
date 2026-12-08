# Tasks: Recognise shipped test and benchmark programs by what is inside them

**Input**: `specs/1706-test-runner-evidence/` (spec, plan, research, data-model, contracts/document.md, quickstart)
**Base commit**: `dee52f9a`. Tests are requested by the spec (SC-001 to SC-005).

**Rules for every task:**
- **Real trees stay in CI.** ROCm, other projects' trees and control trees are fetched and scanned only in `kusari-sandbox/waybill-fixture-therock-sdk` CI. Only small reports are read back.
- **Synthetic fixtures.** Fixture names are `waybill-fixture-*`; no host path goes in a committed file.
- **Predictions.** Every count is predicted in its measurement file before the run, then marked held or failed.
- **Never as evidence:** a file's name, path, directory, project or vendor (FR-005). Names are used only to *find* candidate trees (research R3).
- **Python** as `python3 -I -B`. Never pipe a check through `head`. Mutations restored with `cp` and checked with `cmp`.
- **Exhaustive matches.** Every `match` on `TestRule` and C62 values stays exhaustive.

## Phase 1: Setup

- [ ] T001 Build the base binary from a worktree at `dee52f9a` as `target/release/waybill-base-1706`. Record commit, toolchain and host in `specs/1706-test-runner-evidence/measurements/environment.md`.
- [ ] T002 (a push to the public fixture repository's `main`, as for every earlier census) In the fixture repository, add `census/candidates_1706.py` and `.github/workflows/census-1706.yml`, `job: candidates` (research R3). It finds candidate trees and pins each by URL, version and sha256 in the report:
  - Ubuntu 24.04 `Contents-amd64` (snapshot date pinned): packages with programs under `/usr/libexec/installed-tests/` or named `*-tests`;
  - conda-forge `repodata.json` (date pinned);
  - PyPI wheels listing native test or benchmark programs;
  - Homebrew bottles.

  It then downloads a sample of each, extracts it (no package database), and reports the files carrying any research R2 evidence.
- [ ] T003 In the fixture repository, add `census/test_runners.py` and `job: evidence` to `census-1706.yml`. Inputs are the ROCm SDK (pinned as in spec 1705), the trees T005 keeps, and the controls (research R3: googletest built from its pinned release tarball and installed; Ubuntu `libgtest-dev`, `libbenchmark-dev`, `libbenchmark-tools`, `catch2`, `doctest-dev`; coreutils `test`, PostgreSQL `pgbench`, `redis-benchmark`, `sysbench`, `fio`).

  For every executable and shared library it records (FR-003):
  - per framework, the runner evidence found: imported symbols, defined dynamic symbols, defined `.symtab` symbols, framework strings, a compiled-in framework tree (from waybill's document);
  - program or library;
  - what links it;
  - whether waybill at the scanned ref already scopes it, and how;
  - whether a `.symtab` is present;
  - its ground-truth label (FR-003): test, benchmark, product or unknown, from provenance only. Control trees are product; `installed-tests` directories and `*-tests` packages are test; spec 1533's declarations are test; ROCm's #1896 programs are labelled from their CTest or packaging evidence where it exists, else unknown.

  Mach-O and PE files are counted, and read only through waybill's document (research R3).

  It writes a JSON report and a step summary, and is checked locally on synthetic trees before it is pushed.

## Phase 2: Foundational — measure at the base (blocks every story)

No source file under `waybill-cli/src` changes in this phase.

- [ ] T004 Write the predictions for the candidate census in `measurements/candidates.md`, dispatch `job: candidates`, and record what it found.
- [ ] T005 From T004, keep at least four non-ROCm trees from at least three projects (SC-004), each pinned. Record why each was kept and why the others were not, and whether any real product with a self-test mode was found. If none was, write so in `candidates.md`: that case is then covered only by T009's synthetic fixture, and the PR says so. **If fewer than two non-ROCm projects qualify, stop and report:** no rule can satisfy SC-004.
- [ ] T006 Write predictions in `measurements/baseline.md`, then dispatch `job: evidence` at `waybill_ref=dee52f9a` on the ROCm SDK, T005's trees and the controls. Record the measured counts per tree beside the predictions, held or failed, with run IDs.
- [ ] T007 Write `measurements/rule.md` (FR-004, FR-006). For each candidate rule, its coverage of the payload per tree and its false positives per control. The candidates include:
  - (a) a program importing or defining a framework's runner;
  - (b) (a) plus the framework's own `main` evidence;
  - (c) a program with a compiled-in framework tree and runner evidence;
  - (d) each framework-library signal (US3).

  Coverage and false positives are counted against T003's ground-truth labels only (`unknown` counts toward neither). Choose the rule with zero false positives and the most coverage, held on at least two non-ROCm projects. **If none is clean, stop** (FR-009): the PR is the census, C226 candidates and this record.
- [ ] T008 Write `measurements/goldens.md`: the format and corpus goldens predicted to change, with reasons, found by searching the committed documents for files with the chosen rule's evidence.
- [ ] T009 Synthetic trees and their base baselines in `waybill-cli/tests/fixtures/test_runner_evidence/`, through `waybill-cli/tests/test_runner_evidence.rs` (update switch `WAYBILL_UPDATE_TEST_RUNNER_EVIDENCE`). Commit with no source change. The trees, each built from synthetic ELF files carrying the evidence T007 adopted:
  - a googletest test program;
  - a Google Benchmark program;
  - a test program from a second framework family;
  - a framework library shipped as a product (a `-dev`-shaped tree);
  - a product tool named `waybill-fixture-x-test` with no runner evidence;
  - a product with a self-test mode (runner evidence without the framework's `main`, if T007 found that distinguishes it);
  - a test program inside a tree with an OS package database that owns it;
  - a control tree with none of these.

## Phase 3: User Story 2 — a program carrying a framework's runner is test (P1)

- [ ] T010 [US2] `waybill-cli/src/scan_fs/binary/test_runner.rs`: from a `BinaryScan`, the runner evidence T007 adopted (data-model "Runner evidence"). Framework signatures are a `const` table, one row per framework with the evidence T006 measured. Unit tests per row.
- [ ] T011 [US2] `waybill-cli/src/scan_fs/binary/scan.rs`, only if T007's rule needs evidence the scan does not keep: add exactly that (for example, imported names matching the table's runner symbols), nothing broader.
- [ ] T012 [US2] The binary tier writes the evidence as an internal annotation on the file entry (`scan_fs/binary/mod.rs`, `generate/root_selector.rs::is_internal_emission_key`).
- [ ] T013 [US2] `waybill-cli/src/scan_fs/test_scope.rs`:
  - the rule, applied to every binary file component with adopted evidence that nothing scoped already and no OS package owns, regardless of `installed_tree` (FR-013, FR-014);
  - new `TestRule` variants with C62 `test-runner` and `benchmark-runner`;
  - C226 `scoped` keys, and `runner-evidence` per framework with reasons not scoped;
  - C226 present when a declaration was read **or** any file had runner evidence, absent otherwise (FR-008). A test covers a tree with runner evidence and no declaration.
- [ ] T014 [US2] Docs: C62 and C226 in `docs/reference/sbom-format-mapping.md`; the parity extractors are unchanged (existing rows).
- [ ] T015 [US2] Tests in `waybill-cli/tests/test_runner_evidence.rs`:
  - each framework's program is test or benchmark scoped in all three formats, with its derivation;
  - the controls are not scoped;
  - the OS-owned program is not scoped and is counted;
  - the control tree is byte-identical;
  - a source check that `test_runner.rs` and the rule's code contain no path, directory or file-name condition (`Path`, `file_name`, `starts_with("/` and the like; research R6).

## Phase 4: User Story 3 — framework libraries (P3)

- [ ] T016 [US3] Only if T007 adopted a library signal: apply it in `test_scope.rs` with its C62 value. Test the library beside its programs (scoped) and the same library in a `-dev`-shaped tree (not scoped). Otherwise record "not adopted" in `rule.md` and skip.

## Phase 5: After and polish

- [ ] T017 Dispatch `job: evidence` at the branch head against `dee52f9a`. Write `measurements/after.md` with SC-001 to SC-004 per tree, held or failed, including googletest in the ROCm SDK and #1896's 10 programs.
- [ ] T018 Mutations in `measurements/mutations.md`, each caught by a test:
  - the rule applied to a library;
  - applied to an OS-owned file;
  - applied when another rule already scoped it;
  - the benchmark derivation swapped with the test one;
  - one framework row removed;
  - the `main`-evidence condition dropped (if adopted);
  - gated on `installed_tree`;
  - C226 counts not incremented.
- [ ] T019 Docs: `docs/architecture/scanning.md`, `CHANGELOG.md`, CLAUDE.md's Recent Changes entry by hand.
- [ ] T020 The pre-PR gate through `scripts/gate.sh` with both `--expect` patterns. `git diff dee52f9a -- Cargo.lock '*/Cargo.toml'` must be empty.
- [ ] T021 Open the PR: `Closes #1896` only if SC-001 to SC-004 hold, else `Refs`; golden changes listed with reasons; the attribution line. Get CI green, reading every job's conclusion.
- [ ] T022 Corpus: `gh workflow run public-corpus.yml -f branch=1706-test-runner-evidence -f regen_goldens=true`. Check the `scanned commit:` line; every changed golden must be in `goldens.md`.

## Dependencies

- T002 and T003 (fixture repository) come before T004 and T006.
- T005 can stop the work (too few projects), and so can T007 (no clean rule).
- US2 before US3. T017 after both.

**Parallel**: T002 and T003. T014 and T015 once T013 is in.

## Implementation strategy

The measurement is most of the work, and it decides everything else. US2 is one evidence table and one rule in an existing pass. US3 is conditional.
