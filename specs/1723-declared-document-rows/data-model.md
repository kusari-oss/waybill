# Data model: every reader document row is declared

Extends spec 1722's data model. All types are internal (`pub(crate)`).

## DocumentFact<T> (`scan_fs/catalog/facts.rs`)

| Field | Type | New here | Meaning |
|---|---|---|---|
| `id` | `&'static str` | — | The fact's id; the channel `FactDecl`'s where one exists. |
| `keys` | `&'static [&'static str]` | **yes** | Every row key `rows` can produce. Empty for a fact with no row. The key audit checks these against the catalog (R7). |
| `rows` | `fn(&T) -> Vec<Row>` | — | The rows, in the order every format writes them. |
| `across` | `Across<T>` | gains `Drop` | The archive rule. |
| `rebase` | `Option<fn(&mut T, &dyn Fn(&Path) -> PathBuf)>` | **yes** | Moves a member value's paths under the archive's mount before its rule applies. Only the Go toolchains set it (R4). |

**Validation:**
- Every row a fact produces has a key in `keys`: a `debug_assert` in `rows`, and the per-fact unit tests.
- Every key in `keys` has a catalog row of document scope (the audit).

## Across<T>

| Variant | Member value | Counted in `summaries_not_merged` |
|---|---|---|
| `ParentOnly` | dropped | yes |
| `Sum(fn(&T, &T) -> Option<T>)` | added; the parent's kept when `None` | when `None` |
| `Union(fn(&T, &T) -> T)` | combined | no |
| **`Drop`** (new) | dropped | **no** |

## DocumentFacts

New methods:
- **`rows_keyed(&decl, key) -> Vec<Row>`:** the fact's rows with that key. For an emitter that writes one fact's rows in two places (cache warming, R3).
- **`remove(&decl) -> Option<T>`:** removes a fact. Used for the Maven coordinate's suppression (R5). `None` when absent or once the set has been cloned, as `get_mut`.
- **`merge_member(member, rebase: &dyn Fn(&Path) -> PathBuf) -> usize`:** applies each member fact's `rebase`, then its rule. Returns the count for `summaries_not_merged`, as before.

## The declared list

`DECLARED_DOCUMENT_FACTS: &[&'static dyn Declared]`, where `Declared` exposes `id()` and `keys()`. It lists all 19:
- spec 1722's seven: C222, C229, the Gradle, Haskell and Pants summaries, cargo divergences, the reader root anchors;
- this part's twelve.

## The twelve facts

| Declaration (beside its type) | `T` | `keys` | `across` | `rebase` |
|---|---|---|---|---|
| `cmake::fetches::FETCH_COVERAGE_DOC` | `String` | C231 | `Sum(sum_counts)` | — |
| `cmake::build_tree::COVERAGE_DOC` | `String` | C246 | `Sum(sum_counts)` | — |
| `cmake::searches::FIND_COVERAGE_DOC` | `FindCoverage` | C237 | `Sum(typed, = sum_counts over wire)` | — |
| `golang::GO_MOD_WHY_DOC` | `GoModWhyStatus` | C195, C196 | `ParentOnly` | — |
| `golang::TRANSITIVE_COVERAGE_DOC` | `GoTransitiveCoverage` | C110, C111 | `ParentOnly` | — |
| `golang::FALLBACK_COUNT_DOC` | `usize` | C117 | `ParentOnly` | — |
| `golang::CACHE_WARMING_DOC` | `CacheWarmingResult` | C119, C118 | `ParentOnly` | — |
| `golang::WORKSPACE_MODE_DOC` | `WorkspaceMode` | C112 | `ParentOnly` | — |
| `golang::TOOLCHAINS_DOC` | `Vec<PathBuf>` | C136 | `Union(sorted, deduplicated)` | each path through the mapping |
| `os_release::MISSING_FIELDS_DOC` | `Vec<String>` | C22 | `Drop` | — |
| `helm::EXTRACTION_MODE_DOC` | `HelmExtractionMode` | C123 | `ParentOnly` | — |
| `maven::SCAN_TARGET_COORD_DOC` | `ScanTargetCoord` | none | `ParentOnly` | — |

Module paths are indicative; each declaration sits beside its value's type. The `golang` declarations are placed where their types are defined.

## Catalog (`docs/reference/sbom-format-mapping.md`, `parity/catalog.rs`, `parity/extractors/mod.rs`)

- **`Scope`** (new enum, `parity::catalog`): `Component`, `Document`, `Relationship`. It parses from the catalog's last column: `component`, `document`, `relationship`.
- **`CatalogRow`** gains `scope: Option<Scope>`. *(Changed at implementation:* `sbom parity-check` parses the catalog at runtime, so a missing or unknown scope parses as `None` rather than panicking. A unit test fails when any row has none, so the gate still fails closed.)
- **`ParityExtractor`** gains `scope: Scope`.

**Invariants:**
- for every row id, `CatalogRow.scope == ParityExtractor.scope`;
- every CycloneDX extractor that reads a `waybill:` property reads it only at that scope.

## Fields removed

**The carriers:**
- **`ScanDiagnostics`:** eleven fields, all but `go_graph_completeness*`, `scan_ambiguities` and the three pass inputs (`git_submodule_dirs`, `cmake_links`, `cmake_compile_edges`).
- **`DbScanResult`:** `scan_target_coord`.
- **`ScanResult`:** twelve fields.
- **`ScanArtifacts`:** twelve fields.

**The passes' states:**
- **`ComponentPassState`:** `cmake_find_coverage`, `cmake_build_tree_coverage` and the coordinate; it gains `document_facts`.
- **`PreJoinState` and `CommandState`:** `scan_target_coord`.

**CycloneDX:** the builder and `MetadataExtras` lose eleven fields and eleven setters (the coordinate's path there is measured at T001).

Exact before and after counts are recorded in `measurements/fields.md` (SC-001).
