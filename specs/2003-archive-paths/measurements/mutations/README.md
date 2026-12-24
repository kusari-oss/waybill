# Mutations (spec 2003)

`run.py OUT [ID ...]` applies each mutation in `mutations.py`, runs its tests (`--lib --bins --test it`, filtered), and reverts with a copy. Results are in `results.tsv`. All 12 were killed.

The first run had two mutations that tested nothing, and both were rewritten and run again (`X1`, `X2` rows):
- `X1` borrowed a temporary in `for_member` and never compiled. It now replaces the scan command's `patterns_only()` with an empty set.
- `X2` kept the literals in `literal_paths` only, so it survived. `ExclusionSet::is_empty` reads `entries`, so the walker never consulted `literal_paths`. It now returns the whole set.
