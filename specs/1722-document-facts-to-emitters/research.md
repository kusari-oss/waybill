# Research: document facts reach the emitters (#1834, emitter side, part 1)

All measurements at `ef567b5b` (main after spec 1721).

## R1. The six facts, end to end

| Fact (channel id) | Value | Rows (key: value) | Within a scan | Across archive members today | Readers besides its rows |
|---|---|---|---|---|---|
| git submodule coverage (`git-submodule-coverage`, C222) | `SubmoduleCoverage` | `waybill:git-submodule-coverage`: `wire()` string | `KeepFirst` | sum counts, on the rendered string | — |
| CMake declared downloads (`cmake-declared-downloads`, C229) | `String` (already JSON) | `waybill:declared-downloads`: the string | `KeepFirst` | sum counts | — |
| Gradle summary (`gradle-scan-summary`) | `GradleScanSummary` | `waybill:gradle-resolution-tier`: `mixed` or the tier; `waybill:gradle-fallback-reason` when `fallback_summary` is set | `KeepFirst` | parent only, counted | — |
| Haskell summary (`haskell-parse-summary`) | `HaskellParseSummary` | `waybill:cabal-entries-skipped`: `skipped_entries`; `waybill:hpack-read-outcome` (C200) when `hpack_read` is set | `KeepFirst` | parent only, counted | `pass:project-discovery` reads `root_declared_member_dirs` and amends C200 (`amend_scope_dropped`). Each format's graph completeness reads `hpack_unread`. |
| Pants resolve parts (`pants-resolve-part`) | `ResolveSummaryPart` (`KeepAll`), merged in `read_all` into `PantsResolveSummary` | `waybill:resolve-ownership`: `as_wire_value()` (R2) | `KeepAll` | parent only, counted (the merged summary) | — |
| cargo divergences (`cargo-divergences`) | `Vec<DivergenceRecord>` | none | `KeepFirst` | parent only, counted when non-empty | the scan command's collision check (`waybill:purl-collisions-detected`) |

**The path today:**
- `read_all` resolves each fact into a `ScanDiagnostics` field.
- `scan_path_with` copies them to `ScanResult`, rendering C222 to its string on the way.
- The archive merge applies its per-field rule.
- `execute` moves the Haskell summary through `PreJoinState`.
- `ScanArtifacts` borrows the rest.
- **CycloneDX adds three hops:** `cyclonedx/mod.rs` calls a `with_*` setter per fact, `CycloneDxBuilder` holds an owned clone per fact, and `MetadataExtras` borrows each.
- **SPDX 2.3 and 3** read `ScanArtifacts` directly.

**Two facts in place of the six's fields:**
- **cargo divergences.** `divergence_records` has no other writer: `read_all` extends an empty list with the fact (`package_db/mod.rs:2162`). So the field goes whole.
- **The Pants parts.** They are merged into one summary in `read_all`, and only the summary has a row.

**Decision:** move exactly these six, as clarified. For each fact, the fact set holds a value iff today's field is `Some` (or, for divergences, non-empty). Without that, parent-only counting would change on archive scans.

## R2. A row's value is a JSON value

Measured on the committed baselines (`last_four_readers/pants-pex.*`):
- **The Pants row** is a JSON object in the SPDX 2.3 envelope's `value`: SPDX writes `as_wire_value()`.
- **CycloneDX** writes the same object's compact string (`as_wire_str()` is `as_wire_value().to_string()`).
- **Every other moved row** is a string in all three formats (`json!(string)` in SPDX).

**Decision:** a row is `(key, serde_json::Value)`.
- SPDX 2.3 and 3 put the value into their envelope as they do now (`push(out, key, value)`).
- CycloneDX writes `Value::String(s)` as `s`, and any other value as its compact `to_string()`.

This reproduces all six rows in all three formats from one declaration. FR-002 is corrected accordingly.

**Alternative rejected:** per-format row functions. That is three declarations per fact, and nothing needs it.

## R3. Rows are contiguous per fact in every format

