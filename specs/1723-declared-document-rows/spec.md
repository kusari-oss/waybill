# Feature Specification: Every reader document row is declared (#1834, and #1835's catalog half)

**Feature Branch**: `1723-declared-document-rows`
**Created**: 2026-12-13
**Status**: Draft
**Input**: finish #1834, and the catalog half of #1835 (scope recorded in the catalog, and an audit of document keys). Builds on:
- spec 1722 (#1976): the `DocumentFacts` set, carried from `read_all` to the emitters. Each `DocumentFact` declares its rows and its rule across archive members (`Across`). Six facts moved.
- spec 1690 (#1845): the document-fact channel (`FactDecl<T>`: an id, a within-scan rule, a serialised form);
- spec 1683: the archive merge (`scan_fs/archive/merge.rs`) and `summaries_not_merged`;
- milestones 013 and 071: the catalog (`docs/reference/sbom-format-mapping.md`) and the parity extractors.

## Context

Spec 1722 moved six reader document facts into one set. The rest still travel field by field: through `ScanDiagnostics`, `ScanResult` and `ScanArtifacts`, then a per-field rule in the archive merge, then one hand-written block per emitter. A reader that adds such a row still edits all of these. And nothing checks that a document row a reader declares has a row in the catalog.

**Measured at `c0b2bb3d`** (re-derived at plan time):

1. **Twelve reader-origin facts reach the documents outside the set** (eleven as first written; the twelfth was found at plan, below). *(Corrected while writing: the input said nine plus two. `cmake_find_coverage` was missing from it, and `go_graph_completeness` does not reach the documents.)*
   - **Ten fields reach `ScanArtifacts` under the same name.**
     - CMake: `cmake_fetch_coverage`, `cmake_build_tree_coverage`, `cmake_find_coverage`.
     - Go: `go_mod_why`, `go_transitive_coverage`, `go_cache_warming`, `go_workspace_mode`, `go_toolchains_detected`.
     - Other: `os_release_missing_fields`, `helm_extraction_mode`.
   - **One reaches them under another name:** the go.sum fallback count (`ScanDiagnostics.gosum_fallback_count` becomes `go_transitive_fallback_count`).
   - *(Amended at plan, research R1:* a twelfth, the Maven scan-target coordinate. It is a reader fact with no row, reaching documents through root selection, and #1834 names it as a side channel. It moves as spec 1722 moved cargo divergences.)
   - *(Amended at plan, research R2:* the other document values on `ScanResult` are computed by passes, the dispatcher, the archive descent or an operator flag, and stay out.)
2. **Their writers.**
   - **The Go reader,** through its internal fact `golang::SIGNALS`, copied into the diagnostics in `read_all`: transitive coverage, cache warming, workspace mode, toolchains and the fallback count.
   - **The CMake reader,** through `cmake::FETCHES`. `read_all` derives the three coverages after its entry passes.
     - **A later edit:** a component pass (`scan_fs/component_passes.rs`) edits `cmake_build_tree_coverage`, adding C246's `compile-edges` counts once owners are known.
   - **Helm,** through its internal fact `helm::EXTRACTION_MODE`.
   - **The os-release reading** in `read_all`, through `ScanDiagnostics::record_missing_os_release_field`.
   - **`pass:go-mod-why`,** an entry pass, not a cataloger.
3. **Archive rules today.**
   - **Sum:** the CMake fetch and build-tree coverages.
   - **Union:** the Go toolchains.
   - **Parent only, counted in `summaries_not_merged`:**
     - Go transitive coverage, fallback count, cache warming, `go_mod_why` and workspace mode;
     - Helm's mode.
   - **Dropped without being counted:** `os_release_missing_fields`, a rule `Across` does not have.

   The find coverage also sums its counts (research R1, *resolved at plan*).
4. **Three diagnostics fields are written and never read:**
   - `go_graph_completeness`;
   - `go_graph_completeness_reason`;
   - `scan_ambiguities`.

   The last is documented as emitted: its doc comment and `docs/ecosystems.md` say an ambiguous Yocto scan records `waybill:scan-ambiguity`. Nothing emits it, and the catalog has no such row. The only test that checks for it asserts its absence on a clean tree. None of the three is a document fact today.
5. **The catalog has no scope.**
   - **Where scope lives today:** the catalog has 254 `C` rows and no scope column. Scope exists only as the parity extractors' macro argument (`component` or `document`), on the macro-generated extractors; others are hand-written.
   - **The existing key gate is a sample.** `tests/mapping_doc_bidirectional.rs` checks the CycloneDX keys of 9 ecosystem fixtures against the catalog, so keys only other trees emit are unchecked.

## Clarifications

### Session 2026-12-13

- Q: What happens to `os_release_missing_fields` when an archive member has it (FR-003)? → A: A fourth archive rule, `Across::Drop`: the member's value is discarded and not counted in `summaries_not_merged`, as the merge does today. Nothing changes, the archives INFO line included.
- Q: Should this part also emit `waybill:scan-ambiguity`, the reader fact that `docs/ecosystems.md` documents and nothing emits? → A: No. It is out of scope; an issue is filed for the missing row, confirmed by a scan that shows it absent. This part stays byte-identical.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Every reader document fact travels in the set (Priority: P1)

A maintainer finds every reader-origin document row in one place: a `DocumentFact` declared beside its value's type, inserted where it is produced, and written by one rows call per format. No reader-origin document fact has a field of its own on the carriers between `read_all` and the emitters.

**Why this priority**: it finishes #1834. Until then, a contributor copying an existing row finds two patterns, and the older one adds struct fields and a merge rule.

**Independent Test**: the twelve facts (Context item 1, as amended at plan) have no fields on the carriers, and their rows come from their declarations. Every committed baseline, the format goldens and the corpus goldens are byte-identical.

**Acceptance Scenarios**:

1. **Given** any scan, **When** it runs on this branch, **Then** its documents match the base commit's, apart from changes predicted per file before the code changes (none expected).
2. **Given** a fact a pass writes or edits (`go_mod_why`; the build-tree coverage's compile-edge counts), **When** the scan is emitted, **Then** the rows carry the pass's value, as today.
3. **Given** a fact that was not produced, **When** the scan is emitted, **Then** none of its rows appear, as today.

---

### User Story 2 - Archive members combine as today (Priority: P1)

An operator scanning a tree that holds archives gets the same combined rows, and the same `summaries_not_merged`, as before. Each moved fact's archive rule is declared with the fact.

**Why this priority**: the merge's per-field rules go with the fields. A rule declared wrongly would change archive output silently.

**Independent Test**: scans of trees holding archives whose members produce each moved fact that a test can produce. The combined rows and `summaries_not_merged` equal the base's.

**Acceptance Scenarios**:

1. **Given** members whose CMake coverages sum with the parent's, **When** the merge runs, **Then** the summed rows are the base's.
2. **Given** a member whose value is kept from the parent only, **When** the merge runs, **Then** the member's value is dropped and counted in `summaries_not_merged`, as today.
3. **Given** a member with Go toolchains, **When** the merge runs, **Then** they are unioned with the parent's, as today.
4. **Given** a member with missing os-release fields, **When** the merge runs, **Then** the member's value is discarded and not counted, as today (FR-003).

---

### User Story 3 - The catalog says each row's scope (Priority: P2)

A reader of the catalog, or a test, learns from the catalog itself whether a row is a component, document or relationship row. Today that is known only from an argument in test-support code.

**Why this priority**: #1835's audit, #1485's serialised document and #1836's import validation all need to know a key's scope. The catalog is their one source.

**Independent Test**: every catalog row carries a scope. A test fails when a row's scope disagrees with its extractor's.

**Acceptance Scenarios**:

1. **Given** the catalog, **When** it is parsed, **Then** every row has exactly one scope.
2. **Given** a row whose scope is changed in the catalog alone, **When** the test runs, **Then** it fails, naming the row.

---

### User Story 4 - A declared document row must be catalogued (Priority: P2)

A maintainer who declares a document fact with a row key the catalog does not have, or has with another scope, gets a failing test that names the key. This is before any scan or fixture produces the row.

**Why this priority**: the existing gate catches a new key only if one of 9 fixtures emits it. A declaration-level check catches it whatever tree would emit it.

**Independent Test**: the test passes on the branch's declarations. It fails when a declared row key is renamed to one without a catalog row, or to a component-scope one.

**Acceptance Scenarios**:

1. **Given** every declared document fact (spec 1722's six and this part's), **When** the audit runs, **Then** each row key has a catalog row of document scope.
2. **Given** a declaration whose row key has no catalog row, **When** the audit runs, **Then** it fails, naming the fact and the key.

---

### Edge Cases

- **A fact with no row in some scans:** the build-tree coverage only with `--cmake-build-tree`, and the find coverage only when a `find_package` was read. Its rows appear exactly when they do today.
- **A value only an external tool can produce:** for example, Helm's rendered mode needs `helm`. *(Amended at analyze: cache warming's failure row needs no toolchain; it is produced with no `go` on `PATH`, research R10.)* If no test can produce it, its declaration's rows are checked from a constructed value, and the plan records why.
- **`--split` documents:** each carries the rows it carries today.
- **An archive member with a fact the parent lacks:** the member's value is taken where today's rule takes it (sum, union), and dropped where today's rule drops it.
- **Log lines** keep their text, payload, condition and target.
- **A test tree with an archive:** its root is canonicalized, because the archive merge and `pass:workspace-member` disagree under a linked root (#1977).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every reader-origin document fact that reaches a document (Context item 1, re-derived at plan) MUST travel in the `DocumentFacts` set as a `DocumentFact`. Its per-fact fields MUST go from every carrier: `ScanDiagnostics`, `DbScanResult`, `ScanResult`, `ScanArtifacts`, the pass states that hold one (component, pre-join, command), and the CycloneDX builder's carriers.
- **FR-002**: Each emitter MUST write a moved fact's rows by calling its declaration, at the position those rows have today in that format, as spec 1722 FR-003 does.
- **FR-003**: Each moved fact MUST declare its archive rule, as the merge behaves for that fact today (spec 1722 FR-004). Where a channel declaration exists (Helm's mode, the Maven coordinate), its within-scan rule is unchanged. The other ten are derived in `read_all` or by a pass, and have none (research R6).
  - **`os_release_missing_fields`:** the merge drops a member's value without counting it. It gets a fourth archive rule, `Across::Drop`, that does the same: the member's value is discarded and not counted (clarification 2026-12-13).
- **FR-004**: A pass that writes, edits or removes a moved fact MUST do so through the set, and its value MUST reach the rows. This covers `pass:go-mod-why`, the component passes that edit the build-tree and find coverages, and the suppression of the Maven coordinate (research R5).
- **FR-005**: The catalog MUST record each row's scope: component, document or relationship. A test MUST fail when the catalog's scope for a row disagrees with its extractor's, for every row whose extractor states one. For the rest, the plan derives the scope and records how.
- **FR-006**: A test MUST fail when a declared document fact has a row key with no catalog row of document scope. The test MUST enumerate every declared document fact, spec 1722's and this part's, from one list. Adding a document fact without adding it to that list MUST fail too.
- **FR-007**: Every document change MUST be predicted per file before the code changes. None is expected.
- **FR-008**: `summaries_not_merged` MUST be unchanged on every archive scan.
- **FR-009**: For each moved fact that no committed document pins byte for byte, a baseline MUST be saved at the base commit, before any code change. If no test can produce the value, the plan MUST record why, and the declaration's rows MUST be checked from a constructed value. Synthetic `waybill-fixture-*` trees only.
- **FR-010**: Test roots that reach an archive MUST be canonicalized (#1977).
- **FR-011**: Order and testing as spec 1722: mutations on targeted subsets, each new test case scanning once, no adjacent-swap sweep. Zero new Cargo dependencies.
- **FR-012**: When this part lands, #1834 MUST be closed with a comment naming what stays out:
  - facts computed by passes that are not catalogers (graph completeness, compositions, workspaces-detected);
  - a single emission place per format.

### Key Entities

- **Document fact**: a typed value a cataloger or a pass produces about the whole document. It has an id, keys, rows and an archive rule; where it comes from a channel declaration, that declaration also gives a within-scan rule and a serialised form (spec 1722).
- **Catalog row**: one entry in the format-mapping catalog. It gives a key's location in each of the three formats and, new here, its scope.
- **Declared document facts list**: every document fact the code declares, in one place, so a test can audit their row keys.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: No reader-origin document fact has a field of its own on any carrier FR-001 names. The before and after field counts are recorded.
- **SC-002**: Every committed baseline, the format goldens and the corpus goldens are byte-identical, apart from changes predicted per file (none expected).
- **SC-003**: Archive scans whose members produce each moved fact a test can produce give the base's combined rows and `summaries_not_merged` (FR-008).
- **SC-004**: Every catalog row has one scope, and the scope test fails when any one row's scope is changed in the catalog alone.
- **SC-005**: The key audit passes on the branch's declarations. It fails when a declared row key is renamed to one with no catalog row, and when the catalog row of a declared key is given component scope.
- **SC-006**: Each moved fact's emission, archive rule and pass write, made a no-op or swapped one at a time, fails at least one test in a targeted subset. Any survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test. *(Amended 2026-12-13, at implementation, by the maintainer's decision: an emission is mutated only when no committed document pinned it before this spec, which is C246, C119, C112 and C136. Every other moved fact's rows were pinned by the format or corpus goldens at the base, and the full suite was byte-identical after each move. The archive rules, the rebase, the keyed selection, the pass writes and reads, and the audits' inputs are all mutated.)*
- **SC-007**: #1834 is closed, and its closing comment names what stays out.

## Assumptions

- The inventory is re-derived at plan time; this spec's counts are a starting point.
- The three write-only fields (Context item 4) are not document facts, and this part does not move or remove them. That `waybill:scan-ambiguity` is documented but never emitted is filed as an issue, confirmed by a scan that shows the row absent (clarification 2026-12-13). Emitting it would change documents.
- The scope column's form (a new column, or a marker in an existing one) is a plan decision. The catalog's narrative text is unchanged.
- The existing sample-based key gate (`mapping_doc_bidirectional.rs`) stays. The audit adds a declaration-level check for document rows.
- Out of scope:
  - #1835 item 1 (enums for `evidence_kind`, `sbom_tier`, source mechanism and the binary strings), and the component-annotation half of its audit;
  - facts computed by passes that are not catalogers;
  - a single emission place;
  - #1977.
