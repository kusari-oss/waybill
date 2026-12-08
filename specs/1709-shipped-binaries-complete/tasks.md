# Tasks: Shipped binaries and libraries, present, linked and listed once

**Input**: `specs/1709-shipped-binaries-complete/` (spec, plan, research R1–R7, data-model, contracts/document.md, quickstart)
**Base commit**: `a6ea799f`. Tests are requested by the spec (SC-001 to SC-006).

**Rules for every task:**
- **Synthetic fixtures only:** `waybill-fixture-*` ELF and `ar` files. No third-party binary is committed.
- **The SDK** is measured on the local extracted copy (kept for this purpose: `scratchpad/rocm-local/vol/sdk`, sha256-verified tarball), or in the fixture repository's CI. Nothing from it is committed except counts.
- **Predictions first:** every count is predicted in `measurements/` before the run, then marked held or failed.
- **Python** as `python3 -I -B`. Never pipe a check through `head`. Mutations are restored with `cp` and checked with `cmp`.
- **Exhaustive matches** on `BinaryRole`, `Route` and the resolution reason (Principle IV).
- **The gate** runs with no `+toolchain` (#1189), through `scripts/gate.sh` with both `--expect` patterns.

**Execution order differs from priority:** US3 (copies) lands before US1 (soname), because US1 scenario 6 and clarification Q2 need copies already folded (research R4 "Order").

## Phase 1: Setup

- [x] T001 Build the base binary at `a6ea799f` as `target/release/waybill-base-1709`. Record commit, toolchain and host in `specs/1709-shipped-binaries-complete/measurements/environment.md`.
- [x] T002 Write the predictions in `specs/1709-shipped-binaries-complete/measurements/sdk-before.md`, then measure the SDK at the base: scan the local SDK copy with `waybill-base-1709` (same flags as the SDK SBOM: `--root-name rocm-sdk-gfx1150 --root-version 7.14.0a20260612`), and record:
  - the `dynamic-linkage` stand-ins, by name, and which ship in the tree (predicted 24 and 11);
  - static-library components (predicted 0);
  - components sharing a `file-sha256` (predicted 79 over 36 hashes);
  - each format's size;
  - the binary tier's timing line.

## Phase 2: Foundational (blocks every story)

- [x] T003 Write `waybill-cli/tests/shipped_binaries_complete.rs`: a scan harness (copied from `tests/wildcard_pins_note_os.rs`) comparing all three formats to baselines under `tests/fixtures/shipped_binaries_complete/`, with update switch `WAYBILL_UPDATE_SHIPPED_BINARIES_COMPLETE`. Build ELF files with `common::installed_lib::elf_with_dynamic(e_type, soname, needed, runpath, rodata)`, which already writes `DT_SONAME`, `DT_NEEDED` and `DT_RUNPATH`. Add a minimal `ar` builder (`!<arch>\n` plus one member). These trees:
  - `soname`: a tool whose RUNPATH misses `libwaybill-fixture.so.1`, with the library under `lib/sub/` declaring that `DT_SONAME`;
  - `soname_ambiguous`: two different files declaring one soname;
  - `soname_external`: a needed soname no file declares;
  - `soname_runpath_ok`: RUNPATH finds the library (control);
  - `soname_build_runpath`: a `/home/runner/…` RUNPATH;
  - `soname_copies`: the library shipped as three identical copies, all declaring the soname;
  - `archives`: one unlisted archive, one listed by a synthetic CMake exported-targets record (spec 1532's shape), an empty `!<arch>\n` file, and a thin archive (`!<thin>\n`);
  - `archive_in_tar`: a `.tar` (opened by spec 1683) holding an `ar` member;
  - `package_ar`: an `ar` holding `debian-binary` (an opkg-shaped package, named `waybill-fixture.ipk`, and the same bytes named `waybill-fixture.a`). Expected unchanged by this spec: no static-library component, whatever the name;
  - `copies_one_dir` (one copy with a different file mode), `copies_two_dirs`, `copy_and_symlink`;
  - `control`: none of the shapes.
- [x] T004 Predict each tree's base output in `specs/1709-shipped-binaries-complete/measurements/baseline.md`, then save the baselines at the base commit and mark each prediction held or failed.

## Phase 3: User Story 2, every static archive is present (P1)

**Goal:** FR-004, FR-005; clarified Q1.
**Independent test:** the `archives` baseline diff, and the control unchanged.

- [x] T005 [US2] Add `BinaryRole::StaticLibrary` in `waybill-common/src/resolution.rs`. Map it in every exhaustive match: the emitters (`generate/cyclonedx/builder.rs` → `library`, `generate/spdx/packages.rs` → `LIBRARY`, `generate/spdx/v3_packages.rs` → `library`), `generate/orphan_reason.rs` (an unowned one is `unowned-binary`), and any other match the compiler lists.
- [x] T006 [US2] In `waybill-cli/src/scan_fs/binary/mod.rs` and `scan.rs`: recognise `ar` by content (`!<arch>\n` / `!<thin>\n`), and emit a file component instead of dropping it:
  - SHA-256, path, `StaticLibrary`, C10 `waybill:binary-class` = `ar`;
  - only when no `ar` member is named `debian-binary` (Debian and opkg packages keep today's handling);
  - not parsed or opened;
  - `.o` stays dropped;
  - the shared exclusions apply unchanged.

  Then check that spec 1705's file-to-package pass gives a listed archive its edge (research R3).
- [x] T007 [US2] Add C10's `ar` value to `docs/reference/sbom-format-mapping.md`. Update the parity extractors if C10's values are enumerated anywhere.
- [x] T008 [US2] Regenerate the `archives` and `archive_in_tar` baselines (the nested one under `<archive>!/<member>`, spec US2 scenario 4; the thin and empty archives are still components). The diff must be exactly the archive components (and the listed one's edge), with `control` unchanged. Assert in all three formats: type and purpose, hash, class `ar`, the listed archive's edge, and no contents read.

## Phase 4: User Story 3, one file, one component (P2)

**Goal:** FR-006.
**Independent test:** the three copies baselines.

- [x] T009 [US3] In `waybill-cli/src/scan_fs/binary/mod.rs`, after hashing, fold binary file components with the same directory and SHA-256 into one: primary path lexically smallest, the others in `extra_source_paths`, named as spec 1681 names a symlink chain. Copies in different directories stay separate. A symlink to a copy joins the same component.
- [x] T010 [US3] Regenerate `copies_*` and `copy_and_symlink`. Assert:
  - `copies_one_dir`: one component with all three paths;
  - `copies_two_dirs`: unchanged, still one component (the same name is already merged, T004);
  - `copy_and_symlink`: one component;
  - identical in all three formats.

## Phase 5: User Story 1, a shipped library is one component, linked from what loads it (P1)

**Goal:** FR-001 to FR-003; clarified Q2.
**Independent test:** the `soname*` baselines.

- [x] T011 [US1] In `waybill-cli/src/scan_fs/binary/scan.rs`, read each ELF file's own `DT_SONAME` (the `object` crate's dynamic section) onto `BinaryScan`. Add unit tests on the T003 builder's output.
- [x] T012 [US1] In `waybill-cli/src/scan_fs/binary/linkage.rs`:
  - build the shipped-soname index (data-model), after T009's fold;
  - add the soname route, tried only after the standard directories and RUNPATH (implemented as a post-pass, `mod.rs::resolve_by_soname`, not a `Route` variant: the index is complete only after the walk, so `resolve_in_tree` could never return it);
  - one distinct content resolves; none is not shipped (unchanged); several distinct contents are ambiguous, and the stand-in gets `waybill:soname-resolution` with the candidate paths;
  - never follow a RUNPATH outside the root.

  Unit tests for each data-model row.
- [x] T013 [US1] Add the `waybill:soname-resolution` row to `docs/reference/sbom-format-mapping.md`, with extractors for all three formats (`parity/extractors/`). The sbom-format-mapping coverage gate requires both in the same change.
- [x] T014 [US1] Add the counts (`soname_resolved`, `soname_ambiguous`, `static_libraries`, `copies_folded`) to the binary tier's INFO summary (research R5).
- [x] T015 [US1] Regenerate the `soname*` baselines. Assert, in all three formats:
  - `soname`: one component, and the tool's edge to it;
  - `soname_copies`: resolves to the folded component, not ambiguous;
  - `soname_ambiguous`: the stand-in remains, with the annotation;
  - `soname_external` and `soname_runpath_ok`: byte-identical to the base;
  - `soname_build_runpath`: not followed, and the soname rule applies.

## Phase 6: Polish and cross-cutting

- [ ] T016 Measure the SDK after: the same scan as T002 at the branch, into `specs/1709-shipped-binaries-complete/measurements/sdk-after.md`, against the predictions:
  - stand-ins 24 → 12, with each of the 12 shipped ones gone and the 25 binaries now linked;
  - 822 static-library components, 758 with a package edge;
  - 79 → 36 components across shared hashes;
  - format sizes against research R6's prediction;
  - timing.

  Explain every mismatch before continuing.
- [ ] T017 Committed goldens and existing tests:
  - **Predicted to change:** the tests that plant static-library-shaped `ar` files (`installed_lib_targets.rs`, `installed_record_scope.rs`, `scan_therock_last_orphans.rs`) gain those archives as components. Predict each per assertion before running.
  - **Predicted unchanged:** the ipk tests (`ipk_m190_parity.rs`, `ipk_yocto_reader_fixes.rs`, `os_readers_on_trait.rs`, `five_readers.rs`), whose `ar` files are packages. Also the format and corpus goldens: no committed golden holds a static library, a shipped stand-in or identical copies (check by the T002/T016 queries).
  - **Record:** both in `measurements/goldens.md` before accepting any change.
- [ ] T018 Mutations, script in `specs/1709-shipped-binaries-complete/measurements/mutate.py`, results in `measurements/mutations.md`. Each mutation is restored with `cp` and checked with `cmp`:
  - archives dropped again;
  - archives recognised by name instead of content;
  - a listed archive's edge removed;
  - copies not folded;
  - copies folded across directories;
  - `Route::Soname` skipped;
  - ambiguity counting files instead of contents;
  - the ambiguous annotation removed;
  - a RUNPATH outside the root followed.
- [ ] T019 [P] Documentation: `docs/architecture/scanning.md` (the three rules, and that v4 Fix 3 is unchanged: real `ar` files never reach it; narrowing it to `.o` was tried and reverted at T017). CHANGELOG under `[Unreleased]`. The CLAUDE.md "Recent Changes" entry, written by hand.
- [ ] T020 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [ ] T021 Open the PR (`Closes #1915`, `Closes #1916`, `Closes #1917`) with the SDK before and after, the mutation results and the size cost. Dispatch the corpus run (`gh workflow run public-corpus.yml -f branch=1709-shipped-binaries-complete -f regen_goldens=true`). Check the `scanned commit:` line and that every golden is byte-identical, or changed only as predicted.

## Dependencies

- T001 → T002. T003 → T004 → every story.
- US2 (T005–T008) is independent.
- US3 (T009–T010) before US1 (T011–T015): the soname index is built after the fold.
- T016–T021 after all three stories; T019 can run with T018.

## Parallel examples

- T005 (`waybill-common`) and T011 (`scan.rs` `DT_SONAME`) touch different files.
- T007 and T013 (mapping doc rows), once their code exists.

## Implementation strategy

US2 first: the largest addition (822 components on the SDK) and fully independent. Then US3, then US1, because the soname rule depends on the fold. One PR, because all three are binary-tier changes measured on one SDK run, with one goldens prediction.
