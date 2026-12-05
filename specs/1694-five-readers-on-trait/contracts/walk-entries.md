# Contract: entries produced during the walk

## A cataloger

- May push entries from its walk callbacks with `ctx.push(<its own id>, entry)`.
- Returns from `finalize` only what it produces after the walk; it does not return the pushed entries again.
- Reads its configuration from the context it is given at `registration` and `finalize`, never from a variable a flag or `scan_path` sets.

## The dispatcher

- Puts a cataloger's pushed entries in front of the entries its `finalize` returns, in the order the walk collected them.
- Treats them as the cataloger's output: stamped with its identifier, taken at its pinned position, and discarded with the rest when the cataloger fails or returns an undeclared fact.
- Leaves entries pushed under an identifier that is not a cataloger's where they are, for the caller.

## Unchanged

- The walk's per-reader counts (`repo report`) still include pushed entries.
- No document, flag, environment variable or log line's text.
