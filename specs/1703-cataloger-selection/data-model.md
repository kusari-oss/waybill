# Data model

## Tag

`Ecosystem(&'static str)` | `Tier(&'static str)` | `Evidence(&'static str)`. On the command line a tag is written `ecosystem:npm`, `tier:design`, `evidence:lockfile`. A cataloger's tags are what it emits, as measured (spec FR-005); ecosystem tags may exceed `covers()`.

## Selection

Built from `--catalogers <terms>` before the scan.

| Field | Meaning |
|---|---|
| `mode` | `Replace` (bare terms) or `Adjust` (`+` / `-` terms), or `Default` when the option is absent |
| `selected: BTreeSet<CatalogerId>` | the catalogers that run |
| `default: BTreeSet<CatalogerId>` | the catalogers this invocation's other flags would run (spec FR-006a) |
| `deselected: BTreeSet<CatalogerId>` | the default set minus `selected` |
| `added: BTreeSet<CatalogerId>` | `selected` minus the default set |

**Rules:**
- **Unknown, mixed or empty terms:** an unknown identifier or tag, a mix of bare and prefixed terms, an empty value or an empty term is an error before the scan. An empty *set* is reachable only through `-` terms, and is allowed.
- **Order:** `+` / `-` terms apply in order.
- **Contradictions:** a `+` or bare term naming a cataloger an existing flag keeps out of the default set is an error before the scan (research R7). A `-` term never contradicts.

## C255 reasons and the new class

| Reason (wire) | `Loss` | Reason code | Graph completeness | Ecosystems | Root containment |
|---|---|---|---|---|---|
| `deselected` | `Chosen` | `cataloger-deselected: <ids>` | `partial` | each in its **ecosystem tags** and present in the document `incomplete` (measurement: `covers()` is unchanged) | no loss |
| `input-deselected` | `InputChosen` | none of its own | unchanged | unchanged | no loss |

## The row `waybill:catalogers-selected`

Document-scope, JSON, keys sorted. Present only when `ran` differs from the default set. `added` is present only when non-empty, which in this part is never (measurements/flags.md).

```json
{"added": [], "deselected": ["npm"], "ran": ["…"]}
```

Two classes, as `InputUnavailable` is separate from `Failure`: only `Chosen` entries name catalogers in the reason code. `--fail-on-lost-reader` and root containment treat both as no loss. `Reason::is_known_gap` is gone: `compositions::root_loss` now matches `Loss` exhaustively (same results for every earlier reason; `Chosen` lowers the root's claim to `incomplete`, `InputChosen` lowers nothing).
