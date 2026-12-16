---
description: "Tasks for spec 1965: fingerprint records as library evidence, the engine and the migration (#1999 slice 2)"
---

# Tasks: Fingerprint records as library evidence, the engine and the migration

**Input**: `specs/1965-fingerprint-symbol-engine/` (spec, plan, research, data-model, contracts/, quickstart)

**Tests**: yes. The spec's acceptance scenarios and SC-001–SC-007 need them.

**Base**: `main` at `2f1e01b7`. Corpus figures are read from commits' git objects (`git show`, `git ls-tree -l`), never from the shared clone's working tree ([[feedback-measure-shared-clone-from-commits]]).

**Corpus**: the change waybill needed (Decision 10, `contracts/corpus-symbols.md`) merged as kusari-sandbox/waybill-fingerprints#8. The pin is the later merge, **C** = `f7cf3e7689e12da04d296e4d64a2a32ec61623f3` (kusari-sandbox/waybill-fingerprints#9, which includes #8). After the census (T039) the snapshot was re-pinned to `9aa3669a21f8b2420a6a8f0751637796009dc90d` (#10: the record names the census found missing, `contracts/corpus-symbols.md`); measurements quoted at `f7cf3e7` remain at that commit.

## Phase 1: Setup

- [X] T001 Confirm the corpus change at C from git objects in this session's own clone (`~/Projects/waybill-fingerprints-waybill`), and record C and the checks in `specs/1965-fingerprint-symbol-engine/research.md` R2:
  - `symbols/index.json` is version 1 and lists exactly the 24 files;
  - the 11 symbols-only files carry the `names` in `contracts/corpus-symbols.md`;
  - `libraries/curl.json` names are `["curl", "libcurl"]`;
  - every set is unchanged from `ada683a`: same `defined` lists, 31 sets, 1,544 distinct symbols, 0 shared across slugs;
  - `symbols/openssl.json` still has `versions`;
  - **compatibility (FR-005):** a build from before this change (`main` `2f1e01b7`, debug) given C's `libraries/` as `--corpus-source` loads every entry and exits 0. This was already seen on #8's `libraries/`; repeat it at C and record it.
- [X] T002 Extend `scripts/refresh-identity-snapshot.sh` and `scripts/check-identity-snapshot.sh` to copy and compare `symbols/` as they do `libraries/`, so a file added, missing or different in either directory fails the check. Add cases for `symbols/` to `waybill-cli/tests/identity_snapshot_check.rs`.
- [X] T003 Run `scripts/refresh-identity-snapshot.sh C`. Commit `waybill-cli/src/scan_fs/binary/identity/snapshot/` (`snapshot.json`, `libraries/`, `symbols/`). Run `bash scripts/check-identity-snapshot.sh` and confirm it passes. `build.rs` does not embed `symbols/` yet, so documents are unchanged except curl's names.
- [X] T004 [P] Curated parity (FR-009, SC-002), before anything is deleted.
  - **The test:** a temporary unit test `s1965_curated_parity` in `waybill-cli/src/scan_fs/binary/symbol_fingerprint.rs`. It reads `identity/snapshot/symbols/*.json` from the source tree and asserts, for each of the 7 built-in records (except `openssl`, whose shared record is replaced) and the 15 bundled ones, that a curated set exists in the same slug with:
    - the same symbols (sorted);
    - `required` equal to the record's `min_symbols` / `required`;
    - the smallest count reaching `min_share` equal to that `required`.
  - **Record:** the output in `specs/1965-fingerprint-symbol-engine/measurements/curated_parity.md`, including that `libcurl`'s record maps to slug `curl` (sets `libcurl`, `libcurl-gnutls`).
  - **Removal:** the test goes with the tables in T030.
- [X] T005 [P] Write `specs/1965-fingerprint-symbol-engine/measurements/predict_census.py` (Python stdlib, `-I -B`).
  - **Input:** reads the corpus at C from git objects (`--corpus-repo ~/Projects/waybill-fingerprints --commit C`): `observations/index.json`, each listed file's symbol list, and `symbols/`.
  - **Output:** for every observed file, the libraries it reaches under research R4's rule (integer comparison), with the reached set and counts. Writes `predicted_census.json`.
  - **Known answer first:** it must reproduce `measurements/own-sets/margins.md` at C. That is 64 of 64 held-out builds narrowed, and 13 of 88 out-of-sample files reaching exactly the entry listed. A mismatch means the script is wrong.
