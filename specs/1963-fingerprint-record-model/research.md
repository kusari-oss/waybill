# Research: Fingerprint records: what a record should be able to say (spec 1963)

Each entry says whether it was **measured** (with the command or artifact), **read** (file and line, at `main` `5dee7bbc`), or **predicted**. Predictions are verified at the task that uses them.

## R1. The current record sets (read; re-derived at plan time)

- **Built-in:** `waybill-cli/src/scan_fs/binary/symbol_fingerprint.rs:80` `FINGERPRINTS`, 7 records: openssl, zlib, libcurl, sqlite, pcre, pcre2, gnutls.
- **Bundled libraries:** `binary/bundled_fingerprints.rs`, 15 records (`library: "…"` occurs 15 times): expat, gmp, libblkid, libcap, libdrm, libdw, libelf, liblzma, libmount, libnl, libva, mpfr, ncurses, numactl, zstd.
- **External corpus:** `kusari-sandbox/waybill-fingerprints/corpus/`, 7 v1 records (gnutls, libcurl, openssl, pcre, pcre2, sqlite, zlib) plus an index. Each record has the keys `library`, `min_symbols`, `notes`, `symbols`, `target_purl`, `version_hint` (read from `openssl.json` through the GitHub API).
- **Slug drift:** `libcurl` (built-in and external) against `curl` (the curated libraries, `cpe_table.toml`).

## R2. Milestone 110's version-2 model and what reads it (read)

- **The record:** `fingerprints/record.rs::CorpusRecordV2` declares `id`, `purl`, `purl_aliases`, `cpe_candidates`, `version_range`, `architectures`, `abi`, `indicators` (`IndicatorKind` → `IndicatorSpec`: `symbol-set`, `rodata-literal`, `exact-hash`), `collision.look_alikes` (`purl`, `shared_indicators`), `provenance` (tier, extracted from, its SHA-256, toolchain, date, verified) and `schema_version`.
- **What the matcher reads:** `fingerprints/matcher.rs` reads `purl_aliases`, `cpe_candidates` and `version_range` (around line 304). The binary tier calls it only when `--fingerprints-corpus` is set (`binary/mod.rs:482`, `:1343`). Nothing reads `collision`, `architectures`, `abi` or the provenance tier; 72 `#[allow(dead_code)]` markers sit across `fingerprints/*.rs`.
- **The upgrade:** v1 records become v2 at load (`loader.rs::upgrade_v1_to_v2`).

**Consequence (clarification 3):** the design maps these fields onto the library entry, one disposition each (FR-005). Their code is retired in the implementation spec.

## R3. ELF symbol versions (measured)

