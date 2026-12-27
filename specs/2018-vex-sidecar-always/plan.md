# Plan: spec 2018, VEX statements always go to the OpenVEX sidecar

**Spec:** [spec.md](spec.md) · **Branch:** `2018-vex-sidecar-always`

## Summary

CycloneDX stops writing `vulnerabilities` (D1). It co-emits the OpenVEX sidecar SPDX already writes (D2) and references it with a native `exploitability-statement` external reference (D3). `sbom edit` removes that reference when it drops or renames components (D5), parity F1 reads it (D6), and the public corpus keeps the sidecar as a golden (D7). The CycloneDX statement mapping is removed (D8). `sbom enrich` is unchanged.

## Technical Context

- **Language/Version:** Rust, pinned. No new dependency.
- **Testing:** unit tests in `generate/cyclonedx`, `generate/openvex`, `cli/scan_cmd.rs`, `edit/cdx.rs`; the Nix-stub integration tests (`nix_closure_backport_vex.rs`, `closure_vex_subject.rs`, `nixpkgs_declarations.rs`, `closure_runtime_scope.rs`, `nix_allow_ifd.rs`) retargeted from CycloneDX `vulnerabilities` to the sidecar and the reference. The Nix stub needs no `nix`, so all of them run on this Mac.
- **Goldens:** 428 committed `"vulnerabilities": []` lose the key; the 5 Nix-closure corpus goldens are regenerated in CI and gain `openvex.json`.
- **Verification:** `make verify-local` (with the mutations), then `make verify-pr`.

## Research (the read-only map, 2026-12-26)

- **R1, the source of statements:** `openvex::vex_statements(scan)` (`openvex/mod.rs:311`) is the single source. CycloneDX takes it at `cyclonedx/mod.rs:227` for `vulnerabilities[]` and C193; the SPDX serializers take it for C193 and build the sidecar with `serialize_openvex` (`:437`), which returns `None` without statements. C193 stays computed from the statements; C220 never used them.
- **R2, the sidecar's path:** `OPENVEX_EMITTING_FORMATS` (`scan_cmd.rs:32`) lists SPDX formats; the first requested one names the sidecar (#1443) through `sidecar_path_for`. `--output openvex=` is rejected without SPDX (`:3068`). The write loop (`:5485`) takes any non-primary artifact named `waybill.openvex.json` as the sidecar and writes it once. Adding `cyclonedx-json` after the SPDX ids keeps every SPDX-run name and gives a CycloneDX-only run one.
- **R3, the reference:** `openvex::sidecar_reference(overrides, doc_formats, doc_default)` (`:483`) gives SPDX its relative path; SPDX 2.3 adds the sidecar's SHA-256. CycloneDX's serializer ignores its `OutputConfig` today (`cyclonedx/mod.rs:73`) and must read the overrides like SPDX's. CycloneDX 1.6 and 1.7 both have top-level `externalReferences` with type `exploitability-statement` and an `iri-reference` url (`measurements/base.txt`, schemas vendored under `tests/fixtures/schemas/`).
- **R4, `--split`:** `split.rs:1300` passes each group `overrides["openvex"] = <subproject>.waybill.openvex.json` and writes its sidecar once; CycloneDX reading the override gives each group's document its own reference.
- **R5, `sbom edit`:** `Edit::remove_openvex_references` defaults to none for CycloneDX (`edit/mod.rs:254`, "CycloneDX carries its VEX in the document"); SPDX's implementations are in `edit/spdx23.rs:398`, `edit/spdx3.rs:473`. CycloneDX gets one that removes D3's entry. Its `vulnerabilities[]` pruning (`edit/cdx.rs:239`) stays for older documents and enrich output.
- **R6, parity:** `f1_cdx` (`parity/extractors/cdx.rs:1543`) reads non-empty `vulnerabilities` or C193; it reads the reference instead. The mapping doc's F1 row (`sbom-format-mapping.md:417`) and C193 row (`:236`) are rewritten.
- **R7, the corpus harness:** it scans all three formats (`harness.rs:285`); the sidecar lands beside the SPDX 2.3 document under its derived name. `layer2_golden.rs` compares per `FailureFormat` (`Cdx`, `Spdx23`, `Spdx3`); an `OpenVex` format, optional per target, compares `openvex.json`. `mask_nondeterministic` already masks `timestamp` and waybill version strings, and masks SPDX's sidecar checksum (`:343`, test `m865_masking_tests.rs`); D3's CycloneDX hash needs the same. The regen workflow uploads the whole `fixtures/public_corpus/` directory and `corpus-regen-matches.sh` counts its files, so the new goldens are carried. A harness change makes dispatched runs include the Nix-closure targets (`public-corpus.yml:137`).
- **R8, what goes:** `vex.rs`'s `BomRefIndex`, `build_vulnerabilities`, `cdx_state`, `cdx_justification` have no other caller (the enrich mutator builds its own `analysis.state`). The builder's C193 cross-check warning goes with them. Of `vex.rs`'s 14 tests, those stating claims (root override, split, absent subject, F1/C193 agreement) move to `openvex` tests on the sidecar; those stating CycloneDX shape go.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependency |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: CycloneDX's native `exploitability-statement` reference; no `waybill:` key is added (FR-003's audit) |
| VII. Test isolation | Pass: the Nix stub, synthetic fixtures, `--offline` |
| VIII. Completeness | Pass: every statement is still written, in the sidecar (FR-008) |
| IX. Accuracy | Pass: an SBOM stops carrying claims about a point in time |
| X. Transparency | Pass: the CycloneDX document names where its VEX is |
| XI. Enrichment | Pass: VEX is still produced "when vulnerability context is available", as OpenVEX |

## Phases

The research is the map above and `measurements/base.txt`. Predictions go in `measurements/predictions.md` before the goldens are regenerated. The tasks are in [tasks.md](tasks.md).
