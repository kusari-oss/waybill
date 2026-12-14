# Tasks: A serialised document per cataloger (#1485)

**Input:** `specs/1957-cataloger-document-dump/`: the spec (3 clarifications), the plan, research R1–R10, the data model, `contracts/cli.md` and the quickstart.
**Base:** `main` at `8ff5c2a6`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-005 are tests.

**Rules for every task** (the practice since 2026-12-14):
- **Subset per step:** `cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test cataloger_documents --test cdx_regression --test spdx_regression --test spdx3_regression`, adding `--test <name>` for any suite a step touches.
- **The gate** is the only full suite. Never build while a suite runs.
- **Clippy:** `cargo clippy --workspace --all-targets -- -D warnings`. Never `cargo fmt`.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:** only on new logic; the runner selects its subset at build time. Restore with `cp` and check with `cmp`.
- **Code:** no new `unwrap` outside `#[cfg(test)]`, no new dependency. Test trees use synthetic `waybill-fixture-*` names, and test roots are canonicalized (#1977).
- **The end:** push, corpus dispatch (`-f branch=`) and PR together; the corpus result is added to the description afterwards; no commit after the corpus run.

## Phase 1: Setup

- [X] T001 Write `specs/1957-cataloger-document-dump/measurements/entries.md` by reading the code, not by patching it (analyze I1): which fields the cargo, pip, dpkg and binary-tier readers set on an entry, and where and in which spelling each records its paths. The count of paths outside the root is measured later with the dump itself (T008a).

## Phase 2: Foundational (blocking every story)

- [X] T002 Write unit tests first in a new `waybill-cli/src/scan_fs/catalog/document.rs`:
  - **`relative`:** a path under the canonical root and under the given spelling; the root itself (`.`); a `path+file://` marker; a Windows-separated path on Windows only; a path outside the root (`outside-scan-root:<file name>`).
  - **An entry:**
    - its narrow fields go to `binary` and `ecosystem` only when set, and the objects are absent otherwise;
    - internal keys go to `process_state`, and other keys, `waybill:` and bare, to `annotations`;
    - `depends` comes out sorted and de-duplicated.
  - **A document:**
    - entries sorted per research R6;
    - claims sorted, relative, without inode numbers;
    - facts with no JSON form omitted;
    - empty sections omitted;
    - a component's internal keys moved to `process_state`.
  - **Status:** each `CatalogerStatus` maps to its R5 text.
- [X] T003 Implement `document.rs` (data model): `CatalogDocument`, `Entry` and their parts (serde, `skip_serializing_if` for empty sections), `relative`, the conversion from a captured output, and `DumpSink` (a `Mutex<Vec<CatalogDocument>>`). Declare the module in `scan_fs/catalog/mod.rs`. T002 passes. Commit.

## Phase 3: User Story 1 — see what each cataloger said (P1) 🎯 MVP

**Goal:** `sbom scan --dump-catalogers <DIR>` writes one document per cataloger, with its status, as it returned its output.

**Independent test:** `cargo nextest run --test cataloger_documents -E 'test(/s1957_us1/)'`.

- [X] T004 [US1] Add `dump: Option<&'a DumpSink>` to `CatalogContext` (`scan_fs/catalog/mod.rs`). Every literal construction (16 at the base, listed by `grep -rn "CatalogContext {" waybill-cli/src`) takes `dump: None`. Builds unchanged.
- [X] T005 [US1] Capture in `waybill-cli/src/scan_fs/catalog/dispatch.rs`, as research R1 describes:
  - **`finalize_all`:** after the undeclared-fact and undeclared-claim checks, prepend the walk-pushed entries, then capture the output before `os_claims`, `claims` and `known_gaps` are taken. At the end of each cataloger's iteration (including the not-registered and failed branches), push its document with its final status and its C255 records.
  - **`finalize_unwalked`:** the same.
  - **When `ctx.dump` is `None`:** nothing is captured, and the order of everything else is unchanged.
- [X] T006 [US1] In `waybill-cli/src/scan_fs/mod.rs`, `ScanRequest` carries the sink to every context it builds; `ScanRequest::for_member` sets `None`.
- [X] T007 [US1] In `waybill-cli/src/cli/scan_cmd.rs`, add `--dump-catalogers <DIR>` (help starts `[unstable]`, per `contracts/cli.md`):
  - **Before the scan:** refuse a non-directory path (exit 1, the contract's message) and create a missing directory.
  - **During it:** create the sink and pass it to the scan and to the resolved-phase run.
  - **After the scan, before any SBOM is written:** first add a `kept-out` document for every cataloger in the four lists that has none and that `FlagState::kept_out_by` keeps out (research R1, analyze U1: under `--no-package-db` the tree-phase dispatch never runs). Then write each document as `<DIR>/<id>.json` (pretty JSON, trailing newline) through a temporary file renamed into place. A failure ends the scan naming the file.
- [X] T008 [US1] Write `waybill-cli/tests/cataloger_documents.rs`, with a canonicalized synthetic tree (cargo with lockfile, `requirements.txt`, a dpkg database with `os-release`, an ELF library). Tests `s1957_us1_*`:
  - one document per cataloger in `waybill catalogers list`, each naming its cataloger and status;
  - the cargo, pip and dpkg documents hold their entries with raw dependency names;
  - with `--catalogers=-npm`, `npm`'s document says `deselected` with its record; without `--nix-closure` the closure read runs and finds nothing, so `nix_closure` says `ran` (spec 1718 measured it; the document reports what the scan recorded);
  - with `--no-package-db`, every cataloger still has a document, and the tree-phase ones say `kept-out` (analyze U1). A test-only check fails on any cataloger without a document;
  - an image scan (`common::synthetic_image`): no document holds the extracted root's temporary path, and the binary document's paths are image-relative (analyze C1);
  - a read-only `<DIR>`: exit 1 and no SBOM written, skipped when permissions do not bind (as spec 1702's mode tests are; analyze C2);
  - no document contains the absolute root (either spelling), an inode, a timestamp, or a spec 1955 internal key in an `annotations` map;
  - the SBOMs are byte-identical with and without the option;
  - a file passed as `<DIR>` is refused with exit 1 and nothing written;
  - a tree with a tar holding a crate dumps no member documents (the member's cargo entries are absent from `cargo.json`).

  Run the subset. Commit.
- [X] T008a [US1] With the dump as the instrument (analyze I1), write `specs/1957-cataloger-document-dump/measurements/outside-root.md`: how often `outside-scan-root:` appears, and from which catalogers, on the suite's tree and on two cached corpus trees (`~/.cache/waybill/corpus`).

**Checkpoint:** the dump is usable for triage.

## Phase 4: User Story 2 — a reader change shows in its own golden (P1)

**Goal:** reader goldens for cargo (lockfile), pip (manifest), dpkg (installed database) and the binary tier; deterministic dumps.

**Independent test:** `cargo nextest run --test cataloger_documents -E 'test(/s1957_us2/)'`.

- [X] T009 [US2] Add `s1957_us2_reader_goldens`. The four documents are compared to `waybill-cli/tests/fixtures/cataloger_documents/{cargo,pip,dpkg,binary}.json`, written with `WAYBILL_UPDATE_CATALOGER_DOCUMENTS=1` and checked by reading them, against T001's field listing, before committing.
- [X] T010 [US2] Add `s1957_us2_two_scans_give_identical_dumps`: two scans of one tree (separate temporary roots, same content) give byte-identical directories. Run the subset. Commit.

## Phase 5: User Story 3 — a format external tools can target (P2)

**Goal:** a committed schema every dumped document validates against.

**Independent test:** `cargo nextest run --test cataloger_documents -E 'test(/s1957_us3/)'`, and the schema unit test.

- [X] T011 [US3] Write `docs/reference/cataloger-document.schema.json` (JSON Schema 2020-12) from the data model: required header fields, the status enumeration, the record shape, the entry with its `binary`, `ecosystem`, `annotations` and `process_state` objects, and closed values enumerated with spec 1954's texts.
- [X] T012 [US3] In `document.rs`'s tests, add `s1957_the_schema_enumerations_equal_the_types`: the schema's status enumeration equals the status texts, and each vocabulary enumeration equals its `vocab` type's `TEXTS`, in both directions.
- [X] T013 [US3] Add `s1957_us3_every_document_validates` to the suite: every document from the mixed-tree scan, and the four goldens, validate against the schema with `jsonschema`. Its control is a document with an unknown status, which fails. Run the subset. Commit.

## Phase 6: Polish and cross-cutting

- [X] T014 Write `specs/1957-cataloger-document-dump/measurements/mutate.py` (spec 1956's runner, build-time subset) and `mutations.md`. Mutations of new logic only:
  - `relative`'s branches: under the root, the given spelling, the marker, outside the root;
  - entry sorting and `depends` de-duplication;
  - the `process_state` separation;
  - the `binary` and `ecosystem` objects present when empty;
  - capture after the claims are taken (the claims vanish);
  - the status mapping;
  - `for_member` passing the sink;
  - writing after the SBOMs;
  - one reader's output changed, which must fail that reader's golden only (SC-005).
- [X] T015 Write:
  - `docs/reference/cataloger-documents.md`: what the documents are, `[unstable]`, the format version, how to read one, and the schema's location;
  - a link from `docs/user-guide/cli-reference.md`'s `sbom scan` section;
  - the CHANGELOG (`Unreleased`, `Added`);
  - the `CLAUDE.md` "Recent Changes" entry, by hand.
- [ ] T016 Run the gate. Confirm no Cargo file changed against `main`.
- [ ] T017 Push, dispatch the corpus with `-f branch=1957-cataloger-document-dump`, and open the PR (`Refs #1485`), all in one step. Add the corpus result to the description when it reports.

  After the land:
  - sync `main`;
  - close #1485 if nothing remains, noting that #1836 is next;
  - update memory.

## Dependencies

- **T001** comes before code.
- **T002–T003** block every story.
- **US1 (T004–T008)** comes first: US2 and US3 read its dumps.
- **US2 (T009–T010)** and **US3 (T011–T013)** each need US1. They share the suite file, so they run in sequence.
- **Polish:** T014 after US3; T015 at any time after T008; then T016 → T017.

## Parallel opportunities

T011's schema and T015's documentation are writing, not building, and can be done while a suite runs. Code tasks run in sequence.

## Implementation strategy

**MVP:** US1 (the dump), which gives triage on its own. US2 adds the localised goldens, and US3 the schema that #1836 builds on.
