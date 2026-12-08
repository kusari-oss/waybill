# Contract: a pass

**A pass edits what several catalogers produced.** It is not a cataloger: it finds nothing, and operators cannot select it.

## Declaring one

A `static` implementing `Pass`, listed in its place's list (`ENTRY_PASSES` in part 1) in the position it should take when nothing else orders it. It states:
- `id`;
- `reads` and `writes`, as `Resource`s of its place's state;
- `after` and `before`, with other passes or a `FixedPoint`, only where the resources do not already order it.

## What the scan guarantees

- **Order:** it runs after every listed pass that writes what it reads, and after everything in `after`; and before everything in `before`. An anchor can move a pass only across passes it shares no resource with. Across one it does share a resource with, the listed order is the data flow, and an anchor that contradicts it is refused as a cycle. So passes are listed where they run, and their anchors check that placement.
- **No overreach:** it sees its place's state and nothing else. It does not read the catalog or the environment.
- **Missing input:** when a cataloger it depends on found nothing, failed, or was deselected, it sees that cataloger's value as empty, and it runs.
- **Failure:** a pass that can fail declares `may_fail`. If it returns an error, its writes are undone, one WARN is logged, and C255 records `pass-failed` with its id (`pass:<name>`). The scan continues, and completeness is `unknown`.

## What admission refuses

Each is refused with a message naming the passes involved; a built-in list that fails admission fails a unit test:
- a cycle;
- an `after` or `before` that cannot hold (every resource is present at the start, so a read never needs one by itself);
- an unknown id in `after`;
- a fixed point of another place.

## Documents

No document changes when passes move. C255's reason list gains `pass-failed`, which appears only when a pass fails; no built-in pass can fail today.
