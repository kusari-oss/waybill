# Contract: the scan command's passes after the closure join

## What a scan observes (unchanged)

For every scan, against the base commit `d94b93ab`:

1. **Documents.** All three formats are byte-identical (SC-002). No C255 or C105 change is predicted (research R5).
2. **Scan-ending cases** (SC-003). Each prints `Error: <message>` to stderr, exits 1 and writes no document:

   | Case | Message source |
   |---|---|
   | `--nix-closure --nix-closure-require-root-contents`, root contents unread | `closure_root_contents_verdict` |
   | `--root-cpe` with no named subject | `apply_root_cpes` (`--root-cpe: this scan has no named subject …`) |
   | `--root-cpe` with a subject outside the component set | `apply_root_cpes` (defensive) |
   | a fatal resolved-phase cataloger error | the `CatalogError`'s message (unreachable from a scan; unit-tested) |

3. **`--fail-on-lost-reader`.** Every document is written, then the scan exits 3 when the final failure list holds a failure or a known gap (spec 1698).
4. **Logs.** Every INFO and WARN line keeps its text, payload and condition, compared as a sorted multiset. Three INFO lines are emitted later than today (research R8). The `owner_census` DEBUG events are unchanged.
5. **The stub `nix`.** Under `--nix-closure`, its call log is identical: the same calls in the same order.

## What a maintainer or plugin author sees

- `execute` runs `admit(&command_passes::list())` once; a refused built-in list panics. It then runs `run_passes`, applying `?` to the result, and calls none of the 24 passes by name (SC-001).
- **A pass at `Place::Command`:**
  - declares what it reads and writes from `CommandState`'s resources;
  - may anchor `after` a pass or a point (`ClosureJoin`, `ResolvedPhase`), or `before` a point;
  - may return `PassError::fatal` to end the scan, or `PassError::recoverable` only if it declares `may_fail`.
- **Points.** `ClosureJoin` is first: every listed pass runs after the closure's components and edges are in the lists. `ResolvedPhase` marks where the file tier runs: a pass declared `before` it does not see file-tier components, and one listed after `resolved-phase` does.
- **No cataloger inputs at this place yet** (`INPUTS = []`). Part 3b's closure-join pass will declare `nix_closure`.
- **`run_passes` at every place** returns `Result<(), PassError>`. A fatal error from any place ends the scan through that place's error type (data model).
