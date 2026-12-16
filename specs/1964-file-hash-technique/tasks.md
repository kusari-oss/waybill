---
description: "Tasks for spec 1964: file-level components name hash-comparison"
---

# Tasks: File-level components name the technique that identified them (#2000)

**Input**: `specs/1964-file-hash-technique/` (spec, plan, research, data-model, contracts/output.md, quickstart)

**Tests**: a new focused suite (`tests/file_hash_technique.rs`) and unit tests for the rule. The spec's acceptance scenarios need them.

**Base commit**: `main` at `03e7381b` (the branch point). Every "before" in this file means that commit.

## Phase 1: Setup

- [X] T001 Re-derive research R1–R4 at the branch head, and correct `specs/1964-file-hash-technique/research.md` where a fact has moved:
  - the two callers of `entry_technique` and `PACKAGE_DB_CONFIDENCE`;
  - the builders of `file-sha256` entries;
  - the production readers of `evidence.technique` and `evidence.confidence`;
  - the deduplicator's key and sort;
  - the counts: CycloneDX 381 components in 160 documents (382 in 161 counted a gitignored failed-test output); SPDX 2.3 and SPDX 3, 376 packages in 157 documents each.

## Phase 2: Foundational (blocks the stories)

- [X] T002 Write `specs/1964-file-hash-technique/measurements/predict.py` (Python standard library, `-I -B`, run from the repository root). It reads every JSON file under `waybill-cli/tests/fixtures` at the base commit (`git show 03e7381b:<path>`) and writes `measurements/predicted.json`. For each file it lists the components predicted to change:
  - **CycloneDX:** every component, walked recursively through nested `components`, whose `purl` contains `file-sha256=`. The fields are `evidence.identity[0].confidence`, `methods[0].technique` and `methods[0].confidence`, going from `manifest-analysis`/0.85 to `hash-comparison`/1.0.
  - **SPDX 2.3:** every package with a `file-sha256` package URL in `externalRefs`. The field is its `evidence.identity` annotation's `technique`/`confidence`, from `package-database`/0.85 to `hash-match`/1.0.
  - **SPDX 3:** every `software_Package` with a `file-sha256` `software_packageUrl`. The field is the `Annotation` whose subject is that package and whose statement is `evidence.identity`.
  - **No change:** files with no such component get none: cataloger documents and other non-SBOM JSON.

  It also explains the 381/376 and 160/157 gaps, as counts by fixture directory (which documents exist in only one format), and prints totals.
  - **Known answer first:** the script must reproduce R4's counts on the base. If it doesn't, the script is wrong.
- [X] T003 Write `specs/1964-file-hash-technique/measurements/check_diff.py`. For every file `git diff --name-only 03e7381b -- waybill-cli/tests/fixtures` lists, and every file in `predicted.json`, it:
  - parses the base and the working copy;
  - **checks every predicted field holds its new value;**
  - masks those fields only, and requires the rest of each document to be equal;
  - requires the changed-file set to equal the predicted set;
  - reports every mismatch with its path.

  Note on volatile fields: committed goldens are already masked (serials, dates, tool versions), so no other masking is needed. If any field differs for that reason, stop and record it as a finding.

  **Controls,** run by the script with `--self-test` on copies in a temporary directory:
  1. changing one non-predicted field (a component `name`) must be reported;
  2. leaving one predicted component at `manifest-analysis` must be reported;
  3. an unpredicted changed file must be reported.

## Phase 3: User Story 1 — A file-level component says how it was identified (P1) 🎯 MVP

**Goal**: every `file-sha256` component names `hash-comparison` at 1.0 in all formats. Components identified from a file's contents and the file tier are unchanged.

**Independent test**: `cargo nextest run --test file_hash_technique` passes, and each case's assertion fails when T004's rule is reverted (mutation, T016).

- [X] T004 [US1] In `waybill-cli/src/scan_fs/mod.rs`, add the rule beside `entry_technique`.
  - **The functions:** `pub(crate) fn entry_evidence(entry: &package_db::PackageDbEntry) -> (ResolutionTechnique, f64)`.
    - It returns `(ResolutionTechnique::HashMatch, 1.0)` when `entry.purl.as_str().contains("?file-sha256=")`, checked first.
    - Otherwise it returns `(entry_technique's current rule, PACKAGE_DB_CONFIDENCE)`.
    - Keep `entry_technique(entry)` as `entry_evidence(entry).0`, so `census_entry_technique` reports the same technique the component gets.
  - **Doc comment:** add one sentence each:
    - why `?file-sha256=`: the codebase's marker for a file-level component, as in `installed_lib/contain.rs` and `generate/bsi.rs`;
    - why it goes first: the identity is the hash itself.
  - **Census note:** this changes spec 1646's DEBUG census line for a Go binary's file-level entry (`detected-go`) from `package-database` to `hash-match`. No test asserts it (`tests/binary_kind_technique.rs` K5 checks only that `detected-go` entries are not `pkg:golang/`). Record it in `research.md` R2.
