# Data model: spec 1677

No new persisted or emitted data. There's no new annotation key, C-row or CLI flag.
The conditional change (R4) reshapes two in-process values.

## RuleKind (new, conditional)

| Value | Produced by resolver rule | Meaning |
|---|---|---|
| `Fetch` | 1 (`_deps/<n>-src`), 2 (ExternalProject source dir) | the include is a fetched source tree |
| `Search` | 3 (`<prefix>/include` of a `<Name>_DIR`) | the include is a package search's install prefix |

Rule 4 (git submodule) keeps resolving to `Target::Purl` and has no kind.

## Target (changed, conditional)

`Target::Name(String)` → `Target::Name(String, RuleKind)`. `Target::Purl(String)` is
unchanged. `Resolver::resolve`/`resolve_noting` signatures are unchanged.

## Candidate lookup in `compile_edges` (changed, conditional)

| Map | Key | Value | Order |
|---|---|---|---|
| `by_kind` (new) | `(lower-cased name, RuleKind)` | `(rank, purl, entry index)` | min `(rank, purl, index)` within the kind |
| `by_name` (today's, unchanged) | lower-cased name | `(rank, purl, entry index)` | min over all candidates |

The candidate's kind is `Fetch` for `cmake-fetchcontent*` and
`cmake-externalproject`, and `Search` for `cmake-find-package`.

Lookup for `Target::Name(n, k)` is `by_kind[(n, k)]`, else `by_name[n]` (FR-005).
Invariant: when a name has candidates of only one kind, the result equals today's,
which is the structural half of FR-006.

## US1 record row (measurement)

| Field | Values |
|---|---|
| shape | `fc-wrapper`, `ep-case` |
| layout | `same`, `split` |
| CMake | 3.31.6, 4.4.5 |
| components carrying the name | list of PURLs |
| include → rule → target (current) | per include |
| target the rule identifies | PURL |
| variant differs? | none / edges / annotations (C245 `basis`) |
| verdict | reproduced / invisible / unreachable (+ preventing rule) |
