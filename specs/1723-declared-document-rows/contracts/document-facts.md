# Contract: declared document rows (internal, spec 1723)

This extends `specs/1722-document-facts-to-emitters/contracts/document-facts.md`. It is internal, with no stability promise.

## What changes from spec 1722's contract

1. **Every reader-origin document fact is in the set** (research R2's boundary). None travels as a field of `ScanDiagnostics`, `DbScanResult`, `ScanResult`, `ScanArtifacts` or the CycloneDX carriers.
2. **A fact declares its keys.** `rows` may only produce declared keys.
3. **Every document fact is listed** in `DECLARED_DOCUMENT_FACTS`.
4. **Two archive behaviours are added:**
   - `Across::Drop`: the member's value is discarded and not counted;
   - a `rebase` step that moves a member value's paths under the archive's mount before its rule.
5. **An emitter may select a fact's rows by key** (`rows_keyed`) when it writes them in more than one place.
6. **A pass may remove a fact** (`remove`), as it may edit one (`get_mut`).

## Adding a document-scope row from a reader (replaces spec 1722's steps)

1. Return the value as a fact (spec 1690), if the reader does not already.
2. Declare a `DocumentFact<T>` beside `T`: its keys, rows, `Across` rule and, if its value holds paths a member could produce, `rebase`.
3. Add it to `DECLARED_DOCUMENT_FACTS`.
4. Add a catalog row for each key, with scope `document`, and its extractors (the existing gate requires them).
5. In `read_all` (or the entry pass that produces it), insert the value (one line).
6. In each format's emitter, call its rows where they belong (one line per format).

**What a test catches:**
- **Steps 3 and 4.** Skipping either fails a unit test, with no scan needed.
- **Step 6.** Skipping it in one format fails the parity gate on the first document that carries the row.

## The catalog's scope

- **The column.** Every catalog row states its scope in a last column, `Scope`: `component`, `document` or `relationship`.
- **The extractors.** Each row's parity extractor declares the same scope, and its CycloneDX extractor reads its key only at that scope.
- **For later work.** #1485's document and #1836's import read a key's scope from these; nothing else may define it.

## Guarantees kept from spec 1722

- **Presence.** A fact is present exactly when today's field is set.
- **Byte identity.** Rows are written at today's positions, so documents are unchanged.
- **Archive behaviour.** Every member value is combined as the merge combines it today, and `summaries_not_merged` counts what it counts today.
- **Edits.** They reach the rows; `get_mut` and `remove` return `None` once the set is cloned for emission.

## Not in this contract

- Facts computed by passes, the dispatcher or the archive descent (research R2's table).
- A single emission place.
- Per-component annotation keys: #1835's component half.
