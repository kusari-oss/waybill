# Research: pkg-config `Name:` as identity evidence (#2005)

Measured 2026-12-16 at main `0ebb326` (spec 1968 merged).

## R1. Where a pkg-config record gets its name

**Decision**:
- **Parse:** `pkgconfig::parse_in` also reads `Name:`, expanded like the other fields.
- **Carry:** the field travels as `Record.module_name: Option<String>`.
- **Decide:** `resolve::resolve`, which already builds every record's purl, gains the identity catalog and decides the record's identity. That catalog is `JoinedEntryState.identity`, which the calling pass `installed-lib-resolve` (`joined_entry_passes.rs:261`) already holds.

**Measured**:
- **Today's naming:** `classify_name` takes the file stem as `Record.name`. `resolve` lowercases it as `Live.lname` and builds `pkg:generic/<lname>@<version>` (`resolve.rs` about line 321). The entry's `name` is `lname` (about line 1402).
- **What `lname` is also used for:**
  - matching `Requires:` module names to records (`resolve_requires`, line 1124: `m.lname == lname`);
  - matching shipped binaries by name (`names_library(file_name, lname)`);
  - matching link names.

  All of those are *module* names. So the identity cannot replace `lname`; it is a separate value used for the purl and the entry's name.
- **Self-edges:** `resolve_requires` drops an edge whose target purl is the record's own (`Some(p) if p != l.purl.as_str()`). So when LibreSSL's `openssl.pc`, `libssl.pc` and `libcrypto.pc` all resolve to `libressl@4.4.1`, `openssl → libssl` and `openssl → libcrypto` become self-edges and are dropped by existing code.

**Alternatives**: deciding at parse time in the cataloger (the cataloger has `CatalogContext.identity`, but the record is not yet a purl there, and resolve owns naming); renaming after resolve (every name-keyed index would then be built on the old names).

## R2. What `Name:` names

**Decision**: a `Name:` value names the corpus library whose slug or listed name equals the whole value, ignoring case, or failing that its part before the first `-`. A name the corpus lists for two libraries names nothing. The record's file stem resolves the same way, as spec 1967's `cpe_slug` resolves a component name: its own slug, else the one library listing it.

The rule fires when:
- the `Name:` library exists; and
- it differs from the stem's library, or the stem is a shared name.