waybill reads no ELF symbol-version data: no `.gnu.version_d`, `.gnu.version_r` or versym. `grep -rn "gnu.version\|verdef\|versym" waybill-cli/src` finds only a comment (`version_strings.rs:33`, about glibc's `GLIBC_X.Y`). So symbol versions (`OPENSSL_3.0.0`) are a candidate discriminator that waybill cannot use today. The census measures how often they are present and decisive (FR-006); the implementation spec adds the reader only if they earn a place.

## R4. Symbol ledgers for versions (measured)

- **OpenSSL renumbers at each major release** (`util/libcrypto.num`, column 3):
  - **`master`:** 5,717 symbols at `4_0_0`, 18 at `4_1_0`, 527 at `4_2_0`.
  - **`openssl-3.0.0` tag:** all 5,427 at `3_0_0`.
  - **`openssl-3.5.0` tag:**

    | introduced at | 3.0 | 3.0.3 | 3.0.8 | 3.0.9 | 3.1 | 3.2 | 3.3 | 3.4 | 3.5 |
    |---|---|---|---|---|---|---|---|---|---|
    | symbols | 5,427 | 2 | 1 | 1 | 4 | 103 | 12 | 186 | 190 |

  So within one major series the ledger gives lower bounds ("has a 3.4 symbol, so at least 3.4"). Telling majors apart (1.1 against 3.x) needs the difference between two tags' ledgers. Upper bounds need removals.
- **zlib keeps its history:** `zlib.map` has version nodes from `ZLIB_1.2.0` through `ZLIB_1.3.2` (15 nodes), each listing the symbols it introduced.
- **Decision:** FR-007's two libraries are OpenSSL (ledgers at tags, as set differences across majors) and zlib (`zlib.map`). The census then checks the derived ranges against real binaries whose version is known from a banner or a package.

## R5. Native output fields (measured for CycloneDX; SPDX predicted)

- **CycloneDX 1.6 and 1.7** (`tests/fixtures/schemas/cyclonedx-1.6.json`, `-1.7.json`): `evidence.identity` is an array, or a single `componentIdentityEvidence`. Each entry is `{field, confidence, concludedValue, methods, tools}`, with `field` drawn from `group`, `name`, `version`, `purl`, `cpe`, `omniborId`, `swhid`, `swid`, `hash`. Several `field: purl` entries, each with a `concludedValue` and a `confidence`, therefore express clarification 1's candidates natively.
- **SPDX 2.3 and 3.0.1 (predicted, audited at the task):** neither has a field for an identity that is possible but not concluded. A package's purl external reference or identifier asserts the identity. So the ambiguous shape needs a `waybill:` row there, like C333.

## R6. Where to measure (decided; precedent specs 1685–1706)

- **A census workflow** `census-1963.yml` in `kusari-sandbox/waybill-fixture-therock-sdk`, modelled on `census-defined.yml` (spec 1688). That workflow already has the three jobs this spec needs:
  - **Linux (`ubuntu-24.04`):** the SDK tarball (pinned), `postgres:16` by digest, and the runner's `/usr`;
  - **macOS:** the Homebrew Cellar;
  - **Windows:** `System32`'s DLLs and `C:\Program Files\Git\mingw64\bin`.

  Tools: `readelf`, Apple `nm`, `llvm-readobj`. The census script lives in the fixture repository; the spec's `measurements/` records run IDs, the script's SHA-256 and the derived tables.
- **Added inputs:**
  - **LibreSSL:** Homebrew `libressl` on the macOS runner (not installed locally, measured), and Alpine's `libressl` package in a container on the Linux job (predicted available, verified at the task);
  - **BoringSSL:** the SDK's `bin/rdcd` and `lib/librdc_client.so.1.3`, statically inside (spec 1687), and Debian/Ubuntu's `android-libboringssl` package (predicted available, verified at the task);
  - **OpenSSL 1.1:** a pinned container image that ships it, chosen at the task. Homebrew's `openssl@1.1` is not installed locally (measured).
- **Local probes (macOS host):** Homebrew `openssl@3` 3.6.5, `gnutls` 3.8.13_2, `sqlite` 3.54.1, `pcre2` 10.49 (measured, `brew --prefix`), for Mach-O exports; and the ledgers (R4).
- **TheRock:** only through the fixture workflows (FR-010). The census reuses the pinned SDK URL, version ID and SHA-256 its other jobs use.

## R7. The question FR-004 raises: candidate sets across entry files (prediction to test)

- **Hypothesis H1:** no cross-entry declaration is needed. The engine matches every entry's symbol evidence against a binary. The candidate set is every entry whose evidence the binary satisfies, and each entry's discriminators confirm or exclude it.
- **Test:** the fork-overlap census. For each pair of forks, how many of each existing record's symbols each defines. If OpenSSL, LibreSSL and BoringSSL satisfy each other's symbol sets, H1 yields a candidate set of three, and the discriminators must narrow it.
- **Where H1 would fail:** a shared symbol set no per-library entry can state without repeating it in each file. The note then measures the repetition and proposes the smallest change (FR-004).

## R8. "Present" and "decisive" (decided)

- **Present:** the discriminator can be read from the binary (a soname exists; `.gnu.version_d` holds a definition; a banner is found; a build ID exists).
- **Decisive:** among the candidates the symbol set allows for that binary, the discriminator alone leaves exactly one, and it is the right one. "Right" is known from the binary's package, path or banner, recorded per row.
- **Reported:** per discriminator and per input root, as present/total and decisive/present.
- **Build IDs (analysis U1):** a build ID names no library without a table of known IDs, so "decisive" does not apply. It is reported as present only, and the note treats it as milestone 110's `exact-hash` indicator, decided by that field's FR-005 disposition.

## R11. Checking the probe against waybill (decided; memories "never model the reader", "a zero result can mean broken")

- **The census probe is a second reader of symbols.** It reuses `census/defined_symbols.py`'s readers (spec 1688), which were checked then against waybill scans at two refs.
- **Known-answer check:** each census job also scans its roots with waybill built at this spec's base commit. The probe's predicted matches (a built-in or bundled record reaching `required` on defined symbols) are compared with the `symbol-fingerprint` components waybill emits. Every difference is explained before any table built on the probe is trusted.
- **Positive control for stripped code (analysis U3):** the Linux job strips a copy of a known library (`strip --strip-all`) and records both, so a stripped input is guaranteed.
- **`records.json` reaches the census by copy:** `census/records-1963.json` in the fixture repository, with its SHA-256 recorded on both sides (analysis U2).

## R9. The note's location and the consumer measurement (decided)

- **The note:** `specs/1963-fingerprint-record-model/design.md`. The reference docs change only in the implementation spec.
- **The consumer measurement (FR-011, optional):** how consumers read several `evidence.identity` conclusions on one component. Run only in the private comparison repository; the note records only what the shape needs.

## R10. No waybill code change is planned (decided)

The probes read binaries with `readelf`, `nm` and `llvm-readobj`, and Python's standard library (`-I -B`). waybill's own reading is needed only to state what it reads today (R3, done by reading the code). So the gate and corpus runs are not needed (spec Constraints). If a task finds that waybill must emit something for a probe, it stops and amends this plan with a debug-only path (FR-012).
