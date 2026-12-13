# Contract: document facts reach the emitters (internal, spec 1722)

This extends `specs/1690-catalog-document-facts/contracts/facts.md` and fills its "Not in this contract" section. It is internal, with no stability promise.

**Extended by spec 1723** (`specs/1723-declared-document-rows/contracts/document-facts.md`): every reader-origin document fact is in the set, a fact declares its keys and is listed, `Across::Drop` and `rebase` join the archive rules, and the catalog records each row's scope.

## Two declarations

- **`FactDecl<T>` (spec 1690):** how a cataloger returns a value, and how values from several catalogers combine within one scan. Unchanged.
- **`DocumentFact<T>` (this spec):** how a value reaches documents. It declares:
  - the value's rows, the same rows for all three formats;
  - how the parent's value and an archive member's combine.

  Where both declarations exist, they share an id.

## Adding a document-scope row from a reader

1. Return the value as a fact (spec 1690), if the reader does not already.
2. Declare a `DocumentFact<T>` beside `T`: its rows and its `Across` rule.
3. In `read_all`, resolve the channel fact and insert the value under the `DocumentFact` (one line).
4. In each format's emitter, call the fact's rows where they belong (one line per format).

No field is added to `ScanDiagnostics`, `ScanResult`, `ScanArtifacts` or the CycloneDX builder, and no rule is added to the archive merge.

## The fact set guarantees

1. **Presence:** a fact is present exactly when its producer produced it. Its rows are written only when it is present.
2. **Rows:** each format writes a fact's rows in the declared order, at the place its emitter calls them. SPDX 2.3 and 3 write each value unchanged. CycloneDX writes a string value as itself, and any other value in compact form.
3. **Archive merge:** a member's value is combined by the fact's `Across` rule, and is counted in `summaries_not_merged` when that rule drops it (`ParentOnly`, or a `Sum` that cannot combine).
4. **Edits:** a pass may edit a fact through `get_mut` before emission; the edit reaches the rows. Once the set has been cloned for emission, `get_mut` returns `None`.
5. **Typed reads:** any step may read a fact by its declaration, and so by its type.

## Not in this contract

- **Moving the remaining fields:** the ten reader-origin fields that are not document facts yet, and facts computed by passes that are not catalogers (graph completeness, compositions).
- **A generic emission place** for facts whose code waybill does not know (#453, #1485).
- **#1485's serialised per-cataloger document.**