**Measured** (`measurements/name_lines.py`, over this machine's Homebrew Cellar, `name_lines_homebrew.txt`): 502 `.pc` files.
- **Name differs from stem:** 97 (405 equal).
- **Name names a different corpus library:** 4 files, all OpenSSL's `libcrypto.pc` and `libssl.pc` (stem shared, `Name:` → `openssl`). `sqlite3.pc` (`SQLite`) resolves to `sqlite` both ways.
- **LibreSSL** is not installed here. Its v4.4.1 templates (libressl/portable) give:
  - `openssl.pc`: stem → `openssl`, `Name: LibreSSL` → `libressl`. Fires.
  - `libcrypto.pc`, `libssl.pc`: shared stems, `LibreSSL-…` → `libressl`. Fire.
  - `libtls.pc`: stem → `libressl` (a name only LibreSSL lists), `LibreSSL-libtls` → `libressl`. Same library, so it does not fire, and keeps today's `libtls@4.4.1` with LibreSSL's CPE.
- **The corpus's shared names** are exactly `libcrypto` and `libssl` (`libressl`, `openssl`).

**Narrowed after the census** (clarification 4, T022):
- **What the first version did:** it fired whenever the stem's library was not the `Name:` library, including a stem the corpus does not list.
- **What the census found:** in the ROCm SDK, libnl's `libnl-genl-3.0.pc`, `libnl-idiag-3.0.pc`, `libnl-nf-3.0.pc`, `libnl-route-3.0.pc` and `libnl-xfrm-3.0.pc` (`Name: libnl-genl` and so on, prefix `libnl`) merged into `pkg:generic/libnl@3.12.0`, while `libnl-3.0@3.12.0` stayed separate.
- **Why the measurement missed it:** this machine's Homebrew Cellar has no libnl.
- **The rule now:** it requires the stem to resolve to a different corpus library, or to be a shared name.

**Alternatives**: exact `Name:` strings as new corpus data (clarification Q3 chose the existing catalog); a `Name:` that renames every record whose `Name:` names any corpus library. The latter would rename `libtls` and `sqlite3`, beyond the defect, with no measured gain.

## R3. The merge (clarification Q1)

**Decision**: a record identified by `Name:` gets `pkg:generic/<library slug>@<version>` and the slug as its name. The existing deduplicator then merges it with that library's other components of the same version. That includes the banner identification, which is named by its slug: `binary/entry.rs::version_match_to_entry` writes `name: m.library.slug()`.

**Measured**: the census Cellar's LibreSSL banner component is `pkg:generic/libressl@4.4.1`. The OpenSSL records of one version share a prefix and version.

**Prediction:**

| Install | Records today | Expected result |
|---|---|---|
| LibreSSL 4.4.1 | `openssl@4.4.1`, `libcrypto@4.4.1`, `libssl@4.4.1`, plus the banner component `libressl@4.4.1` | one `pkg:generic/libressl@4.4.1`, CPE `openbsd:libressl` |
| OpenSSL 3.5.10, 4.1.1 (Cellar) and 3.3.0 (Strawberry) | `openssl@X`, `libcrypto@X`, `libssl@X` | one `pkg:generic/openssl@X`, CPE `openssl:openssl` |

`libtls@4.4.1` is unchanged. Spec 1714's link-name attribution follows the record, so `libcrypto`'s and `libssl`'s files are contained in the merged component.

Whether `library_identity::reconcile_fingerprints` then joins LibreSSL's versionless symbol identification (`pkg:generic/libressl`) to the record is decided by spec 1965's rule:
- today the record names are `libcrypto`/`libssl`, which are shared, so the join is `ambiguous`;
- after this spec a record is named `libressl`, the library's own slug, so the join may happen.

That is recorded as a prediction to verify on the census, not assumed.

## R4. Showing why (FR-007, Principle V audit)

**Decision**: new row **C336** `waybill:pkg-config-name`. Its value is the `Name:` evidence of a component identified by it: a JSON array, sorted, of `{"file": "<root-relative .pc path>", "name": "<Name: value>"}`. Where it goes:
- **CycloneDX:** natively, as the `value` of the component's `manifest-analysis` identity method. The property is not written, as C283 and C333 are not.
- **SPDX 2.3 and 3:** an annotation, because neither format has an identity-evidence field.
- **Merges:** the deduplicator unions it across merged records.

**Audit**:
- **CycloneDX** `evidence.identity[].methods[].value` is "the value or contents of the evidence", the native construct. Spec 1966 used it for symbol counts.
- **SPDX 2.3** has no per-package identity-evidence field. `comment` is free text.
- **SPDX 3** `software_Package` has none either.

So the annotation is the documented parity bridge, row C336 with its justification.

**Alternatives**: no record (the `.pc` path is already in `waybill:source-files`, but nothing says *which line* decided the identity, which FR-007 requires); a CycloneDX property (Principle V: the native field takes precedence).

## R5. What changes

**Measured**:
- **Committed documents:** no committed document has a pkg-config record whose `Name:` names a corpus library.
  - The documents under `tests/fixtures` hold no OpenSSL-family pkg-config component; the only `openssl` components there come from CMake find modules and Nix closures.
  - No `.pc` file is committed (`git ls-files '*.pc'`: 0).
  - The two suites that write `libcrypto.pc` or `openssl.pc` (`cpe_identity_corpus::us1_a_shared_name_gets_none`, `fingerprint_identity_output::s1966_us2_a_versioned_record_takes_precedence`) write no `Name:` line, so they keep today's results.

  So no committed document or existing test is predicted to change.
- **Census:** the census at `0ebb326` (run 49898353691, the branch that became main) has the records R3 predicts:
  - **Homebrew Cellar:** LibreSSL 4.4.1, plus OpenSSL 3.5.10 and 4.1.1;
  - **Windows Strawberry Perl:** OpenSSL 3.3.0.
- **The ROCm SDK** has no OpenSSL-family pkg-config record.
- **Corpus goldens:** none predicted to change. No corpus target holds such a record (the `nix-closure-*` OpenSSL components are closure members).
