# Research: every reader document row is declared (#1834, #1835's catalog half)

All measurements at `c0b2bb3d` (main after spec 1722).

## R1. The facts, end to end

**Twelve facts, not eleven.** The Maven scan-target coordinate is a reader fact with no row. It reaches documents through root selection, and #1834 names it as a side channel ("a root override"), as spec 1722 moved cargo divergences. The spec's Context is amended.

| Fact | Value today | Rows (catalog row: key) | Written by | Archive rule today | Readers besides its rows | Committed pins |
|---|---|---|---|---|---|---|
| CMake fetch coverage | `Option<String>` (wire JSON) | C231 `waybill:cmake-fetch-coverage` | `read_all`, from `cmake::FETCHES` after the entry passes | sum counts | — | 17 files |
| CMake build-tree coverage | `Option<String>` | C246 `waybill:cmake-build-tree-coverage` | `read_all`; edited by a component pass (C246 `compile-edges`, `compile-edges-dropped`) | sum counts | — | **0** |
| CMake find coverage | `Option<FindCoverage>`, rendered to `Option<String>` (`wire()`) in `scan_path_with` | C237 `waybill:cmake-find-coverage` | `read_all`; edited by `cmake_search_pair::pair` (component pass) | sum counts (on the wire form) | — | 9 files |
| `go mod why` status | `Option<GoModWhyStatus>` | C195 `waybill:go-mod-why`, C196 `waybill:go-mod-why-reason` (when `reason` is set) | `pass:go-mod-why` (an entry pass) | parent only, counted | — | 21 files, 9 corpus |
| Go transitive coverage | `Option<GoTransitiveCoverage>` | C110 `waybill:go-transitive-coverage`, C111 `…-reason` (when not complete) | Go reader → `golang::SIGNALS` → `read_all` | parent only, counted | — | 21, 9 |
| go.sum fallback count | `Option<usize>` (`gosum_fallback_count`, then `go_transitive_fallback_count`) | C117 `waybill:go-transitive-fallback-count` | as above | parent only, counted | the scan command's cache-warming advisory log | 21, 9 |
| Go cache warming | `Option<CacheWarmingResult>` | C119 `waybill:go-cache-warming-failed` (when a workspace failed), C118 `waybill:go-cache-warming-mode`, **at two positions** (R3) | as above | parent only, counted | — | C118: 21, 9. C119: **0** |
| Go workspace mode | `Option<WorkspaceMode>` | C112 `waybill:go-workspace-mode` (`Detected` or `Malformed`; `Absent` writes nothing) | as above | parent only, counted | — | **0** |
| Go toolchains | `Option<Vec<PathBuf>>` | C136 `waybill:go-toolchain-detected` | as above | **union, each member path moved under the archive's mount** (R4) | — | **0** |
| os-release missing fields | `Vec<String>` | C22 `waybill:os-release-missing-fields` (when non-empty) | `read_all` (`record_missing_os_release_field`, two calls) | **dropped, not counted** (R4) | — | 349, 81 |
| Helm extraction mode | `Option<HelmExtractionMode>` | C123 `waybill:image-extraction-completeness` | Helm → `helm::EXTRACTION_MODE` → `read_all` | parent only, counted | — | 4 files |
| Maven scan-target coordinate | `Option<ScanTargetCoord>` on `DbScanResult` (not the diagnostics) | none | Maven → `maven::SCAN_TARGET_COORD` → `read_all`; **removed** by the component pass that suppresses it when a Maven main module covers it (`scan_fs/mod.rs:2120`) | parent only, counted | root selection (pre-join, command passes, the scan command, the emitters), the orphan classifier, OpenVEX | to measure (R11) |

All twelve keys exist in the catalog, each with document scope.

**The path today:** `ScanDiagnostics` (or `DbScanResult`) → `scan_path_with` locals → `ScanResult` → the archive merge's per-field rule → `scan_cmd` destructure → `ScanArtifacts`. CycloneDX adds a `with_*` setter, a builder field and a `MetadataExtras` field per fact. SPDX 2.3 and 3 read `ScanArtifacts`. The pre-join and command states hold the Maven coordinate as a field.