- [X] T006 [P] Write `specs/1965-fingerprint-symbol-engine/measurements/check_diff.py`.
  - **What it compares:** every tracked fixture JSON at the base (`git archive 2f1e01b7`) with the working copy. It reports any changed file and any difference inside one.
  - **Prediction:** no committed document changes (research R12), so it masks nothing, except documents whose expected change T037 or T041 records.
  - **Controls (`--self-test`):** a changed component name in a copy is reported; a changed unrelated file is reported.

## Phase 2: Foundational (blocks every story)

- [X] T007 New `waybill-cli/src/scan_fs/binary/identity/symbols.rs` (declared in `identity/mod.rs`).
  - **Types:** `SymbolSet {file, defined, min_share, builds, curated}`, `Build`, `Curated` (with optional `Upstream`), `Versions {file, series: [Series {series, tag, ledger_sha256, added, removed}]}` and `LibrarySymbols {slug, names, symbols, versions}`, all `#[serde(deny_unknown_fields)]`.
  - **Decoding:** `decode_symbols(files: &BTreeMap<String, Vec<u8>>, source) -> Result<Vec<LibrarySymbols>, EntryError>` reads `index.json` through `decode::decode_index` (version 1) and each listed file.
  - **Refusals:**
    - a missing listed file;
    - a slug that differs from its index line;
    - an empty `symbols`;
    - an unsorted, duplicate or empty `defined`;
    - a `min_share` outside (0, 1];
    - empty `builds` with no `curated`.
  - **`reaches(count, len, min_share) -> bool`:** `count × 10000 ≥ ⌈min_share × 10000⌉ × len`, computed in integers from the four-place value.
  - **Unit tests:** each refusal; `versions` decoded (FR-018); `reaches` at exactly `min_share`, one below, and libva's 6 of 11 at 0.5454.
- [X] T008 Layers carry symbol sets, in `waybill-cli/src/scan_fs/binary/identity/decode.rs` and `mod.rs`.
  - **The layer:** `Layer` gains `symbols: Vec<LibrarySymbols>`. `layer_from_files` takes the `symbols/` files too (names prefixed `symbols/`, absent when there are none). `layer_from_dir` reads an optional `symbols/` subdirectory with its own `index.json`.
  - **The digest:** `local_digest` covers both directories' files under their prefixed names, so a local source's digest changes when its sets change.
  - **Unit tests:** a local directory with and without `symbols/`; the digest changing when only a set changes.
- [X] T009 Embed the sets. In `waybill-cli/build.rs` `emit_identity_snapshot`, also emit `snapshot/symbols/*.json` byte-inverted as `SNAPSHOT_SYMBOL_FILES`, with `rerun-if-changed` on the directory. Add `decode::snapshot_symbol_files()`; `snapshot_layer()` builds the layer from both directories.
  - **Unit test:** the generated bytes contain none of `SSL_CTX_new`, `deflateInit_` or `XML_ParserCreate` as text (FR-003).
- [X] T010 The cache, in `waybill-cli/src/scan_fs/binary/identity/cache.rs`.
  - **Write:** `store` always creates `<commit>/symbols/` (empty when the commit has none).
  - **Read:** `read` returns the symbol files and whether `symbols/` exists. In `identity::for_scan`, `fetch_into_cache` and `update`, an entry without `symbols/` was written before this change:
    - **a scan using `current.json`'s entry:** it is unreadable (`cache::OLDER_ENTRY`), so the scan falls back to the embedded snapshot with one WARN naming `waybill corpus update`, online or offline, because no scan fetches by itself (spec 1962);
    - **`--corpus-rev` at it:** fetched again when online, refused offline, as for an uncached commit;
    - **`waybill corpus update`:** replaces it.
  - **Unit tests:** each case; an entry for a commit that truly has no sets (empty `symbols/`) is not fetched again.
