# Implementation Plan: A serialised document per cataloger (#1485)

**Branch**: `1957-cataloger-document-dump` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1957-cataloger-document-dump/spec.md`

## Summary

**The document.** A versioned wire type, `CatalogDocument` (`scan_fs/catalog/document.rs`), is converted from a cataloger's output at the dispatcher. That happens as each cataloger is finalised: after validation, before its claims and gaps are folded into the scan (research R1), and so before any cross-reader pass (clarification 3).

**Which catalogers.** Every cataloger in the scan's lists gets a document with its status and its C255 records (clarification 2). Archive member runs are not captured (R2).

**What an entry holds** (R3):
- common fields;
- a `binary` object and an `ecosystem` object for the narrow fields;
- `annotations`, and `process_state` for spec 1955's internal keys (clarification 1).

**The rules:**
- **Paths** are relative to the scan root, and a path outside the root becomes `outside-scan-root:<file name>` (R4).
- **Internal facts** are omitted.
- **Ordering** is fixed, and there are no timestamps (R6).

**The option and its checks.** `sbom scan --dump-catalogers <DIR>` (unstable) writes the documents before the SBOMs (R7). A committed JSON Schema describes them (R8). Reader goldens cover cargo, pip, dpkg and the binary tier (R9). The SBOMs do not change.

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate.
- **Primary dependencies:** existing only: `serde`/`serde_json`, `clap`, `tempfile` (atomic writes), spec 1954's `vocab`, spec 1955's `annotation_keys`. Dev: `jsonschema` 0.46 (already used for the CycloneDX and SPDX schemas). **Zero new Cargo dependencies.**
- **Storage:** files the operator asks for; nothing else.
- **Testing:**
  - the new `tests/cataloger_documents.rs` (goldens, schema validation, determinism, path and key checks, statuses, unchanged SBOMs);
  - unit tests in `document.rs` (conversion, paths, ordering, process state, components);
  - the build-time subset per step, and the gate once.
- **Target platform:** every host waybill builds on. Path conversion handles `\` on Windows the way `sbom_path` does.
- **Project type:** CLI.
- **Performance goals:** no cost without the option (capture is skipped when `ctx.dump` is `None`).
- **Constraints:** SBOMs byte-identical; documents deterministic.
- **Scale:** 46 documents per scan; one module, one dispatcher change, 16 context constructions, one option.

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust | Pass; no new dependencies. |
| III. Fail closed | Pass. A bad `<DIR>` is refused before the scan; a write failure ends it before any SBOM is written. |
| IV. Type-driven | Pass. The wire type is its own type, with typed closed values. |
| V. Specification compliance | Pass. The SBOMs are unchanged. |
| VII. Test isolation | Pass. Synthetic trees, offline. |
| X. Transparency | Pass, and the point: what each cataloger said, and its status, is visible. |
| Pre-PR verification | The gate, then the corpus on the branch head. |

**After design:** no violation.

## Project Structure

### Documentation

```text
specs/1957-cataloger-document-dump/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/cli.md
├── checklists/requirements.md
└── measurements/
    ├── entries.md               # what each sample reader's entries hold, from the code
    ├── outside-root.md          # how often `outside-scan-root:` occurs, measured with the dump
    └── mutate.py, mutations.md
```

### Source code

```text
waybill-cli/src/scan_fs/catalog/document.rs     # CatalogDocument, Entry, relative(), from_output(), DumpSink
waybill-cli/src/scan_fs/catalog/mod.rs          # CatalogContext.dump; module declaration
waybill-cli/src/scan_fs/catalog/dispatch.rs     # capture in finalize_all and finalize_unwalked
waybill-cli/src/scan_fs/mod.rs                  # ScanRequest carries the sink; for_member sets None
waybill-cli/src/cli/scan_cmd.rs                 # --dump-catalogers: validate, create the sink, write before the SBOMs
docs/reference/cataloger-document.schema.json   # the schema
waybill-cli/tests/cataloger_documents.rs        # the suite
waybill-cli/tests/fixtures/cataloger_documents/ # the four reader goldens
```

## Order of work

1. **Read:** what a cargo, a pip, a dpkg and a binary-tier entry hold, and where each records paths (`measurements/entries.md`, from the code). Paths outside the root are counted later with the dump itself (analyze I1).
2. **The wire type, tests first:** `document.rs` unit tests (paths in each spelling and outside the root, a `path+file://` marker, inode-free claims, ordering, `process_state`, the binary and ecosystem objects present only when set, a component's internal keys moved), then the type and its conversion.
3. **Capture:** `CatalogContext.dump` (the 16 constructions take `None`); `finalize_all` and `finalize_unwalked` capture as R1 describes; `ScanRequest` and `for_member`.
4. **The option:** `--dump-catalogers` (validate, sink, write before the SBOMs, atomic).
5. **The schema,** and the unit test that holds its enumerations equal to `CatalogerStatus` and the `vocab` texts.
6. **The suite** (R9). Goldens written once, then checked.
7. **Mutations** of new logic only: path conversion (each branch), ordering, process-state separation, capture placement (after the claims are taken), the status mapping, the member exclusion, write-before-SBOM.
8. **Docs:** a page `docs/reference/cataloger-documents.md` (what, unstable, how to read one), the CHANGELOG, and `CLAUDE.md` by hand.
9. **Finish:** the gate, then push, the corpus dispatch and the PR together.

## Complexity Tracking

None.
