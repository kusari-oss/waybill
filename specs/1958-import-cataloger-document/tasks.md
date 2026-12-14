# Tasks: Import a cataloger document from a file (#1836)

**Input:** `specs/1958-import-cataloger-document/`: the spec (5 clarifications), the plan, research R1–R14, the data model, `contracts/cli.md` and the quickstart.
**Base:** `main` at `4a43ff42`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-006 are tests.

**Rules for every task** (the practice since 2026-12-14):
- **Subset per step:** `cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test cataloger_documents --test imported_documents --test example_plugin --test cdx_regression --test spdx_regression --test spdx3_regression --test cataloger_selection`. Drop a `--test` whose file does not exist yet, and add any suite a step touches.
- **The gate** is the only full suite. Never build while a suite runs.
- **Clippy:** `cargo clippy --workspace --all-targets -- -D warnings`. Never `cargo fmt`.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:** only on new logic; the runner selects its subset at build time. Restore with `cp` and check with `cmp`.
- **Code:** no new `unwrap` outside `#[cfg(test)]`, no new dependency. Test trees and documents use synthetic `waybill-fixture-*` names, and test roots are canonicalized (#1977).
- **Trust stance:** plugins are trusted. Checks exist to catch mistakes, with messages that point at them. No defences against a malicious document beyond the spec's rules.
- **Public text:** no mention of moving any built-in cataloger to a plugin.
- **The end:** push, corpus dispatch (`-f branch=`) and PR together; the corpus result is added to the description afterwards; no commit after the corpus run.

## Phase 1: Setup

- [X] T001 Re-derive research's measured facts at the branch head, and correct `research.md` where one has moved:
  - **R3:** no `deny_unknown_fields` in `waybill-cli/src/scan_fs/catalog/document.rs`; `parent_purl` is a `String`.
  - **R6:** of the four reader goldens, only cargo's carries `waybill:component-role`.
  - **R7:** `resolve/deduplicator.rs` merges a loser's annotations with `entry().or_insert`, except the Pants keys.
  - **R8:** `Selection::record` writes `added` when it is not empty.
  - **R2:** `--no-package-db` skips `read_all_for_scan` in `scan_fs/mod.rs`.
  - **Root (analyze U2):** in `generate/root_selector.rs`, one main module is the root whatever its ecosystem (`infer_root`). With several, the ladder applies, and `ECOSYSTEM_PRIORITY` puts `generic` last, after cargo and the rest.

## Phase 2: Foundational (blocking every story)

- [X] T002 Write unit tests first in `waybill-cli/src/scan_fs/catalog/document.rs`, for the v1 format:
  - **`Role`:** serialises as `"main-module"`; any other text fails to deserialise.
  - **`Entry::of`:** moves `waybill:component-role` = `main-module` into `role` and drops it from `annotations`; leaves `workspace-root` and `build-tool` roles as annotations.
  - **`deny_unknown_fields`:** an unknown field is refused at each level: the document, an entry, `binary`, `ecosystem`, a record, `claims`, a fact.
  - **`SCHEMA`:** is `waybill-cataloger-document/v1`.
- [X] T003 Implement v1 in `document.rs`:
  - `Role`, and `Entry.role` (skipped when `None`);
  - the move in `Entry::of`;
  - `#[serde(deny_unknown_fields)]` on every document type;
  - `SCHEMA` v1.

  In `docs/reference/cataloger-document.schema.json`: `const` v1, and `role` with `enum: ["main-module"]`. Add `role` to `s1957_the_schema_enumerations_equal_the_types`. T002 passes.
- [X] T004 Regenerate spec 1957's reader goldens (`WAYBILL_UPDATE_CATALOGER_DOCUMENTS=1 cargo nextest run … --test cataloger_documents`). Check the diff is exactly:
  - the `schema` line in all four;
  - in cargo's main module, `"role": "main-module"` added and the `waybill:component-role` annotation removed (FR-023).

  Update the `v0` assertions in `waybill-cli/tests/cataloger_documents.rs`. Subset green. Commit.
- [X] T005 Write unit tests first in a new `waybill-cli/src/scan_fs/catalog/import.rs`, for `read_document`:
  - **Size:** a file over `SIZE_LIMIT` (64 MiB; make it with `set_len`) is refused before it is read, naming the file and the limit.
  - **Digest:** the SHA-256 is of the file's exact bytes.
  - **Parsing:** non-JSON and an unknown field give the file and the line.
  - **Version:** `v0` is refused with a message saying the format moved to v1; any other version is refused, naming it.
  - **Status:** anything but `ran` is refused.
  - **Missing file:** refused, naming it.
- [X] T006 Implement in `import.rs`:
  - `ImportedDocument { id, sha256, file, entries }`;
  - `SIZE_LIMIT`;
  - `read_document(path) -> anyhow::Result<ImportedDocument>`, doing the size check, read, hash and parse, and the version and status checks.

  Declare the module in `waybill-cli/src/scan_fs/catalog/mod.rs`. T005 passes. Commit.

## Phase 3: User Story 1 — add components waybill cannot read itself (P1) 🎯 MVP

**Goal:** `sbom scan --import-catalogers <FILE>` brings a document's entries into the scan, through the same passes as built-in output.

**Independent test:** `cargo nextest run --test imported_documents -E 'test(/s1958_us1/)'`.

- [X] T007 [US1] Write unit tests first in `import.rs` for `to_entry` and `ImportedCataloger`:
  - **Paths:** `.` becomes the root; `a/b` becomes `<root>/a/b`; `path+file://a` becomes `path+file://<root>/a`.
  - **Role:** `role` becomes `waybill:component-role` = `main-module`.
  - **Keys:** a bare key `k` becomes `<id>:k`; `<id>:k` is kept.
  - **Other fields:** every other field is copied. Check by converting back with `Entry::of` and comparing.
  - **The cataloger:** `ImportedCataloger::id()` is the document's id; `finalize` returns the converted entries.
- [X] T008 [US1] Implement `to_entry(&Entry, id, root) -> PackageDbEntry` and `ImportedCataloger` in `import.rs` (data model):
  - `no_walk` registration; no tags, inputs or claims;
  - the id leaked once with `Box::leak` (research R1), with a comment saying why.

  T007 passes.
- [X] T009 [US1] Wire the import into the scan:
  - **`waybill-cli/src/scan_fs/mod.rs`:** `ScanRequest` gains `imports: &'a [ImportedDocument]`, and `for_member` sets `&[]` (FR-013). `scan_path_with` builds an `ImportedCataloger` per document and passes `SCAN_CATALOGERS` followed by them.
  - **`waybill-cli/src/scan_fs/package_db/mod.rs`:** `read_all_for_scan` takes the extra catalogers.
  - **Context constructions:** update every one that passes through. Builds clean.
- [X] T010 [US1] Add the option in `waybill-cli/src/cli/scan_cmd.rs`: `--import-catalogers <FILE>`, repeatable (`ArgAction::Append`), no environment variable, help starting `[unstable]` and naming `docs/reference/cataloger-documents.md#trust`.
  - **Before anything else:** refuse it with `--no-package-db`, with the message in research R2.
  - **Before the dump directory is created and before the scan:** read every file with `read_document`, and refuse a repeated id across files.
  - **Then:** emit research R9's WARN line per document, and pass the documents to `ScanRequest`.
  - **Test literal:** the `ScanArgs` test literal gets the field.
- [X] T011 [US1] Write `waybill-cli/tests/imported_documents.rs`, with a canonicalized tree holding a cargo crate and its lockfile, and hand-written v1 documents. Tests `s1958_us1_*`:
  - **Components:** two imported packages appear in all three formats.
  - **Merging:** an imported entry with the purl of the cargo dependency becomes one component.
  - **Scope (analyze U1):** an imported entry with **no** declared scope, depended on only by an imported development-scope entry, gets the non-runtime scope from the existing scope pass, in all three formats. Control: when an imported runtime entry also depends on it, it stays runtime. An entry that declares its own scope would pass without the pass running.
  - **Graph completeness:** an imported entry nothing depends on makes the graph `partial` (C104, orphaned count in C105), and the control where the main module depends on it is `complete`. Measured at T011: such an entry gets no per-component orphan reason, because no classifier rule explains it; that is existing behaviour for unexplained orphans, not this spec's.
  - **Root (analyze U2):** in a tree of its own, with no cargo crate, an imported main module is the root and its packages hang from it. Beside the cargo crate's main module, the root and its heuristic equal those of the same tree with an npm package in place of the import, two built-in main modules (measured: the synthetic placeholder; research R6, corrected).
  - **Keys:** a bare key and an `<id>:` key both appear as `<id>:…`.
  - **stderr:** carries the WARN line with the path, id and digest.
  - **`--no-package-db`:** with an import, refused with exit 1.
  - **`--split`:** the imported main module has its own document.
  - **An image scan** (`common::synthetic_image`): imported paths resolve under the image's root.
  - **Archive members:** a tree with a tar member gets the imported component once, with no `!/` path.
  - **Empty document (analyze C1):** a document with no entries is accepted, and its cataloger is recorded as having run (its dumped document says `ran`).
  - **Duplicate entries (analyze C1):** two entries with one purl in one document become one component.

  Subset green. Commit.

## Phase 4: User Story 2 — a bad document is refused before anything is written (P1)

**Goal:** every mistake in a document ends the scan with a message that points at it, and nothing is written.

**Independent test:** `cargo nextest run --bins --test imported_documents -E 'test(/s1958_us2|import::tests/)'`.

- [X] T012 [US2] Write unit tests first in `import.rs`, one per research R4 rule, each checking the message names the file, `entries[<i>]`, the purl and the value:
  - **Sections:** non-empty `records`, `components`, `relationships`, `claims`, `facts` and `process_state`; empty lists are accepted.
  - **Cataloger id:**
    - a bad pattern;
    - a built-in id (`cargo`);
    - each reserved id (`waybill`, `cdx`, `spdx`);
    - a repeat across two documents, via the function `scan_cmd` uses.
  - **Keys:** `waybill:x`, an internal `waybill:` key and `other:x` are refused; a bare key and `<id>:x` are accepted.
  - **Paths:** `""`, `/abs`, `C:\x`, `\\server\x`, `../x`, `a/../b`, `outside-scan-root:x`, `path+file:///abs` and `path+file://../x` are refused; `.`, `a/b` and `path+file://a` are accepted.
  - **`parent_purl`:** an invalid one is refused.
- [X] T013 [US2] Implement the checks in `import.rs`, called by `read_document` after parsing. T012 passes.
- [X] T014 [US2] In `imported_documents.rs`, tests `s1958_us2_*`: one end-to-end case per refusal row of `contracts/cli.md`. Each:
  - exits 1;
  - the message contains the expected file and value;
  - no SBOM file exists;
  - the `--dump-catalogers` directory given was not created (SC-002).

  Subset green. Commit.

## Phase 5: User Story 3 — a reader of the SBOM can tell what was imported (P2)

**Goal:** the provenance is in all three formats.

**Independent test:** `cargo nextest run --bins --test imported_documents -E 'test(/s1958_us3/)'`.

- [X] T015 [US3] Add C325 `waybill:imported-by`:
  - **`to_entry` (`import.rs`):** writes it on every imported entry.
  - **`waybill-cli/src/resolve/deduplicator.rs`:** unions it, sorted and de-duplicated. Unit test: a built-in finding and two imports of one purl give an array of the two imports.
  - **`waybill-common/src/types/annotation_keys.rs`:** lists it in `COMPONENT_KEYS`.
  - **`docs/reference/sbom-format-mapping.md`:** a C325 row with scope `component`.
  - **`waybill-cli/src/parity/extractors/`:** its three extractors (`SymmetricEqual`).
- [X] T016 [US3] Add C326 `waybill:imported-documents`:
  - **`import.rs`:** a `DocumentFact` beside `ImportedDocument`, archive rule `ParentOnly`, whose row is a sorted array.
  - **`scan_path_with`:** inserts it into the scan's `DocumentFacts` when there is an import.
  - **The catalog:** a C326 row with scope `document`, and its three extractors.
  - **Spec 1723's test** that every declared key has a document-scope row passes.
- [X] T017 [US3] Add `Selection::with_imports(ids)` in `waybill-cli/src/scan_fs/catalog/selection.rs`. Unit test: `added` and `ran` include the imports, and `differs()` is true. `scan_cmd` calls it with the documents' ids.
- [X] T018 [US3] In `imported_documents.rs`, tests `s1958_us3_*`:
  - **C325:** every imported component carries it in all three formats; the merged component carries it too (SC-001).
  - **C326:** lists the documents sorted.
  - **C256:** has `added`.
  - **Parity:** the three formats agree on C325 and C326 by the parity extractors (SC-005).
  - **The dump:** with `--dump-catalogers`, the imported cataloger's document says `ran` and holds its entries.
  - **With a deselection (analyze C1):** `--catalogers=-npm` plus an import gives C256 with the import in `added` and `npm` in `deselected`, and npm stays out.

  Subset green. Commit.

## Phase 6: User Story 4 — a worked example, and an honest warning (P2)

**Goal:** someone can copy the example, and every doc that mentions the option says what the risk is.

**Independent test:** `cargo nextest run --test example_plugin --test plugin_docs_warning`.

- [X] T019 [P] [US4] Write the example under `examples/plugins/waybill-fixture-deps/` (research R12):
  - **`project/waybill-fixture.deps`:** a `project` line and three packages with owners.
  - **`waybill_fixture_deps.py`:** Python 3, standard library only, `-I -B`-safe. It writes a v1 document to stdout: the project as an entry with `role: main-module`, depending on each package; each package as `pkg:generic/<name>@<version>` with the bare key `owner`.
  - **`expected/waybill-fixture-deps.json`:** the script's output, committed.
  - **`README.md`:** the trust warning first, then what it does, how to run it, and a link to `docs/reference/cataloger-documents.md#trust`.
- [X] T020 [US4] Write `waybill-cli/tests/example_plugin.rs`:
  - **`s1958_us4_the_example_imports`:** scan `project/` with the committed output in all three formats. The packages carry `waybill-fixture-deps:owner`, the root is the project, and C325 and C326 are present.
  - **`s1958_us4_the_script_reproduces_its_output`:** with `python3` on `PATH`, run it with `-I -B` and compare stdout byte for byte.
    - Without `python3`, when `CI` is set on Linux or macOS, fail: those runners have it, so its absence means the test exercised nothing (analyze U3).
    - Elsewhere, print `S1958-PYTHON-ABSENT` and return.
- [X] T021 [US4] Write the docs:
  - **`docs/reference/cataloger-documents.md`:** an "Importing a document" section (the rules from `contracts/cli.md`, provenance, when to use `--supplement-cdx` instead), and a `## Trust` section with User Story 4's four statements.
  - **The CLI reference:** a `--import-catalogers` row in `docs/user-guide/cli-reference.md`, linking the trust section.
  - **`docs/architecture/scanning.md`:** the two mentions of the plugin boundary link the trust section.
  - **`CHANGELOG.md`:** an `Added` entry linking it.
- [X] T022 [US4] Write the docs-warning test, `waybill-cli/tests/plugin_docs_warning.rs`:
  - **The checker:** a function that is true when a text either does not mention `--import-catalogers`, or contains the `## Trust` section or a link to `cataloger-documents.md#trust`.
  - **Control:** unit cases for both outcomes, including a text that mentions the option and has neither.
  - **The scan:** run the checker over every `*.md` under `docs/` and `examples/`, plus `README.md` and `CHANGELOG.md`.
  - **Help:** a test that `waybill sbom scan --help` mentions the trust section beside the option (SC-004).

  Subset green. Commit.

## Phase 7: Polish

- [X] T023 Write `specs/1958-import-cataloger-document/measurements/mutate.py` (spec 1957's runner, with this subset) and `mutations.md`. Mutate the new logic only:
  - **Reading:** each R4 check; the size check; the version and status checks.
  - **`to_entry`:** the path join, the role, the key prefix, C325.
  - **Joining:** the de-duplication union; `for_member` setting none; the `--no-package-db` refusal; `Selection::with_imports`; C326's insertion.
  - **Format:** the `Entry::of` role move; `deny_unknown_fields` on an entry.
  - **Output:** the WARN line.

  Every survivor is explained or killed (SC-006).
- [X] T024 Add the `CLAUDE.md` Recent Changes entry by hand, and tick the tasks.
- [ ] T025 Run the gate. Confirm no Cargo file changed against `main`, and that every committed SBOM baseline passed unchanged (SC-003).
- [ ] T026 Push, dispatch the corpus with `-f branch=1958-import-cataloger-document`, and open the PR (`Refs #1836`), all in one step. Add the corpus result to the description when it reports.

## Dependencies

- **Setup → Foundational:** T001 → T002 → T003 → T004; T005 → T006. T004 and T006 are independent of each other.
- **US1** needs T004 and T006. T007 → T008 → T009 → T010 → T011.
- **US2** needs T006 for the unit tests (T012, T013) and T010 for the end-to-end tests (T014).
- **US3** needs US1's join (T009, T010). T015, T016 and T017 touch different files; T018 needs all three.
- **US4:** T019 can be written at any time after T003 (it needs v1). T020 needs US1 and US3. T021 and T022 need T010 (the option's name and help).
- **Polish:** T023 after US4; T024 at any time after T011; then T025 → T026.

## Parallel opportunities

T019's example and T021's docs are writing, not building, and can be done while a suite runs. T015, T016 and T017 touch separate files. Code tasks otherwise run in sequence: every one builds the same crate.

## Implementation strategy

- **MVP:** Phases 1–3 (v1, reading, the join, the option). A hand-written document then imports.
- **Then:** US2 (the checks) before anything is pushed: an import without its checks is not shippable.
- **Then:** US3 (provenance), then US4 (the example and the warning).
- **Then:** polish.

One PR at the end, as one spec.
