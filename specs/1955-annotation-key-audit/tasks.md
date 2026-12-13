# Tasks: Every `waybill:` annotation key is catalogued, and unknown ones are refused (#1835 item 2)

**Input:** `specs/1955-annotation-key-audit/`: the spec (2 clarifications), the plan, research R1–R9, the data model, `contracts/annotation-keys.md` and the quickstart.
**Base:** `main` at `115bb177`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-005 are tests.

**Rules for every task** (spec 1954's, which carry over):
- **Iteration:** after each step, run the targeted subset; once per phase, the full suite; before the PR, the gate. When the full suite fails, find the step within the phase.
- **The targeted subset:** `cargo nextest run --workspace --no-fail-fast --color never -E 'kind(lib) | kind(bin) | binary(/^(cdx_regression|spdx_regression|spdx3_regression|mapping_doc_bidirectional|holistic_parity.*)$/)'`.
- **Order:** never build while a suite runs.
- **Clippy:** `cargo clippy --workspace --all-targets -- -D warnings`. Never `cargo fmt`.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Measurement:**
  - read writers and committed documents directly, not through one-off probe scripts;
  - the document check (T009) is the measuring instrument, kept as a test.
- **Mutations:** only on new logic. Restore with `cp` and check with `cmp`, never `git checkout`.
- **Code:** no new `unwrap` outside `#[cfg(test)]`, no new dependency, and no key renamed in any document.
- **Commits:** while a mutation run is going, commit by explicit path only.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns. The corpus is dispatched with `-f branch=`, and its `scanned commit:` line is checked. No commit after the final corpus run.

## Phase 1: Setup

- [X] T001 Write `specs/1955-annotation-key-audit/measurements/keys.tsv`. Columns: `key`, `class`, `writer (file:line)`, `emitted_by_committed_document (y/n)`, `scope`.
  - **Rows:** every production `waybill:` literal with no catalog row (the 91), and every emitted key with no row (research R1's 30; they overlap).
  - **Classes:** `internal` (on `is_internal_emission_key`'s list, or withheld otherwise), `component`, `document`, `read-only` (checked here, written by another key's writer), or `not-a-key`.
  - **Method:** read each key's writer. Include the keys a scan can emit that no committed document carries; they need rows too.
  - **Dead reads:** a `read-only` key that nothing writes any more is marked `dead-read`. T008 removes it (no document change) or records it with a reason (U3).
  - **Two re-measurements:**
    - R1's count of emitted keys without a row, over R6's corpus: waybill's outputs, with input documents excluded by directory (U1);
    - where the four relationship-scope rows' keys appear (U4).
- [X] T002 Write `specs/1955-annotation-key-audit/measurements/predictions.md`:
  - **documents:** none change;
  - **tests that change:** the internal-filter tests in `generate/root_selector.rs`;
  - **parity:** the new rows join the ten `holistic_parity` tests. Predict, per new row, whether every format emits it on each ecosystem golden. A parity failure on a new row is a finding.

## Phase 2: Foundational (blocking every story)

- [X] T003 Write the unit tests first in a new `waybill-common/src/types/annotation_keys.rs`:
  - the list is sorted, with no duplicates;
  - `key_kind` finds a `Component` key, an `Internal` key, and `None` for an unknown one;
  - every key starts with `waybill:`.
- [X] T004 Implement `annotation_keys.rs` (data model): `KeyKind`, `COMPONENT_KEYS` and `key_kind`. The list holds:
  - every catalogued component-scope `waybill:` key (168 at the base);
  - every `component` row of `keys.tsv`, whose catalog rows US1 adds;
  - every `internal` row.

  Export the module from `waybill-common/src/types/mod.rs`. T003 passes. Commit.

## Phase 3: User Story 1 — the catalog describes every key waybill emits (P1) 🎯 MVP

**Goal:** every emitted `waybill:` key has a catalog row, and two audits keep it so.

**Independent test:** `cargo nextest run -p waybill -E 'test(/s1955_.*(scan|document)/)'`. The two audits pass on the branch, and each control fails as designed.

- [X] T005 [US1] Add a catalog row in `docs/reference/sbom-format-mapping.md` for every `component` row of `keys.tsv` that is emitted, by a committed document or by a scan. Each row gives:
  - its label;
  - its CycloneDX, SPDX 2.3 and SPDX 3 locations, written as the emitters write them;
  - scope `component`.

  Use the next free C ids.
- [X] T006 [US1] Add each new row's extractors in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3}.rs` (one `*_anno!` line each) and its `ParityExtractor` entry in `mod.rs`. Use `SymmetricEqual` unless the emitters differ by design.
  - Run `mapping_doc_bidirectional`, the extractor tests, spec 1723's scope tests and the ten `holistic_parity` tests.
  - A parity failure is a finding: fix it if it is an emitter gap within this spec's no-document-change rule, otherwise record it in `predictions.md` with an issue.
- [X] T007 [US1] Add document-scope rows, with their extractors:
  - the four `trace-integrity-*` keys;
  - `waybill:enrichment-patch[N]`, as research R7 describes (a patterned label, or a registry exemption, recorded);
  - any other `document` row of `keys.tsv`.

  Run the same suites. Full suite. Commit.

  *Done at implementation:* no document-scope row was needed. The four trace counters are C23's (`waybill:trace-integrity-*`), and `waybill:enrichment-patch[N]` is not a three-format key (research, "R7 revised"): it goes on the outside-component list in T008/T009.
- [X] T008 [US1] Write the source scan in a new `waybill-cli/src/scan_fs/annotation_key_audit.rs`, declared `#[cfg(test)]` at the end of `scan_fs/mod.rs` (spec 1954's lesson). The test `s1955_every_waybill_literal_is_listed_or_catalogued`:
  - reads the production part of each file under `src`, excluding `parity/extractors`;
  - checks each `"waybill:[a-z0-9-]+"` literal against `key_kind` or a catalogued document- or relationship-scope key;
  - fails naming the key and the file;
  - exempts a short named allowlist of `not-a-key` literals from `keys.tsv`, each with a reason (U2).

  Its control parses a synthetic source: it finds an unknown literal, ignores comments and test modules, and fails on an allowlisted literal that is no longer present. Dead reads are removed or recorded as T001 marked them.
- [X] T009 [US1] Write the document check in the same file, as research R6 describes. The test `s1955_every_emitted_key_is_catalogued_at_its_scope` reads the documents waybill wrote under `waybill-cli/tests/fixtures`. Input documents are excluded by a named directory list with reasons, and the test reports how many it read and skipped (U1). Relationship-scope keys are accepted where their row places them (U4). It checks that each `waybill:` key a document carries is:
  - catalogued, at its scope for CycloneDX and SPDX 2.3;
  - not `Internal`.

  Its control is a synthetic document with an uncatalogued key, a key at the wrong scope and an internal key; it fails, naming all three. Full suite. Commit.

  *Done at implementation (T008, T009):*
  - **No not-a-key allowlist:** T001 found no literal of that class. The keys outside the component map (`enrichment-patch[N]`, `vex-binding-status`, `vex-propagation-refusals`, `vex-subcomponent`) are a named list instead, with the place each may sit; `s1955_each_outside_key_is_written_and_documented` fails when production stops writing one or its named document stops mentioning it.
  - **Dead reads removed:** the reconciler no longer reads or strips the singular `waybill:source-manifest` and `waybill:requirement-range`; its test helpers write the plural.
  - **No exclusion list:** SBOM shape selects 1,131 committed documents (1,165 on disk, 34 of them gitignored `*.actual.json` outputs of failed regression tests, which the check skips); none of the 1,165 carries a key waybill does not write. The test asserts it read over a thousand documents and a hundred thousand keys.
  - **Scope in all three formats:** SPDX 3 scope is decided as the parity extractors decide it (an annotation on the `SpdxDocument` is the document's), so it is checked too, not only catalogued.
  - **Found by the first run:** SPDX envelopes also carry `compositions`, `evidence.identity` and `evidence.occurrences`; they are not `waybill:` keys and are skipped, as research R1 noted.
  - **Spec 1954's guard** now lists its test-only modules by name: it read this audit's controls as production writes of `waybill:source-mechanism`.

**Checkpoint:** the catalog is complete, and both audits hold it so.

## Phase 4: User Story 2 — an unknown `waybill:` key is refused at the boundary (P1)

**Goal:** deserialising a component refuses a `waybill:` key that is not a catalogued component key, internal keys included.

**Independent test:** `cargo nextest run -p waybill-common -E 'test(/s1955_/)'`, and the same under `cargo test --release -p waybill-common s1955`.

- [X] T010 [US2] Write the boundary tests in `waybill-common/src/resolution.rs`'s `s1954_boundary_tests` module, reusing its `base()`/`with()`:
  - `waybill:waybill-fixture-unknown` is refused, the error naming it;
  - an internal key is refused as internal;
  - a component carrying every `Component` key deserialises. Each key's value may be any JSON value, except `waybill:source-mechanism`, which takes a C55 value (A1);
  - `acme_corp_owner` passes.

  The `waybill:source-mechanism` case needs a C55 value.
- [X] T011 [US2] Implement:
  - `UnknownKey` in `annotation_keys.rs`;
  - the key check in `vocab::deserialize_annotations` (`waybill-common/src/types/vocab.rs`), as research R4 describes.

  T010 passes. Run the release build: `cargo test --release -p waybill-common s1955`. Full suite. Commit.

## Phase 5: User Story 3 — one list of component keys (P2)

**Goal:** the list equals the catalog's component rows, and the emitters' internal filter reads it.

**Independent test:** `cargo nextest run -p waybill -E 'test(/s1955_.*(catalog|internal)/)'`.

- [X] T012 [US3] In `waybill-cli/src/parity/catalog.rs`, beside spec 1954's vocabulary test, write `s1955_the_component_keys_equal_the_catalog`: the list's `Component` keys equal the catalog's component-scope `waybill:` rows, failing in either direction and naming the key.
- [X] T013 [US3] In `waybill-cli/src/generate/root_selector.rs`:
  - first, record `is_internal_emission_key`'s current keys as a test constant (`OLD_INTERNAL`) asserting each is `Internal` on the list;
  - then make the function `key_kind(key) == Some(KeyKind::Internal)`.

  Its existing tests pass. Full suite. Commit.

## Phase 6: Polish and cross-cutting

- [ ] T014 Write `specs/1955-annotation-key-audit/measurements/mutate.py` (spec 1954's runner) and `mutations.md`. New logic only:
  - the refusal: the unknown branch accepted, and the internal branch accepted;
  - the list-against-catalog test: a key added to the list alone, and a row's scope changed alone;
  - the internal filter: one internal key changed to `Component`;
  - the source scan: an uncatalogued literal added in production code;
  - the document check: its scope comparison dropped, and its internal check dropped.

  Each survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- [ ] T015 Write:
  - the CHANGELOG entry (`Unreleased`, `Changed`);
  - the `CLAUDE.md` "Recent Changes" entry, by hand;
  - a paragraph in `docs/architecture/scanning.md` beside spec 1954's section: the key list, the boundary rule and the two audits.
- [ ] T016 Run the gate. Confirm no Cargo file changed against `main`.
- [ ] T017 Push and dispatch the corpus with `-f branch=1955-annotation-key-audit`, checking its `scanned commit:` line. Open the PR (`Refs #1835`), ending with the attribution line; put the corpus result in its description.

  After the land:
  - sync `main`;
  - close #1835 with a comment naming what stays out: plugin namespaces and the migration guide (#453, #1836), and `source_type`, `npm_role`, `co_owned_by`;
  - update memory.

## Dependencies

- **T001–T002** come before any code change.
- **T003–T004** block every story.
- **US1 (T005–T009)** comes first among the stories: US3's catalog test (T012) needs its rows.
- **US2 (T010–T011)** needs only T004. It can run before or after US1, but not while a US1 suite runs.
- **US3 (T012–T013)** needs US1.
- **Polish:** T014 after US1–US3; then T015, then T016 → T017.

## Parallel opportunities

The catalog rows (T005, T007) are documentation and can be written while a suite runs. Code tasks share `waybill-common` and the catalog, so they run in sequence; a build must never overlap a suite.

## Implementation strategy

**MVP:** US1. The catalog becomes complete and is held complete, which is worth having on its own.

**Then:**
- **US2** closes the namespace at the boundary;
- **US3** gives the boundary, the emitters and the audits one list.
