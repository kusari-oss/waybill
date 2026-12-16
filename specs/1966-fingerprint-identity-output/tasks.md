---
description: "Tasks for spec 1966: fingerprint identities and versions in the output (#1999 slice 3)"
---

# Tasks: Fingerprint identities and versions in the output

**Input**: `specs/1966-fingerprint-identity-output/` (spec, plan, research, data-model, contracts/output.md, quickstart)

**Tests**: yes. The spec's acceptance scenarios and SC-001–SC-006 need them.

**Base**: `main` at `0184a216`. The identity corpus stays pinned at `9aa3669a21f8b2420a6a8f0751637796009dc90d`; this spec needs no corpus change. Corpus figures are read from git objects in this session's own clone (`~/Projects/waybill-fingerprints-waybill`), never a working tree.

## Phase 1: Setup

- [X] T001 [P] `specs/1966-fingerprint-identity-output/measurements/identity_kinds.py` → `identity_kinds.txt`. On the census run at `807fe27` (49766343244; waybill code equal to main's), list every component carrying C283, per root. For each:
  - the kind (symbols only, banner, joined to a record, versioned or not);
  - the CycloneDX identity entry's methods (technique, confidence, in order);
  - `waybill:evidence-kind`.

  It must reproduce research R1's counts (36, 17, 32, 1). This is the base T023 compares against.
- [X] T002 [P] `specs/1966-fingerprint-identity-output/measurements/identity_check.py`. Given a census run, check every component with symbol evidence against `contracts/output.md`:
  - CycloneDX: `concludedValue` equals the purl; the `binary-analysis` method's `value` has the contract's form; confidences by kind; no C283 property.
  - C335 only where predicted.
  - SPDX, on three-format documents only: C283 present and equal to the value's counts. `census-1963` writes CycloneDX alone, so the SPDX checks run on `measure-full`'s documents (T025).

  `--base <run>` also checks that each joined record's primary technique and evidence kind equal the base's (research R9: no merge winner changes). `--self-test` holds three controls that must each be reported: a missing value, a C283 property left in CycloneDX, and a range on a versioned component.
- [X] T003 [P] `specs/1966-fingerprint-identity-output/measurements/check_diff.py`: spec 1965's, with the base `0184a216`. `--self-test` keeps its two controls and gains `--expect` for the `pre_join_passes` census fields (T021).

## Phase 2: Foundational (blocks every story)

- [X] T004 `waybill-cli/src/scan_fs/binary/identity/symbols.rs`: keep `versions` as a `SeriesTable` (data-model.md):
  - per series, `name` `X.Y`, `added`, and the cumulative `exported`;
  - `known`, the union of the exported sets;
  - `tag` and `ledger_sha256` checked, not kept.

  Unit tests:
  - the cumulative sets on a three-series fixture, one series removing a symbol;
  - `known`;
  - `name` parsed as `X.Y`;
  - a `versions` with one series is refused at load (the schema's `minItems: 2`), naming the library.
- [X] T005 `waybill-cli/src/scan_fs/binary/identity/mod.rs`: `SymbolLibrary` carries `Option<SeriesTable>`. Layering is unchanged: a local source's symbols file replaces the slug's, so its `versions` (or their absence) replace too. Unit test: a local source with no `versions` leaves the library without a table; the embedded catalog's `openssl` has one with 10 series.
- [X] T006 `waybill-common/src/types/annotation_keys.rs`: add `waybill:symbol-evidence` as `KeyKind::Internal`. C335's key lands with its catalog row in T015, since spec 1955's test needs both.

**Checkpoint**: `cargo nextest run -p waybill --bins -E 'test(symbols) | test(identity)'`.

## Phase 3: User Story 1 — A reader can see what the symbols concluded, and why (P1) 🎯 MVP

**Goal**: every symbol identification's CycloneDX identity concludes its purl and states the observed evidence; symbol-only evidence at 0.8; C283 leaves CycloneDX's properties.

**Independent test**: `waybill-cli/tests/fingerprint_identity_output.rs` US1 cases pass, and the documents validate.

- [ ] T007 [P] [US1] Tests first in the new suite `waybill-cli/tests/fingerprint_identity_output.rs`. Binaries come from the snapshot's own sets, as in `fingerprint_symbol_sets.rs`; names are synthetic. One case per acceptance scenario:
  1. **Symbols only** (OpenSSL `libcrypto` set, no banner):
     - identity entry at 0.8 with `concludedValue` `pkg:generic/openssl`;
     - one `binary-analysis` method at 0.8, value `defines 534 of the 534 symbols in the libcrypto set of pkg:generic/openssl`;
     - no C283 property;
     - SPDX 2.3 and 3: C283 `534/534`, D1 confidence 0.8.
  2. **Banner** (curl's banner and set): one `binary-analysis` method at 0.85 with the value; `concludedValue` the versioned purl.
  3. **Joined record** (`sqlite3.pc`): `manifest-analysis` 0.85 first, then `binary-analysis` 0.8 whose value names `pkg:generic/sqlite`; `concludedValue` `pkg:generic/sqlite3@<v>`.
  4. **Two libraries in one file:** each component has its own value.
  5. **Validation:** every case's CycloneDX validates against 1.6 and against 1.7 (`--cyclonedx-version 1.7`), using `tests/common/cdx_schema.rs`.
  6. **Parity:** C283's three extractors agree.

  They fail before T008–T011.
- [ ] T008 [US1] `waybill-cli/src/scan_fs/mod.rs`: `entry_evidence` gives evidence kind `symbol-fingerprint` `BinaryAnalysis` at a named `SYMBOL_EVIDENCE_CONFIDENCE` = 0.8, documented as ordinal like milestone 1366's. Every other kind is unchanged. Unit test beside spec 1964's.
- [ ] T009 [US1] Symbol evidence on the entry:
  - `waybill-cli/src/scan_fs/binary/symbol_match.rs`: `SymbolMatch` gains the reached best set's `file`.
  - `waybill-cli/src/scan_fs/binary/entry.rs`: `symbol_match_to_entry` writes the internal `waybill:symbol-evidence` `{library, file, matched, total}` beside C283.
  - `waybill-cli/src/scan_fs/binary/mod.rs`: banner corroboration copies it with C283.
  - Unit tests in `entry.rs`.
  - **Round trips:** spec 1955's deserialization boundary refuses an internal `waybill:` key. List every path that deserializes a `ResolvedComponent` (grep, counted with `wc -l`, each hit read). Confirm none carries a scan's symbol entries, as with spec 1714's internal keys.
- [ ] T010 [US1] CycloneDX:
  - `waybill-cli/src/generate/cyclonedx/evidence.rs`: `append_symbol_evidence(evidence, component)` sets `concludedValue` (the component's purl) on the purl identity entry, and `value` on its `binary-analysis` method, per `contracts/output.md`. It does nothing without `waybill:symbol-evidence`.
  - Call it where `append_identity_source` is called (`builder.rs`) and in `metadata.rs` beside `append_cpe_identity`.
  - `builder.rs`: skip C283's property, beside C333's.
  - Unit tests in `evidence.rs`: one per component kind, and none without the annotation.
- [ ] T011 [US1] C283:
  - `waybill-cli/src/parity/extractors/cdx.rs`: `c283_cdx` reads `M/T` from the `binary-analysis` method values (a `cdx_anno!` no longer applies).
  - `docs/reference/sbom-format-mapping.md`: C283's CycloneDX cell names `evidence.identity[].methods[].value`.
  - Run `cargo nextest run -p waybill --lib -E 'test(parity) | test(catalog) | test(s1955) | test(mapping)'`.
- [ ] T012 [US1] Existing suites that read C283 from CycloneDX: list them (`grep -rln 'fingerprint-symbols-matched' waybill-cli/tests`, counted with `wc -l`, each read). Each reads it through a helper that takes the CycloneDX method value or the SPDX annotation, with no assertion weakened. Record the list in `measurements/kept-suites.md`. Then run the subset: `--bins --test fingerprint_identity_output --test fingerprint_symbol_sets --test bundled_fingerprints --test defined_symbol_fingerprints --test binary_id_enrich --test self_scan_guards`. `fingerprint_symbol_sets` keeps spec 1965's shared-name tests, which guard FR-015.

**Checkpoint**: US1 complete and testable alone.

## Phase 4: User Story 2 — An OpenSSL found only by its symbols gets a version range (P1)

**Goal**: C335 on versionless symbol identifications of a library with `versions`, true for every file the data cannot tell apart; never beside a version.

**Independent test**: the US2 cases in `fingerprint_identity_output.rs` and the per-series known answer.

- [ ] T013 [P] [US2] Tests first, in the same suite. Binaries are built from the snapshot's `versions`: a series' build defines its cumulative exported set, which reaches the `libcrypto` set. Cases:
  - **Each series without a banner:** the range per research R4: `1.1` → `vers:generic/<3.0.0`; `3.5` → `>=3.5.0|<3.6.0`; `3.6` → `>=3.6.0|<4.0.0`; `4.1` → `>=4.1.0`. Same value in all three formats, through C335's extractors.
  - **With a banner:** the banner's version, no C335.
  - **Partial static program:** a subset reaching the set with one series' added symbols gets that series' range.
  - **No consistent series:** symbols added in two series, one of which the other removed. No range, and the census line counts `ranges_declined=1`.
  - **Two files, one purl:** two versionless `pkg:generic/openssl` files in different series merge into one component whose range spans both.
  - **Joined into a versioned record:** no C335.
  - **Local source with no `versions`:** no range.
  - **Validation:**
    - CycloneDX 1.6 and 1.7;
    - SPDX 3.0.1 through `common::spdx3_validate`, using the repository's `.venv/spdx3-validate`. When it is absent the check is skipped with a printed line; `WAYBILL_REQUIRE_SPDX3_VALIDATOR=1` makes it required, as in `binary_hashes_version_files.rs`;
    - **negative controls (SC-005):** one deliberately broken document per validator is rejected, so a validator that accepts anything fails the test.

  They fail before T014–T017.
- [ ] T014 [US2] `waybill-cli/src/scan_fs/binary/symbol_match.rs`: when the reached library's `SeriesTable.file` is a reached set's file, compute the consistent series and the range (data-model.md, research R4). `SymbolMatch` gains `Option<VersionRange>`. Unit tests:
  - each series of a three-series fixture is placed alone;
  - the lacks half (a symbol a series lacks excludes it);
  - the added half (no added symbol excludes it);
  - first open below, last open above;
  - both open → none; none consistent → none;
  - the evidence text for a placed file: the series, how many of its added symbols the file defines, and none of the known symbols it lacks (FR-008).
- [ ] T015 [US2] C335:
  - `entry.rs`: `symbol_match_to_entry` writes `waybill:version-range` `{range, evidence}` when ranged; banner corroboration (`binary/mod.rs`) does not copy it.
  - `annotation_keys.rs`: the key, component scope.
  - Catalog row C335 in `docs/reference/sbom-format-mapping.md` (Principle V clause per `contracts/output.md`).
  - Extractors via `cdx_anno!`/`spdx23_anno!`/`spdx3_anno!` in `parity/extractors/{cdx,spdx2,spdx3}.rs`, registered in `mod.rs`, `SymmetricEqual`, component scope.
  - Run the T011 test filter.
- [ ] T016 [US2] Merges:
  - `waybill-cli/src/scan_fs/library_identity.rs`: `reconcile_fingerprints` removes C335 when the target record has a version.
  - `waybill-cli/src/resolve/deduplicator.rs`: C335 merges as the span of both ranges, open where either is open, removed if fully open; a per-key rule beside the existing ones. The merged `evidence` is both evidences, sorted, de-duplicated, joined with `; `.
  - Unit tests for both.
- [ ] T017 [US2] `waybill-cli/src/scan_fs/binary/mod.rs`: the `binary tier symbol sets (spec 1965)` line gains `ranges` and `ranges_declined`. A unit or integration check reads them.
- [ ] T018 [US2] Known answer: a test reads the embedded snapshot's `versions` and, for each series, builds its exported set. It checks that only that series is consistent and that the range has R4's bounds. This is research R3's result in-tree; `version_rule.py` keeps the observed builds.

**Checkpoint**: US1 and US2 complete; subset as in T012 plus the new suite.

## Phase 5: User Story 3 — Alternatives (P3)

Deferred: no task. Research R2 found no file where one piece of evidence fits several libraries. Clarification Q1: C334 is not built, and the shape stays in spec 1963's design.

## Phase 6: Polish and checks

- [ ] T019 [P] Docs:
  - `docs/reference/binary-identity.md`: what a symbol identification states, and ranges.
  - `docs/reference/identity-corpus.md`: `versions` is now used; the rule and bounds.
  - `CHANGELOG.md` `[Unreleased]`: the four wire changes in `contracts/output.md`.
- [ ] T020 Audits: `bash scripts/check-walker-audit.sh`; `cargo clippy --workspace --all-targets`, zero warnings.
- [ ] T021 Committed documents: the full golden suites through the gate (T024). Then:
  - **Baselines:** regenerate `pre_join_passes` (`WAYBILL_UPDATE_PRE_JOIN_PASSES=1`). Predicted: its 14 `.log.txt` baselines gain `ranges=0 ranges_declined=0`, nothing else. Check per file that removed and added lines are equal once those fields are masked.
  - **The rest:** `check_diff.py --self-test`, then without it. Predicted: no committed JSON document changes. Any change is a finding, recorded in `measurements/diff.md` before going on.
- [ ] T022 `CLAUDE.md` Recent Changes entry, written by hand. Tick the tasks in this file.
- [ ] T023 Push the branch (no PR yet).
  - **Census:** dispatch the fixture repository's `census-1963` at `main` (`0184a216`) and at the head, all jobs.
  - **Check:** `identity_check.py` on the head run, with `--base` on main's.
  - **SC-001:** every symbol identification states its conclusion and evidence.
  - **SC-003:** no range beside a version.
  - **R9:** C335 only on `waybill-fixture-static-sha256`, `vers:generic/>=3.5.0|<3.6.0`; no merge winner changed.
  - **Record:** write `measurements/census.md`.
- [ ] T024 The gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read `GATE_EXIT` and the Summary line from `target/gate/prepr.log`.
- [ ] T025 SDK: the fixture repository's `measure-full` at the head against `main`. Compare the CycloneDX documents:
  - only the predicted fields move (identity entries of symbol identifications, C283 properties);
  - timing within main's spread.

  Add it to `measurements/census.md`.
- [ ] T026 The PR, with **`Closes #1999`** (the last slice).
  - **Corpus run:** dispatch `public-corpus.yml` read-only at the head; that is the final run. Predicted: every golden unchanged, since the corpus documents hold no symbol identification. A regen runs only if that run differs, and then the difference is a finding.
  - **Description:** the census check; the version rule on the observed builds (R3's `version_rule.py`: 0 of 18 excluding, the evidence for SC-002 beside T018); the SDK comparison; the wire changes; the attribution line.
- [ ] T027 Mutations, after the PR opens, on the decision points only. Each runs on the build-time subset (`--bins --test fingerprint_identity_output --test fingerprint_symbol_sets`), reverted with `cp`, checked with `cmp`:
  1. symbol evidence at 0.85 (the confidence by kind dropped);
  2. the series rule's lacks half removed;
  3. its added half removed;
  4. the first series bounded below;
  5. the last series bounded above;
  6. C335 copied onto a banner-corroborated entry;
  7. C335 kept when joining a versioned record;
  8. C335 merged first-wins instead of as a span;
  9. the value's `matched` and `total` swapped;
  10. C283's CycloneDX property not skipped;
  11. the value naming the component's purl instead of the library's.

  Record the results in the PR description.

## Dependencies

- Phase 1 (T001–T003) is independent measurement work, parallel with Phase 2.
- Phase 2 (T004–T006) blocks US1 and US2.
- US1 (T007–T012): T008, T009 and T010 are sequential (shared files); T011 follows T010; T012 last.
- US2 (T013–T018) needs T009 (`SymbolMatch.file`) and Phase 2. Its tests can be written alongside US1.
- Phase 6 follows both stories. T023 needs a pushed branch; T026 follows T021, T023, T024 and T025; T027 follows T026.

## Parallel opportunities

- T001, T002, T003 (scripts) alongside T004–T006.
- T007 (US1 tests) and T013 (US2 tests): both go in one new file, so write them in one sitting.
- T019 docs alongside T020.

## Implementation strategy

MVP is US1 (Phases 2–3): the native identity and the confidence. US2 adds ranges on the same data.

Iteration:
- **Per step:** a build-time subset.
- **Full suite:** the gate is the only one.
- **Corpus:** the PR opens with its read-only run.

No commit after the final corpus run unless a fix is needed.
