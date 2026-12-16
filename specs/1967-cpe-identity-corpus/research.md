# Research: CPE mappings in the identity corpus

All counts from `measurements/cpe_gap.sh` (output `measurements/cpe_gap.txt`) over census-1963 run 49791768636, the SDK's `measure-full` run 49791775650 head documents, and the 28 committed corpus goldens; corpus names at `9aa3669`.

## R1. Where CPEs are computed, and what each place can reach

**Decision**: the CPE lookup takes the scan's identity catalog as an argument. The three pass states that compute CPEs gain the catalog as a start resource: `ComponentPassState` (`pass:cpe-synthesis`), `PreJoinState` (the closure join's merge and emission), and `CommandState` (`fill-missing-cpes`, `closure-cpe-sources`).

**Measured** (every production caller of `synthesize_cpes` and the table):
- `scan_fs/component_passes.rs:305`: `pass:cpe-synthesis`, every component after conversion.
- `cli/scan_cmd.rs:6376` (`fill_missing_cpes`), `:6547` and `:6563` (closure CPE sources: a declared CPE against the curated one, C-row `curated`), `:6767` and `:6803` (`merge_closure_components`, whether an existing CPE is curated and so replaceable).
- `scan_fs/package_db/nix/closure/emit.rs:755`: a declared CPE overriding the curated one.
- `generate/cpe.rs::ncurses_split_cpes` reads the table for ncurses' pairs.
- `secondary_cpes` (CycloneDX builder, metadata, SPDX packages) reads only `component.cpes`, so it follows.
- The catalog already exists for the scan (`identity::for_scan` at the top of `scan_cmd::execute`, `ScanRequest.identity`, `scan_path_with`'s last parameter), and reaches the binary tier and `JoinedEntryState`. It does not reach these three states.

**Rationale**: the catalog is per scan (`--corpus-rev`, `--corpus-source`), so a global table would give a pinned scan the wrong CPEs. Every comparison of the form "is this CPE the curated one" (`c.cpes == synthesize_cpes(c)`) must use the same catalog, or a declared or operator CPE would be misread as curated.

**Alternatives**: a process-wide "scan catalog" set once per scan. Rejected: unit tests run in parallel threads in one process, and spec 1962 already threads the catalog explicitly.

## R2. The lookup order (amended at implementation)

**Decision**: the slug a `pkg:generic` component's CPE is looked up under is the first of:
1. its own name, when the CPE data has that slug;
2. the one library that lists its name (a library's slug counts as its name).

A name two or more libraries list gives nothing.

**Amended at T014**: the plan had a middle step, the library of the component's joined symbol evidence (`waybill:symbol-evidence`). It is dropped because it can never decide anything:
- `reconcile_fingerprints` joins a symbol match into a record only when the record's name is one of that library's names and no other library lists it (`library_identity.rs`, `catalog.names`, `shares_name`, spec 1965). Under exactly that condition, step 2 already gives the same library.
- On the measured data, all 5 joined records (`sqlite3` ×3, `libpcre2-8`, `libtls`) are reached by step 2.
- A mutation removing the step would survive.

What makes steps 1 and 2 agree is a property of the data: no name is one library's slug and another library's name. `s1967_no_slug_is_another_librarys_name` checks it on the embedded catalog, and T022 re-runs it on the corpus's data.

**Rationale**: step 1 keeps today's behaviour for every component that has a CPE today; step 2 adds only components whose name has no row.

## R3. Exactly which components change

**Measured** (`cpe_gap.txt`): of 2,832 versioned, non-file `pkg:generic` components, 435 carry a CPE. Of the 2,397 without one:

| Reason | Components | This spec |
|---|---|---|
| Named by one library that has a row | 8 | gain a CPE |
| Name listed by two libraries (`libssl`, `libcrypto`) | 8 | unchanged |
| One library lists the name, and it has no row | 43 | unchanged (11 libraries need NVD probes; BoringSSL has no release version) |
| No library lists the name | 2,333 | unchanged |
| Own name has a row, version not release-shaped (`libedit` ×5) | 5 | unchanged |

The 8: `sqlite3` ×3 (`3.51.3` in the SDK and the census's SDK, `3.54.1` in the Cellar), `libpcre2-8`, `-16`, `-32`, `-posix` (`10.49`), `libtls` (`4.4.1`). All 8 are reached by name (R2's step 2). 5 of them are records a symbol match joined, and their symbol evidence names the same library (`cpe_gap.txt`, last section); it also names libnl and numactl for `libnl-3.0` and `numa`, which have no row.

Every one of the 8 versions is its library's release: CMake's `sqlite3-config-version.cmake` and the `.pc` files of SQLite, PCRE2 and LibreSSL.

**Committed documents**: none of the 8 is in a committed document, so no golden changes. Each census and SDK document holding one gains the CPE, its secondary CPEs (#1430: one row each, so none), and a C209 change of the same count from `unaddressable` to `with_candidates`.

## R4. The data format

**Decision**: a new corpus directory `cpe/`:
- `cpe/index.json`: `{"version": 1, "entries": [{"slug": "<slug>", "path": "<slug>.json"}, …]}`, sorted by slug, like `symbols/index.json`;
- `cpe/<slug>.json`: `{"slug": "<slug>", "pairs": [{"vendor", "product", "dictionary_entries", "observed", "dictionary_evidence", "title_evidence"}, …]}`, primary pair first.

Unknown fields are refused. Evidence paths are relative to the corpus root. `data-model.md` and `contracts/cpe-data.md` give the rules.

**Measured**: the releases that read the corpus are the nightlies from `v0.21.1-nightly.20261215` on; no stable release reads it. Each reads `libraries/` and `symbols/` with unknown fields refused, and its fetch takes only those two directories (`fetch::corpus_from_tarball`). A local `--corpus-source` reads its top-level `.json` files and an optional `symbols/`, nothing else (`decode::layer_from_dir`). So a `cpe/` directory is invisible to every release, and a CPE field on a library entry would break each one.

**Rationale**:
- **Keyed by slug, no names:** a name has one home (spec assumption).
- **The pair fields are today's:** the converter is mechanical and the rows can be compared exactly.

**Alternatives**: CPEs as a field of `libraries/` entries (breaks released waybills); one file for all rows (a data PR touching one library would conflict with every other).

## R5. Fetch, cache, local sources, and a commit without CPE data

**Decision**:
- **Fetch:** `CorpusFiles` gains `cpe: Option<…>`, and the fetch takes `cpe/` beside `libraries/` and `symbols/`.
- **Cache:** an entry with no `cpe/` was written by an older waybill. It is refused as `OLDER_ENTRY` (re-fetched online, or the embedded snapshot with a WARN offline), never read as a commit without CPEs.
- **A commit with no `cpe/`** (FR-013): refused by `--corpus-rev` and `waybill corpus update` before anything is stored. The message names the embedded snapshot's commit, which has `cpe/` in every waybill built with this spec (changed at implementation from a `FIRST_CPE_COMMIT` constant).
- **Local sources:** a `--corpus-source` directory's optional `cpe/` is a layer, and its files count in the source's digest under names prefixed `cpe/`, as `symbols/` does.

**Measured**:
- `cache::read` refuses an entry without `symbols/` today; this spec changes that test to `cpe/`, which implies `symbols/`, since no commit has CPE data without symbol sets.
- `fetch_into_cache` decodes and loads a commit before storing it, so a refused commit is never cached.
- The nightlies write cache entries without `cpe/`. A newer waybill re-fetches those, and a nightly reads a newer waybill's entries, ignoring `cpe/`.

**Rationale**: the clarified answer (refuse). Reading a cache entry from an older waybill as "no CPEs" would drop every curated CPE without a word.

## R6. The embedded snapshot during development

**Decision**: `build.rs` emits the snapshot's `cpe/` files byte-inverted (`SNAPSHOT_CPE_FILES`), as it does `libraries/` and `symbols/`. `refresh-identity-snapshot.sh` and `check-identity-snapshot.sh` cover `cpe/`.

Until the corpus's data PR merges, the snapshot's `cpe/` is the converter's output beside a `snapshot.json` still naming `9aa3669`. The lint job's snapshot check is red on `unpinned`, as it was for spec 1962 until its data merged. After the merge, the refresh script pins the merge commit and the check goes green.

**Rationale**: waybill can be built, tested and measured against the real rows before the corpus merges. The pin is the last step, and nothing ships unpinned.

## R7. Which checks move to the corpus, and which stay

**Decision**:
- **Move** to the corpus's `scripts/validate.sh` (they read evidence files, which live there now):
  - sorted, no repeated slug (`mappings_alphabetically_sorted`, `m1375_no_duplicate_slug`);
  - every pair a valid CPE 2.3 name (`mappings_all_emit_valid_cpe23`);
  - evidence files exist, counts match them, shared pairs agree (`m1491_every_evidence_path_exists`, `m1491_every_count_matches_its_evidence`, `m1491_shared_pairs_agree`);
  - every pair probed with a positive count (`every_table_pair_exists_in_the_nvd_dictionary`);
  - a committed title query per product (`m1375_every_product_has_a_committed_title_query`);
  - the vendor is NVD's (`m1375_the_vendor_is_nvds_not_the_component_name`);
  - no vulnerability data (`m1491_the_table_carries_no_vulnerability_data`).
- **Stay in waybill, against the embedded snapshot:**
  - decode refusals;
  - every curated library has a row or is on the omission list (`mappings_cover_all_curated_libraries`, both datasets embedded);
  - `boringssl_has_no_release_version`;
  - the rejected names (`ninja`, `cmake`, `libxcrypt`) get no CPE (`m1375_the_rejected_names_emit_no_cpe`, now a regression check on the data);
  - every lookup and version-rule test (ncurses, OpenJDK, CPython, Nix gap libraries, Hackage, release-shaped).
- **The rejection list and its reasons** move into the corpus's documentation with the data. waybill's test keeps the three names as a regression check.

**Rationale**: a check belongs where the facts it reads live. The corpus's CI is what stops a bad row now.

## R8. The operator's `--cpe-map`

**Decision**: unchanged. `cpe_table.rs` keeps the TOML parser for the operator's file (evidence optional, versionless-PURL keys) and its rules; the built-in table, its `BuiltIn` index and `include_str!` are removed. The `cpe-map` pass still runs after the curated CPEs and wins.

## R9. Sequencing with the corpus

**Decision**:
1. This spec writes the format (`contracts/cpe-data.md`) and a converter, `measurements/toml_to_cpe.py`. The converter writes `cpe/` from `cpe_table.toml` mechanically, rewriting evidence paths to the corpus layout.
2. The rows-equal check runs against the converter's output before anything is removed (SC-001).
3. The format, the converter's output and the list of evidence files go to the corpus session. Its data PR commits them with the evidence, the probe script and the checks.
4. After the merge, waybill pins the commit and removes `cpe_table.toml`. (The refusal names the embedded snapshot's commit, so no `FIRST_CPE_COMMIT` constant is kept: changed at implementation.)

**Measured**: 84 rows, 99 pairs, 9 evidence files in 7 spec directories (`specs/1375-generic-cpe-table/` 4, `specs/1283-nix-allow-ifd/`, `specs/1395-nix-python-cpe/`, `specs/1644-bare-version-anchors/` 2, `specs/nix-curated-cpe-gaps/`).

**Rationale**: the same split as #1999. The corpus owns data and its review, waybill owns the reader, and neither blocks on the other until the pin.

## R10. Released waybills against the new data (SC-005)

**Decision**: after the data PR merges, run the latest nightly's `waybill corpus update --rev <merge>` with an isolated `WAYBILL_IDENTITY_CACHE_DIR`, then a scan with that cache. Expected: success, and documents equal to the nightly's own at `9aa3669` apart from C332.

**Rationale**: a real release against the real commit is the claim itself. A test inside this repository could only model the release's reader.

## R11. Cost

**Decision**: the catalog builds a name-to-slugs index once (about 70 names) and a slug-to-pairs map (84 slugs). Each lookup is at most three hash lookups. Measured on the SDK with `measure-full` (median of 3 against main), expected within the run-to-run spread.

## R12. Provenance

**Decision**: no new row. C332 names the corpus commit and each local source with the slugs it added and overrode; a local source's `cpe/` slugs count there. An operator's CPE is marked by `--cpe-map`'s existing records (`cpe_source::operator_surface`).
