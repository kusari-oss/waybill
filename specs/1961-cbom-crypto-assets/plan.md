# Implementation Plan: CBOM: inventory cryptographic assets, starting with Go (#1810)

**Branch**: `1961-cbom-crypto-assets` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1961-cbom-crypto-assets/spec.md`

## Summary

`sbom scan --cbom` (opt-in, decided at plan) adds a built-in `go_crypto` cataloger.

**What it finds.** Cryptographic assets, algorithms and protocols, from two kinds of evidence:
- **Go source:** a bounded import scanner over `*.go` files (research R5).
- **Go binaries:** the function table, read from ELF, Mach-O and PE, stripped or not, for Go 1.16 and later (R3).

Only public crypto packages count (R4). Packages map to assets through a committed table written from Go's documentation, with security levels only where a cited source fixes them (R9).

**How assets are carried.** An asset is a `CryptoAsset` beside the components, not a component without a package URL (R6). That way no pass keyed on package URLs ever sees one.
- **Identity:** follows CycloneDX's own examples (R1).
- **Occurrences:** each carries its evidence level (R8).
- **Providers:** resolved by a pass to the stdlib or x/crypto component (R7).

**How it is emitted.**
- **CycloneDX:** natively, in 1.6 and 1.7 (R14).
- **SPDX:** as packages with purpose `OTHER` / `other` and a `waybill:crypto-asset` row (R2; #1993 tracks SPDX's own fields).
- **Coverage:** a coverage record and a CycloneDX composition (R11).
- **Secrets:** never written (R12).

**For plugins.** Imports and plugins can supply assets through a new `crypto_assets` section of the cataloger document (R13).

**Without `--cbom`,** nothing changes.

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only.
  - a header search over the bytes the Go-binary reader already holds, for the function table (research R3);
  - `serde`/`serde_json`, `tracing`, `clap` (the flag);
  - specs 1689–1960's catalog interfaces (cataloger, inputs, facts, document, import);
  - spec 1960's `provides`.
  - **Zero new Cargo dependencies.**
- **Measurement only:** Go 1.27.3 (and `GOTOOLCHAIN` 1.16.15, 1.18.10, 1.20.14) to build probe binaries, plus Python 3 with `-I -B`.
- **Storage:** none. The package table is committed data, embedded.
- **Testing:**
  - unit tests (table, function-table reader for three layouts, bounded import scanner, identity, merge, emitters, document checks);
  - a new `tests/cbom_go.rs` (source fixture, binaries built from committed sources and the fixture repository's Go binaries, the three formats, 1.6 and 1.7 schemas, secrets, opt-in byte-identity, imports, `--split`, archives);
  - `spdx3-validate` on the SPDX 3 output.
- **Target platform:** every host. Tests that build Go binaries need a Go toolchain and are skipped, with a visible message, when it is absent. The committed fixture-repository binaries need none.
- **Performance goals:** none stated. Reading the function table is one search of a file the Go-binary reader already holds; the plan measures cost on the largest fixture binary.
- **Constraints:** byte-identical without `--cbom`; no key material in any output; no new dependency.
- **Scale:** at most a few dozen assets per scan (one per algorithm, R6).

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust | Pass. No Go toolchain at scan time; no new crate. |
| III. Fail closed | Pass. An unreadable or pre-1.16 binary, an unmapped package and an unresolved provider are each counted in the coverage record, never guessed. |
| IV. Type-driven correctness | Pass. `CryptoAsset`, asset type, evidence level and the table's columns are typed; the 1.6/1.7 field split is a typed decision. |
| V. Specification compliance | Pass. CycloneDX native (`cryptographic-asset`, `cryptoProperties`, `evidence.occurrences`, `provides`, compositions). SPDX has no native form (measured), so the `waybill:` rows C329–C331 are documented as KEEP-NO-NATIVE with extractors, and #1993 is filed. |
| VIII. Completeness | Pass. The coverage record and an `incomplete` composition state what the inventory covers. |
| IX. Accuracy | Pass. The evidence ladder says what was established; "linked" never claims "used"; no verdicts. |
| X. Transparency | Pass. Occurrences, providers and coverage are all in the document. |
| Security | Pass. Secrets are never read or written (R12), and the import refuses key-bearing asset types. |
| Pre-PR verification | The gate, then the corpus on the branch head. |

**After design:** no violation.

## Project Structure

### Documentation

```text
specs/1961-cbom-crypto-assets/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/{cli.md, document.md, output.md}
├── checklists/requirements.md
└── measurements/
    ├── go-binaries.md
    └── go-probe/ (probe.py, build.sh, programs; bin/ ignored)
