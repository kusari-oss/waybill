---
description: "Tasks for spec 1963: fingerprint records, an investigation"
---

# Tasks: Fingerprint records: what a record should be able to say (#1832)

**Input**: `specs/1963-fingerprint-record-model/` (spec, plan, research, data-model, contracts, quickstart)
**Tests**: none. This is an investigation; reproducibility of each probe is the check (SC-005).
**Organization**: by user story. Every number in `design.md` cites a file under `measurements/` (FR-003); a prediction says so.

## Phase 1: Setup

- [X] T001 Re-derive research R1–R3 at the branch head:
  - the 7, 15 and 7 records, with their slugs;
  - which version-2 fields `fingerprints/matcher.rs` reads, and the 72 `#[allow(dead_code)]` markers in `fingerprints/*.rs`;
  - that waybill still reads no ELF symbol versions.

  Correct `specs/1963-fingerprint-record-model/research.md` wherever a fact has moved.

## Phase 2: Foundational (blocks every story)

- [X] T002 Write `specs/1963-fingerprint-record-model/measurements/records.py` and its output `measurements/records.json`: the 29 current records as data, `{source, slug, purl, symbols, min_match, record_names?}`. Read them from:
  - `symbol_fingerprint.rs::FINGERPRINTS` and `bundled_fingerprints.rs::BUNDLED_LIBRARIES` at this commit, parsed from source;
  - the corpus repository's `corpus/*.json` at the commit `tests/fingerprints.rev` pins.

  Every probe and the census read this one file.
- [X] T003 Verify, before the census depends on them, that each predicted input exists (research R6), and record the versions and digests in `measurements/inputs.md`:
  - Alpine's `libressl` package (version, and the image digest);
  - Ubuntu 24.04's `android-libboringssl` (version, and the paths it installs);
  - a pinned image that ships OpenSSL 1.1 (choose one; record its digest);
  - Homebrew's `libressl` formula (version).

  Replace any that is missing with the nearest equivalent, and say so.
- [X] T004 In `kusari-sandbox/waybill-fixture-therock-sdk`, write `census/fingerprint_records.py`. It uses Python's standard library and imports `census/defined_symbols.py`'s readers (spec 1688) instead of re-implementing them (research R11). It reads `census/records-1963.json`, a copy of T002's output, and records the copy's SHA-256 (analysis U2). It writes one `census-1963/v1` document per job (contract `contracts/measurement.md`). For each binary, it records:
  - **`records`:** how many of each record's symbols the binary *defines*, out of how many (spec 1688: defined only);
  - **`defined`:** the binary's full defined-symbol list, only for binaries that reach any record's `required` count (analysis C2), so symbol presence and absence can be evaluated as discriminators;
  - **`sections`:** the binary's section names (analysis C2: section contents);
  - **`discriminators`:**
    - soname (`readelf -d`);
    - ELF symbol versions (`.gnu.version_d`, `readelf -V`);
    - build ID (`readelf -n`), reported as present only (research R8);
    - the version-string prefixes of the 18 curated libraries and the fork banners (`OpenSSL `, `LibreSSL `, `BoringSSL`), found in the file's bytes;
  - **`known_identity` and `known_from`:** from the owning package (`dpkg -S`, `apk info -W`), the Homebrew keg path, a vendored tree's embedded source path, or a banner, never from the symbols under test.
  - **Ground truth for vendored builds (analysis C1):** for SDK binaries, the vendored source trees named in their embedded source paths (`third_party/<x>`, `_deps/<x>-src`), recorded per binary.
- [X] T005 In the same repository, write `.github/workflows/census-1963.yml`, modelled on `census-defined.yml`, with three jobs:
  - **linux:**
    - the SDK tarball (pinned URL, version ID, SHA-256);
    - `postgres:16` by digest;
    - the runner's `/usr`;
    - an Alpine container with `libressl` installed;
    - `android-libboringssl`;
    - the OpenSSL 1.1 image from T003;
    - a stripped copy (`strip --strip-all`) of one known library, beside the original (positive control, research R11);
    - zlib and OpenSSL builds of several known versions (older Alpine and Debian images, digests recorded), so FR-007 has real binaries across releases (analysis A2);
  - **macos:** the Homebrew Cellar, plus `brew install libressl`;
  - **windows:** `System32`'s DLLs and `C:\Program Files\Git\mingw64\bin`.

  Each job also scans its roots with waybill built at this spec's base commit (`5dee7bbc`) and uploads the documents, for the known-answer check (research R11). It uploads each job's document and the script's SHA-256. Push to the fixture repository's `main`, as specs 1685–1706 did.

## Phase 3: User Story 1 — Decide the record model on evidence (P1) 🎯 MVP

