# Data model: document facts reach the emitters

## `DocumentFact<T>` (new, `scan_fs/catalog/facts.rs`)

How a value reaches documents: declared once, beside the value's type.

| Field | Meaning |
|---|---|
| `id: &'static str` | Unique among document facts. The same as the channel `FactDecl`'s id where one exists. |
| `rows: fn(&T) -> Vec<Row>` | The rows, in the order every format writes them. Empty for a fact with no row. |
| `across: Across<T>` | How the parent's value and an archive member's combine (R6). |

## `Row` (new)

`Row { key: &'static str, value: serde_json::Value }`.
- **SPDX 2.3 and 3** write `value` into their annotation envelope, unchanged.
- **CycloneDX** writes a `Value::String` as its string and any other value as its compact `to_string()` (R2).

## `Across<T>` (new)

| Variant | Parent has the fact | Parent lacks it | Counted in `summaries_not_merged` |
|---|---|---|---|
| `ParentOnly` | keeps its own | the member's is dropped | yes, whenever the member has it |
| `Sum(fn(&T, &T) -> Option<T>)` | the sum, or its own when `None` | takes the member's | on `None` only |
| `Union(fn(&mut T, T))` | unions the member's in | takes the member's | never |

## `DocumentFacts` (new)

The scan's document facts. It is `Clone` (each value is an `Arc`).

| Operation | Behaviour |
|---|---|
| `insert(&DocumentFact<T>, T)` | Adds or replaces. |
| `get(&DocumentFact<T>) -> Option<&T>` | Typed read. |
| `get_mut(&DocumentFact<T>) -> Option<&mut T>` | Typed edit. `None` once the set has been cloned (`Arc::get_mut`); passes edit before emission clones it. |
| `rows(&DocumentFact<T>) -> Vec<Row>` | The fact's rows, or none when it is absent. |
| `merge_member(&mut self, member: DocumentFacts) -> usize` | Applies each member entry's `Across`; returns the count to add to `summaries_not_merged`. |

**Presence rule:** a fact is in the set exactly when the field it replaces would have been `Some` (non-empty, for cargo divergences).

## The declarations

| `DocumentFact` | Value | Rows | `Across` |
|---|---|---|---|
| `git_submodule::COVERAGE_DOC` | `SubmoduleCoverage` | `waybill:git-submodule-coverage` | `Sum` (typed, equivalent to `sum_counts` on the wire form) |
| `cmake_download::DECLARED_DOWNLOADS_DOC` | `String` | `waybill:declared-downloads` | `Sum` (`sum_counts`) |
| `gradle::SCAN_SUMMARY_DOC` | `GradleScanSummary` | the tier; the fallback reason when set | `ParentOnly` |
| `haskell::PARSE_SUMMARY_DOC` | `HaskellParseSummary` | C162; C200 when set | `ParentOnly` |
| `pants::RESOLVE_SUMMARY_DOC` | `PantsResolveSummary` | `waybill:resolve-ownership` (an object) | `ParentOnly` |
| `cargo::DIVERGENCES_DOC` | `Vec<DivergenceRecord>` | none | `ParentOnly` |
| `supplement::READER_ROOT_ANCHORS_DOC` | `Vec<String>` | none | `Union` |

## Carriers

- **`DbScanResult.document_facts`:** filled by `read_all`. The six fields leave `ScanDiagnostics`.
- **`ScanResult.document_facts`:** filled by `scan_path_with`, and merged by `archive::merge` through `merge_member`. Six fields leave.
- **`PreJoinState.document_facts`:** in place of `haskell_parse_summary`. The `HaskellParseSummary` resource becomes `DocumentFacts`. `pass:project-discovery` reads and edits it; `pass:reader-root-anchors` writes the anchors. `reader_anchor_guard` and its resource go.
- **`ScanArtifacts.document_facts: &'a DocumentFacts`:** five fields leave.
- **CycloneDX:** `with_document_facts` replaces five setters, one builder field replaces five, and `MetadataExtras.document_facts` replaces five fields.

## Removed

- **Thread-local state:** the reader-root-anchors cell, `install_reader_root_anchors` and `ReaderAnchorGuard`.
- **`supplement::current_root_anchors()`:** becomes `root_anchors(&DocumentFacts)`.
