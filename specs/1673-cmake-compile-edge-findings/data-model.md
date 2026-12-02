# Data model: spec 1673

All state is in process per scan. Nothing new persists.

## Compile edge (existing, spec 1653 US3)

| Field | Meaning |
|---|---|
| `from` | Owner of the compiling unit's directory (`OwnerIndex::owner_of`) |
| `to` | Component PURL. **US1:** must be a PURL in the final component set |
| `provenance.data_type` | `cmake-compile-include` |
| `provenance.source` | Owner file, relative to the scan root |

**Invariant (FR-004):** `to` ∈ emitted components, in all three formats.

## Search rewrite (new, US1, only if reproduced)

`SearchRewrites`: a map from `removed search PURL` to the **set** of
absorbing PURLs, returned by `cmake_search_pair::pair` alongside the existing
`Vec<Pairing>`. It is a set rather than an `Option` because one installed name
can have several records, and pairing absorbs the search into each, as
`Pairing` already does.

- Pairing cases 1–3 (installed record, submodule, in-tree project) give
  their targets.
- Case 4 (built in-tree, no component) gives the empty set.
- `attach_compile` emits an edge to each mapped PURL still present. With an
  empty set, or no target present in `components`, the edge is dropped and
  counted.

## Build-root set (new, US2)

`BTreeSet<PathBuf>`: the canonical `root` of every `BuildEvidence.dirs` entry
(every directory whose `CMakeCache.txt` the scan read, sub-builds included). It is
held by `Resolver` and consulted by rule 3 only.

**Rule 3 (amended):** for each `<Name>_DIR`, walk `ancestors().skip(1).take(3)`,
**skipping** a candidate in the build-root set. The first remaining candidate whose
`include/` encloses the path counts, with the deepest prefix winning and ties
unresolved, as before.

## Name ranking (existing, US3)

`by_name: lowercased entry name → (rank, PURL, index)`, lowest wins.

- Today: FetchContent = 0, ExternalProject = 1, find-package = 1 (`.min(1)`).
- If US3 reproduces: FetchContent = ExternalProject = 0, find-package = 1.
- If it does not: ranks unchanged, and the comment is corrected.

## Measurement record (per story)

| Field | Content |
|---|---|
| Date, host, CMake version, generator | as run |
| Fixture | path, and the probe configuration that produced it |
| `main` output | the edges / components / C246 counts that decide the verdict |
| Verdict | `reproduced` or `not reproduced`, with the deciding rows |
| Follow-up | the fix's mutation test, or "fixture kept as regression test" |

## C246 delta

| Key | Added when | Meaning |
|---|---|---|
| `compile-edges-dropped` | US1 reproduces | Compile edges whose target no component stands for after pairing |
| `build-root-prefixes-skipped` | US2 reproduces | Distinct include directories whose only rule-3 match was a build-root prefix, and which were therefore treated as the project's own (Principle X) |

Every other C246 key is unchanged.
