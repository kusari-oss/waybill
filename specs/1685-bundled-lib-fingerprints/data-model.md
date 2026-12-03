# Data model: spec 1685

Everything here exists only while a scan runs. The one exception is the fingerprint table, which is compiled into the binary.

## BundledFingerprint (new, `binary/bundled_fingerprints.rs`)

A `const` table, `BUNDLED_LIBRARIES: &[BundledFingerprint]`, in a fixed order (research R4).

| Field | Type | Rule |
|---|---|---|
| `library` | `&'static str` | The purl name (`pkg:generic/<library>`). Equal to `CuratedLibrary::slug()` where a curated library exists (R6). |
| `symbols` | `&'static [&'static str]` | Up to 12 public API symbols, each defined by every measured copy of the library (R5). Sorted, unique and at most 12; a test asserts all three. |
| `required` | `usize` | The number a file must **define** to match. At least 6 and at most `symbols.len()`, set by T006 (R5). |
| `record_names` | `&'static [&'static str]` | The names an installed-library record (spec 1531) may carry for this library (R6, R7). Non-empty. |
| `provenance` | `Provenance` | Where `symbols` came from (R2). |

**Guard:** a test asserts `BUNDLED_LIBRARIES.len()` equals the number T007 decides. Its comment names this spec, and says new entries need their provenance and a precision measurement.

## Provenance (new)

| Field | Type | Example form |
|---|---|---|
| `project` | `&'static str` | upstream project (`xz`, `elfutils`, `util-linux`) |
| `tag` | `&'static str` | the release tag T002 pins |
| `file` | `&'static str` | the path in the source tree, e.g. `src/liblzma/liblzma_linux.map` |
| `sha256` | `&'static str` | the sha256 of that file at that tag |

This data is not on the wire (R8). It is there so #1667 can take the entries over, and so a reviewer can check every symbol against its source.

## BinaryScan (changed, `binary/entry.rs:509`)

| Field | Change |
|---|---|
| `defined_symbols: Vec<String>` | **New.** ELF `.dynsym` entries that are not undefined (R3). Empty for Mach-O and PE: the new fingerprints are matched on ELF only. |
| `symbol_names` | Unchanged. It still feeds the existing 7 fingerprints, imports included. |

## A match

The existing `SymbolFingerprintMatch` (`library`, `target_purl` = `pkg:generic/<library>`, `matched_count`, `total_count`, `also_matched`) is reused unchanged. A match from `BUNDLED_LIBRARIES` sets `corpus_sha_annotation: None`, because the external corpus has nothing to do with it.

**`also_matched`:** filled among `BUNDLED_LIBRARIES` matches on the same file whose matched symbol sets overlap, using the existing FR-013 rule. Matches from the two tables are not compared with each other, because their symbol prefixes are disjoint (R5 step 1).

## Identification: the entry a match becomes

The match passes through `symbol_match_to_entry` (existing) and then, in order:
1. **The same file has a curated version-string entry for the same library:** the existing corroboration path (`binary/mod.rs:1044`) adds `waybill:fingerprint-symbols-matched` to that entry. No new component (R6).
2. **Otherwise,** a `PackageDbEntry` with the following values. `evidence_kind = "symbol-fingerprint"`, `confidence = "heuristic"` and `sbom_tier = "analyzed"` are as for the existing 7.

   | Field | Value |
   |---|---|
   | purl | `pkg:generic/<library>`, no version |
   | `evidence_kind` | `"symbol-fingerprint"` |
   | `confidence` | `"heuristic"` |
   | `sbom_tier` | `"analyzed"` |
   | `source_path` | the file |
   | `waybill:fingerprint-symbols-matched` | `"matched/total"` |
3. **Then `library_identity::reconcile`** (spec 1645, extended per R7).

## Reconciliation verdicts for a fingerprint entry (R7)

| Verdict | Condition | Effect |
|---|---|---|
| `merge` | Exactly one installed-library record lists the file among its library files, **and** its name is in `record_names`. | The fingerprint entry takes the record's purl, name and version. The deduplicator merges the two; the record's identity survives, and the fingerprint annotation is kept on the merged component. |
| `name-unrelated` | Records list the file, none with a name in `record_names`. | No change: a separate versionless component. |
| `ambiguous` | Two or more qualifying records. | No change. |
| *(no record lists the file)* | | No change. This is the case US1 is about. |

`version-disagrees` cannot occur for a fingerprint entry, because it has no version.

The verdicts reuse spec 1645's `Verdict` enum and its census log line (`waybill::version_census`). No new wire value.

## Counters (log only, not on the wire)

The binary-tier timing line's existing `symbols_ms` covers matching. One INFO line is added, `binary tier bundled-library fingerprints`, with:
- `matched=<n>`;
- `corroborated=<n>` (case 1 above);
- `merged=<n>`, `name_unrelated=<n>`, `ambiguous=<n>` (reconciliation);
- `per_library=<slug>=<n>,…` (sorted).

SC-001 and SC-003 are checked from this line and from the document.
