# Implementation Plan: Import a cataloger document from a file (#1836)

**Branch**: `1958-import-cataloger-document` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1958-import-cataloger-document/spec.md`

## Summary

**The import.** `sbom scan --import-catalogers <FILE>` (repeatable, unstable) reads cataloger documents and validates them in full before the scan (research R3, R4). Each document becomes an imported cataloger, appended to the scan's cataloger list. Its entries therefore reach the dispatcher and every cross-reader pass like a built-in reader's (R1).

**Validation, to catch mistakes:**
- size (64 MiB, R5) and schema version (v1 only);
- unknown fields;
- status `ran`, and no other section than entries;
- the cataloger id: not built-in, not repeated, not reserved;
- annotation keys under decisions A–C, with the cataloger id as the namespace;
- paths relative and inside the root.

**The format moves to v1** with one typed field, a `main-module` role. The dump writes it in place of the annotation, and the import turns it into waybill's own key (R6).

**Provenance.** Every imported component carries C325 `waybill:imported-by`, which is unioned across de-duplication. The document lists the imports in C326 `waybill:imported-documents`. C256 names the imports in `added` (R7, R8). A WARN line per document says its contents were not produced by waybill (R9).

**Example and docs.** A Python standard-library example plugin for a contrived project ships with its output committed (R12). Every doc that mentions the option carries or links the trust warning, enforced by a test (R11).

**Unchanged:** `--no-package-db` with an import is refused (R2). Without the option, the SBOMs do not change.

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189). The example plugin is Python 3, standard library only, outside the shipped binary.
- **Primary dependencies:** existing only: `serde`/`serde_json` (`deny_unknown_fields`), `sha2` + `data-encoding` (the document digest), `clap` (`ArgAction::Append`), `tracing`, `anyhow`; spec 1957's `catalog::document`, spec 1955's `annotation_keys`, spec 1722's `DocumentFacts`. **Zero new Cargo dependencies.**
- **Storage:** none. The documents are read once per scan.
- **Testing:**
  - unit tests in the new `scan_fs/catalog/import.rs`: each validation rule, the key rules, the path rules, the conversion, the role;
  - `tests/imported_documents.rs`: refusals end to end, the passes applying to imported entries, provenance in three formats, C256, the dump, `--split`, an image scan, archive members, unchanged SBOMs;
  - `tests/example_plugin.rs`;
  - the docs-warning test;
  - spec 1957's suite updated for v1.
- **Target platform:** every host waybill builds on. Path checks refuse Windows absolute forms too. The example's reproduction test needs `python3` and says so when it is absent.
- **Project type:** CLI.
- **Performance goals:** no cost without the option; with it, one read and parse per document.
- **Constraints:** SBOMs byte-identical without the option; imports validated before anything is written.
- **Scale:** documents up to 64 MiB; any number of imports. Each id is leaked once per process (R1).

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. The binary gains no dependency. The example is Python outside the binary, as the SPDX 3 validator is (milestone 078). |
| III. Fail closed | Pass. An invalid document, an unknown version, or `--no-package-db` with an import ends the scan before anything is written. |
| IV. Type-driven correctness | Pass. Closed values stay typed (spec 1954); the role is an enum; unknown fields are refused. |
| V. Specification compliance | Pass. New values are waybill annotations with catalog rows in all three formats. |
| VII. Test isolation | Pass. Synthetic trees and documents, offline. |
| VIII. Completeness | Pass. Imported components go through graph completeness and compositions like any other. |
| X. Transparency | Pass, and central: every imported component and the document name what was imported (C325, C326, C256), and stderr says so on every scan. |
| Strict boundaries | Pass. Scan mode only; no trace-mode change, no C, no `.unwrap()` in production. |
| Pre-PR verification | The gate, then the corpus on the branch head. |

**After design:** no violation.

## Project Structure

### Documentation

```text
specs/1958-import-cataloger-document/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/cli.md
├── checklists/requirements.md
└── measurements/
    ├── dump_sizes.sh, dump_sizes.tsv    # R5: the size limit's measurement
    └── mutate.py, mutations.md
```

### Source code

```text
waybill-cli/src/scan_fs/catalog/document.rs   # v1: Role, role field, deny_unknown_fields; Entry::of moves main-module
waybill-cli/src/scan_fs/catalog/import.rs     # new: ImportedDocument, read_document(), checks, ImportedCataloger, to_entry(), the C326 DocumentFact
waybill-cli/src/scan_fs/catalog/selection.rs  # Selection::with_imports
waybill-cli/src/scan_fs/mod.rs                # ScanRequest.imports; for_member sets none; scan_path_with appends catalogers, inserts C326
waybill-cli/src/scan_fs/package_db/mod.rs     # read_all_for_scan takes the extra catalogers
waybill-cli/src/resolve/deduplicator.rs       # C325 unioned
waybill-cli/src/cli/scan_cmd.rs               # --import-catalogers: refuse with --no-package-db, read and validate, WARN, pass on
waybill-common/src/types/annotation_keys.rs   # C325 catalogued
waybill-cli/src/parity/extractors/            # C325, C326 extractors
docs/reference/sbom-format-mapping.md         # C325, C326 rows
docs/reference/cataloger-document.schema.json # v1: role
docs/reference/cataloger-documents.md         # import section, ## Trust, --supplement-cdx comparison
examples/plugins/waybill-fixture-deps/        # the example
waybill-cli/tests/imported_documents.rs       # the suite
waybill-cli/tests/example_plugin.rs           # the example's tests
waybill-cli/tests/cataloger_documents.rs      # v1 updates; goldens regenerated
```

## Order of work

1. **v1, tests first:**
   - `Role` and the `role` field; `Entry::of` moves `main-module`; `deny_unknown_fields`; `SCHEMA` = v1; the schema file.
   - Regenerate spec 1957's goldens, and check the diff is only `schema` and cargo's role (FR-023).
2. **Reading, tests first:** `import.rs` unit tests for every rule in R4 and the size check, then `read_document` and the checks.
3. **Joining:**
   - `ImportedCataloger` and `to_entry` (relative paths to absolute against `ctx.root`; role to annotation; bare keys prefixed; C325 written);
   - `ScanRequest.imports` (none for members), and `scan_path_with` appending the catalogers;
   - the C326 fact; the de-duplication union; `Selection::with_imports`.
4. **The option:** the `--no-package-db` refusal, then read and validate before the dump directory and the scan, the WARN line, and passing the imports on.
5. **Rows:** C325 and C326 in the catalog, `COMPONENT_KEYS`, extractors, parity.
6. **The suite** (`imported_documents.rs`):
   - every refusal (SC-002);
   - the passes applying to imported entries: merge with a built-in finding, scope, graph completeness, root (FR-011);
   - provenance in three formats (SC-001, SC-005), C256, the dump, `--split`, an image, archive members;
   - unchanged SBOMs (SC-003).
7. **The example:** the script, the contrived project, the committed output, the README, and `example_plugin.rs`.
8. **Docs:** the import section and `## Trust`, the `--supplement-cdx` comparison, the CLI reference, the CHANGELOG; the docs-warning test with its control (SC-004).
9. **Mutations** of new logic only (SC-006).
10. **Finish:** the gate, then push, the corpus dispatch and the PR together.

## Complexity Tracking

None.