## R2. Where "reader-origin" ends

`ScanResult` also carries document values that are not in this part. Each is computed by a pass, the dispatcher, the archive descent or an operator flag, not produced by a reader:

| Value | Row | Computed by |
|---|---|---|
| `installed_library_coverage` | C225 | the joined-entry passes (spec 1718) |
| `bundled_source_trees` | C228 | the summary after the joined-entry passes |
| `python_owned_binaries` | C230 | the joined-entry passes |
| `licence_coverage` | C264 | `pass:licence-attach`, with Homebrew's counts folded in |
| `binary_test_inputs_skipped`, `inventory_evidence`, `unresolved_declared_dep_count` | C223, E1's input, C159 | summaries and edge resolution in `scan_path_with` |
| `cross_ecosystem_edges_report` | C139 | milestone 218's pass |
| `cataloger_failures` | C255 | the dispatcher and `run_passes` |
| `archives` | C252 | the archive descent |
| `no_binary_scan_mode` | C153 | the operator's flag |

**Decision:** a fact is reader-origin when a cataloger produces it, directly or as an internal fact `read_all` resolves, or when `read_all` or an entry pass writes it. A later pass may edit it. The table above stays out, as #1834 allows ("facts computed by generic passes can move later").

**Also out (spec Context item 4):** `go_graph_completeness` and `go_graph_completeness_reason`, written and never read, and `scan_ambiguities`, which no emitter reads. None is a document fact today.

## R3. Rows are contiguous, except cache warming's

**Measured in all three emitters** (`cyclonedx/metadata.rs`, `spdx/annotations.rs`, `spdx/v3_annotations.rs`):
- **Contiguous per fact:** every fact's rows are one block, `go mod why`'s two and the transitive coverage's two included.
- **The exception:** cache warming. C119 is written early and C118 later, with other rows between (C121, C136, C140, C244, C139 in CycloneDX), in all three formats.

**Decision:** a fact declares all its rows in one function. An emitter that writes a fact's rows in more than one place selects them by key: `DocumentFacts::rows_keyed(&decl, key)`.

**Rejected:**
- **Two declarations over one value.** The value would be inserted twice, and a parent-only member value counted twice in `summaries_not_merged` (FR-008).
- **A list of row functions per fact.** It changes spec 1722's seven declarations for one fact's sake.

## R4. Two archive behaviours `Across` lacks

1. **Dropped, not counted** (os-release; clarified). `Across::Drop`: the member's value is discarded and not counted. The merge's comment gives the reason: a scan reads `/etc/os-release` at its root only, so the fields are missing in every member that is not an image.
2. **A union of paths moved under the archive's mount** (the Go toolchains). The merge maps each member path through `Mount::path` before the union. `Across::Union(fn(&T, &T) -> T)` sees no mount.

   **Decision:** `DocumentFact` gains `rebase: Option<fn(&mut T, &dyn Fn(&Path) -> PathBuf)>`, applied to a member's value before its rule, and `merge_member` takes the path mapping. Only the Go toolchains set it.

   **Alternatives rejected:**
   - `Across::UnionPaths`: it would tie path moving to one rule. A `Sum` or a `Drop` of a value holding paths would then need its own.
   - Giving `facts.rs` the `Mount` type: `catalog` would depend on `archive`, for one function.

## R5. Values a pass writes or edits go through the set

| Value | Today | Through the set |
|---|---|---|
| `go mod why` status | `pass:go-mod-why` writes `s.diagnostics.go_mod_why` | `EntryPassState` carries the set; the pass inserts when its status is `Some`. |
| build-tree coverage | the component pass edits `ComponentPassState.cmake_build_tree_coverage` (a JSON string) | `ComponentPassState` carries the set, as `PreJoinState` does since spec 1722; `get_mut` |
| find coverage | `cmake_search_pair::pair` edits `ComponentPassState.cmake_find_coverage` (typed) | typed `DocumentFact<FindCoverage>`; `get_mut` |
| Maven coordinate | the suppression sets `scan_target_coord` to `None` | `DocumentFacts::remove(&decl)` (new) |

