# Contract: compile-edge ranking after spec 1677

Extends spec 1673's `contracts/compile-edges.md` (C1–C5), which replaced its C3 with
"behaviour unchanged, comment corrected". The CLI surface is unchanged: no new flags,
annotation keys or C-rows.

## C6. The matching rule decides a fetch/search tie (conditional on US1)

Applies only if `measurements/us1-tie.md` records a "reproduced" row.

For a compile include that resolves to a name `n`:

1. If it was resolved by rule 1 or 2 and some fetch candidate (FetchContent or
   ExternalProject) is named `n`, the edge targets the fetch candidate with the
   smallest `(rank, purl)`.
2. If it was resolved by rule 3 and some package-search candidate is named `n`, the
   edge targets that search.
3. Otherwise the edge targets the candidate chosen before this spec: the smallest
   `(rank, purl)` over all candidates named `n`.

Names compare lower-cased. Rule 4 is unaffected.

**Observable checks** (in all three formats, edge parity row B1 holding):
- On each reproducing fixture, the project compiling the installed prefix's include
  has a compile edge to the search, and no compile edge to the fetch unless a rule
  1–2 include of the fetch's source exists.
- On every `c1673-*` and spec 1653 fixture, the output is byte-identical to the
  output before this spec.

## C7. Documentation (always)

The `compile_edges` ranking comment describes the code as it is and cites
`specs/1677-compile-edge-rule-rank/measurements/us1-tie.md`.