In CycloneDX (`metadata.rs`), SPDX 2.3 (`annotations.rs`) and SPDX 3 (`v3_annotations.rs`), each fact's rows sit in one block with nothing between them:
- Haskell's two rows (C162 and its conditional C200);
- Gradle's two (the tier and its conditional fallback reason);
- one row each for Pants, C222 and C229.

**Decision:** one call per fact per format (FR-003). No fact needs a call per group.

## R4. Two declarations: the channel's and the document's

`FactDecl<T>` is the channel declaration (spec 1690): it has an id, the within-scan `Rule`, and `to_json` for #1485. 19 of the 25 are internal and never reach a document.
- **Adding rows and an across rule to `FactDecl`** would touch all 25 declarations, and give the internal ones meaningless fields.
- **Two facts need a document declaration with no channel declaration:** the merged Pants summary (derived in `read_all`) and the reader root anchors (written by a pass, R9).

**Decision:** a separate `DocumentFact<T>`, declared beside the value's type:
- `id`;
- `rows: fn(&T) -> Vec<Row>`, which returns an empty vector for a fact with no rows (divergences, the anchors);
- `across: Across<T>`.

Where a channel fact exists, its document declaration uses the same id. `read_all` resolves the channel fact by its `FactDecl` (applying the within-scan rule) and inserts the value under its `DocumentFact`. This matches the clarification: the within-scan rule lives on the channel declaration, the across rule on the document declaration.

**Alternative rejected:** a generic transfer of every untaken channel fact into the fact set. `CatalogOutputs::finish` keeps only the JSON of untaken facts, so a generic transfer would need a type-erased declaration registry. That belongs with #1485's serialised document. Until then, `read_all` takes each document fact by name: a new reader's fact adds one line there, and no field.

## R5. The fact set's storage

`Fact` boxes values as `Box<dyn Any + Send + Sync>`, which cannot be cloned. Two users need to clone:
- **The CycloneDX builder** owns clones of what it emits (`CycloneDxBuilder` has no lifetime).
- **`--split`** copies `ScanArtifacts` (`narrow` is `..self.clone()`; it borrows, so a reference clones for free).

**Decision:** `DocumentFacts` maps an id to an entry holding:
- the value as `Arc<dyn Any + Send + Sync>`;
- the type-erased across rule, captured from its `DocumentFact` at insert;
- the type-erased rows function.

`Clone` is an `Arc` clone. `get_mut` uses `Arc::get_mut`, which succeeds only while the set is unshared: the passes edit before emission clones anything. `ScanArtifacts` borrows `&'a DocumentFacts`, and the CycloneDX builder holds one clone.

