# Tasks: Imports and plugins supply relationships, path claims and document facts (#1990)

**Input:** `specs/1960-import-relationships-claims-facts/`: the spec (5 clarifications, the fifth from analysis; US2 amended at plan), the plan, research R1–R12, the data model, `contracts/document.md` and the quickstart.
**Base:** `main` at `b6bd935c`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-005 are tests.

**Rules for every task** (the practice since 2026-12-14):
- **Subset per step:** `cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test imported_graph --test imported_documents --test plugin_runs --test example_plugin --test plugin_docs_warning --test cataloger_documents --test cdx_regression --test spdx_regression --test spdx3_regression --test mapping_doc_bidirectional --test sbom_format_mapping_coverage`. Drop a `--test` whose file does not exist yet.
- **Check every summary for "leaky":** a test must not leave a process behind (`exec` long commands; wait for deliberate leftovers).
- **The gate** is the only full suite. Never build while a suite runs.
- **Clippy:** `cargo clippy --workspace --all-targets -- -D warnings`. Never `cargo fmt`.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:** only on new logic; the runner selects its subset at build time and reads nextest's `(N slow, N leaky)` notes (spec 1959's runner). Restore with `cp` and check with `cmp`.
- **Code:** no new `unwrap` outside `#[cfg(test)]`, no new dependency. Synthetic `waybill-fixture-*` names; test roots are canonicalized (#1977). Plugin-run tests live in `plugin_runs.rs` (`#![cfg(unix)]`); `imported_graph.rs` is not platform-gated.
- **Trust stance:** plugins are trusted; checks catch mistakes, with messages that point at them.
- **Public text:** no mention of moving a built-in cataloger to a plugin; no naming convention for algorithms implied.
- **The end:** push, corpus dispatch (`-f branch=`) and PR together; the corpus result is added to the description afterwards; no commit after the corpus run.

## Phase 1: Setup

- [X] T001 Re-derive research's measured facts at the branch head, correcting `research.md` where one has moved:
  - **R1:** the `debug_assert!` on `catalog_relationships`, the entry-edge loop, and the component passes' start in `waybill-cli/src/scan_fs/mod.rs` (line numbers).
  - **R2:** the CycloneDX 1.6 `dependency.provides` field; SPDX 2.3's 45 types with `OTHER`; SPDX 3.0.1's `other`. Read from `waybill-cli/tests/fixtures/schemas/`.
  - **R3:** `RelationshipType` used in 37 files; the 10 non-exhaustive checks, by file.
  - **R4:** pinned and unpinned registration and finalize order in `waybill-cli/src/scan_fs/package_db/mod.rs`.
  - **R5:** what each reader of claims does with one (binary tier skips; Maven tags `co-owned-by`; Go-binary suppresses a diagnostic; licence-file reads OS claims only); `.ipk` as the only `ClaimKind::Other` producer; every consumer of the claim sets `read_all` returns, after the dispatcher. The file tier reads `ResolvedSet.accounted` and component paths, not claims.
  - **R8:** `ScanArtifacts::narrow` copies document facts into split documents.

## Phase 2: Foundational (blocking every story)

- [X] T002 Write unit tests first, in `waybill-cli/src/scan_fs/catalog/import.rs` and `document.rs`:
  - **`RelationshipDoc`:** `{from, to, type}` round-trips for each of the six types; a missing field is refused at parse.
  - **Checked in `check()`, naming `relationships[i]`:** an invalid `from` or `to` purl; a type outside `RelationshipKind`'s six.
  - **Imports accept:** `relationships`, `claims.other` and `facts`.
  - **Imports refuse:**
    - `claims.os`, naming it;
    - a claimed path that breaks spec 1958's path rules, naming `claims.other[i]`;
    - a fact key `waybill:x` or `other:x`, naming `facts[i]`;
    - a fact key repeated after prefixing (`x` beside `<cataloger>:x`), naming `facts[i]`;
    - `records` and `components`, as before.
  - **Kept:** a bare fact key is emitted `<cataloger>:<key>`; `<cataloger>:<key>` is kept.
  - **Spec 1958's `s1958_sections_other_than_entries_are_refused`** is updated: only `records` and `components` are still refused.
  - **Schema:** the schema's relationship `type` enum equals `RelationshipKind`'s values (as spec 1957's status test).
- [X] T003 Implement:
  - **`document.rs`:**
    - `RelationshipDoc { from: String, to: String, type: String }` as the document's relationship item. The dump converts from `Relationship`, dropping provenance.
    - A wire-only `RelationshipKind` enum (six values), with exhaustive mappings to and from `RelationshipType` (research R7).
    - The schema's relationship item and `type` enum in `docs/reference/cataloger-document.schema.json` (stays v1).
  - **`import.rs`:** the checks accept the three sections and apply the rules above. `ImportedDocument` carries `relationships`, `claims` (relative paths) and `facts` (key already prefixed, value).

  T002 passes. Spec 1958–1959 suites pass. Commit.

## Phase 3: User Story 1 — a plugin says how its components relate (P1) 🎯 MVP

**Goal:** imported relationships, `provides` included, join the graph and reach all three formats.

**Independent test:** `cargo nextest run --test imported_graph -E 'test(/s1960_us1/)'`.

- [X] T004 [US1] Write unit tests first for `provides`:
  - **CycloneDX** (`waybill-cli/src/generate/cyclonedx/dependencies.rs`): the provider's dependency object gets a sorted `provides` array, absent when empty, and `dependsOn` is unchanged.
  - **SPDX 2.3** (`generate/spdx/relationships.rs`): `relationshipType: OTHER`, `comment: "provides"`.
  - **SPDX 3** (`generate/spdx/v3_relationships.rs`): `relationshipType: other`, `comment: "provides"`.
  - **Graph completeness** (`generate/graph_completeness/`): a component reached only through `provides` is reachable.
- [X] T005 [US1] Add `RelationshipType::Provides` in `waybill-common/src/resolution.rs` (serde `provides`). Decide every exhaustive match the compiler lists, and each of the ten non-exhaustive checks (research R3):
  - **follow it:** graph completeness, orphan classification, `--split` projection;
  - **don't:** scope propagation, transitive dev scope, lifecycle typing, test scope, dependency counting.

  Each decision carries a comment naming spec 1960. Implement the three emitters. T004 passes.
- [X] T006 [US1] A catalog row of relationship scope for `provides` in `docs/reference/sbom-format-mapping.md`, with its three extractors in `waybill-cli/src/parity/extractors/` (CycloneDX `provides`; SPDX `OTHER`/`other` with comment `provides`).
- [X] T007 [US1] Consume relationships in `waybill-cli/src/scan_fs/mod.rs` (research R1):
  - **The guard:** narrow the `debug_assert!` to components and facts.
  - **Joining:** append each cataloger's returned relationships after the entry-derived edges and before the component passes.
  - **An end not in the scan:** dropped, with a WARN naming it, and recorded for C328.
  - **Kept edges:** provenance `cataloger:<id>`, recorded for C327; duplicates kept once.

  `ImportedCataloger` (`import.rs`) returns its document's relationships, converted.
- [X] T008 [US1] C327 `waybill:imported-relationships` and C328 `waybill:imported-relationships-dropped`:
  - document facts beside C326 (sorted arrays, absent when empty), written in the three emitters;
  - catalog rows (document scope);
  - three extractors each.

  Spec 1723's declared-key test passes.
- [X] T009 [US1] Write `waybill-cli/tests/imported_graph.rs` (not platform-gated). Tests `s1960_us1_*`:
  - **Dependency edge:** a `depends_on` edge between two imported entries is in all three formats and in C327.
  - **Provides:** a `provides` edge is in CycloneDX's `provides` and SPDX's `OTHER`/`other`.
  - **Reachability:** the provided entry, reached only through `provides`, is not an orphan (C104 `complete`).
  - **No dependency scope:** a provided entry whose provider has development scope does not take it.
  - **Built-in end:** an edge from an imported entry to a built-in component (a cargo crate) is kept.
  - **Dangling edge:** an edge to a purl not in the scan is dropped; WARN names it; C328 lists it; the scan exits 0.
  - **Duplicates:** the same edge from two documents appears once in each format's graph, and C327 lists it under both catalogers.
  - **An end added later in the scan:** an edge to a file-tier component (a loose file in the tree) is dropped into C328 (research R1).
  - **`--split`:** the provided entry lands in its provider's split document, and C327 is present in each split document.

  Subset green. Commit.

## Phase 4: User Story 2 — a plugin claims the files it reported (P1)

**Goal:** an import's ordinary claims reach every reader of claims.

**Independent test:** `cargo nextest run --test imported_graph -E 'test(/s1960_us2/)'`.

- [X] T010 [US2] Running order and entry order, in `waybill-cli/src/scan_fs/package_db/mod.rs` and `read_all_for_scan` (research R4, clarification 3):
  - imported catalogers go first in the dispatcher's list;
  - their entries are collected after every built-in cataloger's;
  - without imports nothing changes.

  Test: spec 1958's `s1958_us1_imported_entries_join_the_scan` merge case still has the built-in finding winning the tie.
- [X] T011 [US2] Claims (research R5, clarification 5):
  - **`catalog/mod.rs`:** `ClaimKind::Imported`; `ClaimUnions.imported`; `CatalogContext.imported_claims` (`PathClaims::none()` wherever a context is built outside the dispatcher).
  - **`catalog/dispatch.rs`:** an `Imported` cataloger's claims join the shared union and `imported`; readers of claims get `imported_claims` beside `claims` and `os_claims`. An output with claims of an undeclared kind is still discarded.
  - **`import.rs`:** `ImportedCataloger::claims()` returns `ClaimKind::Imported` when its document claims anything. Its output carries the claims: each path joined onto the root, with its canonical form and, on Unix, its inode when it exists. A path that does not exist is accepted, with a WARN naming it.
  - **Readers:** Maven skips a jar in `imported_claims` before the `co-owned-by` tag (`maven.rs`); the Go-binary reader skips a binary in it before reading (`go_binary.rs`); the licence-file reader drops a file in it, as it does OS-claimed ones (`licence_files/mod.rs`).
  - **Unit tests:** OS and `.ipk` claims behave as before, and each reader skips an imported claim.
- [X] T012 [US2] In `imported_graph.rs`, tests `s1960_us2_*`:
  - **The claim works:** a tree with an ELF `lib/libwaybill-fixture-crypto.so.3` (`common::installed_lib::elf_shared_lib`); a document claiming it gives no binary-tier component for it (SC-002). Control: without the claim, the binary tier lists it.
  - **The file tier:** a certificate the document reports as an entry is not listed by the file tier; the control without the document lists it.
  - **The other readers:** an imported claim on a jar (Maven), a Go binary, and a licence file under `share/doc/<name>/`: none is reported, and no `waybill:co-owned-by` appears. Controls: each is reported without the claim.
  - **`claims.os`** is refused end to end, naming it.
  - **A missing claimed path** produces a WARN, and the scan exits 0.

  Subset green. Commit.

## Phase 5: User Story 3 — a plugin records facts about the scan (P2)

**Goal:** plugin facts appear as their own document-scope rows in all three formats.

**Independent test:** `cargo nextest run --test imported_graph -E 'test(/s1960_us3/)'`.

- [X] T013 [US3] Plugin facts:
  - **Carried:** they travel with `ImportedDocument`.
  - **Emitted:** one document-scope row per key, sorted, beside C326, in `generate/cyclonedx/metadata.rs`, `generate/spdx/annotations.rs` and `generate/spdx/v3_annotations.rs`. A string value as itself, anything else compact JSON in CycloneDX; SPDX through the existing `push` helpers.
  - **Dumped:** `CatalogOutput` (`catalog/mod.rs`) gains a list of `(key, value)` plugin facts that `ImportedCataloger` fills, and `Captured::of` writes them as `FactRow`s, so the dump holds them (research R9).
- [X] T014 [US3] In `imported_graph.rs`, tests `s1960_us3_*`:
  - a fact `inventory-coverage` (bare) becomes `waybill-fixture-cbom:inventory-coverage` in CycloneDX `metadata.properties`, SPDX 2.3 and SPDX 3 document annotations, with the same value in each;
  - a `waybill:x` fact key and an `other:x` key are refused end to end;
  - `--dump-catalogers` writes the facts in the imported cataloger's document.

  Subset green. Commit.

## Phase 6: User Story 4 — a CBOM-shaped plugin, end to end (P2)

**Goal:** the shapes #1810 needs reach all three formats, from a plugin and from a file.

**Independent test:** `cargo nextest run --test imported_graph -E 'test(/s1960_us4/)'`.

- [X] T015 [US4] `s1960_us4_a_cbom_shaped_document` in `imported_graph.rs` (imported as a file) and `s1960_us4_a_cbom_shaped_plugin` in `plugin_runs.rs` (the same document printed by a `#!/bin/sh` plugin that `exec`s `cat`) (research R11). Both read one committed fixture, holding:
  - **entries:** the crypto library (`pkg:generic/waybill-fixture-cryptolib@3.1.0`, source `lib/libwaybill-fixture-crypto.so.3`); `pkg:generic/waybill-fixture-crypto-api@1.0`; the certificate (`pkg:generic/waybill-fixture-server.crt?file-sha256=<digest>`, source `certs/waybill-fixture-server.crt`);
  - **the edge:** `cryptolib provides crypto-api`;
  - **the claim:** the `.so`;
  - **the fact:** `inventory-coverage` as an object.

  For both runs, check in all three formats:
  - the `provides` edge, C327 and the fact;
  - the binary tier does not list the `.so`, and the file tier does not list the certificate (both against controls);
  - `crypto-api` is not an orphan.

  The fixture gives no algorithm a package URL (FR-014).
- [X] T016 [US4] Write the docs:
  - **`docs/reference/cataloger-documents.md`:** "What an import may supply" (relationships, `provides`, claims and which readers read them, facts, dropped edges) and a short CBOM note: #1810 adds native crypto components; no algorithm naming convention is implied.
  - **`docs/reference/sbom-format-mapping.md`:** the rows.
  - **`CHANGELOG.md`:** an `Added` entry linking Trust.

  `plugin_docs_warning` passes, with the new text inside the page that holds Trust.

## Phase 7: Polish

- [X] T017 Write `specs/1960-import-relationships-claims-facts/measurements/mutate.py` (spec 1959's runner, with this subset) and `mutations.md`. Mutate the new logic only:
  - **The checks:** `claims.os`, claim paths, fact keys, relationship parsing.
  - **Joining:** the end check (drop vs keep), the C328 record, the C327 record, the duplicate rule.
  - **`provides`:** each emitter's form; graph completeness following it; one scope pass not following it.
  - **Order:** imports first in running order, entries last.
  - **Claims:** the claim kind; inode and canonical form; each of the three readers' skips (Maven, Go-binary, licence-file).
  - **Relationship checks:** the purl check and the type check in `check()`; the `RelationshipKind` mapping.
  - **Facts:** prefixing, emission, the dump.

  Every survivor is explained or killed (SC-005).
- [X] T018 Add the `CLAUDE.md` Recent Changes entry by hand, and tick the tasks.
- [X] T019 Run the gate. Confirm no Cargo file changed against `main`, every committed SBOM baseline passed unchanged (SC-004), and no "leaky" in the summary.
- [ ] T020 Push, dispatch the corpus with `-f branch=1960-import-relationships-claims-facts`, and open the PR (`Refs #1990`, and `Refs #1810` for the CBOM shape), all in one step. Add the corpus result to the description when it reports.

## Dependencies

- **Setup → Foundational:** T001 → T002 → T003.
- **US1** needs T003. T004 → T005 → T006; T007 → T008 → T009 (T007 needs T005).
- **US2** needs T003. T010 → T011 → T012. Independent of US1's code, but shares the test file.
- **US3** needs T003. T013 → T014.
- **US4** needs US1, US2 and US3. T015, then T016.
- **Polish:** T017 after US4; T018 at any time after T009; then T019 → T020.

## Parallel opportunities

T006's catalog row and T016's docs are writing, so they can be done while a suite runs. US2 (ordering, claims) and US3 (facts) touch different files from US1's emitters, but every code task builds the same crate, so they run in sequence.

## Implementation strategy

- **MVP:** Phases 1–3. Relationships, `provides` included, from an import.
- **Then:** US2 (claims, with the ordering change), then US3 (facts), then US4 (the CBOM shape) and the docs.
- **Then:** polish.

One PR at the end, as one spec.
