# Research: the curated libraries as data (spec 1962)

Measured at `dbbaf0d1` (the spec branch, no code change). Each decision names what it rests on.

## R1. What a data entry would have covered (#1667 question 1, measured)

`measurements/spec-classification.md`: of the last 22 identity specs, **1 was data only, 17 needed engine changes, 4 were new parsers.** None was a pure banner, name or anchor addition. The pure additions are older: expat and ncurses (#1526), PHP (#1258), Node (#1244). Each was a prefix, a slug and a version form.

**Decision:** the slice is still worth doing, for the follow-up work it absorbs: another library with a known version form, another name, another anchor text. A new kind of evidence, or a new version form, stays an engine change. The grammar set grows by code; libraries using it grow by data.

## R2. The version grammars (measured from `version_strings.rs`)

| Grammar | Libraries | Parser today |
|---|---|---|
| `dotted-triple` | curl, GnuTLS, LibreSSL, PHP, Node, expat | `parse_semver_triple` |
| `zlib` | zlib | `parse_zlib_version` |
| `ncurses` (patch date kept) | ncurses | `parse_ncurses_full` |
| `openssl` | OpenSSL | `parse_openssl_version` |
| `git-sha` | BoringSSL | `parse_git_sha` |
| `sqlite` | SQLite | `parse_sqlite_version` |
| `pcre` | PCRE, PCRE2 | `parse_pcre_version` |
| `llvm` (suffix kept) | LLVM | `parse_llvm_version` |
| `openjdk` (two schemes) | OpenJDK | `parse_openjdk_version` |

The three anchored libraries version a bare whole string. Their candidate forms are three more grammars:
- `bzip2-date`: `X.Y.Z, DD-Mon-YYYY`, `parse_bzip2_candidate`;
- `whole-triple`: GMP;
- `triple-prerelease`: liblzma, a triple optionally followed by `alpha` or `beta`.

**Decision:** twelve grammars, each a closed enum value naming an existing parser; behaviour unchanged. A grammar is engine; an entry names one.

## R3. Library quirks that live in code today (measured)

Each becomes an entry field, not code:
- **zlib's leading space:** its literal is `" deflate X.Y.Z …"`, so the boundary applies to the byte before one leading space (`main_rule_accepts`, `new_rule_accepts`). → `banner.leading_space: true`.
- **expat's terminator:** the triple must be followed by NUL. → `banner.terminator: "nul"`.
- **The boundary class** (spec 1643): `nul-only`, `anchored`, or `whole-string`. → `banner.boundary`, or implied by an anchor.
- **The anchor:** text (bzip2 `bzip2/libbzip2`, GMP `GNU MP:`) or defined symbols (liblzma `lzma_version_string`, `lzma_version_number`). → `anchor.text` or `anchor.symbols`, plus `anchor.candidate` (a grammar from R2).
- **bzip2's census:** a debug-only census of its date form when its anchor is missing (`bzip2_form_without_anchor`). → `anchor.census_without_anchor: true`, read by the census only.

No other code names a library: outside `version_strings.rs`, callers use the slug or iterate over all libraries (`generate/cpe.rs` tests, `scan_fs/library_identity.rs`, `binary/bundled_fingerprints.rs` tests).

## R4. Prefix order (measured)

None of the 15 banner prefixes is a prefix of another (checked over every pair). `PCRE ` cannot match `PCRE2 `, so "PCRE2 before PCRE" never decided anything.

**Decision:** refuse any entry whose prefix equals another's or is a prefix of another's, across every layered source. No ordering rule is needed or allowed.

## R5. Where entries live in the corpus repository (measured)

At `fff39c6` the repository holds `corpus/index.json` plus seven `corpus/<library>.json` v1 symbol records, with a JSON Schema (`schema/fingerprint-record.v1.json`, `additionalProperties: false`, `symbols` and `min_symbols` required) and a CI workflow (`validate-corpus.yml`: ajv schema validation plus `scripts/validate-invariants.sh`). waybill's reader (`fingerprints/loader.rs`) reads `corpus/index.json` and each listed file with `deny_unknown_fields`.

So a banner field in a v1 record breaks both the schema and every waybill release that reads the corpus. Banner-only libraries (Node, PHP, OpenJDK, LLVM) cannot be v1 records at all.

**Decision:** library entries go in a new directory, `libraries/`, with:
- its own index, `libraries/index.json`;
- its own schema, `schema/library-entry.v1.json`;
- CI validation added beside the existing jobs.

`corpus/` is untouched, so every existing reader, including older releases pointed at a newer commit, sees no change. #1832 later moves symbol records into the library entries.

## R6. Fetching and resolving commits (measured)

- `GET https://api.github.com/repos/kusari-sandbox/waybill-fingerprints/commits/main`, unauthenticated, returns the newest commit's SHA and committer date in one call (rate limit 60 per hour per address). It answers `latest` and dates any commit.
- `https://github.com/<repo>/archive/<sha>.tar.gz` returns the tree. Milestone 108's `fetch.rs` already downloads it, with retries and a timeout, and extracts `corpus/` atomically into a cache. The tarball's pax header carries the commit SHA.
- `git ls-remote` answers `HEAD` too, but it adds a dependency on `git` for a command that otherwise needs none.

**Decision:**
- **`update`** asks the commits API for the newest commit and its date.
- **`update --rev <commit>` and `--corpus-rev <commit>`** ask the same API for that commit's date.
- **Fetching:** both reuse milestone 108's archive fetch, extended to extract `libraries/`.
- **No credentials** (clarify 2).
- **Tests** use a mock server, as milestone 108's do.

## R7. The cache and "the data in use" (decided)

- **Layout:** `~/.cache/waybill/identity/<commit>/libraries/…`, plus `~/.cache/waybill/identity/current.json` (`{commit, date, fetched_at}`), written atomically by `update`.
- **Why a new root:** `~/.cache/waybill/corpus/` is taken by the public-corpus harness (milestone 195), and the fingerprint cache keys on a hash of its source URL.
- **Override:** `WAYBILL_IDENTITY_CACHE_DIR` relocates the root, as `WAYBILL_FINGERPRINTS_CACHE_DIR` does for fingerprints.
- **The data in use:** `--corpus-rev` if given; else `current.json` if it exists and its directory is intact; else the embedded snapshot. A missing or corrupt cache falls back to the snapshot, and the scan says so in its record and one WARN line.

## R8. The embedded snapshot and its check (decided)

- **Where:** committed at `waybill-cli/src/scan_fs/binary/identity/snapshot/`: the `libraries/` tree, plus `snapshot.json` (`{commit, date}`). It is embedded with `include_str!`; no build-time network.
- **Refresh:** `scripts/refresh-identity-snapshot.sh <commit>` replaces the tree from the archive at that commit and writes `snapshot.json`.
- **Drift check:** `scripts/check-identity-snapshot.sh` downloads the archive at the commit `snapshot.json` names, and fails on any difference. It runs as a step in CI's lint job, which has network; locally it is optional.

## R9. Native places for the corpus record (Principle V audit)

- **CycloneDX 1.6/1.7:** `metadata.tools` is "the tool(s) used in the creation, enrichment, and validation of the BOM", and `tools.components[]` accepts any component type, `data` included. A `data` component with `data[].type: dataset` fits: name `waybill-fingerprints`, `version` the full commit, an external reference of type `vcs` to the repository. **Native.**
- **SPDX 2.3:** `creationInfo.creators` names who or what created the document (`Tool: waybill-<version>`). A dataset the tool read did not create the document; no other field records data used. **No native place.**
- **SPDX 3.0.1:** `CreationInfo.createdUsing` lists `Tool` elements, and `Tool` has no version property. A Dataset-profile `dataset_DatasetPackage` would need a relationship to the document that no relationship type states ("built from data" is not one). **No native place.**

**Decision:**
- **CycloneDX** carries the commit natively in the `data` component.
- **All three formats** carry a document row, C332 `waybill:identity-corpus`, holding the full record: the commit, its date, its origin, the sources layered, overrides and skipped entries. In CycloneDX it sits beside the native component, compared across formats like any row.

## R10. Recording local-source identifications (decided; Principle V audit after analysis C1)

**Audit:**
- **CycloneDX 1.6 (native):** `componentIdentityEvidence.tools` is an array of bom-refs, "the object in the BOM identified by its bom-ref", used for the tools that determined an identity. Banner identifications already write `evidence.identity[{field: "purl", confidence, methods: [binary-analysis]}]`.
- **SPDX 2.3 and 3.0.1:** no per-package field names what determined an identity.

**Decision:**
- **CycloneDX:** each local source becomes a `data` tool component in `metadata.tools.components[]`, with `bom-ref` `identity-source-<12-hex digest>` and version `local:<12-hex digest>`. An identification by that source's entry adds the bom-ref to its `evidence.identity[].tools`. No C333 property in CycloneDX.
- **SPDX 2.3 and 3:** C333 `waybill:identity-source` (`local:<12-hex digest>`) on the package bridges the gap.
- **Paths:** host paths never reach a document; the digest makes the source reproducible.
- **The corpus in use:** its identifications need no per-component record, because the document's commit covers them.
- **Placeholder switch:** under it, the tool components, the `tools` references and C333 are all left out (R11).

## R11. Goldens (clarify, 2026-12-15, user)

Under the debug-only placeholder switch the goldens already use (`WAYBILL_PLACEHOLDER_VERSION`, spec 1691's gate), the corpus record is left out: C332, the CycloneDX `data` tool components, the `evidence.identity[].tools` references, and C333. A release build always writes them, since the switch has no effect there. Dedicated tests in the new suite pin each in the formats that carry it, with and without the switch.

**Corrected at T011.** "None of the 1,144 baselines changes" assumed every golden suite sets the switch. They do not: 22 local suites and the public-corpus harness (milestone 195) mask waybill's version in the comparison instead (#918's `walk_mask`), and the corpus lane runs a **release** build, where the switch does nothing. The first run showed it: `version_string_boundary::b1_nul_preceded_banners_are_byte_identical_to_main` gained C332. So the shared mask also **drops** the records (C332 in all three formats, and CycloneDX's `type: data` tool components): dropped, not masked, because the commit changes with every snapshot refresh, which must change no golden. Self-test `identity_corpus_records_are_dropped`; the 22 suites plus the mask self-tests passed unchanged afterwards (665 tests).

## R12. The staleness note (decided)

The threshold defaults to 90 days, measured against the date of the data in use. `WAYBILL_CORPUS_STALE_DAYS=<n>` changes it, and `0` turns the note off. The note is one INFO line and needs no network. At 90 days, an embedded snapshot in a release a few months old prompts once per scan; a weekly scan on an old release would see it every time, which is the point.

## R13. The format boundary (clarify 5)

**Decision:**
- Entries decode into a typed model (data-model.md) at one function per encoding: `decode_json(bytes) -> Result<Vec<LibraryEntry>, EntryError>`.
- The engine, sources, layering and recording see only `LibraryEntry`.
- A compiled encoding would be one more decoder, chosen by the file's magic or extension.

## R14. Replacing the enum (decided)

- `CuratedLibrary` becomes a loaded catalog: `IdentityCatalog { entries: Vec<LibraryEntry> }`, indexed by slug and by prefix first byte.
- The binary tier receives it through its context; library-identity reconciliation receives it as a pass resource.
- Every exhaustive match becomes a field of the entry.
- The tests that guard the enum become generated tests over the catalog: every slug unique, every boundary/anchor combination valid, every sample matching only its own entry.

## R15. Performance (measured baseline, `measurements/baseline.md`)

| Measure | Runs | Median |
|---|---|---|
| Wall time | 24.0, 21.6, 28.3 s | 24.0 s (about ±13%) |
| `worker_strings_ms` | 1785, 1700, 2385 | 1785 |

Over `/opt/homebrew/Cellar` (2,982 components).

**Decision:**
- **Dispatch** by a table keyed on each prefix's first byte, so each region position tries only the entries that can match there. Today it tries all 15 in sequence.
- **SC-006** is judged on `worker_strings_ms`, alternating base and branch binaries, median of at least 3 each; the component count must stay 2,982.
- **At implementation,** the SDK fixture's `measure` workflow compares base and branch.
