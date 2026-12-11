# Contract: the joined-entries stage

## The list

`JOINED_ENTRY_PASSES` at `Place::JoinedEntries`, in this order (research R1):

```
Point(BinaryJoin)
binary-join            declares binary;          after Point(BinaryJoin)
installed-lib-resolve  declares installed-lib
library-identity
library-fingerprints
file-package-owners
therock-join
join-bundled
owned-binaries
vendored-owners
therock-sysdeps-owners
contain-listed
licence-attach         declares licence_files
archive-entries
```

## Admission and running

- `scan_path_with` calls `admit(&joined_entry_passes::list())`. A refused built-in list panics, as in parts 1 and 2a; a unit test admits the built-in list.
- `scan_path_with` calls `run_passes(&order, &mut state, &mut cataloger_failures)` once, where the binary tier's entries used to join, and then computes the stage summaries from the state.
- `scan_path_with` names none of the 13 passes' functions (`tests/cataloger_reachability.rs`, with the base commit's call lines as the control).
- No pass is `may_fail`, and a unit test asserts it.

## A plugin's view

A pass added at this place:
- may read any resource in `START` or written by an earlier pass;
- may declare a cataloger in `INPUTS`; any other is refused at admission (`UnknownInput`);
- may be ordered `before: [BinaryJoin]`. Listed before the point, it then runs on the readers' entries before the binary tier's entries join. Listed after a pass that writes what it reads, that anchor is a cycle and admission refuses it, as spec 1704 established.

## Recording

`run_passes` records, before each pass, one C255 entry per declared input whose status calls for one (`inputs::input_state`). Only the three declaring passes can produce entries:

```json
{"cataloger":"pass:binary-join","input":"binary","reason":"input-deselected"}
{"cataloger":"pass:installed-lib-resolve","input":"installed-lib","reason":"input-unavailable"}
{"cataloger":"pass:licence-attach","input":"licence_files","reason":"input-deselected"}
```

A kept-out producer (`KeptOut`) and a scan with no dispatch (no status) record nothing.

## Kept out

`finalize_all`, for a cataloger it was given but that is not registered:
1. in `ctx.deselected`: `Deselected`, and the cataloger's own `deselected` entry (unchanged);
2. else if `ctx.flags.kept_out_by(c)` is `Some`: `KeptOut`, recording nothing;
3. else `Lost` (unchanged).

`build_pilot_registry` does not register a cataloger for which `ctx.flags.kept_out_by(c)` is `Some`. That is the only gate.
