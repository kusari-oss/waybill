# Contract: `Cataloger` (internal, spec 1689)

> **Extended by spec 1693.** A cataloger can declare inputs from other catalogers: `specs/1693-cataloger-inputs/contracts/inputs.md`.
>
> **Superseded in part by spec 1692.** The error rules below (items naming FR-010c, and "On `Err`") are replaced by `specs/1692-cataloger-errors/contracts/errors.md`: an error has a kind and a reason, a recoverable one is recorded in the document, and a fatal one ends the scan.

Internal to `waybill-cli`. No stability promise (spec A5).

## What a cataloger provides

| Member | Contract |
|---|---|
| `id()` | Constant for the life of the process. Unique among registered catalogers. |
| `registration(ctx)` | The walker registration: patterns, callbacks, state. Called once per scan, before the walk. May fail; then the cataloger is not run and one WARN is logged. |
| `finalize(ctx, registration)` | Called once per scan, after the walk, with the same registration. Returns everything the cataloger found, or an error. |
| `phase()` | Spec 1700. `Tree` (the default): finalized after the walk, as above. `Resolved`: finalized by `dispatch::run_resolved` once the components it depends on exist, with them in `ctx.resolved`; it returns components and facts only. Listed for the other phase, it is not run and is recorded as `registration-failed`. See `specs/1700-file-tier-archive-catalogers/contracts/file-tier-and-descent.md`. |

## What a cataloger may do
- Read files under `ctx.root`, honouring `ctx.exclude_set` where it walks or reads on its own.
- Read any field of the context.
- Return any combination of kinds; kinds it does not mention are empty.

## What a cataloger may not do
- Read another cataloger's output or state (follow-up: declared inputs, slice 2).
- Write to shared state other than its own registration's state during the walk.
- Set or learn its identifier in the output: the dispatcher stamps it.
- In this slice: read an environment variable that the scan command set from a flag (FR-005).
- In this slice: return an error from a built-in cataloger (FR-010c). An error discards the cataloger's results with only a log line, which Principle X does not accept for a real reader; a built-in may fail once errors are recorded in the document (slice 2).

## What the dispatcher guarantees
1. `registration` is called for every cataloger in list order, at its pinned place among existing registrations if it has one, otherwise after them.
2. One walk runs over all registrations.
3. `finalize` is called for every successfully registered cataloger, in list order.
4. On `Err`: one `WARN` with `cataloger` and `error` fields; the cataloger has no output; the scan continues.
5. Entries reach `read_all`'s `out` at the cataloger's pinned position if it has one, otherwise after every pinned reader and before the cross-reader passes, in list order, in the order the cataloger returned them.
6. Claims are merged into the non-OS claimed sets before `maven::finalize` and `go_binary::finalize` run.
7. Components and relationships are returned on `DbScanResult`, unchanged and in order.

## Adding a reader of this kind
1. Implement `Cataloger` in the reader's module.
2. Add it to `BUILTIN_CATALOGERS`.

No edit to `read_all`, `run_shared_walker_pilot` or `SharedPilotOutput`.