**The find coverage stays typed.** Its rows render `wire()`, empty when `wire()` is `None`. Its archive `Sum` is a typed field-wise sum, tested equal to `sum_counts` over the wire form, as spec 1722 did for C222. Presence is as today: `read_all` inserts it only when a search was read (`finds.read > 0`). The merge's `counts` already added nothing for an absent value.

**Rejected:** inserting the find and build-tree coverages only after the component passes. It works, but then two passes edit a fact outside the set while FR-004 says they go through it, and the two cases would be the only exceptions.

## R6. The Go signals are five facts

`golang::SIGNALS` is one internal fact. Today `read_all` copies five of its parts into five fields, each with its own archive rule (four parent-only, one union).

**Decision:** five `DocumentFact`s, inserted where `read_all` copies them today:
- the transitive coverage;
- the fallback count;
- cache warming;
- the workspace mode;
- the toolchains.

One fact per field keeps `summaries_not_merged` counting exactly as today: one per parent-only value a member produced. They have no channel `FactDecl` of their own; `SIGNALS` stays the channel fact. The same holds for the three CMake coverages (from `cmake::FETCHES`) and the os-release fields, which `read_all` writes itself.

**Presence:** each is present iff today's field is `Some`. The workspace mode is present when the reader set it, `Absent` included, as today; its rows are empty for `Absent`. The os-release fields are present iff non-empty.

## R7. The key audit

**Decision:** declare the keys, list the facts, and check both against the catalog.
- **Declared keys.** Each `DocumentFact` gains `keys: &'static [&'static str]`: every key its rows can use, constants where the emitters use constants. `rows` (and `rows_keyed`) `debug_assert`s that each row's key is declared. Spec 1722's seven declarations gain their keys. Those with no row (cargo divergences, the reader root anchors, the Maven coordinate) declare none.
- **One list.** `DECLARED_DOCUMENT_FACTS: &[&dyn Declared]` in `catalog/facts.rs` lists every document fact, by id and keys.
- **Unit test, the catalog.** Every listed key has a catalog row of document scope (FR-006). It parses the catalog with `parity::catalog::parse_mapping_doc`, in the lib target, beside the existing gate that requires extractors for catalog rows.
- **Unit test, the list.** Every `static …: DocumentFact<` outside a `#[cfg(test)]` module in `waybill-cli/src` is in the list, by id, so a new declaration that is not listed fails.
- **Per-fact unit tests.** For each moved fact, a constructed value gives its rows: keys and the text the emitters write today. This also covers FR-009's facts that no test can produce.

**Alternative rejected:** probing keys by calling `rows` on sample values. A row written only for some values could be missed.

## R8. The catalog's scope

**Measured:**
- **The rows.** The catalog and the extractor registry (`parity/extractors/mod.rs`) list the same 283 rows: 16 A, 4 B, 254 C, 2 D, 1 E, 1 F, 4 G, 1 H.
- **Extractor scope today.** 250 C rows have macro-generated extractors whose argument is `component` (167) or `document` (83). Four C rows have hand-written ones: C23, C185, C208, C263.
- **The other sections:**
  - A (native component fields) and D (evidence) are component rows;
  - B (relationships) are relationship rows;
  - E (compositions), F (vulnerabilities) and G (the document envelope) are document rows;
  - H1 (nested component representation) is read at implementation.

**Decision:**
- **The catalog column.** Every table holding catalog rows gains a last column, `Scope`: `component`, `document` or `relationship`. It is last so the parser's positions for id, label and the three locations do not move. `CatalogRow` gains `scope: Scope`, and parsing fails on a missing or unknown scope (SC-004: every row has exactly one). *(Changed at implementation:* `scope: Option<Scope>`, with a unit test requiring every row to have one, because `sbom parity-check` parses the catalog at runtime and must not panic.)
- **The registry field.** `ParityExtractor` gains `scope: Scope`:
  - for macro rows, the macro's argument;
  - for the rest, from their section or by reading the extractor.
