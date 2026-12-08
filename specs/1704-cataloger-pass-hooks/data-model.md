# Data model

## Pass

| Field | Meaning |
|---|---|
| `id: PassId` | Unique within a place, written `pass:<name>`; `as_str()` is the wire id used in C255, which never equals a cataloger id. |
| `place: Place` | Part 1 defines `Entries` (the central reader function) only. `Components` and `Command` arrive with their passes in parts 2 and 3. |
| `reads: &[Resource]` | Fields of the place's state it reads. |
| `writes: &[Resource]` | Fields it writes. |
| `after: &[Anchor]` | Explicit constraints: another `PassId` or a `FixedPoint`. |
| `before: &[FixedPoint]` | Fixed points it must precede. |
| `may_fail() -> bool` | Whether `run` can return an error. Default `false`; only such a pass's writes are snapshotted. |
| `run(&mut State) -> Result<(), PassError>` | The work. |

## Resource (Entries place)

`Entries` (the entry list), `Diagnostics`, `GoSignals`, `GoBinaryMainModules`, `GoBinaryCount`, `CmakeFetches`, `ScanMode`, `IncludeDev`, `Root`. Read-only inputs never appear in `writes`.

## FixedPoint

`BinaryJoin`, `ClosureJoin`, `ResolvedPhase`. Each belongs to one place.

## Order

Stable topological sort over:
- a reader after each earlier-listed writer of what it reads;
- the explicit `after` and `before` constraints.

Ties are broken by list position. Because a pass follows every earlier writer of what it reads, an anchor moves it only across passes it shares no resource with; one that would move it across a pass it shares a resource with is a cycle, and is refused (found by the unit tests, T010).

## Admission refuses

Every resource is present at the start, filled from the catalogers before any pass runs. A read is satisfied by the start or by any earlier writer.

- A cycle.
- An `after` or `before` that cannot hold in a stable order.
- An `after` naming an unknown pass, or a fixed point of another place.

## Failure

`PassError { message }`. For a pass that declares `may_fail`, the dispatcher restores the written resources from a snapshot taken before `run`, logs one WARN, and records C255 `{"cataloger": "pass:<name>", "reason": "pass-failed"}`. `Loss::Failure`, so completeness is `unknown`. An error from a pass that did not declare `may_fail` panics in debug builds.
