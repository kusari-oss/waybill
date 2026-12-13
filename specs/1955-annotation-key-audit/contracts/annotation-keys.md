# Contract: `waybill:` annotation keys at the component boundary

This extends spec 1954's contract (`specs/1954-component-value-types/contracts/component-values.md`) at the same boundary: a serialised `ResolvedComponent`, which a plugin's or an imported document's components would cross.

## The rule

A component's `extra_annotations` map may hold:

| Key | Accepted? |
|---|---|
| a `waybill:` key the catalog lists with component scope | yes; for `waybill:source-mechanism`, the value must be in C55's vocabulary (spec 1954) |
| any key outside `waybill:` (for example `acme_corp_owner`) | yes, with any JSON value |
| an internal `waybill:` key (a marker waybill's passes use) | no: refused, naming the key |
| any other `waybill:` key | no: refused, naming the key |

**The catalog is the list a plugin author reads.** `docs/reference/sbom-format-mapping.md`'s component-scope rows are the accepted `waybill:` keys. A test keeps the code's list equal to it.

## What waybill guarantees about its own output

- Every `waybill:` key in a document waybill writes has a catalog row, at the scope where it appears.
- No internal key appears in any document.

## Not in this contract

- **Plugin namespaces, prefixing, and refusing all `waybill:` keys from plugins:** decisions A–C of the 2026-12-13 design chat. They come with the plugin boundary (#453, #1836), together with the migration guide for moving a built-in reader (ROCm/TheRock first) into a plugin.
- **How waybill's own per-cataloger document (#1485) carries internal state:** designed with that document.
- **Document- and relationship-scope keys at a boundary:** none deserialise today.
