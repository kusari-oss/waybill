# Implementation Plan: Imports and plugins supply relationships, path claims and document facts (#1990)

**Branch**: `1960-import-relationships-claims-facts` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1960-import-relationships-claims-facts/spec.md`

## Summary

**Relationships.** The scan starts consuming a cataloger's returned relationships, joining them after the entry-derived edges and before the component passes (research R1). An end not in the scan drops the edge, with a WARN and C328 (R8).

**`provides`.** A new relationship type (R2), written natively in each format: CycloneDX `dependencies[].provides`, SPDX 2.3 `OTHER` and SPDX 3 `other`, each with comment `provides`. Graph completeness, orphan classification and `--split` follow it; the dependency passes do not (R3).

**What an import may supply.** Spec 1958's import accepts three more things (R10):
- **relationships**, a wire type `{from, to, type}` (R7);
- **ordinary path claims** (`claims.other`), kept as a set of their own and skipped by every reader of claims (the binary tier, Maven, the Go-binary reader, the licence-file reader), because imports now run first; their entries are still collected last (R4, R5, clarification 5);
- **document facts**, keyed under the cataloger's namespace and emitted one row per key in all three formats (R6).

**Records.** C327 lists the imported edges kept; the dump carries all three sections (R9).

**Proof.** A CBOM-shaped fixture, as a plugin and as a file, checks every shape in all three formats (R11). The format stays v1, and without the new sections nothing changes.

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate.
- **Primary dependencies:** existing only: `serde`/`serde_json`, `tracing`, `anyhow`; specs 1958–1959's `catalog::{import, plugin, document}`; the spec 1722 document-facts path; the parity extractors. **Zero new Cargo dependencies.**
- **Storage:** none.
- **Testing:**
  - unit tests in `import.rs`, `document.rs` and the emitters;
  - a new `tests/imported_graph.rs` (not platform-gated): relationships, `provides`, claims and the four readers, facts, dropped edges, `--split`, ordering, the CBOM fixture as a file, refusals; the same fixture as a plugin in `plugin_runs.rs`;
  - spec 1958–1959 suites updated where an import's refusals changed;
  - parity through `row_all_formats`;
  - the build-time subset per step, and the gate once.
- **Target platform:** every host. Plugin-run tests are Unix-only, as in spec 1959.
- **Project type:** CLI.
- **Performance goals:** none. Without the new sections nothing new runs.
- **Constraints:** SBOMs byte-identical without the new sections; no test leaves a process behind.
- **Scale:** relationships and facts bounded by the 64 MiB document limit.

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust | Pass; no new dependency. |
| III. Fail closed | Pass. A malformed relationship, claim or fact ends the scan before anything is written. A dangling edge is dropped *with a record* in the SBOM and on stderr, not silently (clarification 1). |
| IV. Type-driven correctness | Pass. `Provides` is a typed variant; the relationship wire type is typed; exhaustive matches force a decision at every site. |
| V. Specification compliance | Pass. `provides` is written in each format's native form (CycloneDX's field; SPDX's own `OTHER`/`other` for relationships its list lacks). New `waybill:` rows (C327, C328) have catalog rows in all three formats. |
| VIII. Completeness | Pass. Graph completeness follows `provides`, so provided components are not misreported as orphans; dropped edges are recorded. |
| X. Transparency | Pass. Imported edges, dropped edges and plugin facts are each visible in the SBOM. |
| Pre-PR verification | The gate, then the corpus on the branch head. |

**After design:** no violation.

## Project Structure

### Documentation

```text
specs/1960-import-relationships-claims-facts/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/document.md
├── checklists/requirements.md
└── measurements/
    └── mutate.py, mutations.md
```

### Source code

```text
waybill-common/src/resolution.rs                 # RelationshipType::Provides
waybill-cli/src/scan_fs/catalog/document.rs      # RelationshipDoc {from, to, type}; Captured writes plugin facts; schema
waybill-cli/src/scan_fs/catalog/import.rs        # accept relationships, claims.other, facts; checks; ImportedCataloger output (relationships, claims, plugin facts); C327/C328 facts
waybill-cli/src/scan_fs/catalog/mod.rs           # CatalogOutput carries plugin facts; ClaimKind::Imported, ClaimUnions.imported, CatalogContext.imported_claims
waybill-cli/src/scan_fs/catalog/dispatch.rs      # the third claim union
waybill-cli/src/scan_fs/package_db/{maven,go_binary,licence_files/mod}.rs  # skip a file an import claims
waybill-cli/src/scan_fs/package_db/mod.rs        # imports first in run order, entries last
waybill-cli/src/scan_fs/mod.rs                   # consume catalog relationships (guard narrowed); drop-with-record; the ten non-exhaustive sites
waybill-cli/src/generate/cyclonedx/dependencies.rs  # provides
waybill-cli/src/generate/spdx/{relationships,v3_relationships}.rs  # OTHER/other + comment
waybill-cli/src/generate/{cyclonedx/metadata.rs, spdx/annotations.rs, spdx/v3_annotations.rs}  # plugin fact rows, C327, C328
waybill-cli/src/generate/graph_completeness/, orphan_reason.rs, split.rs  # follow provides
waybill-cli/src/parity/extractors/               # provides row, C327, C328
docs/reference/sbom-format-mapping.md            # rows
docs/reference/cataloger-document.schema.json    # relationship item, type enum
docs/reference/cataloger-documents.md            # import sections, provides, claims, facts, CBOM note
waybill-cli/tests/imported_graph.rs              # the suite
waybill-cli/tests/plugin_runs.rs                 # the CBOM fixture as a plugin
```

## Order of work

1. **`Provides`, tests first.** Add the variant and let the compiler list every exhaustive match. Decide each one, and each of the ten non-exhaustive sites, per research R3.
2. **Emitting `provides`:** CycloneDX `provides`; SPDX 2.3 `OTHER`/comment; SPDX 3 `other`/comment; a parity row. Unit tests on each emitter.
3. **The wire type:** `RelationshipDoc`, and the schema's relationship item.
4. **Consuming relationships:** join after the entry edges, check the ends, drop with WARN and C328, record C327, de-duplicate; the guard narrowed.
5. **Ordering and claims:** imports first in run order, their entries collected last; the imported claim set; the three readers skip it; tests that a built-in finding still wins a tie and that each reader skips a claimed file.
6. **Imports accept the new sections:** relationships, `claims.other` (OS claims refused), facts. The checks with their messages; `ImportedCataloger`'s output; plugin facts carried to the emitters and the dump.
7. **Fact emission:** one row per key, three formats, sorted.
8. **The suite:** the CBOM fixture as a file and as a plugin, every R11 check, the refusals, the dropped edge, ordering, and SBOMs unchanged without the sections.
9. **Docs:** the reference page (relationships, `provides`, claims and what reads them, facts, the CBOM note and its limits), the catalog rows, the CHANGELOG, the docs test.
10. **Mutations** of new logic only, then the gate, then push, the corpus dispatch and the PR together.

## Complexity Tracking

None.
