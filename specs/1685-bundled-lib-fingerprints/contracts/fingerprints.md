# Contract: bundled-library fingerprint identifications (spec 1685)

There is one new catalog row, C253 `waybill:record-declared-name` (FR-013, renamed records). Otherwise this contract restates the existing fingerprint wire (milestone 096, spec 1639) as it applies to matches from the new table, and states what must **not** change.

## A new identification (US1)

A file that defines at least `required` of a `BUNDLED_LIBRARIES` entry's symbols, with no curated entry for that library on the file and no qualifying installed-library record, produces one component.

| Format | Field | Value |
|---|---|---|
| CycloneDX | `purl` | `pkg:generic/<library>` (no `@version`) |
| CycloneDX | `version` | absent or empty, exactly as for the existing 7 fingerprints |
| CycloneDX | `evidence` | the existing mapping for `evidence_kind = symbol-fingerprint` |
| CycloneDX | property `waybill:confidence` (C16) | `heuristic` |
| CycloneDX | property `waybill:fingerprint-symbols-matched` | `"<matched>/<total>"` |
| CycloneDX | property `waybill:fingerprint-also-matched` (C242) | only when another bundled-library fingerprint matched overlapping symbols on the same file |
| SPDX 2.3 / 3.0.1 | the same values | through the existing extractors; `assert_parity` holds |

**No version is taken from a file name, a soname or a symbol version name** (FR-007). The component carries a version only after reconciliation merges it onto a record (below), and that version is the record's.

## Corroboration of a curated match (in-file)

When the same file already produced a curated version-string entry for the library (`expat`, `gmp`, `liblzma`, `ncurses`), no new component is emitted. That entry gains `waybill:fingerprint-symbols-matched`, as the existing 7 already do.

## Merge onto an installed-library record (US2, FR-003)

When exactly one installed-library record lists the file and carries one of the library's record names:
- **One component.** Its purl, name and version are the record's.
- **Annotations:** the component also carries `waybill:fingerprint-symbols-matched`.
- **Unchanged:** the record's other annotations, such as its `waybill:source-mechanism` and its library files, are unchanged.

## A renamed record (FR-013)

When exactly one installed-library record lists the file, its matched library files are that file alone, and its name is not one of the library's names:
- **One component:** `pkg:generic/<library>@<record version>`, name `<library>`.
- **C253 `waybill:record-declared-name`:** the record's declared name, as a string (`"rocm_sysdeps_blkid"`), in CycloneDX properties and the SPDX 2.3 / 3.0.1 annotation envelope, parity `SymmetricEqual`.
- **Unchanged:** the record's `waybill:source-mechanism`, source files and other annotations; the component also carries `waybill:fingerprint-symbols-matched`.

## What does not change

- **The existing 7 fingerprints:** their symbols, required counts, their matching on all `.dynsym` entries (imports included), and their output.
- **The external corpus:** `--fingerprints-corpus`, `--fingerprints-source`, `WAYBILL_FINGERPRINTS_*`, the fetch, the cache, and `waybill:fingerprint-corpus-sha` / `waybill:fingerprint-confidence`. They apply only to the external-corpus path. Bundled-library matches never carry them.
- **Documents of trees with no file matching a new fingerprint:** byte-identical (FR-009).
- **OS-owned files:** never scanned as binaries, so never matched (FR-009).

## Examples

The counts below are illustrative only. The real symbol sets and required counts come from T006.

A bundled liblzma, renamed, with no record:

```json
{
  "type": "library",
  "name": "liblzma",
  "purl": "pkg:generic/liblzma",
  "properties": [
    {"name": "waybill:confidence", "value": "heuristic"},
    {"name": "waybill:fingerprint-symbols-matched", "value": "12/12"},
    {"name": "waybill:source-files", "value": "[\"lib/libwaybill-fixture_lzma.so.5\"]"}
  ]
}
```

A file defining 5 of liblzma's symbols, with `required` at 9: no liblzma component.

A program importing `lzma_code` and friends from a shared liblzma: no liblzma component from this table (FR-012). The existing 7 are unaffected either way.
