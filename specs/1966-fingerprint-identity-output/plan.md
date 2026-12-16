# Implementation Plan: Fingerprint identities and versions in the output

**Branch**: `1966-fingerprint-identity-output` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1966-fingerprint-identity-output/spec.md`

## Summary

Write what spec 1965's symbol-set engine concludes, in three places:
- **CycloneDX identity:** each symbol identification's identity entry concludes the component's package URL, and its `binary-analysis` method states the observed evidence (library, set, counts) as its `value`. Symbol-only evidence is 0.8; a banner stays 0.85.
- **Version range:** for OpenSSL `libcrypto` identified by symbols with no version from other evidence, a `waybill:version-range` row (C335) from the identity corpus's `versions`, in every format.
- **C283:** leaves CycloneDX's properties, where the native value now carries it.

`waybill:identity-candidates` (C334) is not built: no file in the census needs it (research R2, clarification Q1).

## Technical Context

**Language/Version**: Rust stable, workspace toolchain pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `serde`/`serde_json`, `tracing`; spec 1965's `identity::symbols` (decodes `versions`, now kept), `binary::symbol_match`, `library_identity::reconcile_fingerprints`, the CycloneDX evidence builder. **Zero new Cargo dependencies** (FR-016).
**Storage**: N/A. Everything is in process for one scan; the `versions` data is part of the embedded snapshot and the cache, unchanged since spec 1965.
**Testing**: `cargo nextest` (build-time subset per step; the gate as the only full suite); synthetic binaries from the snapshot's own sets and from per-series symbol lists built from the snapshot's `versions`; the shared CycloneDX 1.6/1.7 validators; `spdx3-validate` 0.0.5.
**Target Platform**: all of waybill's (Linux, macOS, Windows); the matcher already reads ELF, Mach-O and PE.
**Project Type**: CLI (`waybill sbom scan`), its output documents.
**Performance Goals**: no measurable change. Ranges are computed only for files a library with `versions` identified: OpenSSL `libcrypto`, 18 observed files in the census inputs.
**Constraints**: documents change only as predicted (research R9), verified by a masked diff with controls; corpus goldens only through `public-corpus.yml`.
**Scale/Scope**: 10 OpenSSL series and 6,062 known symbols (`versions` at `9aa3669`); 86 symbol identifications in the census (R1).

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No new dependency. |
| III. Fail Closed | Pass. No range is written when the rule finds no consistent series or the range would state nothing; a version from any other evidence always wins. A merged component's range is the span of its files' ranges, never one file's. |
| IV. Type-Driven Correctness | Pass. `versions` decoded into typed series (spec 1965 already refuses unknown fields); the rule is integer and set arithmetic. |
| V. Specification Compliance | Pass. CycloneDX's own `evidence.identity[]` carries the conclusion, the confidence and the method's observed value (#1442); C283 leaves CycloneDX's properties because the native field now carries it (as C333). C335 is audited: no format has a field for a version range (CycloneDX 1.7's `versionRange` is for an external component's accepted range; design section 6). |
| VII. Test Isolation | Pass. Synthetic binaries in temporary trees; the identity cache isolated per suite (spec 1962). |
| VIII. Completeness | Pass. A versionless OpenSSL found by symbols gains a range (the census's static control). |
| IX. Accuracy | Pass. 0 of 18 observed OpenSSL files get a range excluding their true version (R3); open bounds where the data cannot tell builds apart. Symbol evidence is marked below a banner's confidence. |
| X. Transparency | Pass. The method's value and the range's evidence state what was observed. |
| XII. External Data | Pass. No network; the data is the pinned corpus. |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1966-fingerprint-identity-output/
├── spec.md
├── plan.md               # this file
├── research.md           # R1–R9
├── data-model.md
├── quickstart.md
├── contracts/
│   └── output.md         # the identity entry, C335, C283's move, the census line
├── measurements/
│   ├── version_rule.py, version_rule.txt   # R3
│   └── multi_named.py, multi_named.txt     # R2
├── checklists/requirements.md
└── tasks.md              # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/binary/identity/symbols.rs    # keep `versions`: SeriesTable (exported set per series, known symbols)
waybill-cli/src/scan_fs/binary/identity/mod.rs        # SymbolLibrary carries Option<SeriesTable>; layering unchanged (a symbols file replaces the slug's)
waybill-cli/src/scan_fs/binary/symbol_match.rs        # SymbolMatch gains the reached set's file and Option<VersionRange>; the rule and the bounds (R4)
waybill-cli/src/scan_fs/binary/entry.rs               # symbol_match_to_entry: internal `waybill:symbol-evidence`, C335 when ranged
waybill-cli/src/scan_fs/binary/mod.rs                 # banner corroboration copies `waybill:symbol-evidence` with C283, never C335; census fields
waybill-cli/src/scan_fs/mod.rs                        # entry_evidence: symbol-fingerprint → BinaryAnalysis at 0.8
waybill-cli/src/scan_fs/library_identity.rs           # reconcile_fingerprints drops C335 when the record has a version
waybill-cli/src/resolve/deduplicator.rs               # C335 merges as the span of both ranges
waybill-common/src/types/annotation_keys.rs           # `waybill:version-range` (component), `waybill:symbol-evidence` (internal)
waybill-cli/src/generate/cyclonedx/evidence.rs        # append_symbol_evidence: value and concludedValue
waybill-cli/src/generate/cyclonedx/builder.rs, metadata.rs   # call it; skip C283's property
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs   # C335; C283's CycloneDX extractor reads the method value
docs/reference/sbom-format-mapping.md                 # C335 row; C283's row names the native field
docs/reference/binary-identity.md, identity-corpus.md # identities and ranges
CHANGELOG.md                                          # the wire changes
waybill-cli/tests/fingerprint_identity_output.rs      # new suite: US1, US2
```

