# Research: CycloneDX 1.7 on request

## R1. Does any emitted content need to change?

**Decision:** No. Only `specVersion` changes.

**Measured** (`measurements/probe.md`): 245 of 245 committed CycloneDX documents, and both ROCm SBOMs, validate against the official 1.7 schema with only `specVersion` changed. All three documents broken on purpose are rejected.

**Alternatives considered:** auditing 1.7's changelog field by field. Not needed for validity, because the schema is the contract and it accepts every current document. 1.7's new fields are out of scope (spec Assumptions).

## R2. Where the version is written

**Measured** on `main` at `56d7a784`:
- **Writing:** exactly one non-test place writes `"specVersion"`, `generate/cyclonedx/builder.rs` (the `json!({"bomFormat": "CycloneDX", "specVersion": "1.6", …})` literal). Both writing commands reach it through `CycloneDxConfig`:
  - `sbom scan`, through `generate/cyclonedx/mod.rs::serialize`, which builds the config from `ScanArtifacts`;
  - `sbom generate`, which builds the config in `cli/generate.rs:178`.
- **Split documents:** each comes from `ScanArtifacts::narrow`, which ends `..self.clone()`, so a new field on `ScanArtifacts` reaches every split document with no further code.
- **`$schema`:** no document carries one.

**Decision:**
- `CycloneDxConfig` gains `version: CycloneDxVersion` (default `V1_6`);
- `ScanArtifacts` gains `cyclonedx_version`;
- `cli/generate.rs` sets it from its own flag.

## R3. Where the version is read

**Measured:**
- `supplement/parser.rs:153` accepts `1.4 | 1.5 | 1.6`.
- `edit/mod.rs::detect` accepts only `1.6`, as `Format::CycloneDx16`. That variant's `label()` (`"cyclonedx-1.6"`) is written into the document's derivation record (`edit/derivation.rs:161`) and the log line (`cli/edit.rs:316`). `cli/edit.rs:333` tests `== Format::CycloneDx16`.
- Signing, signature verification, binding verification and trace binding never read `specVersion` (all their `"1.6"` occurrences are in tests).
- `sbom edit` mutates the parsed document and never writes `specVersion`, so it already keeps the input's version.

**Decision:**
- The supplement parser accepts `1.7`.
- `edit::Format` gains `CycloneDx17` (label `cyclonedx-1.7`), and an `is_cyclonedx()` replaces the equality test, so every match stays exhaustive (Principle IV). No CycloneDX editing logic depends on the version.

**Alternatives considered:** `Format::CycloneDx(version)`. Rejected: the derivation label is a closed set already written into documents, and two variants keep it a plain match.

## R4. The flag and its environment variable

**Measured:** 14 CLI flags already use clap's `env = "WAYBILL_…"`. `sbom scan` and `sbom generate` have separate argument structs.

**Decision:**
- **Flag:** `--cyclonedx-version <1.6|1.7>`, with `env = "WAYBILL_CYCLONEDX_VERSION"`, on both commands, as a `ValueEnum` whose possible values are exactly `1.6` and `1.7` (`#[value(name = "1.6")]`).
- **Errors:** clap refuses any other value before the command runs, listing the possible values (spec US1 scenario 6).
- **Precedence:** the flag wins over the variable, which is clap's behaviour.

## R5. Tests and schemas

**Measured:**
- **Validator:** `tests/common/cdx_schema.rs` validates 1.6 through a retriever: the real JSF schema, and the SPDX reference stubbed as a string.
- **Schema references:** 1.7 references the same two files plus `cryptography-defs.schema.json` (`#/definitions/algorithmFamiliesEnum`, `#/definitions/ellipticCurvesEnum`).
- **Format goldens:** `tests/cdx_regression.rs` covers 11 ecosystem trees (apk, bazel, cargo, cmake, deb, gem, golang, maven, npm, pip, rpm).

**Decision:**
- **Vendoring:** add `cyclonedx-1.7.json` and `cryptography-defs.schema.json`, byte-for-byte from the specification's `1.7` tag, with their sha256 recorded.
- **Validator:** `cdx17_validator()` uses the same retriever plus `cryptography-defs`.
- **Comparison test:** `tests/cyclonedx_1_7.rs` scans each of the 11 trees at 1.6 and at 1.7. It asserts the 1.7 document is schema-valid, and that the two documents are equal once `specVersion` is set aside. The schema types `specVersion` only as a string, so the test also asserts its value.

## R6. The constitution

**Measured:** version 4.1.0, last amended 2026-11-25. Principle V lists "CycloneDX 1.6 — valid JSON or XML serialization…".

**Decision:** Principle V names "CycloneDX 1.6 (the default) or 1.7, on request". Version 4.2.0 (MINOR: a principle's scope is widened, none removed), with a new Sync Impact Report at the top, as the file's convention has it.

## R7. Agent context

CLAUDE.md's entry is written by hand at close-out, not by `update-agent-context.sh`.