- [X] T011 Fetching, in `waybill-cli/src/scan_fs/binary/identity/fetch.rs`.
  - **Move here:** `build_client`, `get_with_retry` and the tarball reader from `scan_fs/binary/fingerprints/fetch.rs`. The reader keeps `libraries/` and `symbols/` (never `observations/`).
  - **Return:** `libraries(endpoints, sha)` returns both maps.
  - **Unit tests:** with the existing `archive()` helper, a commit with `symbols/`, and one without (spec 1962's `8dad4d6c` shape).
- [X] T012 The catalog, in `waybill-cli/src/scan_fs/binary/identity/mod.rs`. `IdentityCatalog::build` layers the symbol sets, and a later layer's slug replaces an earlier one's, recorded as an override as entries are. Per slug it then holds:
  - **names:** the entry's names together with the sets' names;
  - **sets and origin:** the sets, and the layer that supplied them;
  - **symbols-only slugs:** a slug with sets and no entry is a library of its own.

  **The overlap check:** `build` refuses two slugs whose sets share a symbol, with `IdentityError::SymbolOverlap { from, slug, other, symbol }` (FR-004). It is checked after layering, over curated and derived sets alike.

  **Accessors:** `symbol_libraries()`, `names(slug)`, `symbol_origin(slug)`. The load paths (`for_scan`, `fetch_into_cache`, `update`, `embedded`) carry the sets.

  **Unit tests:**
  - an overlap across slugs is refused, naming both and the symbol;
  - an overlap within one slug's own sets is allowed;
  - a local override replaces the set;
  - names are the union;
  - the embedded catalog holds 24 symbol libraries and 31 sets.
- [X] T013 Read `.symtab` for matching, in `waybill-cli/src/scan_fs/binary/scan.rs`.
  - **The field:** `BinaryScan` gains `fingerprint_symbols`: `symbol_names`, plus on ELF the `.symtab` global and weak definitions (`!is_undefined()`, binding global or weak, never local).
  - **Measure first (R5),** with a probe switch (`WAYBILL_PROBE_1965_SYMTAB=always|gate|off`, removed before the PR). Compare the binary tier's `symbols` time from its INFO timing line, N = 3 per arm, on a root of ELF files with a `.symtab` and no package database: `/usr/local/go` copied out of a pinned `golang` image (`docker create` + `docker cp`), not `postgres:16`, whose binaries are claimed and stripped (research R5). Each arm also reports how many files had a `.symtab` read; it must be above 0. Record min, median and max per arm in `specs/1965-fingerprint-symbol-engine/measurements/symtab-cost.md`.
  - **Decide:** walk always if `always` costs no more than the run-to-run spread over `off`. Otherwise use the gate: one probe symbol per set, searched in `.strtab` with `memchr::memmem`. The SDK arm is T043.
- [X] T014 New `waybill-cli/src/scan_fs/binary/symbol_match.rs`.
  - **`match_symbols(fingerprint_symbols, catalog) -> Vec<SymbolMatch>`:** for every symbol library, count each set's symbols the file defines; the library is identified when any set `reaches`. The reported counts are the reached set with the highest share; a tie goes to the first set in file order. Every reached library is returned (Decision 7), sorted by slug.
  - **The match:** `SymbolMatch { library, matched_count, total_count, target_purl: pkg:generic/<slug>, origin }`.
  - **Unit tests:** two libraries on one file are both returned; the boundaries; the tie rule; an empty input gives nothing.
- [X] T015 One matcher in `waybill-cli/src/scan_fs/binary/mod.rs`.
  - **Replaced:** the three paths (built-in `symbol_fingerprint::scan`, `bundled_fingerprints::match_defined`, the version-2 pass) become one `symbol_match::match_symbols(&scan.fingerprint_symbols, catalog)`.
  - **Removed:** the external corpus load, `v2_records_by_source` and the attribution registry (Decision 9).
  - **Unchanged:**
    - corroboration (an existing entry for the same slug on the file gains C283, `matched/total`);
    - the bundled-match timing counters (`bundled_matched` becomes the symbol-match count);
    - `parent_purl` for owned files.
- [X] T016 The entry, in `waybill-cli/src/scan_fs/binary/entry.rs`. `symbol_match_to_entry` takes `&SymbolMatch`:
  - **Same output as today:** `pkg:generic/<slug>`, evidence kind `symbol-fingerprint`, C283;
  - **New:** C333 when `origin` is a local source, as `version_match_to_entry` does;
  - **Removed:** the C58, C59 and C242 writes and `v2_match_to_entry`.
- [X] T017 Reconciliation, in `waybill-cli/src/scan_fs/library_identity.rs`. `reconcile_fingerprints` takes the catalog and looks up `catalog.names(slug)` instead of `bundled_fingerprints::by_library`, for every symbol-identified library (research R7). Update its callers.

**Checkpoint**:
- `cargo build`;
- `cargo nextest run -p waybill --bins -E 'test(identity) | test(symbol_match) | test(s1965)'` passes;
- `cargo nextest run -p waybill --test bundled_fingerprints --test defined_symbol_fingerprints` gives failures only where research R4 predicts the bundled sets now reach Mach-O/PE (fixed in T022).

## Phase 3: User Story 1 — OpenSSL, LibreSSL and BoringSSL are told apart (P1) 🎯 MVP

**Goal**: each fork's files are identified as that fork, from its own sets; LibreSSL's tools are not called OpenSSL.

**Independent test**: `cargo nextest run -p waybill --test fingerprint_symbol_sets -E 'test(us1)'`.

- [X] T018 [US1] New suite `waybill-cli/tests/fingerprint_symbol_sets.rs`, part US1. Binaries are built at test time from the snapshot's own sets, read from `waybill-cli/src/scan_fs/binary/identity/snapshot/symbols/`, using:
  - `installed_lib::elf_shared_lib_with_dynsym(rodata, defined, &[])`;
  - `installed_lib::elf_with_symtab(ET_EXEC, rodata, defined, &[])`;
  - `installed_lib::macho_dylib_with_symbols(cstring, defined, &[])`.

  File names are synthetic (`libwaybill-fixture-*`). Each case is checked in CycloneDX, SPDX 2.3 and SPDX 3:
  - **`s1965_us1_each_fork_is_its_own`:** an ELF defining OpenSSL's `libcrypto` set gives `pkg:generic/openssl`, and no `libressl` or `boringssl` component; likewise LibreSSL's `libcrypto` and BoringSSL's `libssl`.
  - **`s1965_us1_libressl_tools_are_libressl`:** a program defining LibreSSL's `libcrypto`, `libssl` and `libtls` sets, plus 7 of the retired `openssl` record's 10 symbols, gives `pkg:generic/libressl` and no `pkg:generic/openssl`.
  - **`s1965_us1_static_program`:** an `ET_EXEC` whose `.symtab` alone defines OpenSSL's `libcrypto` set is identified as OpenSSL.
  - **`s1965_us1_too_few_symbols`:** a stripped program, and one defining 10 of OpenSSL's 534, give no fingerprint component.
  - **`s1965_us1_two_libraries`:** one file defining zlib's set and OpenSSL's `libcrypto` set gives both components (Decision 7).
  - **Schema:** the CycloneDX documents validate (`common::cdx_schema`).

## Phase 4: User Story 2 — The other libraries keep being found, and in more places (P1)

**Goal**: the 21 carried-over records, now data, find what they find today, plus Mach-O, PE and static code; `curl` not `libcurl`.

**Independent test**: `cargo nextest run -p waybill --test fingerprint_symbol_sets -E 'test(us2)' --test bundled_fingerprints --test defined_symbol_fingerprints`.

- [X] T019 [US2] `fingerprint_symbol_sets.rs`, part US2:
  - **`s1965_us2_curated_boundaries`:** for each of the 21 carried-over records (`measurements/curated_parity.md`), an ELF defining exactly `required` of its set is identified, and one defining `required − 1` is not. Today's thresholds are kept (SC-002).
  - **`s1965_us2_bundled_in_macho_and_pe`:** a Mach-O and a PE defining expat's set are identified as `pkg:generic/expat` (new in this slice).
  - **`s1965_us2_static_zlib`:** an `ET_EXEC` whose `.symtab` alone defines zlib's set is identified.
  - **`s1965_us2_curl`:** an ELF defining the `libcurl` set gives `pkg:generic/curl`, never `pkg:generic/libcurl`. The same file also carrying curl's banner gives one component, `pkg:generic/curl@<version>`, with C283 (Decision 8).
  - **`s1965_us2_output_unchanged` (FR-016):** a fingerprint-only component keeps today's shape in all three formats: `pkg:generic/<slug>`, evidence kind `symbol-fingerprint`, `binary-analysis` at 0.85 (D1 `binary-analysis`), C283 `matched/total`, and no C58, C59 or C242.
- [X] T020 [US2] `fingerprint_symbol_sets.rs`: `s1965_us2_record_names_from_data`. A tree holding a pkg-config record named `blkid` that lists a library file defining libblkid's set merges as spec 1685 does. The name comes from the corpus's `symbols/libblkid.json`, not from code.
- [X] T021 [US2] Bring the kept suites onto the data: `waybill-cli/tests/bundled_fingerprints.rs` and `waybill-cli/tests/defined_symbol_fingerprints.rs`.
  - **Allowed changes:** every assertion that changes must be one research R4 predicts: the bundled sets now reach Mach-O and PE, and `.symtab`.
  - **Record:** list each changed assertion, old and new, with the reason, in `specs/1965-fingerprint-symbol-engine/measurements/kept-suites.md`.
  - **Remove:** the `WAYBILL_FINGERPRINTS_*` environment handling they no longer need.
- [X] T022 [US2] Run `cargo nextest run -p waybill --test bundled_fingerprints --test defined_symbol_fingerprints --test fingerprint_symbol_sets --no-fail-fast --color never`. Confirm the Summary line names no failure.

## Phase 5: User Story 3 — The corpus is the one source of fingerprint data (P2)

**Goal**: sets are pinned, recorded, updatable, reproducible and extensible like banners; older builds and caches are unaffected.

**Independent test**: `cargo nextest run -p waybill --test identity_corpus -E 'test(s1965)' --test self_scan_guards --test identity_snapshot_check`.

- [X] T023 [US3] Extend `waybill-cli/tests/identity_corpus.rs` (its wiremock corpus server) with `s1965_*` cases:
  - **A local source adds a set:** `--corpus-source` with a `symbols/` subdirectory adds `waybill-fixture-lib`. A file defining its set is identified, C333 names the local source, and C332 lists the source.
  - **A local source overrides a set:** recorded in C332's `overrides`.
  - **A local source overlapping a corpus set:** the scan exits 1 before reading anything, naming both slugs and the symbol.
  - **`--corpus-rev` at a mock commit with no `symbols/`:** no fingerprint identifications, and C332 names that commit.
  - **`waybill corpus update`:** stores `symbols/`.
  - **A cache entry without `symbols/`:** online it is fetched again (one request to the mock); offline it gets one WARN and no fingerprint identifications.
- [X] T024 [US3] Run `waybill-cli/tests/self_scan_guards.rs`; it must pass with the sets embedded (FR-003, SC-007). Add one assertion there: waybill's own scan has no `symbol-fingerprint` component.
- [X] T025 [US3] Docs: `docs/reference/identity-corpus.md` gains a `symbols/` section covering:
  - the layout, the index version, `names`, and `versions` decoded but unused;
  - local sources' `symbols/` subdirectory;
  - the overlap refusal;
  - the cache rule for entries from older builds.

## Phase 6: User Story 4 — Old flags and commands keep working for one release (P2)

**Goal**: each deprecated flag and command warns once and behaves as `contracts/cli-deprecations.md` says.

**Independent test**: `cargo nextest run -p waybill --test fingerprint_deprecations`.

- [X] T026 [US4] `waybill-cli/src/cli/scan_cmd.rs`.
  - **The alias:** `--fingerprints-rev` (`WAYBILL_FINGERPRINTS_REV`) becomes an alias of `--corpus-rev`, refused when both are given with different values, before anything is read.
  - **No-ops:** `--fingerprints-corpus`, `--fingerprints-source` and `--fingerprints-source-no-default`, with their environment variables, each print the contract's one WARN and do nothing else.
  - **Removed:** the milestone 108/110 environment re-exports (around the `WAYBILL_FINGERPRINTS_*` exports near the `--fingerprints-rev` handling) and `parse_fingerprints_rev`'s now-unused paths.
  - **`--help`** says "deprecated" for each.
- [X] T027 [US4] `waybill-cli/src/cli/fingerprints_cmd.rs`.
  - **`fetch [--rev]`:** runs exactly `waybill corpus update [--rev]` after one WARN.
  - **`list`:** prints one WARN naming `waybill corpus status`; exit 0.
  - **`cache-clear [--keep-rev]`:** prints one WARN saying nothing replaces it and naming the identity cache directory; removes nothing; exit 0.
- [X] T028 [US4] New suite `waybill-cli/tests/fingerprint_deprecations.rs`. Each flag, variable and command:
  - prints exactly one WARN, matched by text;
  - produces documents byte-identical to its replacement's, or to no flag where there is none (the deprecated runs mask nothing but the serial);
  - `--fingerprints-rev X --corpus-rev Y` exits 1 with nothing written;
  - `fingerprints fetch` against the mock gives the same output and exit status as `corpus update`.

## Phase 7: Polish, retirement and checks

- [X] T029 Retire milestone 109: delete `waybill-cli/src/scan_fs/binary/source_binding/` and its tests `waybill-cli/tests/binary_source_binding_cmake.rs` and `binary_source_binding_regression.rs`. All 7 tests skip today (research R9).
- [X] T030 Retire the tables and the version-2 module:
  - **Delete:** `waybill-cli/src/scan_fs/binary/symbol_fingerprint.rs` (and T004's temporary test), `bundled_fingerprints.rs`, and `waybill-cli/src/scan_fs/binary/fingerprints/` (the helpers moved in T011).
  - **`BinaryScan.defined_symbols`:** remove it if nothing else reads it. Check with `grep -rn defined_symbols waybill-cli/src | wc -l` and read every hit; do not sample.
  - **The `Confidence` newtype** goes (research R9).
- [X] T031 Retire the old pin: remove `tests/fingerprints.rev`, its reading in `waybill-cli/build.rs`, and `waybill-cli/tests/hermetic_build_pin.rs`.
- [X] T032 Retire the suites for removed code (research R9): `fingerprints_v1_regression.rs`, `fingerprints_v2_e2e.rs`, `fingerprints_env_flags.rs`, `fingerprints_fetch_cmd.rs`, `fingerprints_list_cmd.rs`, `fingerprints_cache_clear_cmd.rs`, `scan_fingerprint_corpus_external.rs`, `scan_fingerprint_corpus_annotation_provenance.rs`, `airgapped_fingerprint_roundtrip.rs`. Before deleting each, list the behaviour it checks that T028 or T023 does not, in `specs/1965-fingerprint-symbol-engine/measurements/retired-suites.md`, and add any still-current behaviour to those suites.
- [X] T033 [P] `xtask/src/bench/`: remove the `fingerprints-corpus` mode (`schema.rs`, `matrix.rs`, `docs.rs`, `mod.rs`, `run.rs`), its rows in `docs/perf/baseline.json`, and its mention in `docs/perf/numbers.md`. Run `cargo nextest run -p xtask`.
- [X] T034 [P] Catalog and docs. In `docs/reference/sbom-format-mapping.md`:
  - C58 and C59 gain "not written since spec 1965 (the external corpus is retired)";
  - C242 gains "not written since spec 1965: own sets are disjoint; slice 3's candidate row replaces it";
  - C333 mentions fingerprint identifications from a local source.

  Update `docs/reference/binary-identity.md`, `docs/reference/identifiers.md` and `docs/ecosystems.md` where they describe the old records, flags or commands. Run `cargo nextest run -p waybill --lib -E 'test(parity) | test(catalog) | test(s1955)'`.
- [X] T035 Walker and dead-code audits: `bash scripts/check-walker-audit.sh`, and `cargo clippy --workspace --all-targets`, zero warnings. Then grep the tree for leftovers:
  - `fingerprints::`, `symbol_fingerprint::`, `bundled_fingerprints::`, `source_binding::`;
  - `WAYBILL_FINGERPRINTS_` outside the deprecation code and its tests;
  - `fingerprints.rev`.

  Read every hit; pipe to `wc -l`, never `head`.
- [X] T036 Remove T013's probe switch (`WAYBILL_PROBE_1965_SYMTAB`) and keep only the decided path. Confirm with `grep -rn WAYBILL_PROBE_1965 waybill-cli | wc -l` → 0.
- [X] T037 Committed documents: run the full golden suites through the gate (T040). Then run `python3 -I -B specs/1965-fingerprint-symbol-engine/measurements/check_diff.py --self-test`, then without it.
  - **Predicted:** no committed document changes.
  - **Any change is a finding:** record it in `measurements/diff.md` with its cause before going on (a committed fixture binary reaching a set through `.symtab`, Mach-O or PE, research R12).
- [X] T038 `CLAUDE.md` Recent Changes entry, written by hand. Tick the tasks in this file.
- [ ] T039 Push the branch (no PR yet). Then:
  - **Census:** dispatch the fixture repository's `census-1963` workflow at `main`'s `2f1e01b7` and at the branch head, all jobs.
  - **Compare:** each root's fingerprint identifications, file by file, with `predicted_census.json`. Write `specs/1965-fingerprint-symbol-engine/measurements/census.md`.
  - **SC-001:** 0 LibreSSL files called OpenSSL, and every fork's library files identified as their own fork.
  - **SC-003:** the predicted Mach-O, PE and static identifications present, and every other difference explained.
- [X] T040 The gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read `GATE_EXIT` and the Summary line from `target/gate/prepr.log`.
- [ ] T041 Corpus goldens.
  - **Refresh:** dispatch `public-corpus.yml` with `regen_goldens=true` at the head, and confirm the "scanned commit:" line. Download the artifact into a new directory.
  - **Expect:** that only targets whose binaries reach a set changed. Predict which before reading the artifact, from T039's census findings and each target's binaries.
  - **Check:** copy only changed goldens, check them with `check_diff.py`, commit and push.
- [ ] T042 The PR. Dispatch `public-corpus.yml` read-only at the head; that is the final run, with no commit after it unless a fix is needed. Open the PR with **`Refs #1999`**, not `Closes`: this is slice 2 of 3. Its description gives:
  - the census comparison;
  - the `.symtab` cost;
  - curated parity;
  - the retired code and suites;
  - the deprecations;
  - the attribution line.
- [X] T043 The SDK arm of R5: once the branch is pushed, run the fixture repository's `measure-full` workflow at the branch head (N ≥ 3) for the binary tier's `symbols` time. Add it to `measurements/symtab-cost.md` and the PR description. If it exceeds T013's decision, gate `.symtab` and re-run the census check.
- [ ] T044 Mutations, after the PR opens, on the decision points only. Each runs on the build-time subset (`--bins --test fingerprint_symbol_sets --test identity_corpus --test fingerprint_deprecations`), reverted with `cp`, checked with `cmp`:
  1. the share comparison off by one (`>` for `≥`);
  2. a set's local symbols counted from `.symtab`;
  3. undefined symbols counted;
  4. the overlap check removed;
  5. only the first reached library emitted;
  6. an older cache entry taken as "no sets";
  7. the `--fingerprints-rev` alias dropped;
  8. a deprecation warning printed twice;
  9. names taken from the `libraries/` entry only.

  Record the results in the PR description.

## Dependencies

- **Setup** (T001–T006), after the corpus change merges; T004, T005 and T006 in parallel after T003.
- **Foundational:** T007 → T008 → T009 → T010/T011 → T012; then T013 → T014 → T015 → T016 → T017.
- **Stories:** US1 (T018) and US2 (T019–T022) after Foundational. US3 (T023–T025) after T010–T012. US4 (T026–T028) after Foundational.
- **Polish:**
  - T029–T036 after the stories (T030 after T015–T017 no longer reference the tables);
  - T037, then T038 and T039;
  - T040 before T041;
  - T042 after T041;
  - T043 any time after T039;
  - T044 after T042.

## Parallel opportunities

- T004, T005 and T006 (different files).
- US1 and US2 tests (one suite file, written in sequence; the code under them is shared).
- US3's tests while US4 is written.
- T033 and T034 (xtask and docs).

## Implementation strategy

**MVP:** Foundational plus US1, the wrong OpenSSL identity fixed by own sets. US2 keeps every existing identification and adds the predicted gains. US3 and US4 complete the move to data and the migration. Retirement comes last, once nothing references the old code.

Per the 2026-12-14 practice:
- a build-time subset of tests per step;
- the gate as the only full suite;
- the PR opened with the corpus dispatch;
- mutations after the PR opens.
