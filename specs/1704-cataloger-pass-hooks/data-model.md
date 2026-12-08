# Data model

## Pass

| Field | Meaning |
|---|---|
| `id: PassId` | Unique within a place; `as_str()` is the wire id used in C255. |
| `place: Place` | `Entries` (central reader function), `Components` (scan's outer function), or `Command` (scan command). Part 1 uses `Entries` only. |
| `reads: &[Resource]` | Fields of the place's state it reads. |
| `writes: &[Resource]` | Fields it writes. |
| `after: &[Anchor]` | Explicit constraints: another `PassId` or a `FixedPoint`. |
| `before: &[FixedPoint]` | Fixed points it must precede. |
| `run(&mut State) -> Result<(), PassError>` | The work. |

## Resource (Entries place)

`Entries` (the entry list), `Diagnostics`, `GoSignals`, `GoBinaryMainModules`, `GoBinaryCount`, `CmakeFetches`, `ScanMode`, `IncludeDev`, `Root`. Read-only inputs never appear in `writes`.

## FixedPoint

`BinaryJoin`, `ClosureJoin`, `ResolvedPhase`. Each belongs to one place.

## Order

Stable topological sort over:
- a reader after each earlier-listed writer of what it reads;
- the explicit `after` and `before` constraints.

Ties are broken by list position.

## Admission refuses

- A cycle.
- A read satisfied only by a later-listed writer, with no `after` that orders it.
- An `after` naming an unknown pass, or a fixed point of another place.

## Failure

`PassError { message }`. The dispatcher restores the written resources from a snapshot taken before `run`, logs one WARN, and records C255 `{"cataloger": <pass id>, "reason": "pass-failed"}`. `Loss::Failure`, so completeness is `unknown`.
