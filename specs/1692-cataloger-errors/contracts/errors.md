# Contract: cataloger errors

Internal interface; no stability promise. Replaces the error clauses of `specs/1689-cataloger-trait/contracts/cataloger.md` (FR-010, FR-010c).

## A cataloger

- May return `Err(CatalogError)` from `finalize`. It must choose a kind and a reason; there is no other way to build one.
- Chooses **fatal** only when a document without its results would break an existing contract (cargo's unsupported lockfile). Everything else is **recoverable**.
- Passes the file the error is about with `.at(path)` when there is one. It need not make the path relative.
- Declares the PURL types it inventories in `covers()`.
- Returns nothing else on error: no partial output.

## The dispatcher

| Event | Log | Kept | Document |
|---|---|---|---|
| `Ok(output)` | none | the output | no record |
| `Ok` with an undeclared fact | the existing warning | nothing | record, `undeclared-fact` |
| `Err`, recoverable | "cataloger failed; its results are not in the document" | nothing | record, the error's reason and file |
| `Err`, fatal | none of its own | nothing | none: `finalize_all` returns the error, the scan ends non-zero, no file is written |
| registration fails to build | the existing warning | nothing | record, `registration-failed` |

- Catalogers after a fatal one are not finalized.
- A record's file is relative to the scan root or absent. The message is never recorded.

## The document

Row C255 `waybill:cataloger-failures`, document scope, all three formats, absent when no cataloger failed:

```json
[{"cataloger":"npm","reason":"unsupported-lockfile-version","file":"web/package-lock.json"}]
```

When present:

- `waybill:graph-completeness` carries the reason code for a failed cataloger, naming the ecosystems it covers.
- The root's dependency claim is not `complete` (CycloneDX `compositions`, SPDX 3, row E1's condition).
- For each covered ecosystem with components, `assemblies` is not `complete` and its dependency claim is withheld.

## Exit status

Unchanged: a recoverable failure does not change the exit status; a fatal one is the status cargo's unsupported lockfile gives today.