**Goal**: the model, decided case by case on measurements.
**Independent test**: every case row in `design.md` names a file under `measurements/` (SC-001), and re-running it reproduces it.

- [X] T006 [P] [US1] Write `measurements/homebrew_overlap.py`. For Homebrew's `openssl@3` 3.6.5, `gnutls`, `sqlite` and `pcre2` (versions and keg paths in its header), it reports how many of each record's symbols each Mach-O library defines: Apple `nm -gU`, leading underscore stripped. Output: `measurements/homebrew_overlap.md`.
- [X] T007 [P] [US1] Write `measurements/ledgers.py`. It reads:
  - OpenSSL's `util/libcrypto.num` and `util/libssl.num` at the tags `OpenSSL_1_1_1w`, `openssl-3.0.0`, `openssl-3.5.0` and `master`;
  - zlib's `zlib.map` at its latest release tag.

  It derives two things:
  - for each library, the symbols each release introduced, plus, between majors, the symbols added or removed (set differences);
  - a function from a defined-symbol set to the version range consistent with it.

  Each source is recorded with its commit. Output: `measurements/ledgers.md`, with the per-release counts (research R4).
- [X] T008 [US1] Dispatch `census-1963`. Confirm every job ran on the inputs T003 recorded, and that the run used the fixture commit and script SHA-256 you expect. Write `measurements/census.md` with the run ID, that commit, the script's SHA-256, and these tables:
  - **known-answer check (first; research R11):** the probe's predicted matches against the `symbol-fingerprint` components waybill emitted, per root, with every difference explained. No other table is trusted until this one is clean or explained;
  - **fork overlap:** OpenSSL 3.x, OpenSSL 1.1, LibreSSL and BoringSSL, against each record;
  - **vendored builds (analysis C1):** SDK binaries whose embedded source paths name a vendored tree of a library with a record, against what the records match in them;
  - **discriminators:** present and decisive, per root (research R8);
  - **renamed private copies:** TheRock's `librocm_sysdeps_*` against their upstream records;
  - **static and stripped:** BoringSSL inside `rdcd` and `librdc_client.so.1.3`, the stripped control against its original, and any other stripped binaries found;
  - **per format:** ELF against Mach-O against PE symbol forms (underscore, ordinals, decorated names).
- [X] T009 [US1] Apply T007's version function to every census and Homebrew binary whose version is known. Write `measurements/versions.md`. Per row, it records:
  - the derived range, and whether it contains the true version;
  - whether it names one release series.

  Classify each measured library as decisive or not (clarification 4).
- [X] T010 [US1] Test hypothesis H1 (data-model; research R7; FR-004) against T008's fork-overlap table:
  - the candidate set each binary would get when every library entry's `symbols` is matched;
  - whether the discriminators narrow it to the right one;
  - whether any shared symbol set forces repeating it across entry files.

  Write `measurements/h1.md`, stating which parts of H1 hold, which do not, and the smallest change for any part that fails.
- [X] T011 [US1] Write `specs/1963-fingerprint-record-model/design.md` sections 2–5 (contract `design-note.md`), each row citing T006–T010:
  - Model;
  - Cases (six rows);
  - Discriminators;
  - Versions.
- [X] T012 [US1] Write `design.md` section 7, the version-2 dispositions:
  - nine rows, each with where the field goes in the library entry, or why it is dropped (clarification 3);
  - the version-2 code retired;
  - the matcher logic ported.

  Read `fingerprints/{record,matcher,loader,multi_source,v2_bridge}.rs` for what each does.

## Phase 4: User Story 2 — How an uncertain identification appears (P1)

**Goal**: a narrowed and an ambiguous identification, shaped for four formats, native first.
**Independent test**: the note's CycloneDX fragments validate against the vendored 1.6 and 1.7 schemas, and every `waybill:` row has its Principle V audit.

- [X] T013 [US2] Audit the formats for a field that states a possible but unconcluded identity (Principle V; analysis I1). Record what each candidate field asserts in `measurements/output_audit.md`.
  - **CycloneDX 1.6 and 1.7:** the specification's own text for `evidence.identity`, `field`, `confidence`, `concludedValue` and `methods`. Do several `field: purl` entries with confidence below 1 read as candidates, or as several conclusions? Clarification 1 says nothing is concluded, so a field that means "concluded" may not carry a candidate.
  - **SPDX 2.3 and 3.0.1** (research R5 predicts none): external references, identifiers, annotations and relationships, from the specifications and the vendored schemas under `waybill-cli/tests/fixtures/schemas/`.
