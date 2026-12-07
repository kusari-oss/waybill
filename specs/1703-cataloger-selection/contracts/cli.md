# Contract: the CLI surface

## `waybill catalogers list [--json]`

**Human form.** One line per cataloger, sorted by identifier, with these columns:

```
ID  PHASE  DEFAULT  TAGS  INPUTS
```

**Machine form (`--json`).** An array of objects:

```json
{"id": "npm", "phase": "tree", "default": true, "tags": ["ecosystem:npm", "evidence:lockfile", "tier:source"], "inputs": []}
```

`inputs` names the producer for each declared input, and `"claims"` when the cataloger reads path claims.

The identifiers are exactly those `--catalogers` accepts.

## `waybill sbom scan --catalogers <terms>`

**Terms:**
- comma-separated, each an identifier or `key:value` tag;
- all bare: they replace the default set;
- all prefixed with `+` / `-`: they add to or remove from the default set, in order.

**Errors, before any cataloger runs, exit status 1:**
- `--catalogers: unknown cataloger or tag: <term>[, <term>…]`
- `--catalogers: mix bare terms (replace) or +/- terms (adjust), not both`
- `--catalogers: <term> contradicts <flag>`

**Absent:** the default set, byte-identical output.

## What a selected scan records

- C255 entries: `deselected` for each deselected cataloger, `input-deselected` for each consumer of one.
- The reason code `cataloger-deselected: <ids>` in `waybill:graph-completeness-reason`; graph completeness `partial`.
- Each ecosystem the deselected catalogers cover marked `incomplete`.
- `waybill:catalogers-selected`.

`--fail-on-lost-reader` is not triggered by a deselection.
