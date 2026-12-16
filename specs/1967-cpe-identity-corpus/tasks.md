---
description: "Tasks for spec 1967: CPE mappings in the identity corpus (#1667)"
---

# Tasks: CPE mappings in the identity corpus

**Input**: `specs/1967-cpe-identity-corpus/` (spec, plan, research, data-model, contracts/cpe-data.md, quickstart)

**Tests**: yes. The acceptance scenarios and SC-001–SC-006 need them.

**Base**: `main` at `f7772d3b`. The identity corpus is pinned at `9aa3669a21f8b2420a6a8f0751637796009dc90d` until the corpus's data PR merges (T024), then at its merge commit. Corpus figures are read from git objects in this session's own clone (`~/Projects/waybill-fingerprints-waybill`), never a working tree.

**Iteration**: a build-time subset per step (`cargo nextest run -p waybill --lib --bins --test <suite>`); the gate is the only full suite.

## Phase 1: Setup

- [X] T001 [P] `specs/1967-cpe-identity-corpus/measurements/toml_to_cpe.py` (Python 3.12, `tomllib`, run with `-I -B`): read `waybill-cli/src/generate/cpe_table.toml` and write `<out>/cpe/index.json` and one `<out>/cpe/<slug>.json` per row, in the shape of `contracts/cpe-data.md`.
  - Copy each pair's fields exactly, in the row's order.
  - Rewrite each evidence path `specs/<dir>/measurements/[cpe/]<file>` to `<prefix>/<dir>/<file>` (`--evidence-prefix`, default `measurements/cpe`). The per-directory level is needed: three directories hold an `nvd-titles.txt`.
  - Write `<out>/evidence.tsv` (source path → corpus path) for the handoff.
  - Refuse a key that is not `pkg:generic/<slug>`, and any evidence path outside that pattern.
  - Print the counts. Known answer: 84 rows, 99 pairs, 9 evidence files.
- [X] T002 [P] `specs/1967-cpe-identity-corpus/measurements/cpe_compare.py`: given a base and a head census run (or two `measure-full` document sets), compare per document, by purl, each component's:
  - `cpe`;
  - `waybill:cpe-candidates`;
  - the secondary-CPE properties;
  - C209's counts.

  Print every difference. `--expect <file>` lists the predicted (document, purl, CPE) additions; anything else is a finding. `--self-test` must report two controls: a changed CPE and a removed one.
- [X] T003 [P] `specs/1967-cpe-identity-corpus/measurements/check_diff.py`: spec 1966's masked diff with the base `f7772d3b`. Keep its controls, and add one that changes a component's `cpe` (SC-004: the diff must detect a CPE change).

## Phase 2: Foundational (blocks every story)

- [X] T004 `waybill-cli/src/scan_fs/binary/identity/cpe.rs` (new; `mod cpe;` in `identity/mod.rs`): `CpeEntry { slug, pairs: Vec<CpePair> }`, `CpePair { vendor, product, evidence: PairEvidence }`, and `decode_cpe(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<CpeEntry>, EntryError>`.
  - Apply every load rule in `contracts/cpe-data.md` with `#[serde(deny_unknown_fields)]`.
  - Validate the CPE 2.3 name with `waybill_common::types::cpe::Cpe::parse` on `cpe:2.3:a:<vendor>:<product>:*:*:*:*:*:*:*:*`.

  Unit tests: a valid two-entry directory. Each rule refused with the file named:
  - an unknown field;
  - index version 2;
  - a listed file missing;
  - a slug mismatch;
  - a repeated slug;
  - an empty `pairs`;
  - a repeated pair;
  - an invalid vendor;
  - `dictionary_entries` 0;
  - a bad date;
  - an empty evidence path.
