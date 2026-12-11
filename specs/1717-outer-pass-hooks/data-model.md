# Spec 1717 data model

All types are crate-internal. None is serialised except through the C255 entries that already exist.

## `CatalogerStatus` (new, `scan_fs/catalog/inputs.rs`)

What became of a cataloger by the end of the dispatch. `finalize_all` computes it, and it is the only source of a consumer's input state.

| Variant | Meaning | Its output |
|---|---|---|
| `Ran` | finalized without loss | kept |
| `Degraded` | ran without one of its inputs | kept |
| `Lost` | registration refused, admission refused, failed, or undeclared fact | discarded |
| `Deselected` | the operator's `--catalogers` removed it | none |
| `DeselectedDegraded` | ran, but without a deselected cataloger's output | kept |

**No status:** under `--no-package-db` nothing is dispatched, so every package cataloger has no status, and a consumer reads it as "not produced".

**Inside the dispatch,** a cataloger the pilot leaves unregistered because of a flag (`go_binary` under `--no-binary-scan`, the binary tier under `--no-binary-scan=all`) is `Lost`. That is how `finalize_all` treats it today, and T006 keeps it; see `measurements/input-rule.md`. No cataloger or pass reads either one.

## `input_state(status) -> (InputState, Option<Reason>)` (new, factored out of `finalize_all`)

The one rule, used by catalogers and by passes:

| Producer status | Input state | Recorded reason |
|---|---|---|
| none (`--no-package-db`: nothing dispatched) | `NotProduced` | none |
| `Ran` (fact absent) | `NotProduced` | none |
| `Ran` (fact present) | `Present` | none |
| `Degraded` | `Present` or `NotProduced` | `input-unavailable` |
| `DeselectedDegraded` | `Present` or `NotProduced` | `input-deselected` |
| `Lost` | `Unavailable` | `input-unavailable` |
| `Deselected` | `Unavailable` | `input-deselected` |

T003's unit tests pin this table to the dispatcher's behaviour at the base commit, before the rule is factored out.

## `ComponentPassState` (new, `scan_fs/component_passes.rs`, `Place::Components`)

| Field | Resource | Type | Start? |
|---|---|---|---|
| `components` | `Components` | `Vec<ResolvedComponent>` | yes |
| `relationships` | `Relationships` | `Vec<Relationship>` | yes |
| `root`, `exclude_set`, `scan_mode` | `Root` (one resource) | borrowed | yes |
| `git_submodule_dirs` | `SubmoduleDirs` | `SubmoduleDirs` | yes |
| `cmake_links`, `cmake_compile_edges` | `CmakeEdgeInputs` | owned | yes |
| `cmake_find_coverage` | `CmakeFindCoverage` | `Option<…>` | yes |
| `cmake_build_tree_coverage` | `CmakeBuildTreeCoverage` | `Option<String>` | yes |
| `search_pairings`, `search_rewrites` | `SearchPairing` | owned | written by `cmake-search-pair` |
| `pants_go_build_files` | `PantsGoBuildFiles` | `Option<Vec<PathBuf>>`; the pass builds the `Input` from it and the status (as implemented) | yes |
| `scan_target_coord` | `ScanTargetCoord` | `Option<String>` | yes |
| `root_anchors` | `RootAnchors` | `(Vec<String>, Vec<String>)` | written by `root-anchors` |
| `failures` | (not a resource) | `Vec<CatalogFailure>` | pass entries appended |

**`save`/`restore`** are no-ops (`Saved = ()`): no component pass may fail (FR-009, `measurements/steps.md`), so `run_passes` never calls them. A unit test asserts that no pass in the list declares `may_fail`. *(Amended at T022; the plan had said each written resource would be cloned.)*

## `Input<T>` (spec 1693's, reused)

`Present(T) | NotProduced | Unavailable`. For a pass, the state holds the value. Unlike a cataloger's `ctx.inputs`, it is resolved once, before the list runs, from `CatalogerStatus` and the fact `read_all` resolved.

## `Pass::inputs()` (new default method)

`fn inputs(&self) -> &'static [CatalogerId] { &[] }`. The producers whose output the pass reads.
- **Before each pass runs,** `run_passes` looks up each declared producer's status through `input_state`, and appends the C255 entry its reason calls for: `cataloger = pass:<name>`, `input = Some(producer)`, `ecosystems = []`.
- **At admission,** a pass declaring an input it has no state field for is refused. A unit test covers this.

## C255 entries a pass adds (FR-006, FR-012)

```json
{"cataloger":"pass:pants-go-enrich","input":"pants_go","reason":"input-deselected"}
{"cataloger":"pass:pants-go-enrich","input":"pants_go","reason":"input-unavailable"}
```

One per pass and missing producer. They are ordered with the other entries as C255 already orders them.