```

### Source code

```text
waybill-common/src/crypto.rs                       # CryptoAsset, AssetType, EvidenceLevel, Occurrence, identity
waybill-cli/src/scan_fs/package_db/go_crypto/
├── mod.rs                                         # the cataloger (kept out without --cbom), source + binary findings → assets
├── imports.rs                                     # bounded Go import scanner
├── pclntab.rs                                     # function-table reader (1.16, 1.18, 1.20 layouts)
├── table.rs                                       # the embedded package → asset table and its loader
└── packages.tsv                                   # the table (committed data, cited)
waybill-cli/src/scan_fs/package_db/go_binary.rs    # under --cbom, return linked crypto packages as an internal fact
waybill-cli/src/scan_fs/catalog/{mod.rs, selection.rs, document.rs, import.rs}  # output kind, kept-out flag, document section, import checks
waybill-cli/src/scan_fs/ (a component pass)        # providers resolved (R7)
waybill-cli/src/cli/scan_cmd.rs                    # --cbom, WAYBILL_CBOM
waybill-cli/src/generate/cyclonedx/                # components, provides, occurrences, composition, 1.6/1.7 split
waybill-cli/src/generate/spdx/{packages, relationships, annotations, v3_*}.rs  # packages + rows
waybill-cli/src/generate/split.rs, scan_fs/archive/merge.rs                    # assets follow providers; rebased paths
waybill-cli/src/parity/extractors/                 # B6, C329, C330, C331
docs/reference/{sbom-format-mapping.md, cataloger-documents.md, cataloger-document.schema.json}, docs/user-guide/cli-reference.md, docs/cbom.md (new)
waybill-cli/tests/cbom_go.rs, tests/fixtures/cbom_go/   # source fixture (synthetic), Go program sources for built binaries
```

## Order of work

1. **Model and table:** `CryptoAsset` and its identity; the table file with its sources; table loader tests. A unit test that every Go 1.27 public crypto package is either mapped or listed as generic.
2. **Readers:** the function-table reader (fixtures: the measurement programs, built in tests when Go is present, plus the fixture repository's binaries), with three layouts and stripped/unstripped tests; then the bounded import scanner, with the comment and string cases.
3. **The cataloger and the flag:** `--cbom`, `FlagState`, kept-out; `go_binary`'s internal fact under `--cbom`; source findings through the walker; assets merged by identity.
4. **Through the scan:** `ScanArtifacts.crypto_assets`; the provider pass; `--split`; the archive merge; the coverage record.
5. **Emission:** CycloneDX (1.6 and 1.7, composition, occurrences, provides); SPDX 2.3 and 3 (packages, rows, edges); catalog rows B6, C329–C331 and extractors; schema and `spdx3-validate` tests.
6. **The document:** the `crypto_assets` section; import checks (types, no key material); the dump; the schema file.
7. **Secrets test, opt-in byte-identity, the suite.**
8. **Docs:** `docs/cbom.md` (what is inventoried, the evidence ladder, coverage, the security-level sources, no verdicts), the mapping rows, the CLI reference, the cataloger-document page (keeping Trust), the CHANGELOG.
9. **Mutations** of new logic only, then the gate, then push, the corpus dispatch and the PR together.

## Complexity Tracking

None.