- [X] T005 [US1] Use `entry_evidence` at both conversion sites:
  - `waybill-cli/src/scan_fs/mod.rs`, around line 1187: `technique` and `confidence` from one call;
  - `waybill-cli/src/scan_fs/package_db/nix/closure/contents.rs` `component_from_entry`, around line 469, the mirror its test pins field by field.

  `PACKAGE_DB_CONFIDENCE` keeps its value and its two uses go through `entry_evidence`.
- [X] T006 [P] [US1] Unit tests in `waybill-cli/src/scan_fs/mod.rs`'s test module, under the existing `#[cfg_attr(test, allow(clippy::unwrap_used))]` convention:
  - an entry with `pkg:generic/libwaybill-fixture.so?file-sha256=<64 hex>` gives `(HashMatch, 1.0)`;
  - the same entry with a binary evidence kind (`EmbeddedVersionString`) still gives `(HashMatch, 1.0)`;
  - `pkg:generic/waybill-fixture@1.0` with `EmbeddedVersionString` gives `(BinaryAnalysis, 0.85)`;
  - `pkg:cargo/waybill-fixture@1.0` with no kind gives `(PackageDatabase, 0.85)`;
  - `entry_technique` equals `entry_evidence(..).0` for all four.
- [X] T007 [US1] Write `waybill-cli/tests/file_hash_technique.rs`. Its tree is built in a temporary directory with `tests/common` helpers and synthetic `waybill-fixture-*` names:
  - an ELF shared library with no banner (`installed_lib::elf_shared_lib`);
  - an ELF carrying a known banner, so it yields a banner component (the control). Use `elf_shared_lib(b"waybill-fixture-leading\0expat_2.7.5\0")`: `tests/version_string_boundary.rs` builds the same bytes and its b1 golden shows `pkg:generic/expat@2.7.5` with `binary-analysis`;
  - a static library (`!<arch>` bytes as `shipped_binaries_complete.rs::static_lib` builds them);
  - a gzipped tar holding one ELF (`common::archives::{tar, gzip, file, elf}`), so the archive and its member are both components;
  - a Mach-O (`installed_lib::macho_dylib`) and a PE (`installed_lib::pe_dll_with_exports`).

  Scan it in all three formats (`installed_lib::scan_with` or the suite's own helper). The tests:
  - **`s1964_file_level_components_are_hash_comparison`:** every CycloneDX component whose `purl` contains `file-sha256=` has `evidence.identity[0]` = `{confidence: 1.0, field: "purl", methods: [{technique: "hash-comparison", confidence: 1.0}]}`. The test counts them and requires at least one for each kind: ELF, Mach-O, PE, static library, archive and archive member.
  - **`s1964_spdx_d1_is_hash_match`:** in SPDX 2.3 and SPDX 3, the D1 annotation of each of those packages is `{"technique": "hash-match", "confidence": 1.0}`.
  - **`s1964_contents_identified_components_keep_their_technique`:** the banner component keeps `binary-analysis` at 0.85 in all three formats.
  - **`s1964_file_tier_unchanged`** (`#[cfg(unix)]`): run with the default `--file-inventory` (`orphan`, which lists a file no other component covers; there is no `all` mode) on a tree holding an executable shell script (`#!/bin/sh`, mode 0755). The file tier's allowlist has no plain text files (spec 1960). Assert first that the script's component exists, then that it keeps `hash-comparison` at 1.0 and has no package URL.
  - **`s1964_cyclonedx_1_7_matches`:** the same tree scanned with `--cyclonedx-version 1.7` gives the same identity entries, and validates with `cdx17_validator`. The 1.6 document validates with the 1.6 validator (`tests/common/cdx_schema.rs`).
  - **`s1964_imported_file_level_entry_follows_the_rule`:** import a cataloger document (`--import-catalogers`) with one entry whose `purl` is `pkg:generic/waybill-fixture-imported?file-sha256=<64 hex>`. Build it with `tests/imported_documents.rs`'s entry and document shape: `schema` `waybill-cataloger-document/v1`, status `ran`. Its component names `hash-comparison` at 1.0 (spec Edge Cases).
- [X] T008 [US1] Update catalog row D1 in `docs/reference/sbom-format-mapping.md`: after the sentence on `manifest-analysis`, add that a file-level component, named by its own hash (`?file-sha256=`), is `hash-comparison` at 1.0, as the file tier's components are (spec 1964). Check that the parity catalog parser still reads the row: `cargo nextest run --lib parity`.

**Checkpoint**: T006 and T007 pass. A scan of one Homebrew `libcrypto.3.dylib` (spec 1963 `output_shapes.sh`'s input) shows the file component at `hash-comparison`/1.0 and `openssl@3.6.5` still at `binary-analysis`.

## Phase 4: User Story 2 — Nothing else moves (P1)

**Goal**: the committed documents change only in the predicted fields.

**Independent test**: `check_diff.py` reports 0 mismatches, and its three controls fire.

- [X] T009 [US2] Find, from `predicted.json`, every fixture directory with a predicted change, and map each to its test file and update variable. Search `waybill-cli/tests/*.rs` for the directory name and its `WAYBILL_UPDATE_*` variable, and record the table in `measurements/suites.md`.
  - **Expected:** about 30 directories (research R4).
  - **The public-corpus goldens:** `waybill-cli/tests/fixtures/public_corpus/` are **never regenerated locally** (spec 840's rule zero, `docs/development/refreshing-corpus-goldens.md`; one corpus golden is Linux-only). They are refreshed by dispatching `public-corpus.yml` with `regen_goldens: true`, which uploads the refreshed tree as an artifact (T014). Record that here.
- [X] T010 [US2] Regenerate each suite with its variable, one suite at a time, with `cargo nextest run --test <suite> --no-fail-fast --color never`. Then re-run each suite without the variable, and confirm it passes. Leave `public_corpus` alone: T014 refreshes it through CI.
- [X] T011 [US2] Run `python3 -I -B specs/1964-file-hash-technique/measurements/check_diff.py --self-test`, then without `--self-test` (`public_corpus` excepted until T014 refreshes it).
  - **Expected:** the controls fire, and 0 mismatches.
  - **Any mismatch is a finding.** Explain it in `measurements/diff.md` before going on. If it is a merge outcome, research R3's prediction was wrong; correct R3 and the spec's FR-004 statement.

  Write the summary to `measurements/diff.md`: files, components and fields changed, against the prediction.

## Phase 5: Polish

- [ ] T012 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read `GATE_EXIT` and the summary line from `target/gate/prepr.log`.
- [ ] T013 Add the `CLAUDE.md` Recent Changes entry by hand, and tick the tasks.
- [ ] T014 Push the branch, then refresh the corpus goldens through CI and open the PR.
  1. **Refresh:** dispatch `gh workflow run public-corpus.yml --ref 1964-file-hash-technique -f branch=1964-file-hash-technique -f regen_goldens=true`, and confirm its "scanned commit:" line names the head.
  2. **Take the refreshed goldens from the artifact:** download them (`gh run download`), copy only the `public_corpus` goldens over the branch's, run `check_diff.py` over everything, then commit and push.
  3. **Final run:** dispatch the same workflow without `regen_goldens`. This is the final run, so there is no commit after it unless a fix is needed.
  4. **The PR:** open it with `Closes #2000`, together with step 3's dispatch. Report the prediction against the diff and the counts, and end with the attribution line.
- [ ] T015 Wait for CI and the corpus run.
  - **If the final corpus run fails on a golden,** compare the difference with `check_diff.py` before anything else. A difference outside the predicted fields is a finding. Never regenerate locally.
  - **No commit after the final corpus run** unless a fix is needed; a fix needs a new refresh-and-final pair.
- [ ] T016 Mutations, after the PR opens, on the decision points only. Run each with the build-time subset (`--lib --test file_hash_technique --test <one golden suite>`). Revert with `cp`, and check the revert with `cmp`.
  1. drop the `file-sha256` check (every component goes back to `PackageDatabase`);
  2. check it after the evidence kind, not first;
  3. the confidence 0.85 instead of 1.0;
  4. `HashMatch` replaced by `BinaryAnalysis`;
  5. the closure mirror left on the old rule. The mirror's pinning test must fail.

  Record the results in the PR description.

## Dependencies

- **Order:** T001, then T002 and T003 (both needed before T011), then T004, T005, T006 [P], then T007, then T008.
- **US2:** after US1. T009, then T010, then T011.
- **Polish:** T012–T016 in order.

## Parallel opportunities

- T002 and T003 (two scripts) while T004–T006 are written.
- T006 with T007.
- T008 at any time after T004.

## Implementation strategy

**MVP:** US1 (T004–T008). It is the fix. US2 is the proof that nothing else changed, and it gates the PR. Per the 2026-12-14 practice:
- a build-time subset of tests per step;
- the gate as the only full suite;
- the PR opened with the corpus dispatch;
- mutations after the PR opens.