- [X] T005 `waybill-cli/src/scan_fs/binary/identity/mod.rs`, `decode.rs`: the layer and the catalog.
  - **Layer:** `Layer.cpes: Vec<cpe::CpeEntry>`. `layer_from_files` takes `cpe: Option<&BTreeMap<…>>`. `layer_from_dir` reads an optional `cpe/` subdirectory, and its files count in the local digest under names prefixed `cpe/`.
  - **Catalog build:** layers CPE entries by slug (a later layer replaces whole; `added`/`overrides` in `SourceReport`; a repeated slug within a layer is `DuplicateSlug`).
  - **Catalog fields:** keeps `cpes: HashMap<String, Vec<(String, String)>>` and `by_name: HashMap<String, Vec<String>>` (every library's names from both directories, each slug as its own name, sorted, de-duplicated).
  - **Accessors:** `cpe_pairs(slug)`, `only_library_named(name)`. `shares_name` is left as it is (deviation, recorded at implementation: rebuilding it on `by_name`, which counts slugs as names, could change spec 1965's join guard).

  Unit tests:
  - layering (replace whole, added/overrides);
  - `by_name` for `sqlite3` (one library), `libcrypto` (two), a slug (itself);
  - `shares_name` still answers `true` for `libcrypto`;
  - no name in the embedded catalog is one library's slug and another library's name (the spec's edge case; expected none, with the offending names listed if any).
- [X] T006 `waybill-cli/build.rs`, `identity/decode.rs`: embed the snapshot's `cpe/` inverted (`SNAPSHOT_HAS_CPE`, `SNAPSHOT_CPE_FILES`), as `symbols/`; `snapshot_cpe_files()`; `snapshot_layer` passes it.
- [X] T007 Run T001 into `waybill-cli/src/scan_fs/binary/identity/snapshot/cpe/` (`snapshot.json` still names `9aa3669`: unpinned until T025). `scripts/check-identity-snapshot.sh` fails on `unpinned` until then, as for spec 1962.
- [X] T008 Rows-equal check (SC-001, FR-010): a unit test `s1967_the_embedded_cpe_data_equals_the_table` compares every `(slug, [(vendor, product)])` in `identity::embedded()` with `cpe_table::built_in()`, in order, and checks `dictionary_entries` and `observed` per pair (known answer 84 rows, 99 pairs). Record its output in `specs/1967-cpe-identity-corpus/measurements/rows_equal.txt`. The test is removed with the table (T027); the record stays.
- [X] T009 `waybill-cli/src/generate/cpe.rs`: `synthesize_cpes(component, catalog: &IdentityCatalog)`. The `generic` arm and `ncurses_split_cpes` read `catalog.cpe_pairs(..)` instead of `cpe_table::built_in()`. **Only lookup step 1 (own name).** A `#[cfg(test)] fn synthesize_cpes_embedded(c)` uses `identity::embedded()` for the existing unit tests.
- [X] T010 Thread the catalog (research R1): `Resource::IdentityCatalog` as a start resource and an `identity: &'static IdentityCatalog` field of:
  - `ComponentPassState` (`scan_fs/component_passes.rs`, `pass:cpe-synthesis`);
  - `PreJoinState` (`cli/pre_join_passes.rs`; `merge_closure_components` in `cli/scan_cmd.rs`; `package_db/nix/closure/emit.rs:755`);
  - `CommandState` (`cli/command_passes.rs`; `fill_missing_cpes`, the closure CPE sources at `scan_cmd.rs:6547`, `:6563`).

  `scan_path_with` and `scan_cmd::execute` pass the scan's catalog. Each pass that calls the lookup declares the resource in `reads`.
- [X] T011 Byte-identical checkpoint (plan step 8c): `WAYBILL_UPDATE_*` regeneration of every committed golden suite (enumerated with `grep -rhoE 'WAYBILL_UPDATE_[A-Z0-9_]+' waybill-cli/tests | sort -u`), then T003. Expected: 0 findings across all committed documents, and the control reported. Record it in `measurements/step1_identical.txt`. Anything that moves stops the work until explained.

**Checkpoint**: the CPE data is read from the catalog and every document is unchanged.

## Phase 3: User Story 1 — A library's CPE follows what it was identified as (P1) 🎯 MVP

**Goal**: lookup step 2, the unique name (data-model "Lookup key"; the symbol-evidence step was dropped, research R2).
**Independent test**: `waybill-cli/tests/cpe_identity_corpus.rs` US1 cases; census and SDK show exactly the 8 predicted additions.

- [X] T012 [US1] Predictions first: `specs/1967-cpe-identity-corpus/measurements/expected_additions.tsv`, from `cpe_gap.txt`. One line per (root or document, purl, expected primary CPE):
  - `sqlite3` ×3 → `sqlite:sqlite`;
  - `libpcre2-8`, `-16`, `-32`, `-posix` → pcre2's primary pair;
  - `libtls` → libressl's primary pair, each at its own version.

  Committed goldens: none.
- [X] T013 [P] [US1] Tests in `waybill-cli/tests/cpe_identity_corpus.rs` (new; Unix-gated where it builds ELF files, `#![cfg(unix)]` on the file if all are). Each scans a temporary tree; the main module is a synthetic `waybill-fixture-*` project:
  - `us1_a_pc_record_under_another_name` (`sqlite3.pc` 3.54.1 → sqlite's CPE at 3.54.1; purl and name unchanged);
  - `us1_a_joined_record_takes_the_symbols_library` (an ELF defining sqlite's set from the embedded snapshot, listed by a `sqlite3.pc`; reuse `tests/common/installed_lib.rs` helpers);
  - `us1_a_unique_name_without_symbols` (`libpcre2-16.pc` 10.49);
  - `us1_a_shared_name_gets_none` (`libcrypto.pc`: no CPE; control `openssl.pc` 3.5.10 gets `openssl:openssl`);
  - `us1_an_unknown_name_gets_none`;
  - `us1_a_slug_with_a_row_is_unchanged` (`zlib` 1.3.2: exactly today's pairs);
  - `us1_the_version_rules_hold` (ncurses split under `ncurses` and under its name `ncursesw`; OpenJDK's suffix dropped). The release-shaped rule belongs to `fill_missing_cpes` and keeps its unit tests;
  - `us1_all_three_formats` (CycloneDX `cpe`, SPDX 2.3 `cpe23Type`, SPDX 3 external identifier, `waybill:cpe-candidates` equal to the CPE list, C209 moved by one);
  - case: names match exactly, checked in `generate::cpe`'s unit test (`SQLite3`, `OpenSSL`), because the pkg-config reader lowercases module names before any lookup (found at implementation).

  Before T014, the name and joined cases must fail and the rest pass.
- [X] T014 [US1] `waybill-cli/src/generate/cpe.rs`: lookup step 2, `catalog.only_library_named(&component.name)`, applied only when `cpe_pairs` has the slug. The planned symbol-evidence step is not built: research R2 (amended) shows it never decides anything. Unit tests:
  - each step alone;
  - step 1 before step 2;
  - a shared name gives none;
  - the version rules key on the slug found (`ncursesw` at `X.Y.YYYYMMDD` takes ncurses' split form, if `ncursesw` is an ncurses name).
- [X] T015 [US1] Regenerate the committed suites and run T003. Expected: 0 findings (the 8 are in no committed document). Record it in `measurements/us1_identical.txt`.

**Checkpoint**: US1's tests pass; committed documents unchanged.

## Phase 4: User Story 2 — The CPE pairs live in the identity corpus with their evidence (P1)

**Goal**: the data travels like the corpus's other directories, a commit without it is refused, and the corpus holds it.
**Independent test**: US2 cases in `cpe_identity_corpus.rs` and `identity_corpus.rs`; the pinned commit's rows equal the table; a release reads the new commit.

- [X] T016 [US2] `identity/fetch.rs`: `CorpusFiles.cpe: Option<BTreeMap<…>>`; `corpus_from_tarball` takes `cpe/*.json`. A fetched commit with `cpe: None` is refused with `contracts/cpe-data.md`'s message, naming `FIRST_CPE_COMMIT` (a `pub const` in `identity/mod.rs`, set to the pin at T025). This happens in `fetch_into_cache` before anything is stored. Unit tests (the existing mock archive helpers):
  - the archive's `cpe/` is taken;
  - a commit without it is refused, and nothing is cached.
- [X] T017 [US2] `identity/cache.rs`: `store` writes `cpe/`. `read` refuses an entry without `cpe/` as `OLDER_ENTRY`; update its text to name CPE data, e.g. "cached by a waybill from before the CPE data (no cpe/)". Unit tests:
  - an entry from spec 1965 (`symbols/`, no `cpe/`) is refused;
  - a full entry reads back equal.
- [X] T018 [US2] Tests in `waybill-cli/tests/identity_corpus.rs` (its wiremock corpus server):
  - `s1967_corpus_rev_without_cpe_is_refused` (exit 1, the message, no SBOM, nothing cached);
  - `s1967_corpus_update_without_cpe_is_refused` (`current.json` unchanged);
  - `s1967_an_older_cache_entry_is_fetched_again` (`--corpus-rev` online), `s1967_an_older_cache_entry_is_refused_offline` (`--corpus-rev --offline`: exit 1), and `s1967_current_naming_an_older_entry_falls_back` (`current.json` naming it: the WARN naming `waybill corpus update`, the embedded snapshot's CPEs);
  - `s1967_a_fetched_commit_brings_its_cpe_data` (a changed row in the served commit changes that component's CPE; C332 names the commit).
- [X] T019 [P] [US2] Tests in `waybill-cli/tests/cpe_identity_corpus.rs`:
  - `us2_a_local_source_overrides_one_slug` (`--corpus-source` with `cpe/zlib.json` → zlib's CPEs from it; C332 lists the digest with `zlib` under `overrides`);
  - `us2_a_local_source_adds_a_slug` (a new library's row reaches a `.pc` record of it);
  - `us2_cpe_map_still_wins` (an operator row over the corpus's);
  - `us2_a_malformed_local_cpe_file_is_refused` (exit 1, file and reason, before any SBOM);
  - `us2_the_digest_counts_cpe_files` (changing only `cpe/` changes the source's digest).
- [X] T020 [US2] `scripts/refresh-identity-snapshot.sh`, `scripts/check-identity-snapshot.sh`: cover `cpe/` beside `libraries/` and `symbols/` (absent at commits without it). `waybill-cli/tests/identity_snapshot_check.rs`: a `cpe/` byte difference fails the check.
- [X] T021 [US2] Handoff to the corpus session: `specs/1967-cpe-identity-corpus/measurements/corpus-handoff.md` covers:
  - `contracts/cpe-data.md`;
  - the converter's output (T007) and `evidence.tsv`;
  - the evidence files to copy, with their source paths at `f7772d3b`;
  - `scripts/probe-cpe-dictionary.sh`;
  - the checks that move (research R7, each named);
  - the rejected names and their reasons, from `generate/cpe.rs` and the table header;
  - the proposed schema files `schema/cpe-index.v1.json` and `schema/cpe-entry.v1.json`.

  Send it to the corpus session, or ask the user to relay it. The corpus's data PR is theirs. This task can run as soon as T007 is done, in parallel with US1.
- [X] T022 [US2] When the corpus has a branch with the data: run `scripts/check-identity-snapshot.sh --against <their checkout>`. The `cpe/` files must equal T007's byte for byte, or the differences must be the agreed evidence-path layout only. Re-run T008 against their files, and T005's slug-and-name check against their names.
- [ ] T023 [US2] Docs, written now and finished at T025's commit:
  - `docs/reference/identity-corpus.md` (`cpe/`, its rules, FR-013, the cache);
  - `docs/architecture/purls-and-cpes.md`, `docs/architecture/generation.md`, `docs/user-guide/cli-reference.md` (the curated CPEs live in the corpus; the lookup's three steps; `--cpe-map` unchanged).
- [ ] T024 [US2] Wait for the corpus's data PR to merge. Record its merge commit.
- [ ] T025 [US2] Pin it: `scripts/refresh-identity-snapshot.sh <merge>`, set `FIRST_CPE_COMMIT`, and run `scripts/check-identity-snapshot.sh` (clean). Re-run T008 (rows equal at the pin), then the committed suites and T003: 0 findings, apart from C332's commit where it is not masked.
- [ ] T026 [US2] Released waybills (SC-005, research R10): with the latest nightly's binary and an isolated `WAYBILL_IDENTITY_CACHE_DIR`, run:
  1. `waybill corpus update --rev <merge>`;
  2. a scan of `examples/` or a small fixture tree;
  3. the same scan with the nightly at `9aa3669`.

  Record the commands and results in `measurements/released_nightly.md`. First diff the two commits' `libraries/` and `symbols/`. Expected: success; if they are equal, equal documents apart from C332's commit; otherwise differences only where those directories changed.
- [ ] T027 [US2] Remove the table:
  - `waybill-cli/src/generate/cpe_table.toml`;
  - `cpe_table.rs`'s built-in half (`BUILT_IN`, `BuiltIn`, `built_in()`, `Origin::BuiltIn`'s evidence rules; keep the operator parser and its tests);
  - T008's test;
  - the data-enforcement tests research R7 moves (`mappings_alphabetically_sorted`, `mappings_all_emit_valid_cpe23`, `m1375_no_duplicate_slug`, `m1375_every_product_has_a_committed_title_query`, `m1375_the_vendor_is_nvds_not_the_component_name`, `every_table_pair_exists_in_the_nvd_dictionary`, `m1491_every_evidence_path_exists`, `m1491_every_count_matches_its_evidence`, `m1491_shared_pairs_agree`, `m1491_the_table_carries_no_vulnerability_data`).

  Keep and point at the embedded catalog:
  - `mappings_cover_all_curated_libraries`;
  - `boringssl_has_no_release_version`;
  - `m1375_the_rejected_names_emit_no_cpe`;
  - every lookup and version-rule test.

  Record each removed test and where its check now lives in `measurements/moved-checks.md`. `grep -rn cpe_table.toml` outside `specs/` and `CHANGELOG.md`: 0.

**Checkpoint**: waybill holds no CPE pair of its own; the pinned corpus supplies all 84.

## Phase 5: Polish and checks

- [X] T028 `CHANGELOG.md` `[Unreleased]`:
  - **Changed:** the curated CPEs moved to the identity corpus, and a corpus commit without them is refused;
  - **Added:** a component's CPE follows its identification (own name, symbol evidence, the one library that lists its name), and 8 measured components gain one.
- [ ] T029 Audits:
  - `scripts/check-walker-audit.sh`;
  - `cargo clippy --workspace --all-targets`;
  - the catalog-key guards (`annotation_key_audit`; no new key expected).
- [ ] T030 `CLAUDE.md` Recent Changes entry, written by hand. Tick the tasks in this file.
- [ ] T031 Push the branch. Census: dispatch the fixture repository's `census-1963` at `main` (`f7772d3b`) and at the head, all jobs. Run `cpe_compare.py --expect expected_additions.tsv` on the pair: exactly the 8 predicted additions, nothing else (SC-002, SC-003). Re-run `cpe_gap.sh` on the head run. Expected: 0 `name-of-row-library`, and the other counts unchanged. Write `measurements/census.md`.
- [ ] T032 The gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [ ] T033 SDK: `measure-full` at the head against `main`. Check:
  - `cpe_compare.py` (only `sqlite3@3.51.3` gains a CPE);
  - the three formats agree on it;
  - timing, median of 3, within the spread (SC-006).

  Add the result to `measurements/census.md`.
- [ ] T034 Final read-only `public-corpus.yml` run at the head; open the PR ("Refs #1667"). The description covers:
  - the measured gap;
  - the 8 additions;
  - rows equal;
  - the released-nightly check;
  - the census and SDK comparisons;
  - the corpus data PR's link;
  - the attribution line.
- [ ] T035 Mutations, after the PR opens, on the subset `--bins --test cpe_identity_corpus --test identity_corpus`:
  1. step 2 removed;
  2. step 2 accepting a shared name;
  3. step 1 moved after step 2;
  4. the version rules keyed on the component's name instead of the slug found;
  5. a later CPE layer merging instead of replacing;
  6. `--cpe-map` applied before the curated CPEs;
  7. the release-shaped rule in `fill_missing_cpes` dropped;
  8. a commit without `cpe/` accepted;
  9. a cache entry without `cpe/` read;
  10. `cpe/` left out of the local digest.

  Record the results in the PR description.

## Dependencies

- Phase 1 tasks are independent of each other.
- Phase 2 is sequential: T004 → T005 → T006 → T007 → T008 → T009 → T010 → T011.
- US1 (T012–T015) depends on Phase 2.
- US2's code (T016–T020) depends on T005–T006 only, and can run beside US1.
- T021 needs T007. T022 needs the corpus branch. T024 is external. T025 needs T024. T026 needs T025. T027 needs T025.
- Phase 5 needs both stories. T031 and T033 need T025, so that the census runs pinned.

## Parallel opportunities

- T001, T002, T003.
- T013 (tests) beside T012 (predictions).
- US2's T016–T020 beside US1's T014–T015, on different files.
- T021 (handoff) as soon as T007 is done; the corpus works while waybill continues.

## Implementation strategy

1. **MVP:** Phase 2 plus US1. The CPE data is read from the catalog (unpinned, from the converter), and the 8 components gain their CPEs.
2. **US2:** the fetch, cache, local-source and refusal behaviour; then the corpus's data PR, the pin and the table's removal.
3. **Nothing opens a PR before the pin (T025):** CI's snapshot check is red while unpinned, and the PR would claim data its pinned corpus does not hold.