**Alternatives rejected:**
- giving the builder a lifetime (a wide change for one field);
- rendering rows early (the emitters also need typed reads: Haskell's `hpack_unread`, the anchors).

## R6. The archive merge's rules, declared

**`Across<T>`:**
- **`ParentOnly`:** a member's value is dropped and counted in `summaries_not_merged`.
- **`Sum(fn(&T, &T) -> Option<T>)`:**
  - the parent has none: the member's value is taken;
  - `None`: the parent's is kept and counted.
- **`Union(fn(&mut T, T))`.**

`DocumentFacts::merge_member(&mut self, member) -> usize` applies each entry's rule and returns the count, which the merge adds to `not_merged` as today.

**Equivalence for C222.** Its wire form always has every key (`pinned`, and `skipped` with every reason in `SkipReason::ALL`). So a typed sum (add `pinned`, and each reason) gives the same wire string as `sum_counts` over the two wires. Overflow is checked in both (`checked_add`, then `None`). A unit test compares the two over generated values.

**C229** is a `String` and uses `sum_counts` itself.

## R7. Who reads and edits the facts after `read_all`

**Readers and editors:**
- `pass:project-discovery`: reads Haskell's `root_declared_member_dirs`, and amends C200 (`PreJoinState.haskell_parse_summary`, resource `HaskellParseSummary`).
- the collision check in `execute`: reads divergences.
- each format's graph completeness: reads Haskell's `hpack_unread`.
- `pass:reader-root-anchors`: writes the anchors (R9).

**Decision:** `PreJoinState` holds `document_facts: DocumentFacts`, in place of `haskell_parse_summary` (the resource is renamed `DocumentFacts`). The two passes read and write through it, and `execute` takes it back after the list. The collision check and the emitters read by declaration (`facts.get(&haskell::PARSE_SUMMARY_DOC)`).

## R8. Field counts

| Struct | At `ef567b5b` | After | Removed | Added |
|---|---|---|---|---|
| `ScanDiagnostics` | 23 | 17 | `cmake_declared_downloads`, `git_submodule_coverage`, `divergence_records`, `gradle_scan_summary`, `pants_resolve_summary`, `haskell_parse_summary` | — (the set goes on `DbScanResult`) |
| `ScanResult` | 36 | 31 | the same six (`declared_downloads` for C229) | `document_facts` |
| `ScanArtifacts` | 81 | 77 | five (divergences never reached it) | `document_facts` |

**CycloneDX's own carriers:**
- five `with_*` setters become one (`with_document_facts`);
- five builder fields become one;
- five `MetadataExtras` fields become one.

## R9. The reader root anchors

- **Who computes them:** `pass:reader-root-anchors` (spec 1720), from the components (top-level submodules) and `ScanResult`'s declared anchors. It installs them with `supplement::install_reader_root_anchors` and keeps the guard in `PreJoinState.reader_anchor_guard`.
- **Who reads them:** `supplement::current_root_anchors()`, the sorted union of the supplement's anchors and the reader's. Its four readers:
  - `cyclonedx/dependencies.rs:81`;
  - `spdx/document.rs:746`;
  - `spdx/v3_document.rs:754`;
  - `graph_completeness/mod.rs:293`.

**Decision:**
- The pass inserts `supplement::READER_ROOT_ANCHORS_DOC` (`Vec<String>`, no rows) into the fact set.
- `current_root_anchors()` becomes `root_anchors(&DocumentFacts)`: the supplement's cell, unioned with the fact, sorted and deduplicated as now.
- The four readers pass the set.
- Removed: the reader thread-local cell, `install_reader_root_anchors`, `ReaderAnchorGuard`, and `PreJoinState.reader_anchor_guard` with its resource.

The anchors never cross the archive merge, since the pass runs after it. Their across rule is `Union` anyway, for correctness if that changes.

## R10. Tests and baselines

**Already pinned byte for byte, in single scans:**

| Row | Fixture documents | Corpus documents |
|---|---|---|
| C222 | 9 | 15 |
| C229 | 5 | 0 |
| Gradle tier | 9 | 0 |
| Gradle fallback reason | 4 | 0 |
| C162 | 38 | 42 |
| C200 | 14 | 27 |
| Pants | 10 | 12 |
| `purl-collisions-detected` | 1 (`cataloger_errors/divergent`) | 0 |

Spec 1690's `catalog_facts_byte_identity.rs` pins the Haskell, Pants JVM and Gradle facts.

**Not pinned:**
- an archive member producing any moved fact (`tests/archives.rs` has none);
- `--split` documents carrying them (the Pants split suites assert values, not documents);
- the reader anchors with a supplement's anchors at once.

**Decision:** a new suite, `tests/document_facts.rs`, with baselines saved at `ef567b5b`:
1. **`archive-members`:** a parent and a tar member, each with a `.gitmodules` and a CMake declared download (C222 and C229 sum), plus member-only Gradle, Haskell, Pants and divergent cargo projects (each dropped and counted). It saves the documents and the archives INFO line (`summaries_not_merged`).
2. **`split`:** a two-subproject tree with Haskell, Pants and Gradle, under `--split`. It saves every split document.
3. **`anchors-with-supplement`:** a tree with a top-level submodule, scanned with a supplement that declares root anchors.

Each scans once. Synthetic `waybill-fixture-*` names; trees built in the test as `archives.rs` builds them.

**Unit tests:**
- C222's typed sum against `sum_counts`;
- `DocumentFacts` (insert, get, get_mut once shared fails, each across rule, presence);
- `read_all` inserting each fact iff today's field would be set.

**Not added:** a unit test of each fact's rows. The committed baselines above pin every row's text in all three formats, so it would duplicate them.

**No timing criterion.** The change adds one map lookup per fact per format and removes copies. Nothing in this part is a candidate for a slowdown, and the spec has no timing criterion.
