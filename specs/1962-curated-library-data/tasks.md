# Tasks: the curated libraries as data (#1667, first slice)

**Input:** `specs/1962-curated-library-data/`: the spec (5 clarifications plus the plan's decisions), the plan, research R1–R15, the data model, three contracts, the quickstart and `measurements/`.
**Base:** `main` at `a3e18cb`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-008 are tests.

**Rules for every task:**
- **Subset per step:** `cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test identity_corpus --test library_identity --test cdx_regression --test spdx_regression --test spdx3_regression --test mapping_doc_bidirectional --test sbom_format_mapping_coverage --test document_facts --test cataloger_documents`. Add the suites a task touches; drop a `--test` whose file does not exist yet. Check every summary for "leaky".
- **The gate** is the only full suite; never build while a suite runs.
- **Clippy:** `cargo clippy --workspace --all-targets -- -D warnings`. Never `cargo fmt`.
- **Code:**
  - no new `unwrap` outside `#[cfg(test)]`, no new dependency;
  - synthetic `waybill-fixture-*` names; test roots canonicalized (#1977);
  - Unix-only helpers and imports go inside the Unix-only test that uses them.
- **No test reaches the network:** fetches go to a `wiremock` server; local sources are temp directories.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:** about 15–20 decision points, run after the PR opens, alongside CI (memory: mutate only what changes). Restore with `cp`, check with `cmp`. Results go in the PR description unless a survivor needs a test.
- **The end:** push, corpus dispatch (`-f branch=`) and PR together. The corpus result goes in the description; no commit after the corpus run unless a fix is needed (then re-dispatch).
- **The corpus repository** (`kusari-sandbox/waybill-fingerprints`) is a separate repository. Confirm with the maintainer before opening its PR (T024).

## Phase 1: Setup

- [X] T001 Re-derive research's measured facts at the branch head, and correct `specs/1962-curated-library-data/research.md` wherever one has moved:
  - **Libraries and grammars:** 18 curated libraries and 12 grammars (R2).
  - **No prefix overlap:** no banner prefix equals or begins another (R4).
  - **The corpus repository:** still at `fff39c6`, with v1 `additionalProperties: false` (R5).
  - **Baselines:** 1,144 committed baselines over 52 update switches (R11).
  - **Library-named code:** only zlib's leading space and bzip2's census name a library outside the tables (R3).

## Phase 2: Foundational (blocking every story)

- [X] T002 Write unit tests first in `waybill-cli/src/scan_fs/binary/identity/mod.rs` and `decode.rs`:
  - **Decoding:** every field of data-model.md decodes; an unknown field is refused; an unknown grammar or anchor kind is kept as text.
  - **Exclusivity:** exactly one of `banner` and `anchor`; within an anchor, exactly one of `text` and `symbols`.
  - **Slugs and names:** a slug pattern violation is refused; a name with no `alias_sources` entry is refused.
- [X] T003 Implement the typed model and the one format boundary (`decode_json`, plus the index reader for `index.json`) in `waybill-cli/src/scan_fs/binary/identity/{mod.rs,decode.rs}` (R13). T002 passes.
- [X] T004 Write unit tests first, then implement `IdentityCatalog` in `waybill-cli/src/scan_fs/binary/identity/mod.rs` (data-model "Source"):
  - **Layering:** sources layered in order; a new slug adds, an existing slug overrides, and each override is recorded.
  - **Refusals:** a duplicate slug within one source; a prefix that equals or begins another after layering; a sample that does not yield its own entry at its stated version, or that yields another entry. Each refusal names the source and the entry.
  - **Skipped:** entries with an unknown grammar or anchor kind are skipped and recorded (FR-018).
  - **Indexes:** by slug and by first byte of each prefix.
- [X] T005 Author the 18 entries from today's code in `waybill-cli/src/scan_fs/binary/identity/snapshot/libraries/<slug>.json`, with `libraries/index.json` and `snapshot.json`. Until T025 pins it, `snapshot.json` is `{"commit": "unpinned", "date": null}`, which C332 records as is. `scripts/check-identity-snapshot.sh` (T022) fails on `unpinned`, so the PR cannot go green before the pin:
  - **Prefixes, grammars and boundaries:** copied from `pattern_at`; zlib `leading_space: true`; expat `terminator: "nul"`.
  - **Anchors:** bzip2, GMP, liblzma, with `census_without_anchor` for bzip2.
  - **Names:** from `CuratedLibrary::names()`, each alias with spec 1645's cited source.
  - **Samples and observations:** from the existing banner tests and fixtures, naming the build and version each was observed in.
  - **Embedding:** `include_str!` from `identity/snapshot/`.
  **Done with two changes:** samples are `{text, version}` objects (data-model and `entry-format.md` updated), `evidence.provenance` is required and `observed` lists only recorded builds (php, node, bzip2, liblzma). The snapshot is embedded with `include_bytes!` of each file with every byte inverted, not `include_str!`: stored as text, zlib's sample made waybill identify zlib in itself (`measurements/byte-identity.md`).
- [X] T006 Replace the `CuratedLibrary` enum with the catalog (R14):
  - **The banner engine** (`waybill-cli/src/scan_fs/binary/version_strings.rs`) dispatches on the prefix's first byte (R15), and reads boundary, leading space, terminator, anchor and candidate grammar from the entry.
  - **Parsers:** unchanged, selected by `Grammar`. The census and `bzip2_form_without_anchor` read the entry's flag.
  - **The binary tier** receives the catalog through `waybill-cli/src/scan_fs/catalog/context.rs`; an archive member's scan shares its parent's.
  - **Every other `scan_binary` caller:** `scan.rs` reads the anchor symbols (today `ANCHOR_SYMBOLS`) from the catalog. The Nix closure contents pass calls `scan_binary` through `embedded::embedded_contents` (`scan_fs/package_db/nix/closure/contents.rs:382`), so it gets the scan's catalog too; so do the test probes (`probe_1714.rs`, `probe_1715.rs`). The `closure_binary_contents` suite must pass unchanged.
  - **Library identity:** `waybill-cli/src/scan_fs/library_identity.rs` and the other slug users (`generate/cpe.rs` tests, `binary/bundled_fingerprints.rs` tests) look libraries up by slug in the catalog.
  - **Scan setup:** `waybill-cli/src/cli/scan_cmd.rs` builds the catalog from the embedded snapshot before the scan.

  Subset green, with every baseline unchanged. Commit.

  **Done.** The handle keeps the name `CuratedLibrary` (a `&'static LibraryEntry`, compared by slug); a catalog is `&'static` (`IdentityCatalog::load` leaks it once per scan). The Nix closure contents path and the probes call `scan_binary`, which uses the embedded catalog: they keep only `cargo_auditable`, which no catalog affects. `.symtab` is gated on the anchor symbols' common prefix (`lzma_version_`, one search, as before). The unused `strum` dev-dependency is removed.
## Phase 3: User Story 2: existing scans do not change (P1)

**Goal:** moving facts to data moves no result.

**Independent test:** every committed baseline is unchanged; each library's positive controls give today's identification.

- [X] T007 [US2] Generated tests in `waybill-cli/src/scan_fs/binary/identity/mod.rs` replace the enum's exhaustive tests (SC-005):
  - for every entry, each sample yields its own slug at its stated version and no other entry;
  - slugs unique; no prefix overlap;
  - every anchored entry has an anchor and a candidate grammar;
  - every name beyond the slug has a source.
  **Done** in `identity/mod.rs` (`s1962_every_entry_passes_its_generated_checks`, `s1962_the_snapshot_loads`) and `version_strings.rs` (`s1643_every_entry_follows_its_class`, `s1962_the_snapshot_keeps_its_classes`, slug and name checks over the catalog).
- [X] T008 [US2] Run the baseline suites: CycloneDX, SPDX 2.3 and SPDX 3 regression, `library_identity`, the banner and anchor suites of specs 1643–1647, the fixture-backed binary suites. Confirm every one passes unchanged, and record the list run in `specs/1962-curated-library-data/measurements/byte-identity.md`.

  Commit.

  **Done:** 24 suites, 360 passed (`measurements/byte-identity.md`).
## Phase 4: User Story 1: teach waybill a library with data alone (P1) 🎯 MVP

**Goal:** a new library, or a new name, from a data entry alone.

**Independent test:** `cargo nextest run --test identity_corpus -E 'test(/s1962_us1/)'`.

- [X] T009 [US1] `--corpus-source <DIR>` (repeatable) and `WAYBILL_CORPUS_SOURCES` in `waybill-cli/src/cli/scan_cmd.rs` (contract `cli.md`):
  - each directory is read through the same decoder and layered after the corpus in use;
  - every refusal ends the scan with exit 1 before anything is read, naming the source and the entry;
  - no document is written.
  **Done:** `identity::for_scan` layers each directory after the corpus in use; a refusal names `--corpus-source <dir>` and the entry. A prefix overlap names the entry from the later source.
- [X] T010 [US1] Identification provenance (R10): the binary tier marks a component identified by a local-source entry with the source's `local:<12-hex digest>` (internal until emission). Code in `waybill-cli/src/scan_fs/binary/identity/record.rs` and the binary tier's component builder. Emission is T012's.
  **Done:** the per-entry `origin` (set when a catalog is built) and C333 on the component, written by `binary::entry::version_match_to_entry` only when `record::recording()`.
- [X] T011 [US1] Write `waybill-cli/tests/identity_corpus.rs` (not platform-gated) with tests `s1962_us1_*`:
  - **A new library:** a contrived library `waybill-fixture-lib`, banner `WaybillFixtureLib X.Y.Z`, grammar `dotted-triple`, in a temp-dir source; a binary built from `common::installed_lib::elf_shared_lib` carrying the banner is identified at its version, with C333 (SC-001).
  - **A new name:** a pkg-config record under the new alias beside a binary with that library's banner joins as one library.
  - **Refusals:** a sample that does not match its own banner, and one that matches another entry's, each refused naming source and entry.

  Subset green. Commit.

  **Done:** 3 tests, each with its control (without the source: no identification, or two components).
## Phase 5: User Story 3: a document says which data produced it (P1)

**Goal:** every document names the corpus commit; `--corpus-rev` repeats a scan.

**Independent test:** `cargo nextest run --test identity_corpus -E 'test(/s1962_us3/)'`.

- [X] T012 [US3] The corpus record (contract `output.md`):
  - `CorpusRecord` in `waybill-cli/src/scan_fs/binary/identity/record.rs`;
  - C332 `waybill:identity-corpus` as a `DocumentFact` (ParentOnly), listed in `DECLARED_DOCUMENT_FACTS`;
  - CycloneDX's `data` tool component for the corpus in `waybill-cli/src/generate/cyclonedx/metadata.rs`;
  - C332 in `waybill-cli/src/generate/spdx/{annotations.rs,v3_annotations.rs}`;
  - local-source provenance (R10): a `data` tool component per local source, and its bom-ref in each identified component's `evidence.identity[].tools`, in `waybill-cli/src/generate/cyclonedx/{metadata.rs,evidence.rs}`; C333 on SPDX packages only.

  All of these are left out when `version::stated()` is the placeholder (the debug-only switch), and written otherwise (R11).
  **Done.** C332 is inserted by the scan command, after the scan, so an archive member never carries one. G1's CycloneDX extractor now skips `type: data` tool components (they are data a tool used, not tools that wrote the document). Found: 22 golden suites and the release-built corpus lane mask waybill's version instead of setting the switch, so the shared golden mask also drops the records (research R11, corrected).
- [X] T013 [US3] Catalog rows and keys:
  - C332 (document) and C333 (component) in `docs/reference/sbom-format-mapping.md`, with Principle V's audit from R9;
  - extractors in `waybill-cli/src/parity/extractors/`: the C333 CycloneDX extractor reads `evidence.identity[].tools` and the referenced component's version;
  - C333 in `waybill-common/src/types/annotation_keys.rs`.
  **Done:** rows in the C325–C331 table; `c333_cdx` reads `evidence.identity[].tools` and the referenced tool's version.
- [X] T014 [US3] The cache and fetch (R6, R7):
  - **`identity/cache.rs`:** `WAYBILL_IDENTITY_CACHE_DIR`, `<commit>/libraries/`, `current.json` written atomically, and "the data in use" with its fallback (WARN and `origin: embedded`).
  - **`identity/fetch.rs`:** the commits API for a commit's SHA and date, and milestone 108's archive fetch extended to extract `libraries/`.
  - **Unit tests** against `wiremock`.
  **Done.** `cache.rs` (`<root>/<commit>/{meta.json,libraries/}`, `current.json`, atomic writes) and `fetch.rs` (commits API; milestone 108's retry, now `get_with_retry`, and `libraries_from_tarball`). A fetched commit is decoded and loaded, samples included, before it is stored. `WAYBILL_IDENTITY_CORPUS_URL` points both at one base (a mirror, or the tests' mock).
- [X] T015 [US3] `--corpus-rev <commit>` and `WAYBILL_CORPUS_REV` in `waybill-cli/src/cli/scan_cmd.rs` (FR-010):
  - an uncached commit is fetched for this scan and does not change `current.json`;
  - under `--offline` an uncached commit refuses, exit 1, naming `waybill corpus update --rev <commit>`;
  - an unknown commit refuses, naming it;
  - a corpus format version this waybill cannot read refuses.
- [X] T016 [US3] Tests `s1962_us3_*` in `waybill-cli/tests/identity_corpus.rs`:
  - **The record:** C332 and the CycloneDX `data` component appear in all three formats with the switch unset, and are absent with it set; parity agrees.
  - **Reproduction:** a mock corpus at a second commit; scanning with `--corpus-rev <it>` records it, and repeating that scan gives identical identifications (SC-003).
  - **Refusals:** `--offline` with an uncached commit; an unknown commit.
  - **Local source provenance:** C333 names the local source, and C332's `sources` lists its digest and additions.

  Subset green. Commit.

## Phase 6: User Story 4: taking newer data on purpose (P2)

**Goal:** explicit updates, status, and a staleness note.

**Independent test:** `cargo nextest run --test identity_corpus -E 'test(/s1962_us4/)'`.

- [X] T017 [US4] `waybill corpus update [--rev <commit>]` and `waybill corpus status [--json]` in a new `waybill-cli/src/cli/corpus_cmd.rs`, wired as a top-level noun (contract `cli.md`):
  - the update prints old → new, or "is current";
  - it refuses under `--offline`, on network failure, on an unknown commit, and on an unreadable format version, leaving `current.json` unchanged.
- [X] T018 [US4] The staleness INFO line in `waybill-cli/src/scan_fs/binary/identity/mod.rs`, emitted once per scan: `WAYBILL_CORPUS_STALE_DAYS` (default 90; `0` off), computed from the date of the data in use, no network (R12).
  **Done:** `identity::staleness_note`, logged by the scan command; no note for data with no date.
- [X] T019 [US4] Tests `s1962_us4_*`:
  - `status` on a fresh install says `embedded`;
  - `update` against a mock moves `current.json`, prints both commits, and the next scan records the new commit;
  - scans with every network path refused (a refused proxy, as spec 1723's `go-signals` case does) succeed with the default data (SC-004);
  - the staleness line appears past the threshold, and not at `0`;
  - a corrupt `current.json` falls back with a WARN, and `status` reports the fallback;
  - `update` refuses a higher format version, refuses under `--offline`, and fails cleanly on a network error (the mock returns 500), leaving `current.json` unchanged.

  Subset green. Commit.

  **Done**, except that the network failure is a refused connection rather than a 500: both go through the same retry and error path, and the 500 would add 7 s of back-off.
## Phase 7: User Story 5: private and local sources (P2)

**Goal:** layering, overrides and refusals, visibly.

**Independent test:** `cargo nextest run --test identity_corpus -E 'test(/s1962_us5/)'`.

- [X] T020 [US5] Tests `s1962_us5_*` (the code is T004 and T009):
  - **Order:** two sources layered in order, where the later one wins on a shared slug, and the override appears in C332 naming its source digest.
  - **Overriding a built-in:** a source overriding zlib with a narrower prefix; the identification follows the override and carries C333.
  - **Refusals:** a malformed source refuses before reading, naming the source and the entry; a prefix overlap across sources is refused.
  - **Skipped:** an entry with an unknown grammar is skipped and listed in C332's `skipped`, while the rest of its source is used (FR-018).
  - **Archives:** an archive member's scan uses the same catalog as its parent.
  - **Format version:** a `--corpus-source` whose `index.json` has a higher format version is refused before the scan.

  Subset green. Commit.

## Phase 8: User Story 6: the corpus repository is the place to contribute (P3)

**Goal:** the entries' canonical home, and a snapshot that cannot drift.

**Independent test:** the repository's CI validates the entries; the snapshot check passes on the pinned commit and fails on a one-byte change.

- [X] T021 [US6] Write the schemas `schema/library-entry.v1.json` and `schema/library-index.v1.json` (contract `entry-format.md`) as copies in `waybill-cli/tests/fixtures/schemas/`. Validate the snapshot's 18 entries against them in a test, with a control: an entry with an extra field fails.
  **Done:** `s1962_us6_the_snapshot_is_valid_against_the_schemas`, with five entry controls and one index control. Grammars, candidates and anchor kinds are enums in the schema, so a typo fails the corpus repository's CI; a new grammar is a schema change made with its waybill change.
- [X] T022 [US6] `scripts/refresh-identity-snapshot.sh <commit>` and `scripts/check-identity-snapshot.sh`:
  - **Refresh:** fetches the archive at a commit, replaces `identity/snapshot/libraries/`, writes `snapshot.json` with the commit and its date.
  - **Check:** fails on `"commit": "unpinned"`; otherwise downloads the archive at `snapshot.json`'s commit and fails on any difference.
  - **CI:** add the check as a step in `.github/workflows/ci.yml`'s lint job.
  **Done.** The check also takes `--snapshot` and `--against` (T023's local copy). It runs in the lint job, after the held temp-path check; it fails until T025 pins the snapshot.
- [X] T023 [US6] A unit test for the check's logic, driven against a local copy so it needs no network: identical copy → pass; a one-byte change → fail (SC-007).
  **Done:** `tests/identity_snapshot_check.rs` (Unix: the script is bash): identical copy passes; a changed byte, an added file, `unpinned` and a non-commit each fail.
- [X] T024 [US6] **Confirm with the maintainer first.** Then open the corpus repository PR (`kusari-sandbox/waybill-fingerprints`):
  - `libraries/` with the 18 entries from T005;
  - the two schemas;
  - `.github/workflows/validate-corpus.yml` extended to validate `libraries/`;
  - `scripts/validate-invariants.sh` extended: slugs unique, the index equal to the files present, no prefix overlap;
  - the README's scope widened (version strings and names now live here).

  `corpus/` is untouched.
  **Done:** kusari-sandbox/waybill-fingerprints#3 (opened with the maintainer's go-ahead). The entries are byte for byte the snapshot. Under `ajv --strict=true` the schema needed restructuring (`strictRequired` refuses a `required` its own subschema does not define). Each planted fault is refused by the schema or the invariants.
- [X] T025 [US6] After the corpus PR merges: run `scripts/refresh-identity-snapshot.sh <merge commit>`. The snapshot must be byte-identical to T005's entries; only `snapshot.json` changes. The check passes.

  Subset green. Commit.

  **Done:** pinned to `8dad4d6c0653827d5d654bd63297a7fff28b5458` (2026-12-15T17:38:20Z). Only `snapshot.json` changed, and `check-identity-snapshot.sh` passes. With a real date, from 2027-03-15 every scan would log the staleness note, and suites compare logs. So `.cargo/config.toml` also sets `WAYBILL_CORPUS_STALE_DAYS=0` for cargo-run processes, with a test.

## Phase 9: Polish

- [X] T026 Docs:
  - **`docs/reference/identity-corpus.md`** (new; prose says "identity corpus", distinct from the fingerprint corpus and the public-corpus harness): what the corpus holds; the embedded snapshot; updating and status; `--corpus-rev`; local sources and overrides; what documents record; contributing.
  - **`docs/user-guide/cli-reference.md`:** `waybill corpus`, `--corpus-rev`, `--corpus-source`, and the environment variables.
  - **`CHANGELOG.md`.**
  - **Mapping rows** C332 and C333 (T013).
- [X] T027 SC-006: alternate base and branch release builds (base: a release build at `dbbaf0d1`, the baseline's commit; rebuild it if the session copy is gone) with `specs/1962-curated-library-data/measurements/time.sh`, at least 3 runs each. Compare `worker_strings_ms` and the component count (2,982), and write `measurements/sc006.md`. Dispatch the SDK fixture's `measure` workflow (`waybill_ref` = branch, `base_ref` = main) and add its result.
  **Done** (`measurements/sc006.md`). Homebrew Cellar: the same 2,982 components; `worker_strings_ms` median 1,040 ms against 1,638. SDK fixture `measure` run 49598721517: identical output (324 components, 313 versioned `pkg:generic`). That tree holds no binaries, so it does not exercise the banner scan.
- [X] T028 Add the `CLAUDE.md` Recent Changes entry by hand, and tick the tasks.
- [X] T029 Run the gate. Confirm:
  - no Cargo file changed against `main` (FR-019);
  - every committed baseline passed unchanged (SC-002);
  - no "leaky" in the summary.
  **Done:** `scripts/gate.sh` prepr pass: clippy clean, 11,446 tests run, 11,446 passed (62 skipped), the doctest suites ok, no leaky. Cargo files against `main`: only the removal of the unused `strum` dev-dependency (FR-019 is about new ones). Two earlier gate runs failed on clippy (test-only methods, a complex type) and on three tests (fixed in `996644d3`).
- [ ] T030 Push, dispatch the corpus with `-f branch=1962-curated-library-data`, and open the PR (`Refs #1667`), all in one step.
- [X] T031 After the PR opens, alongside CI, write `specs/1962-curated-library-data/measurements/mutate.py` (spec 1961's runner, this subset, a `DECISION_POINTS` default) and run about 15–20 decision points:
  - each refusal in layering (duplicate slug, prefix overlap, failed sample);
  - override versus add;
  - skipped unknown grammar;
  - zlib's leading space and expat's terminator;
  - the first-byte dispatch;
  - "the data in use" order and its fallback;
  - `--corpus-rev` not changing `current.json`;
  - the `--offline` refusal;
  - the record left out only under the switch;
  - C333 only for local sources;
  - the staleness threshold and `0`.

  Record the result in the PR description; a survivor gets a test in a follow-up commit and a corpus re-dispatch.

  **Done:** 19 decision points on the build-time subset (7,173 tests, ~16 s each), 18 killed. `e2` (expat's terminator ignored) survived: no test had a versioned expat banner followed by anything but NUL. `s1962_a_nul_terminator_is_required` now kills it. The result is in the PR description.

## Dependencies

- **Setup → Foundational:** T001 → T002 → T003 → T004 → T005 → T006.
- **US2** needs T006. T007 → T008.
- **US1** needs US2 (byte-identical engine). T009 → T010 → T011.
- **US3** needs US1 (C333 and local sources). T012 → T013 → T014 → T015 → T016.
- **US4** needs T014 (cache and fetch). T017 → T018 → T019.
- **US5** needs US1 and US3 (C332's sources). T020.
- **US6:** T021 → T022 → T023 can start after T005. T024 needs the maintainer's go-ahead. T025 needs T024 merged.
- **Polish:** T026 after T013; T027 after T025; T028; T029 → T030 → T031.

## Parallel opportunities

- T005's entries (data, with evidence) can be written while T002–T004 build.
- T021–T023 (schemas, scripts) can be written while a suite runs, as can T026's docs.
- T024's corpus repository PR can be reviewed while waybill's US4/US5 work proceeds.

Every code task builds the same crate, so code runs in sequence.

## Implementation strategy

- **MVP:** Phases 1–4. The catalog replaces the enum with byte-identical results, and a local source teaches waybill a library.
- **Then:** US3 (the record and `--corpus-rev`), the other P1.
- **Then:** US4 and US5 (P2).
- **Then:** US6: the corpus repository PR and the snapshot pin. The waybill PR opens only once the pin is a real merge commit.
- **Then:** polish.

One waybill PR at the end, plus the corpus repository PR before it.
