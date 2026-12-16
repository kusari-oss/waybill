# Research: Fingerprint identities and versions in the output (spec 1966)

Every number here was measured at plan time; each section names its source. The identity corpus is read at the pin, `9aa3669`, from git objects only.

## R1. Symbol identifications today, by kind

**Source:** spec 1965's census at `807fe27` (fixture `census-1963`, run 49766343244, 17 roots), whose waybill code equals main's `0184a216` (later commits change only documentation and tests).

Components carrying C283, by whether they carry a version and whether a manifest-sourced component is part of them (`measurements/identity_kinds.py` → `identity_kinds.txt`, T001):

| Kind | Components | What CycloneDX's identity says today |
|---|---|---|
| Symbols only, no version | 36 | one method, `binary-analysis` at 0.85 |
| Banner on the same file (versioned, no record) | 17 | one method, `binary-analysis` at 0.85 (the banner's entry) |
| Joined to a versioned record | 32 | `manifest-analysis` at 0.85, plus `binary-analysis` at 0.85 (spec 1646's `also`) |
| A versionless CMake reference sharing the purl (Strawberry Perl's `pkg:generic/gnutls`, `FindGnuTLS.cmake`) | 1 | as above |

No committed document holds a symbol identification (spec 1965 R12, re-checked by its `check_diff.py`: 1,389 fixtures). So every change in this spec shows only in new fixtures, the census and the SDK.

**Decision:** the identity changes apply to all four kinds, per technique (R5).

## R2. Alternatives: no measured case

**By construction:** no single piece of evidence can fit two libraries. The catalog refuses a symbol in two libraries' sets (spec 1965) and a banner prefix that begins another (spec 1962); an anchor belongs to one entry.

**Measured:** `measurements/multi_named.py` on the census above. 11 files are named by several libraries:

| Libraries | Files | Example | Evidence |
|---|---|---|---|
| openssl, php | 4 | `usr-bin:phpdbg8.3` | PHP's banner and OpenSSL's banner, each its own |
| openssl, zlib | 4 | `brew-cellar:…/FindOpenSSL.cmake` | CMake references to each package |
| curl, zlib, zstd | 2 | `sdk:…/LLVMConfig.cmake` | CMake references |
| curl, expat, pcre2, zlib | 1 | `brew-cellar:…/CMakeLists.txt` | CMake references |

Each name comes from its own evidence: co-resident libraries, not alternatives.

**Decision** (clarification Q1): `waybill:identity-candidates` (C334) is not built. The shape stays in spec 1963's design. User Story 3 waits for a measured case.

## R3. The version rule, on every observed OpenSSL file

**Source:** `measurements/version_rule.py` → `version_rule.txt`. It reads the corpus's `symbols/openssl.json` and `observations/` at `9aa3669`. For each observed OpenSSL file that reaches the `libcrypto` set at `min_share` (spec 1965's integer rule), it computes the consistent series by the corpus's rule and the range (R4), and checks the range against the file's true version.

- **The data:** 10 series (1.1, 3.0, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 4.0, 4.1); 6,062 symbols known to some series; the `libcrypto` set is 534 symbols at `min_share` 0.5.
- **18 files reach the set:**
  - 15 `libcrypto` builds, 1.1.1n to 4.1.1 (ELF, Mach-O, PE; Alpine, Debian, Ubuntu, Homebrew, Git for Windows, Strawberry Perl, the Windows OpenSSL install, a static build). Each is consistent with exactly one series, its own.
  - Debian stretch's 1.1.0l `libcrypto` (333 of 534): consistent with 1.1 only.
  - The two static control programs, `waybill-fixture-static-sha256` (356 of 534) and `waybill-fixture-static-tls` (425 of 534): consistent with 3.5 only (true version 3.5.10).
- **Ranges excluding the true version: 0 of 18.**
- **Known answer:** spec 1963 design section 5 placed every build of known version it read in its own series. Here 15 of 15 builds are placed in exactly one series.
- **1.0.2 builds:** Ubuntu xenial's 1.0.2g and Debian stretch's 1.0.2u `libcrypto` define 46 of the 534 symbols, below `min_share`, so symbols never name them OpenSSL and no range question arises. The open lower bound (clarification Q3) is what keeps 1.1.0l's range true (`<3.0.0`).
- **6 observations have no symbol list** at this commit (four `openssl` programs, the two stripped static controls); they define nothing a symbol rule could read.

## R4. The range's bounds

**Decision:**
- **Lower bound:** the lowest consistent series' `X.Y.0`, except the first series in the data, which is open below (clarification Q3).
- **Upper bound:** the next series in the data after the highest consistent one (`3.6` → `<4.0.0`), except the last series, which is open above.
- **No bound at all** (every series consistent, or the lowest is the first and the highest the last): no range; the range would state nothing.
- **No consistent series:** no range.

**Rationale:** the clarification's principle, "true for every build the data cannot tell apart", applied at both ends. A build newer than the data's last series (a future 4.2) defines the symbols 4.1 knows and possibly new ones no series knows, so the rule finds it consistent with 4.1; `<4.2.0` would be false for it. Bounding by the next series in the data, not `X.(Y+1).0`, keeps adjacent ranges contiguous (1.1 → `<3.0.0`, the form the clarification gave) without asserting versions the data does not name.

**Alternatives considered:**
- `X.(Y+1).0` as the upper bound (`3.6` → `<3.7.0`, as design section 6's illustration). Rejected: it is narrower than the data supports and differs from the clarified first-series form.
- Bounding the last series at `X.(Y+1).0`. Rejected: false for a newer build the data cannot tell apart.

**Flagged for review:** the open upper bound applies Q3's principle, not a separate answer.

## R5. Where the symbol evidence goes in CycloneDX

**Facts** (`generate/cyclonedx/evidence.rs`):
- `build_evidence` writes one identity entry, `field: purl`, with one method per technique (spec 1646 merges absorbed techniques into `also`).
- A banner and symbols are both `binary-analysis`, so a component a banner and symbols identified has one `binary-analysis` method.
- Identity evidence is edited after building by `append_cpe_identity` and `append_identity_source` (`builder.rs:1766`; `metadata.rs:1733` for the root).

**Decision:**
- **Confidence:** a symbol entry's evidence is `binary-analysis` at **0.8** (`entry_evidence`, by evidence kind `symbol-fingerprint`). A banner stays 0.85, and so does every other kind.
  - Symbols only: one `binary-analysis` method at 0.8.
  - Joined to a record: `manifest-analysis` at 0.85 plus `binary-analysis` at 0.8.
  - With a banner: one `binary-analysis` method at 0.85, the banner's; the symbols are corroboration on the same entry, as today.
- **The method's value:** a new `append_symbol_evidence` sets `value` on the `binary-analysis` method of the purl identity entry when the component carries symbol evidence, for example `defines 534 of the 534 symbols in the libcrypto set of pkg:generic/openssl`. It sets that entry's `concludedValue` to the component's package URL.
  - The value names the library the symbols concluded, so a joined record (`pkg:generic/sqlite3@3.54.1`) states that its symbols concluded `pkg:generic/sqlite`.
  - The entry's own conclusion stays the component's identity.
- **The data it reads:** an internal annotation, `waybill:symbol-evidence` = `{"library", "file", "matched", "total"}`. It is set with C283 wherever C283 is set: the symbol entry, and the banner entry it corroborates. It is listed as `KeyKind::Internal`, so no emitter writes it.

**Spec refinement** (FR-001, FR-003): "at confidence 0.8" holds where symbols are the component's only binary evidence. With a banner, the one `binary-analysis` method keeps the banner's 0.85 and gains the symbols' value. A second method of the same technique would break spec 1646's one-method-per-technique shape.

**Alternatives considered:**
- A second `binary-analysis` method for the symbols beside the banner's. Rejected: spec 1646's shape is one method per technique, and two methods with one technique read as two analyses.
- A second identity entry concluding `pkg:generic/<slug>` on a joined record. Rejected: two conclusions on one component is the ambiguous shape's meaning, and a joined record is not ambiguous.
- `value` on `IdentityMethod` in `waybill-common`. Rejected for now: the value is CycloneDX's and only CycloneDX writes it, so it can stay in the CycloneDX builder over an internal annotation, as C333 does.

## R6. C283 in CycloneDX

**Decision** (clarification Q2): skip the property in the CycloneDX builder, beside C333's skip (`builder.rs:1437`). SPDX 2.3 and 3.0.1 keep the annotation. C283's CycloneDX extractor reads the counts from the `binary-analysis` method's value (`defines M of the T symbols …` → `M/T`), as C333's reads the tool component's version. The CHANGELOG records the wire change.

## R7. C335 `waybill:version-range`

**Decision:**
- **Value:** a JSON object `{"range": "vers:generic/…", "evidence": "…"}`. The evidence names each consistent series and what placed the file, for example `series 3.5: defines 12 of the 190 symbols it added, and none of the 191 symbols known to other series that it lacks`.
- **Where:** a component annotation, in every format: a CycloneDX property, and an SPDX 2.3 and 3.0.1 annotation (no format has a field; design section 6).
- **Set** on the symbol entry when its library has `versions` for the reached set's file, and when no other evidence on the file gives a version.
- **Removed** where the entry takes a version:
  - corroborating a banner: the banner entry is kept and the range is not copied;
  - joining a versioned record: removed in `reconcile_fingerprints`.
- **Merged** in the deduplicator as the span of both ranges (open where either is open), never first-wins. Two versionless `pkg:generic/openssl` entries from different files become one component, and the first file's range could exclude the second's version.

## R8. The census line

**Decision:** the binary tier's existing INFO line, `binary tier symbol sets (spec 1965)`, gains `ranges` and `ranges_declined` (no consistent series, or a range that would state nothing). `stated` (identities written) is the line's existing `matched`.
- **Prediction:** the 14 `pre_join_passes` log baselines that carry this line gain `ranges=0 ranges_declined=0` and nothing else.
- **Alternative considered:** a new line. Rejected: it would change the same baselines, with one more line.

## R9. What changes, predicted before implementing

- **Committed documents:** none. No committed document holds a symbol identification, and C335 appears only with one. The 14 `pre_join_passes` log baselines gain the two census fields (R8).
- **Census and SDK, CycloneDX:** every symbol identification's identity entry gains `concludedValue` and a `binary-analysis` value. Symbols-only components go from 0.85 to 0.8, and joined records' `binary-analysis` method from 0.85 to 0.8. C283 leaves the properties.
- **Census and SDK, SPDX 2.3 and 3:** the D1 evidence annotation's confidence goes from 0.85 to 0.8 for symbols-only components. C283 is unchanged.
- **Ranges:** one census component gains C335: `waybill-fixture-static-sha256`, `vers:generic/>=3.5.0|<3.6.0`. Every other OpenSSL `libcrypto` identification in the census carries a banner version (R3's other builds are versioned by banner or record in the scans).
- **Corpus goldens:** none (no symbol identification in them).
- **Merge winners:** none change. The deduplicator picks the higher confidence, and ties go to the reader's order. A joined record (0.85) now outranks its symbol entry (0.8), but in every joined record the census shows, the record already won the tie: the SDK's `sqlite3@3.51.3` lists `manifest-analysis` first. The implementation's census comparison checks each joined record's primary technique and evidence kind against the census at `807fe27`.
