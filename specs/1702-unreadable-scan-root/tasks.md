# Tasks: Refuse a scan root the scanner cannot read

**Input**: `specs/1702-unreadable-scan-root/` (spec, plan, research, quickstart)
**Base commit**: `7826bf3a`. Tests are requested by the spec (FR-008, SC-005).

**Rules for every task:**
- Fixture names are `waybill-fixture-*`. No host path in a committed file.
- Never pipe a check through `head`. Run Python as `python3 -I -B`.
- A mutation is reverted with `cp` and confirmed with `cmp`, and its edit must compile.
- A test that sets a mode restores it before the temporary directory is dropped.
- Mode tests skip, with a printed reason, when the user can read a mode-000 directory (running as root).

## Phase 1: Setup

- [ ] T001 Build the base-commit release binary as `target/release/waybill-base-1702`. Record the environment (commit, toolchain, OS, effective user id, and whether that user can list a mode-000 directory) in `specs/1702-unreadable-scan-root/measurements/environment.md`

## Phase 2: Foundational — measure at the base commit (blocks every story)

No source file under `waybill-cli/src` changes in this phase.

- [ ] T002 FR-001, FR-002: write `measurements/modes.md`.
  - Write research R2's predictions first.
  - Then scan with the base binary a root holding a `requirements.txt` at mode 000, 444, 111 and 555, plus:
    - a readable root whose only subdirectory is mode 000;
    - a root that is a symbolic link to a mode-000 directory;
    - an empty readable directory;
    - an empty directory at mode 444.
  - For each, record the exit status, the component count, `waybill:graph-completeness`, the WARN lines, and whether the document was written. Also record what `read_dir` and the first entry's `symlink_metadata` return.
  - State which cases count as unreadable, and why.
- [ ] T003 FR-003: write `measurements/commands.md`.
  - Search `waybill-cli/src/cli/` for every option that takes a directory to scan, and add any to the list: `sbom scan --path`, `repo report --path`, `--image`, `--helm-chart`, `--cmake-build-tree`, the archive descent's members.
  - For each, measure with the base binary whether a mode-000 directory gives a quiet empty result, and record the verdict.
- [ ] T004 Save the baseline of the unreadable-subdirectory tree (three formats, warnings, status) at the base source, through `waybill-cli/tests/unreadable_scan_root.rs` with an update switch, in `waybill-cli/tests/fixtures/unreadable_scan_root/`. Commit phase 2 with no source change.

## Phase 3: User Story 1 — a scan of an unreadable directory fails instead of claiming completeness (P1)

**Goal**: `sbom scan --path` refuses a root the scan could see nothing in.
**Independent test**: each unreadable case exits 1 with the error and writes no file. The controls are unchanged.

- [ ] T005 [US1] `waybill-cli/src/scan_fs/root_access.rs`:
  - add `ensure_readable_dir(path) -> Result<(), RootAccessError>`. It fails when `read_dir` fails, or when the first entry's `symlink_metadata` fails. An empty listable directory passes;
  - add `RootAccessError { path, operation, source }` with `Display`;
  - add unit tests `s1702_*`: a readable directory, an empty one, and on Unix modes 000, 444 and 111, each skipping as root;
  - declare the module in `waybill-cli/src/scan_fs/mod.rs`.
- [ ] T006 [US1] In `waybill-cli/src/cli/scan_cmd.rs`, call it right after the existing `--path` directory check. The error is "--path must be a readable directory: {path} ({reason})".
- [ ] T007 [US1] Tests in `waybill-cli/tests/unreadable_scan_root.rs` (`#![cfg(unix)]`):
  - the three unreadable modes, and the symbolic link to one, each exit 1. Stderr contains "--path must be a readable directory:" and the path, and no output file exists;
  - the controls (555, the default, and an empty directory) write their documents;
  - the unreadable-subdirectory tree matches its baseline. This is the guard that the root check's first-entry test never rejects a partly unreadable tree, whose first entry may itself be the unreadable subdirectory (#1864);
  - when the user can list a mode-000 directory (root), each mode test prints the fixed marker `S1702-MODE-TESTS-SKIPPED` with the reason and returns.

**Checkpoint**: US1 passes alone.

## Phase 4: User Story 2 — every command that takes a scan root behaves the same (P2)

- [ ] T008 [US2] In `waybill-cli/src/cli/report_cmd.rs`, call the check before `canonicalize`, worded "cannot read --path {path}: {reason}" (its existing style). Add tests in `waybill-cli/tests/unreadable_scan_root.rs`: a mode-000 root exits 1 with no output, and a readable control writes its report.
- [ ] T009 [US2] For each other gap T003 found (`--helm-chart`, `--cmake-build-tree`), apply the same check at its existing validation in `waybill-cli/src/cli/scan_cmd.rs`, with a test. Or file it as its own issue with the reason, and record the issue number in `measurements/commands.md`.

## Phase 5: Polish

- [ ] T010 Mutations in `measurements/mutate.py`, results in `measurements/mutations.md`:
  - the check always passes;
  - it skips the entry test;
  - it rejects an empty directory;
  - the scan command does not call it;
  - `repo report` does not call it.

  Every survivor gets a test or a written reason.
- [ ] T011 [P] Add the `CHANGELOG.md` entry under `[Unreleased]` (Fixed) and the `CLAUDE.md` "Recent Changes" line by hand
- [ ] T012 Run `cargo clippy --workspace --all-targets` and `./scripts/check-walker-audit.sh`
- [ ] T013 Privacy check; `git diff 7826bf3a -- Cargo.lock '*Cargo.toml'` must be empty
- [ ] T014 Run the gate, `./scripts/gate.sh` with both `--expect` patterns, and read `target/gate/prepr.log`
- [ ] T015 Open the PR (Closes #1879) and wait for every CI lane. On a failure, read each failing test's diff before changing anything.
  - Confirm that the Linux and macOS lanes ran the mode tests: search their logs for `S1702-MODE-TESTS-SKIPPED`, which must be absent, and for the mode tests' names among the passed ones.
  - If they skipped, the refusal is untested in CI. Say so in the PR, and find a way to run them (a non-root user in the job) before calling it green.
- [ ] T016 Corpus: `gh workflow run public-corpus.yml -f branch=1702-unreadable-scan-root -f regen_goldens=true`. Check the scanned commit, count the `unchanged` lines, and put the result in the PR body.
- [ ] T017 Verify each task's claim, add an "As done" section, and confirm the branch contains `origin/main`

## Dependencies

- Phase 2 blocks everything. US1 runs T005 → T006 → T007. US2 needs T005. Polish comes after both stories.

**Parallel**: T002 and T003 are independent measurements. T011 is independent of T010 and T012.

## Implementation strategy

US1 is the fix. US2 closes the same gap in the other commands. One gate, one PR.
