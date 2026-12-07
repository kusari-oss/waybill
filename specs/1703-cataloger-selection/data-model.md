# Data model

## Tag

`Ecosystem(&'static str)` | `Tier(&'static str)` | `Evidence(&'static str)`. On the command line a tag is written `ecosystem:npm`, `tier:design`, `evidence:lockfile`. A cataloger's ecosystem tags equal its `covers()`.

## Selection

Built from `--catalogers <terms>` before the scan.

| Field | Meaning |
|---|---|
| `mode` | `Replace` (bare terms) or `Adjust` (`+` / `-` terms), or `Default` when the option is absent |
| `selected: BTreeSet<CatalogerId>` | the catalogers that run |
| `deselected: BTreeSet<CatalogerId>` | the default set minus `selected` |
| `added: BTreeSet<CatalogerId>` | `selected` minus the default set |

**Rules:**
- **Unknown or mixed terms:** an unknown identifier or tag, or a mix of bare and prefixed terms, is an error before the scan.
- **Order:** `+` / `-` terms apply in order.
- **Contradictions:** a term that contradicts an existing flag (research R7) is an error before the scan.

## C255 reasons and the new class

| Reason (wire) | `Loss` | Reason code | Graph completeness | Ecosystems | Root containment |
|---|---|---|---|---|---|
| `deselected` | `Chosen` | `cataloger-deselected: <ids>` | `partial` | each in `covers()` `incomplete` | no loss |
| `input-deselected` | `Chosen` | none of its own | unchanged | unchanged | no loss |

## The row `waybill:catalogers-selected`

Document-scope, JSON, keys sorted. Present only when `ran` differs from the default set.

```json
{"added": [], "deselected": ["npm"], "ran": ["…"]}
```