- [X] T014 [US2] Write `design.md` section 6 (clarification 1, FR-008), for CycloneDX 1.6, CycloneDX 1.7, SPDX 2.3 and SPDX 3.0.1:
  - **narrowed:** the library's identity, the evidence, a confidence;
  - **ambiguous:** one component keeping its file-level identity, with every remaining candidate as a possible identity and its confidence.

  Start each shape from a binary component's current `evidence` in a committed golden, which already carries `evidence.identity[0]` (binary analysis, C333's tools) (analysis I1). Validate every shape, embedded in a minimal document (analysis U4):
  - CycloneDX against `waybill-cli/tests/fixtures/schemas/cyclonedx-1.6.json` and `cyclonedx-1.7.json`;
  - SPDX 2.3 against the vendored SPDX 2.3 schema;
  - SPDX 3.0.1 with `spdx3-validate` 0.0.5 (`.venv/spdx3-validate/bin/spdx3-validate`).

  Record the commands and results in `measurements/output_validation.md`.
- [ ] T015 [P] [US2] Optional (FR-011), **not run** (design.md section 9, item 8): in the private comparison repository, measure how consumers read several `evidence.identity` conclusions on one component. Nothing from it enters this repository except what the shape needs, as a neutral sentence in section 6.

## Phase 5: User Story 3 — How today's records move (P2)

**Goal**: a destination for every current record, flag, slug and piece of version-2 code.
**Independent test**: 29 records, 4 flags, one slug decision and the code list, each with a destination (SC-003).

- [X] T016 [US3] Write `design.md` section 8 (clarification 2, FR-009):
  - **Records:** all 29, each joining its library's entry. Name the entry, and the identity change, if any, in emitted documents.
  - **Flags:** each `--fingerprints-*` flag mapped to its `--corpus-*` alias, or the reason it has none. `--fingerprints-corpus` only opted in to data the snapshot will carry; `--fingerprints-source-no-default` has no equivalent.
  - **The `libcurl`/`curl` slug:** one slug chosen. Count `pkg:generic/libcurl` and `pkg:generic/curl` in the committed baselines and the corpus goldens to state the effect.
  - **Version-2 code:** from T012.

## Phase 6: User Story 4 — Re-run any measurement later (P3)

**Goal**: every number reproducible.
**Independent test**: SC-005.

- [X] T017 [US4] Re-run T002, T006 and T007 and compare their outputs byte for byte. Re-dispatch `census-1963` once and compare its documents with T008's run. Record in `measurements/reproduce.md` which outputs matched and why any did not (for example a runner's `/usr` changing between images).

## Phase 7: Polish

- [X] T018 Write `design.md` section 1, the decisions:
  - **#1832's questions 1–2:** citing sections 2 and 6.
  - **Questions 3–5:** citing spec 1962.
- [X] T019 Write `design.md` section 9, what the note does not settle. File the implementation issue (FR-014):
  - its scope taken from sections 2, 6, 7 and 8;
  - linked from #1832;
  - ending with the attribution line, with the measurement half only if every number quoted was executed.
- [X] T020 Check `design.md` against `contracts/design-note.md` and SC-001–SC-004: 6 case rows, 9 disposition rows, 29 migration rows, 5 decisions. Every number must cite a file under `measurements/`, and every prediction must be labelled. Then confirm SC-006: `git diff --stat main -- waybill-cli waybill-common Cargo.toml Cargo.lock` is empty, so the gate and the corpus run are not needed.
- [X] T021 Add the `CLAUDE.md` Recent Changes entry by hand, and tick the tasks. Then run `cargo nextest run --test release_gates`, the one suite that reads `CLAUDE.md` (analysis G1). The full gate is not run when no source changes (spec Constraints); the PR says so.
- [ ] T022 Push, and open the PR (`Refs #1832`), ending with the attribution line.

## Dependencies

- **T001** first.
- **T002** before T004, T006 and T007. **T003** before T005. **T004** before T005.
- **US1:**
  - T006 and T007 in parallel, after T002;
  - T008 after T005;
  - T009 after T007 and T008;
  - T010 after T008;
  - T011 after T006–T010;
  - T012 independently, after T001.
- **US2:** T013 → T014; T015 is optional and in parallel.
- **US3:** T016 after T012 and T011.
- **US4:** T017 after US1's probes.
- **Polish:** T018 and T019 after US1–US3; then T020 → T021 → T022.

## Parallel opportunities

- T006 and T007 (two local probes).
- While the census runs (T008), T012 (version-2 code reading) and T013 (SPDX audit).
- T015 at any time.

## Implementation strategy

**MVP:** Phase 3 (US1), the model decided on evidence. It is #1832's core, and it settles what US2 and US3 then write down. Everything is documentation and measurement, so there is no gate, corpus run or mutation run unless T020 finds a waybill source change.
