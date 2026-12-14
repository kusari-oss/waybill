# Data model: import a cataloger document

## Cataloger document, v1 (the file an import reads; also what the dump writes)

Spec 1957's v0 document, with two changes:

1. **`schema` is `"waybill-cataloger-document/v1"`.**
2. **An entry gains `role`**, optional, with one value: `"main-module"`. The dump writes it for a built-in main module, in place of the annotation `waybill:component-role` = `main-module`; other role values stay annotations.

Reading refuses any field the format does not define, at every level.

### What an import may hold

| Field | Import |
|---|---|
| `schema` | must be `waybill-cataloger-document/v1` |
| `waybill_version` | required, not empty; not interpreted |
| `cataloger` | the imported cataloger's id (rules below) |
| `status` | must be `ran` |
| `entries` | the import's content |
| `records`, `components`, `relationships`, `claims`, `facts` | absent or empty; otherwise refused, naming the section |
| `entries[].process_state` | absent or empty; otherwise refused |

### Cataloger id

- Matches `^[a-z0-9_-]+$`.
- Not a built-in cataloger's id.
- Not another import's in the same scan.
- Not `waybill`, `cdx` or `spdx`.

It is also the plugin's namespace.

### Entry rules (beyond spec 1957's types)

- **`source_path`, every `extra_source_paths` item, and the inside of a `path+file://` marker:**
  - not empty, not absolute (Unix or Windows form);
  - no `..` segment, and not `outside-scan-root:…`;
  - `.` is the scan root.
- **`parent_purl`:** when present, a valid purl.
- **`annotations` keys:**

  | Key | Result |
  |---|---|
  | `<name>` (no colon) | accepted, emitted as `<cataloger>:<name>` |
  | `<cataloger>:<name>` | accepted as written |
  | `waybill:<anything>` | refused |
  | `<other>:<name>` | refused |

## ImportedDocument (in memory, from reading to the scan)

| Field | Meaning |
|---|---|
| `id` | the cataloger id, leaked to `&'static str` once |
| `sha256` | lowercase hex SHA-256 of the file's bytes |
| `file` | the path as the operator gave it (stderr only; never in the SBOM) |
| `entries` | the validated wire entries, paths still relative |

## ImportedCataloger (a `Cataloger`)

| Method | Value |
|---|---|
| `id()` | the document's id |
| `phase()` | tree |
| `tags()` | none (imports are not selectable by `--catalogers`) |
| `covers()`, `inputs()`, `claims()`, `reads_claims()` | defaults: nothing |
| `registration()` | `ReaderRegistration::no_walk` |
| `finalize()` | the entries converted against `ctx.root` |

**Conversion of an entry to a reader entry:**
- relative paths are joined onto the root, and `path+file://<rel>` becomes `path+file://<root>/<rel>`;
- `role` becomes `waybill:component-role` = `main-module`;
- bare keys are prefixed with the cataloger id;
- C325 is added;
- every other field is copied.

## New annotations

| Row | Key | Scope | Value |
|---|---|---|---|
| C325 | `waybill:imported-by` | component | JSON array of `{"cataloger": <id>, "sha256": <hex>}`, sorted. Unioned when de-duplication merges components |
| C326 | `waybill:imported-documents` | document | JSON array of `{"cataloger": <id>, "sha256": <hex>}`, one per imported document, sorted by cataloger. Absent without an import |

C256 `waybill:catalogers-selected` gains `added: [<imported ids>]` and lists them in `ran`. No new field there.

## State

None persists. Documents are read once before the scan, and the imported catalogers live for one scan.