- **Two tests:**
  - **Catalog against registry:** each row's catalog scope equals its registry scope.
  - **Registry against behaviour:** every row whose label is one exact backticked `waybill:` key is probed with a document holding the key once at document level and once on a component. It must read the key only at its registry scope. A prefix row (C23, `waybill:trace-integrity-*`) is probed with each of its sub-keys, or excluded with the reason recorded in `scope.tsv`.

  So a scope cannot drift between the catalog, the declared extractor and what the extractor does.

**Alternatives rejected:**
- **Inferring scope from the location text** ("document-scope", `/components/`). The text is prose, and #1835 asks for scope recorded as data.
- **A separate scope table.** It is one more file to keep in step with the catalog, which a column cannot fall out of.

## R9. The CycloneDX path

As in spec 1722, `MetadataExtras` already borrows the set (`document_facts`), and the builder holds a clone. Each moved fact loses:
- its `with_*` setter;
- its builder field;
- its `MetadataExtras` field;
- its line in `cyclonedx/mod.rs`.

The emitters' test helpers lose the moved fields:
- `MetadataExtras` constructions in `metadata.rs` tests, including C110, C112 and C22's unit tests;
- `ScanArtifacts` constructions in `spdx/*`, `openvex`.

Those unit tests construct the set instead.

## R10. Tests and their trees

A new suite, `tests/declared_document_rows.rs`. Each case scans once, and its baselines are saved at `c0b2bb3d` before any code change:

| Case | Tree | Pins |
|---|---|---|
| `go-signals` | a `go.work` with two modules (`go.mod`, `go.sum`), and a GOROOT-shaped directory (`src/go.mod` with `module std`). Scanned with `--warm-go-cache=per-workspace` and a `PATH` holding no `go`, and **without `--offline`**: under `--offline`, per-workspace warming becomes `offline-inhibited` and records no failure (`scan_cmd.rs:3613`, `warm_cache.rs:206`; *found at analyze*). Every network path is switched off instead: `--no-go-proxy-fetch`, `--no-deps-dev`, `--no-clearly-defined`. `HTTPS_PROXY` and `HTTP_PROXY` point at an unroutable address, so any request that slips through fails rather than reaching the network. | C112, C136, C119 (`go-binary-absent`) and C118 (`per-workspace`), plus C110, C111, C117, C195 and C196 host-independently. Without `go` on `PATH`, every Go subprocess degrades the same way on every host. |
| `cmake-coverages` | a root `CMakeLists.txt` with a `FetchContent_Declare` and a `find_package`, and a synthetic build tree (`compile_commands.json`) passed with `--cmake-build-tree` | C231, C237, and C246 with its `compile-edges` edit |
| `archive-members` | a parent with the CMake fetch and find coverages, and a member `.tar` with each of: CMake (summed), a `go.work` naming a Go module (the workspace mode and four more parent-only values), a GOROOT-shaped directory (toolchains, unioned with moved paths), a `Chart.yaml` (parent-only), an `etc/os-release` missing `VERSION_ID` (dropped, not counted), and a Maven `pom.xml` (the coordinate, if the member produces one) | the combined rows, and the archives INFO line with `summaries_not_merged`. The root is canonicalized (#1977). |

**Constraints on the cases:**
- **Not pinned by this suite:** `--split`. Spec 1722's split case pins the mechanism (`ScanArtifacts::narrow` shares the set), and a moved fact needs nothing of its own there.
- **The coordinate:** whether the member produces it, and which committed documents depend on it, are measured at T001 (R11). If none pins it, a case is added.
- **If a planned value does not appear at the base** (for example, the workspace mode needs `go` after all), the case is adjusted before saving. Otherwise the plan records the value as checked only by its constructed-value unit test (R7).

## R11. Measured at T001, before the baselines

- **The Maven coordinate:** which tests fail when it is dropped. That is the mutation, run once at the base, on a subset that holds the Maven suites.
- **The cases' trees:** that each planned value appears at the base, in all three formats.
- **The archive case's count:** `summaries_not_merged`, recorded from the merge's DEBUG lines (`archive sub-scan value not merged`), and each counted field named, as spec 1722's `paths.md` did.
