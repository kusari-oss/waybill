# Feature Specification: CycloneDX 1.7 on request

**Feature Branch**: `1708-cyclonedx-1-7`
**Created**: 2026-12-08
**Status**: Draft
**Input**: Emit CycloneDX 1.7 on request (`--cyclonedx-version 1.6|1.7`, default 1.6), and accept 1.7 wherever waybill reads CycloneDX.

## Context

CycloneDX 1.7 is the current release of the specification. waybill emits 1.6, and its constitution (Principle V) names 1.6. Some consumers and procurement requirements now ask for 1.7. Others may still accept only 1.6, and which ones accept 1.7 has not been measured. So 1.7 is offered on request, and 1.6 stays the default (decided before this spec).

**Measured before writing** (`main` at `56d7a784`):
- **Schema:** the official CycloneDX 1.7 JSON schema (`CycloneDX/specification`, tag `1.7`: `bom-1.7.schema.json`, plus the three schemas it references: `spdx.schema.json`, `jsf-0.82.schema.json`, `cryptography-defs.schema.json`).
- **Documents:** all 245 committed CycloneDX documents (format, regression and corpus goldens) and two ROCm SBOMs (the installed SDK and TheRock's source tree). Every one validates against 1.7 with only `specVersion` changed to `"1.7"`, and against the vendored 1.6 schema unchanged.
- **Controls:**
  - the goldens mask `serialNumber` as `<masked>`, the only 1.6 failure (227 documents), so it was replaced by a valid UUID before validating;
  - three documents broken on purpose (an unknown component type, an unknown hash algorithm with a short digest, an unknown lifecycle phase) were all rejected by the 1.7 validator.
- **Conclusion:** no change to what waybill emits is needed for validity. The work is the version, the inputs that check it, and the tests.

**Where waybill writes and reads CycloneDX today:**

| Place | Writes or reads | Version handling today |
|---|---|---|
| `sbom scan` (one document, and each `--split` document) | writes | always `1.6`, set in one place |
| `sbom generate` (from an attestation) | writes | the same builder, always `1.6` |
| `sbom edit` | reads and rewrites | accepts `1.6` only; rejects any other version |
| `--supplement-cdx` | reads | accepts `1.4`, `1.5`, `1.6` |
| signing and signature verification | rewrites and reads | version-agnostic |
| binding verification and trace binding | read | version-agnostic |

No document carries a `$schema` reference.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Produce a CycloneDX 1.7 document (Priority: P1)

An operator whose consumer or procurement requirement asks for CycloneDX 1.7 runs a scan asking for 1.7. They get a valid 1.7 document with the same content they would get as 1.6.

**Why this priority**: It is the feature.

**Independent Test**: Scan a tree once at each version. Validate the 1.7 document against the 1.7 schema, and compare it with the 1.6 document.

**Acceptance Scenarios**:

1. **Given** any scan, **When** run with `--cyclonedx-version 1.7`, **Then** the CycloneDX document says `"specVersion": "1.7"` and validates against the 1.7 schema.
2. **Given** the same tree scanned at 1.6 and at 1.7 (with a fixed timestamp), **When** the two CycloneDX documents are compared, **Then** they differ only in `specVersion` and in `serialNumber`, which is a fresh random UUID on every scan whatever the version (measured: three identical scans gave three serial numbers).
3. **Given** `--split` with `--cyclonedx-version 1.7`, **When** run, **Then** every CycloneDX document it writes is 1.7.
4. **Given** `sbom generate` with `--cyclonedx-version 1.7`, **When** run, **Then** its CycloneDX document is 1.7.
5. **Given** the version set by the environment variable and not the flag, **When** scanned, **Then** the result is the same as with the flag. The flag wins when both are set.
6. **Given** `--cyclonedx-version 1.5` or any other value, **When** run, **Then** the command fails before scanning, naming the accepted values.

---

### User Story 2 - Nothing changes for anyone who does not ask (Priority: P1)

An operator who does not pass the flag gets exactly what they get today.

**Why this priority**: 1.6 stays the default, and consumers that accept only 1.6 must not break.

**Independent Test**: Every committed golden is unchanged, and the corpus run is byte-identical.

**Acceptance Scenarios**:

1. **Given** no flag and no environment variable, **When** scanned, **Then** every document is byte-identical to today's, in every format.
2. **Given** `--cyclonedx-version 1.6`, **When** scanned, **Then** the same.
3. **Given** `--cyclonedx-version 1.7`, **When** SPDX formats are also written, **Then** the SPDX documents are byte-identical to those of a 1.6 run.

---

### User Story 3 - 1.7 documents are accepted as input (Priority: P2)

An operator who already has CycloneDX 1.7 documents, from waybill or another tool, can use them wherever waybill takes CycloneDX as input.

**Why this priority**: Once waybill writes 1.7, its own output must round-trip through its own commands.

**Independent Test**: Give a 1.7 document to each place that reads CycloneDX.

**Acceptance Scenarios**:

1. **Given** a 1.7 document as `--supplement-cdx`, **When** scanned, **Then** it is accepted as a 1.6 document is today.
2. **Given** a 1.7 document, **When** edited with `sbom edit`, **Then** the edit succeeds and the output is still 1.7.
3. **Given** a 1.6 document, **When** edited, **Then** the output is still 1.6, unchanged from today.
4. **Given** a 1.7 document, **When** signed and its signature verified, **Then** both succeed, and signing does not change its version.
5. **Given** 1.7 documents, **When** used for binding verification and trace binding, **Then** they behave as 1.6 documents do.

### Edge Cases

- **A version waybill does not support** (`1.8`, `2.0`, empty) in an input: refused with a message naming the supported versions, as today.
- **`sbom edit` of a 1.4 or 1.5 document:** refused, as today (it accepts 1.6, and now also 1.7).
- **Mixed inputs:** a 1.7 supplement in a scan emitting 1.6 is accepted. The output version is the one requested, not the supplement's.
- **Signed documents:** a signature covers the document, `specVersion` included. Changing the version of a signed document would invalidate it. Nothing in this spec changes the version of an existing document.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `sbom scan` and `sbom generate` MUST accept `--cyclonedx-version` with exactly the values `1.6` and `1.7`, default `1.6`. They MUST also accept an environment variable with the same values, following the `WAYBILL_*` convention, which the flag overrides. Any other value MUST fail before scanning.
- **FR-002**: With `1.7`, the CycloneDX document MUST differ from the `1.6` document of the same tree only in `specVersion`, apart from `serialNumber`, which is random on every scan today (`Uuid::new_v4`), and the timestamp, which is equal when pinned.
- **FR-003**: With `1.6` or no setting, every document MUST be byte-identical to today's.
- **FR-004**: The setting MUST apply to every CycloneDX document a command writes, including every `--split` document.
- **FR-005**: The setting MUST NOT change any SPDX document.
- **FR-006**: Commands that rewrite an existing CycloneDX document (`sbom edit`, signing) MUST keep its version.
- **FR-007**: Every place that reads CycloneDX MUST accept 1.7 wherever it accepts 1.6: `--supplement-cdx`, `sbom edit`, signature verification, binding verification and trace binding.
- **FR-008**: The tests MUST validate 1.7 output against the official 1.7 schema and the three schemas it references, vendored as the 1.6 schema is, on the same trees the format goldens use. A test MUST fail if the 1.6 and 1.7 documents of one scan differ in anything but `specVersion`.
- **FR-009**: The constitution's Principle V MUST name CycloneDX 1.6 (default) and 1.7, with the constitution's own version bump.
- **FR-010**: The documentation MUST describe the flag and its environment variable, and update the compliance notes that name 1.6 (CISA 2026 coverage; BSI TR-03183, #1903) to say 1.7 is available.
- **FR-011**: No new Cargo dependencies.
- **FR-012**: Native-fields audit (Principle V): no field is added in any format. The only change is the value of CycloneDX's own `specVersion`, a native field.

### Key Entities

- **CycloneDX version setting**: one of `1.6` or `1.7`, from the flag, else the environment variable, else `1.6`. It decides the `specVersion` of every CycloneDX document a command writes.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On every tree the format goldens use, the 1.7 document validates against the 1.7 schema, and the controls (documents broken on purpose) are rejected.
- **SC-002**: Every committed golden is byte-identical, and a corpus run on all targets is byte-identical.
- **SC-003**: For every tree, scanned with a pinned timestamp, the 1.6 and 1.7 documents differ in `specVersion` and in no other field except the per-scan `serialNumber`.
- **SC-004**: Each place that reads CycloneDX accepts a 1.7 document, and `sbom edit` and signing keep its version.
- **SC-005**: A mutation that makes any writer ignore the setting, or any reader reject 1.7, is caught by a test.

## Assumptions

- **Default stays 1.6.** Changing it is a later spec, after measuring which consumers accept 1.7.
- **Out of scope: 1.7's new fields** (citations, distribution constraints, patents and the others). Using any of them is its own spec, with its native-field audit (Principle V).
- **Out of scope: XML.** waybill writes CycloneDX as JSON.
- **The schemas** are vendored from the specification's `1.7` tag, as the 1.6 schema was, so tests need no network.
- **The JSF signature schema** is the same (`jsf-0.82`) in 1.6 and 1.7, so signing needs no change beyond keeping the version.
