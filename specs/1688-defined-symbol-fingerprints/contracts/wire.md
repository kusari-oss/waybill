# Wire contract (spec 1688)

**No new catalog row, annotation, property or relationship type.**

## What a scan emits differently

1. **A fingerprint component** (technique `symbol-fingerprint`) lists a file in `waybill:source-files` only when the file **defines** at least the required count of the fingerprint's symbols.
   - **ELF:** defined means a `.dynsym` entry that is not undefined.
   - **Mach-O:** defined means a global symbol that is not undefined.
   - **PE:** an export.
   - A fingerprint component left with no file is not emitted.
2. **`waybill:fingerprint-symbols-matched`** (`matched/total`) on a version-string component counts defined symbols only, and is absent when that count is below the required count.
3. **`waybill:fingerprint-corpus-sha`, `waybill:fingerprint-confidence` and `waybill:fingerprint-also-matched`** appear under the same conditions as before, evaluated on defined symbols.
4. **With `--fingerprints-corpus`:** the same rule, for v1 and v2 records.

## Unchanged

- A file's own component, its dynamic-linkage edges, and every identification from another technique (version strings, embedded paths, spec 1685's 15).
- The parity catalog rows for these annotations. Their extractors compare values across formats, and all three formats derive from one component set.
