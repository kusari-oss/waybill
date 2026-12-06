# Contract: path claims between catalogers

Internal interface, no stability promise. Extends `specs/1689-cataloger-trait/contracts/cataloger.md` and `specs/1693-cataloger-inputs/contracts/inputs.md`.

## Producing

1. A cataloger that returns claims declares their kind in `claims()`: `Os` (files an installed OS package owns) or `Other`.
2. It returns them with `CatalogOutput::with_os_claims` or `with_claims`. Returning none is always allowed.
3. An output with claims of a kind its cataloger did not declare is discarded whole: one WARN, C255 `undeclared-fact`, the cataloger counts as lost.
4. A cataloger that fails contributes no claims.

## Reading

5. A cataloger that declares `reads_claims()` finds in `ctx.claims` the union of the claims, of both kinds, of every cataloger that finalized before it and was not lost.
6. Any other cataloger finds `ctx.claims` empty.
7. A claims reader always runs. It cannot tell an empty union from a lost producer; the document can.

## Order

8. List order is run order. Nothing is reordered.
9. `admit` rejects a claims reader that is listed before a cataloger that declares claims: one WARN, C255 `registration-failed`, not run.

## Lost producers

10. For each cataloger listed before a claims reader that declares claims and is lost (failed, rejected, or not registered) or degraded, the dispatcher records `{cataloger: <reader>, input: <producer>, reason: input-unavailable}`, once per pair. The reader then counts as degraded (spec 1693).
11. A cataloger that is not in the list at all is not a lost producer.

## After dispatch

12. `CatalogOutputs::take_claims()` returns the OS union and the union of all claims. The OS union is a subset of the other.
13. `read_all` assigns them to `os_claimed_paths` / `os_claimed_inodes` and `claimed_paths` / `claimed_inodes`. No other code adds to those four fields.

## Read errors (FR-017, FR-018)

14. An OS-package cataloger whose database is absent returns `Ok` with nothing.
15. One whose database exists and cannot be read returns `CatalogError::recoverable(Reason::UnreadableInput, ..).at(<database path>)`.
