# Cataloger documents (unstable)

`sbom scan --dump-catalogers <DIR>` writes one JSON document per cataloger into `<DIR>`, named `<cataloger>.json`. Each holds what that cataloger returned in this scan, **before** any cross-reader pass, de-duplication, resolution or emission. Use it to see which cataloger produced a component and what it said before waybill combined everything. The SBOMs the scan writes are the same with and without the option.

**Unstable.** The format (`"schema": "waybill-cataloger-document/v0"`) may change until an external consumer needs it to be stable (#453). Each change bumps the version. The schema is [`cataloger-document.schema.json`](cataloger-document.schema.json).

## Which catalogers get one

Every cataloger `waybill catalogers list` names gets a document, so a missing file can only mean a defect. Each document states the cataloger's `status`:

| Status | Meaning |
|---|---|
| `ran` | It ran; `entries` may still be empty |
| `degraded` | It ran without the results of a cataloger that was lost |
| `input-deselected` | It ran without the results of a cataloger the operator deselected |
| `lost` | Its results are not in the scan (see `records`) |
| `deselected` | The operator deselected it (`--catalogers`, `--no-binary-scan`) |
| `kept-out` | An operator flag kept it from running (for example `--no-package-db`) |

`records` holds the cataloger's entries in `waybill:cataloger-failures` (catalog row C255): why it lost results, what it ran without, and its known gaps with their files.

A scan re-runs the catalogers on each archive member it opens; those member runs are not dumped.

## What a document holds

| Field | What it is |
|---|---|
| `entries` | What the cataloger found, before resolution: identity, version, the dependency names it declared (unresolved, sorted, once each), source paths, scope, licences, hashes, tier, evidence. Binary-only fields are grouped under `binary`, and single-ecosystem fields (`npm_role`, `co_owned_by`, `shade_relocation`) under `ecosystem`. |
| `entries[].annotations` | The entry's annotations: catalogued `waybill:` keys and keys outside the namespace. |
| `entries[].process_state` | Markers waybill's own passes read, which no SBOM carries (the internal keys in `waybill-common/src/types/annotation_keys.rs`). |
| `components`, `relationships` | Resolved components and edges, for a cataloger that returns them (no built-in does yet). |
| `claims` | The paths the cataloger claims, so other catalogers do not report them again. `os` holds an OS package database's claims, `other` everything else. |
| `facts` | Document facts it reported, by id. Facts waybill keeps internal are not written. |

## Paths

Every path is relative to the scan root, with `/` separators:
- the root itself is `.`;
- a main module's directory is `path+file://<relative>`;
- an absolute path outside the root is `outside-scan-root:<file name>`.

No document holds a host path, an inode number or a timestamp. Two scans of the same tree give identical documents.

## Example

```sh
waybill sbom scan --path . --dump-catalogers /tmp/catalogers
jq '{cataloger, status, found: (.entries // [] | length)}' /tmp/catalogers/*.json
```
