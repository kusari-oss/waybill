# Tasks: Wildcard pins and package-note OS, emitted truthfully

**Input**: `specs/1707-wildcard-pins-note-os/` (spec, plan, research, data-model, contracts/document.md, quickstart)
**Base commit**: `3d943fbc`. Tests are requested by the spec (SC-001 to SC-005).

**Rules for every task:**
- **Synthetic fixtures only.** Names are `waybill-fixture-*`. No third-party file and no host path goes in a committed file (FR-010).
- **Predictions first.** Every count and every document change is predicted in a measurement file before the run, then marked held or failed.
- **Python** as `python3 -I -B`. Never pipe a check through `head`. Mutations are restored with `cp` and checked with `cmp`.
- **The gate** runs with no `+toolchain` (#1189), through `scripts/gate.sh` with both `--expect` patterns.

## Phase 1: Setup

- [ ] T001 Build the base binary from a worktree at `3d943fbc` as `target/release/waybill-base-1707`. Record the commit, toolchain and host in `specs/1707-wildcard-pins-note-os/measurements/environment.md`.

## Phase 2: Foundational (blocks both stories)

No file under `waybill-cli/src` changes in this phase.

- [ ] T002 Write `waybill-cli/tests/wildcard_pins_note_os.rs`: a scan harness (copied from `waybill-cli/tests/test_runner_evidence.rs`) that scans a tree with `--offline` (no PyPI name leaves the test, Principle VII) into all three formats and compares each to a baseline under `waybill-cli/tests/fixtures/wildcard_pins_note_os/`. The update switch is `WAYBILL_UPDATE_WILDCARD_PINS_NOTE_OS`. Add `elf_with_section` copied from `waybill-cli/tests/binary_kind_technique.rs`, and a `package_note(json)` builder (owner `FDO`, type `0xcafe1a7e`). Add these trees:
  - `pins`: `requirements.txt` with `waybill-fixture-a==3.13.*`, `waybill-fixture-d == 1.*`, `waybill-fixture-e==1.0.*,!=1.0.3`, `waybill-fixture-b===1.0`, `waybill-fixture-c==2.0`, `waybill-fixture-r>=2,<3`;
  - `pins_pyproject`: a `pyproject.toml` declaring the same six;
  - `notes_bare`: one ELF per contract row without an `os-release` (deb: `os`+`osVersion`, `os` only, `os`+`distro` disagreeing, `distro` only, neither; rpm: `"os":"rhel","osVersion":"9"`; apk: `"os":"wolfi"`; alpm: `"os":"arch"`; an unknown type `"type":"waybill-fixture-pm"` with `os`, expected unchanged as `pkg:generic/…`, FR-007);
  - `notes_same_os`: `etc/os-release` with `ID=ubuntu`, `VERSION_ID=24.04`, and deb notes with `os` only, with `"distro":"debian"` only (the contract's changed `distro` row), and with neither;
  - `notes_other_os`: `etc/os-release` with `ID=debian`, `VERSION_ID=12`, and deb notes with `os` only (naming `ubuntu`) and with neither;
  - `control`: a tree with neither defect (an exact pin and a note-less ELF).
- [ ] T003 Write the predictions in `specs/1707-wildcard-pins-note-os/measurements/baseline.md` before any run: what each tree emits at the base, per data-model.md "Today" and research R3. Then run T002 at the base with the update switch, save the baselines, and mark each prediction held or failed.
- [ ] T004 Measure the committed documents at the base (SC-001, SC-003): across every committed CycloneDX document, count the components whose version contains `*` or starts with `=`, and those with `waybill:evidence-kind = elf-note-package`. Run the same query on a positive control (the T002 `pins` and `notes_bare` baselines) to prove it fires. Record both in `specs/1707-wildcard-pins-note-os/measurements/baseline.md`. Prediction: 0 and 0 in committed documents (spec Context).

## Phase 3: User Story 1, a wildcard is not a version (P1)

**Goal:** one exact-pin rule for every Python caller (FR-001 to FR-003).
**Independent test:** `pins` and `pins_pyproject` baselines change only as data-model.md "After" says.

- [ ] T005 [US1] In `waybill-cli/src/scan_fs/package_db/pip/requirements_txt.rs`, make `pinned_version_from` return `None` when the operand after `==` contains `*` or starts with `=`, in both of its branches (research R1). Add unit tests beside the existing ones for every row of data-model.md's exact-pin table, in both input forms: whole body (`name==3.13.*`) and constraint alone (`==3.13.*`). Also: an exact pin followed by a marker holding `*` (`waybill-fixture-m==1.0 ; platform_release == "5.*"`) keeps version `1.0` (spec Edge Cases).
- [ ] T006 [US1] In `waybill-cli/src/scan_fs/package_db/pip/mod.rs:1382`, remove #1767's caller filter so the shared rule decides (FR-003). Keep the comment's pointer to #1767 and #1898.
- [ ] T007 [US1] Regenerate the `pins` and `pins_pyproject` baselines. Check that the diff against T003 is exactly the predicted rows: `a`, `d` and `e` lose their version in `requirements.txt`, and nothing else changes in either tree. Add assertions to `waybill-cli/tests/wildcard_pins_note_os.rs`:
  - no emitted version contains `*` or starts with `=` (SC-001);
  - the two readers agree on which declarations are pins (SC-004);
  - each wildcard keeps `waybill:requirement-ranges`.

## Phase 4: User Story 2, the note's OS names the namespace (P1)

**Goal:** `os` and `osVersion` read, and the qualifier rule from the clarifications (FR-004 to FR-007).
**Independent test:** the `notes_*` baselines match `contracts/document.md` row by row.

- [ ] T008 [P] [US2] In `waybill-cli/src/scan_fs/binary/elf.rs`, add `os: Option<String>` and `os_version: Option<String>` (`#[serde(rename = "osVersion")]`) to `ElfNotePackage`. Extend the existing parse tests with a UAPI.8 payload carrying `os` and `osVersion`.
- [ ] T009 [US2] In `waybill-cli/src/scan_fs/binary/entry.rs::note_package_to_entry`, resolve the vendor from `os`, then `distro`, then `os-release` `ID`, then the default, and the qualifier per data-model.md's table. Compare the scan's `ID` after the same normalisation (lowercase, plus `rpm_vendor_from_id` for rpm). Treat empty values as absent. Leave alpm and unknown types unchanged. Add unit tests beside the existing `note_package_to_entry` tests, one per table row, including rpm `rhel`→`redhat` against `ID=rhel`. Name these in the unit tests: `"os":""` and `"osVersion":""` (absent), and `"os":" Ubuntu "` (`ubuntu`) (spec Edge Cases).
- [ ] T010 [US2] Regenerate the `notes_*` baselines. Check that the diff against T003 is exactly the contract's changed rows, and that `notes_bare`'s "neither" row and `notes_other_os`'s "neither" row are unchanged. Add assertions to `waybill-cli/tests/wildcard_pins_note_os.rs` for each contract row, in all three formats (FR-008, SC-002).

## Phase 5: Polish and cross-cutting

- [ ] T011 Run the T004 query on every committed document after the change: 0 and 0 again (SC-001). Run `binary_kind_technique` and `python_owned_binaries`, which build `distro`-only notes with no `os-release` (research R4): unchanged. Record both in `specs/1707-wildcard-pins-note-os/measurements/after.md`.
- [ ] T012 Mutations, each restored with `cp` and checked with `cmp` (SC-005). Keep the script as `specs/1707-wildcard-pins-note-os/measurements/mutate.py` and record the results in `measurements/mutations.md`:
  - the `*` check removed;
  - the `=` check removed in each branch separately;
  - #1767's caller filter restored with the shared check removed;
  - `os` ignored;
  - `distro` read before `os`;
  - `osVersion` ignored;
  - the `ID` match skipped, so the scan's version is always paired;
  - the normalisation skipped in the comparison.
- [ ] T013 [P] Document the note's OS precedence and qualifier rule in `docs/architecture/scanning.md`. Check `docs/reference/sbom-format-mapping.md` for any row naming the note's `distro` key and update it.
- [ ] T014 [P] Add a CHANGELOG entry under `[Unreleased]`, and write the CLAUDE.md "Recent Changes" entry by hand (not with `update-agent-context.sh`).
- [ ] T015 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read the `Summary` line and the doctest lines.
- [ ] T016 Open the PR (`Closes #1898`, `Closes #1891`). Quote the before/after table from `contracts/document.md`, the T004 and T011 counts, and the mutation results.
- [ ] T017 Dispatch the corpus run (`gh workflow run public-corpus.yml -f branch=1707-wildcard-pins-note-os -f regen_goldens=true`). Check the `scanned commit:` line, and that every golden is byte-identical (SC-003).

## Dependencies

- T001 → T002 → T003 → T004 → (US1: T005 → T006 → T007) and (US2: T008 → T009 → T010) → T011 → T012 → T013/T014 → T015 → T016 → T017.
- US1 and US2 touch disjoint files and can be done in either order. Each one's baselines regenerate independently.
- T008 is `[P]` with US1: a different file, no shared state.

## Parallel examples

- US2's T008 (`elf.rs`) while US1's T005 (`requirements_txt.rs`) is written.
- T013 and T014 (documents) together, after T012.

## Implementation strategy

Both stories are P1 and small. Do US1 first: a one-function change whose effect is visible in a single tree. Then US2. One PR, because both are identity defects with one shared measurement (T004, T011) and the same prediction (no committed golden changes).
