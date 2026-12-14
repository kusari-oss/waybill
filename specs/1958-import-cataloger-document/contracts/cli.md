# Contract: `sbom scan --import-catalogers <FILE>`

**[unstable]** The plugin system is not stabilized: the format and the option may change. A plugin is arbitrary code. Whatever produced the document ran with the permissions of whoever ran it, and could do anything they can. waybill accepts the document's claims as written. Run only plugins you trust completely and have verified yourself. See `docs/reference/cataloger-documents.md#trust`.

**Form:** repeatable, one file per occurrence; `--path` and `--image` scans. No environment variable.

| Situation | Behaviour |
|---|---|
| every file valid | one WARN line per file, naming it, its cataloger id and SHA-256, and saying its contents were not produced by waybill; the scan runs with each file as an imported cataloger |
| with `--no-package-db` | refused before the scan, exit 1 |
| a file missing or unreadable | refused before the scan, exit 1, naming the file |
| a file over 64 MiB | refused before it is read, exit 1, naming the file and the limit |
| not JSON, or an unknown field | refused, exit 1, naming the file, with the line and column |
| `schema` not `waybill-cataloger-document/v1` | refused, exit 1, naming the version (v0: saying the format moved to v1) |
| `status` not `ran` | refused, exit 1 |
| a non-empty `records`, `components`, `relationships`, `claims`, `facts` or `process_state` | refused, exit 1, naming the section (and the entry, for `process_state`) |
| cataloger id: bad pattern, built-in, repeated, or reserved (`waybill`, `cdx`, `spdx`) | refused, exit 1, naming the id |
| an annotation key `waybill:…`, or under a prefix other than the cataloger id | refused, exit 1, naming the file, `entries[<i>]`, the purl and the key |
| a path empty, absolute, with `..`, or `outside-scan-root:…` | refused, exit 1, naming the file, the entry and the path |
| an invalid purl, `parent_purl`, closed value, licence or hash | refused, exit 1, naming the file and where |

**Refusals happen before anything is written:** no SBOM, and no dump directory created.

**What an import adds to the SBOM:**
- its entries, reconciled with every other cataloger's output by the same passes;
- C325 `waybill:imported-by` on every component an import contributed;
- C326 `waybill:imported-documents` on the document;
- C256 `waybill:catalogers-selected`, with the imported ids in `added` and `ran`;
- its keys, emitted as `<cataloger>:<name>`.

**Not applied:** archive members' scans.

**Without the option:** every SBOM is byte-identical to before.

# Change: `sbom scan --dump-catalogers <DIR>`

Documents are written as `waybill-cataloger-document/v1`. A built-in main module carries `"role": "main-module"` instead of the annotation `waybill:component-role` = `main-module`. Nothing else changes.
