# Implementation Plan: Every `waybill:` annotation key is catalogued, and unknown ones are refused (#1835 item 2)

**Branch**: `1955-annotation-key-audit` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1955-annotation-key-audit/spec.md`

## Summary

**One list of component annotation keys** goes in `waybill-common/src/types/annotation_keys.rs`, beside spec 1954's vocabularies. Each key is marked `Component` (catalogued) or `Internal` (research R2). It serves three readers:
- **the emitters' internal filter**, which reads it instead of keeping its own list (R3);
- **component deserialisation**, which refuses any `waybill:` key that is not `Component`, internal keys included (R4, clarification 2);
- **two audits** (clarification 1). A source scan holds every `waybill:` literal in production code to the list or the catalog (R5). A check over all 1,131 committed documents holds every emitted key to the catalog at its scope, and no internal key is emitted (R6).

**The catalog gains a row** for every emitted key without one: 30 proven by the committed documents (R1), plus any the classification of the other 61 finds emitted. Each row has its extractors (R8). `waybill:enrichment-patch[N]` gets a document-scope row (R7). No document changes.

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate.
- **Primary dependencies:** existing only:
  - `serde` and `serde_json`, and `thiserror` for `UnknownKey`;
  - spec 1954's `vocab::deserialize_annotations`;
  - spec 1723's catalog parser (`Scope`) and the extractor macros.

  **Zero new Cargo dependencies.**
- **Storage:** none.
- **Testing:**
  - `cargo nextest` (the gate);
  - unit tests in `annotation_keys.rs`: the boundary, and the release build (`cargo test --release -p waybill-common`);
  - the list-against-catalog test, the source scan and the document check, in `waybill-cli`;
  - the ten `holistic_parity` tests over the new rows;
  - the corpus.
- **Target platform:** every host waybill builds on.
- **Project type:** CLI plus its shared library crate.
- **Performance goals:** none. The boundary check is a binary search per `waybill:` key.
- **Constraints:** byte-identical documents; no key renamed.
- **Scale:**
  - about 200 component keys on the list (168 catalogued, plus the new rows, plus about 20 internal);
  - about 30 or more new catalog rows, each with three extractors;
  - 1,131 committed documents read by the document check (1,165 as first counted, which included 34 uncommitted `*.actual.json` files; research, T001 amendment).

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| III. Fail closed | Pass. An unknown or internal `waybill:` key is refused at the boundary in every profile. |
| IV. Type-driven correctness | Pass. The keys are one typed list, with a kind per key. |
| V. Specification compliance | Pass. Every key keeps its name and place; documents are byte-identical. |
| VI. Three-crate architecture | Pass. The list sits in `waybill-common`, beside the deserialisation it serves. |
| VII. Test isolation | Pass. Unit tests and committed documents; no network or privileges. |
| X. Transparency | Pass, and the point: every emitted key gets its catalog row. |
| Pre-PR verification | The full gate, plus the corpus on the branch head. |

**After design:** no violation.

## Project Structure

### Documentation (this feature)

```text
specs/1955-annotation-key-audit/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/annotation-keys.md
├── checklists/requirements.md
└── measurements/
    ├── keys.tsv          # each uncatalogued key: class, writer, emitted by a committed document or not
    ├── predictions.md
    └── mutate.py, mutations.md
```

### Source code

```text
waybill-common/src/types/
├── annotation_keys.rs        # KeyKind, COMPONENT_KEYS, key_kind, UnknownKey, unit tests
└── vocab.rs                  # deserialize_annotations also refuses non-Component waybill: keys
waybill-cli/src/
├── generate/root_selector.rs # is_internal_emission_key reads the list
├── parity/
│   ├── catalog.rs            # the list-against-catalog test
│   └── extractors/{mod,cdx,spdx2,spdx3}.rs   # extractors for the new rows
└── scan_fs/annotation_key_audit.rs           # the source scan and the document check (#[cfg(test)])
docs/reference/sbom-format-mapping.md          # the new rows
```

## Order of work

1. **Classify** (`keys.tsv`): every production literal with no row, and every emitted key with no row (R1). Read each writer: internal, component (emitted or not), document, read-only, or not a key. Record which of the 61 a scan could emit that no fixture does.
2. **Predictions** (`predictions.md`): no document changes; which tests change (the internal-filter tests); which holistic-parity rows the new ones join.
3. **The list:** `annotation_keys.rs`, tests first, with every catalogued component key, every internal key and the new component keys. Then the list-against-catalog test, and `is_internal_emission_key` reading the list, with the unit test that its old set is unchanged. Targeted subset, full suite, commit.
4. **The rows:** a catalog row and three extractors for each emitted uncatalogued key; `waybill:enrichment-patch[N]` per R7. Run `mapping_doc_bidirectional`, the extractor tests and the ten `holistic_parity` tests. A parity failure is a finding to fix or record. Full suite, commit.
5. **The audits:** the source scan and the document check, each with its control. Commit.
6. **The refusal:** `UnknownKey`, `deserialize_annotations` extended, and boundary tests: an unknown key, an internal key, catalogued keys round-trip, a custom key passes. Release-build run. Full suite, commit.
7. **Checks:**
   - mutations of new logic only: the refusal (unknown, and internal), the list-against-catalog test both ways, the internal filter, the source scan, and the document check (an unknown key, a scope mismatch, an emitted internal key);
   - the CHANGELOG, and the `CLAUDE.md` entry by hand;
   - the gate, the corpus (`-f branch=`), the PR;
   - after the land, a comment on #1835 (item 2 done; plugin namespaces wait for #453/#1836).

## Complexity Tracking

None.