**Structure Decision**: the existing single workspace. Nothing new is decoded (spec 1965 already decodes and checks `versions`); this spec keeps it, computes ranges at match time where the file's definitions are in hand, and writes the CycloneDX identity at emission from an internal annotation, the way C333's tool reference is written.

## Design

1. **Data** (`identity/symbols.rs`): `versions` becomes a `SeriesTable` with:
   - `file`, the set file it describes;
   - per series, its `X.Y` name, the symbols it added, and its exported set (cumulative added minus removed, in data order);
   - `known`, the union of the exported sets.

   The catalog keeps it on `SymbolLibrary`.
2. **Range** (`symbol_match.rs`): when the reached library has a `SeriesTable` whose `file` is a set the file reached, compute the consistent series and the range (research R4). The file's definitions are already a `HashSet` there.
   - **Consistent:** the file defines no symbol of `known` outside the series' exported set, and at least one symbol the series added.
   - **None consistent, or a range that states nothing:** no range; counted `ranges_declined`.
3. **Entry** (`entry.rs`):
   - `symbol_match_to_entry` writes the internal `waybill:symbol-evidence` `{library, file, matched, total}` beside C283, and C335 `{range, evidence}` when there is a range.
   - Banner corroboration (`binary/mod.rs`) copies `waybill:symbol-evidence` with C283 and drops the range.
4. **Confidence** (`scan_fs/mod.rs`): `entry_evidence` gives evidence kind `symbol-fingerprint` `BinaryAnalysis` at 0.8 (a named constant, documented as ordinal, as milestone 1366's).
5. **Joins and merges:**
   - `reconcile_fingerprints` removes C335 when the target record has a version.
   - The deduplicator merges C335 as the span of both ranges (open where either is open), like its other per-key union rules.
6. **CycloneDX** (`evidence.rs`): `append_symbol_evidence`, called where `append_identity_source` is, sets on the purl identity entry:
   - `concludedValue` = the component's package URL;
   - on its `binary-analysis` method, `value` = `defines M of the T symbols in the <file> set of pkg:generic/<library>`.

   The builder skips C283's property, beside C333's skip.
7. **Rows and extractors:**
   - C335 via `cdx_anno!`/`spdx23_anno!`/`spdx3_anno!`, component scope.
   - C283's CycloneDX extractor parses `M/T` from the method value.
   - `annotation_keys.rs` lists C335 (component) and `waybill:symbol-evidence` (internal).
8. **Census:** the `binary tier symbol sets (spec 1965)` line gains `ranges` and `ranges_declined`.

## Complexity Tracking

None: no constitution violation to justify.
