# Contract: inputs between catalogers

## A cataloger

- Declares each input as a producer and a fact: `inputs()`.
- Reads an input only through `ctx.inputs.get(&DECL)`, and must handle all three states.
- Must be listed after every producer it names.
- May return its own error when an input is `Unavailable` and it cannot work without it (spec 1692's rules apply).
- A producer always returns a fact that is someone's input, even when empty, so "empty" and "not produced" are not confused.

## The dispatcher

- Before the walk, rejects a cataloger whose producer is not in the list, or is listed at the same or a later position, or which names one fact twice: one WARN, a `registration-failed` record, the cataloger is not registered and not finalized. It never reorders.
- A rejected or failed producer does not reject its consumers.
- Gives each cataloger only the inputs it declared.
- Runs a consumer whose producer was lost, with that input `Unavailable`, and keeps its output.
- Records one `input-unavailable` entry per (consumer, producer) when the producer was lost or was itself recorded this way.
- A fatal error still ends the scan at once.

## The document

Row C255 `waybill:cataloger-failures` gains one reason and one optional field:

```json
[{"cataloger":"cmake","input":"git-submodule","reason":"input-unavailable"},
 {"cataloger":"git-submodule","reason":"registration-failed"}]
```

- `input` is present only with `input-unavailable`. It is a cataloger identifier.
- Entries sort by cataloger, reason, file, input.
- `waybill:graph-completeness` is `unknown` with reason code `cataloger-input-unavailable: <catalogers>`.
- Each ecosystem the consumer covers is `unknown` in CycloneDX `compositions` and in the SPDX annotations; the root's dependency list is `unknown`.
- A scan in which every producer ran and none was degraded carries none of this.

## Facts

- A fact declared with no serialiser is internal: it never appears in any document or in the per-cataloger fact list.
- A fact with a serialiser behaves as spec 1690 defines.
