# Contract: `sbom scan --dump-catalogers <DIR>`

**[unstable]** The format may change until #453's first external consumer; each change bumps the document's `schema` version.

| Situation | Behaviour |
|---|---|
| `<DIR>` absent | created, then one document per cataloger written |
| `<DIR>` an existing directory | documents written; same-named files replaced, others left alone |
| `<DIR>` exists and is not a directory | refused before the scan runs, exit 1: `--dump-catalogers: <DIR> is not a directory` |
| a document cannot be written | the scan ends before any SBOM is written, exit 1, naming the file |

**Files:** `<DIR>/<cataloger-id>.json`, one for every cataloger in the scan's lists, each with its status. A file is written to a temporary name and renamed into place.

**Not written:** documents for archive members' cataloger runs.

**The SBOMs** are byte-identical with and without the option.

**The document's shape:** `data-model.md`. Its schema: `docs/reference/cataloger-document.schema.json`.
