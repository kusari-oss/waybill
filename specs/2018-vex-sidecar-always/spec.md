# Spec 2018: VEX statements always go to the OpenVEX sidecar

**Feature branch**: `2018-vex-sidecar-always`
**Created**: 2026-12-26
**Status**: Draft
**Issue**: #1921 (BSI TR-03183-2 §8.1.14); refs #1903
**Reverses**: spec 1068 FR-001 ("every VEX statement MUST appear in CycloneDX `vulnerabilities[]`")

## The problem, measured

BSI TR-03183-2 v2.1.0 (2025-08-20) §8.1.14: "it is required not to include vulnerability information in an SBOM, even though an SBOM format specification supports that". waybill's CycloneDX output does include it. SPDX output does not: there the same statements go to an OpenVEX file beside the document (the *sidecar*), which the document references.

Measured on main `cff375610` (`measurements/base.txt`):

| | main |
|---|---|
| A CycloneDX-only scan, no statements | writes `"vulnerabilities": []` |
| `--output openvex=<path>` with only `cyclonedx-json` | exit 1: "only valid when an SPDX format is also requested" |
| A scan with statements, CycloneDX only | the statements in `vulnerabilities[]`, no sidecar (code: `OPENVEX_EMITTING_FORMATS` lists SPDX formats only) |
| The 5 Nix-closure corpus goldens (Linux CI, real Nix) | CycloneDX `vulnerabilities[]` 15, 22, 15, 18, 21 entries; SPDX 2.3 `DocumentRef-OpenVEX` and SPDX 3 `vulnerabilityExploitabilityAssessment` reference the sidecar; CycloneDX references nothing |
| Committed test JSON carrying the key | 433 files: 428 `[]`, 5 non-empty (the corpus goldens above); plus the 2 vendored CycloneDX schemas, which define it. (A first census walked the working tree and counted 447, including 12 git-ignored `*.actual.json` leftovers of failed golden comparisons; `git ls-files` gives 433.) |
| Corpus sidecar goldens | none: no target's statements are checked outside CycloneDX |

## Clarifications

### Session 2026-12-26 (maintainer)

- Q: In the SBOM or a sidecar? → A: **always a sidecar**, by default, not only under `--profile bsi-tr-03183`. An SBOM records what the artifact is made of; a vulnerability statement is a claim about it at a point in time (#1921 comment).
- Q: Does `sbom enrich --vex-overrides` change too? → A: **no.** It writes a user-supplied OpenVEX file's statements into an existing CycloneDX document on request. A follow-up issue records it.

### Decided by default (agent), for review in the PR

- **D1, no key at all:** `sbom scan`'s CycloneDX output has no `vulnerabilities` key, empty or not. An empty array was never a claim (spec 1068 said so), and BSI's rule is about the field.
- **D2, CycloneDX writes the sidecar:** a CycloneDX document's run writes the same OpenVEX sidecar SPDX's does, when the scan has statements, whatever formats were asked for. `--output openvex=<path>` is valid with any SBOM format. With SPDX requested, the sidecar's name is unchanged (#1443: named after the first SPDX document). With CycloneDX only, it is named after the CycloneDX document the same way (`out.cdx.json` → `out.openvex.json`). One sidecar per run, as today.
- **D3, CycloneDX references the sidecar:** the document gets a top-level `externalReferences[]` entry of type `exploitability-statement`, CycloneDX's type for a VEX document (1.6 and 1.7). Its `url` is the sidecar's path relative to the document, computed as SPDX computes its reference. It carries `hashes` with the sidecar's SHA-256, as SPDX 2.3's reference carries its checksum, and a comment naming it. A reference is not vulnerability information, so §8.1.14 permits it, and it keeps the three formats equal (F1). Only when a sidecar is written.
- **D4, counts unchanged:** C193 (claims whose component this document does not contain) and C220 (backport CVEs no statement was made for) keep their meaning and stay in all three formats.
- **D5, `sbom edit`:** when an edit drops or renames components of a CycloneDX document, it removes the D3 reference, as it already does for SPDX's (#1454): the sidecar's claims are about components the edited document no longer has as they were. Its pruning of `vulnerabilities[]` in input documents stays, for documents written before this change and by `sbom enrich`.
- **D6, parity F1:** "VEX present" for CycloneDX is the D3 reference, as SPDX's is its reference: both are written under the same condition, a sidecar. Main's CycloneDX rule also counted C193 alone, for a document that counted a claim without carrying any; that clause goes. A non-empty `vulnerabilities[]` still counts, for documents `sbom enrich` writes.
- **D7, the corpus checks the sidecar:** the public corpus harness keeps each target's sidecar as a golden (`openvex.json`) when the scan writes one, masked like the SBOM goldens. Without it, the statements this change moves out of CycloneDX would be checked by no corpus golden.
- **D8, the CycloneDX mapping goes:** `generate/cyclonedx/vex.rs`'s statement-to-`vulnerabilities[]` mapping has no caller after D1 and is removed. Its tests that state claims, not CycloneDX shape, move to the sidecar.

## User scenarios

### US1: A BSI-conformant CycloneDX SBOM (P1)

A supplier delivers a CycloneDX SBOM to a customer who checks BSI TR-03183-2. The SBOM carries no vulnerability information; the statements waybill made are in the OpenVEX file beside it, which the SBOM names.

**Acceptance:**
1. A scan with statements, CycloneDX only → the document has no `vulnerabilities` key; an OpenVEX sidecar is written beside it with every statement; the document's `externalReferences[]` has one `exploitability-statement` entry whose `url` resolves, from the document's directory, to the sidecar, and whose SHA-256 is the sidecar's.
2. A scan with no statements → no `vulnerabilities` key, no sidecar, no reference.
3. All three formats → one sidecar, named as on main; CycloneDX, SPDX 2.3 and SPDX 3 each reference it.

### US2: A vulnerability scanner reads the sidecar (P1)

A user runs a scanner over the CycloneDX SBOM with the sidecar as its VEX input, as `docs/reference/nix-evaluation.md` shows for SPDX. Every claim CycloneDX carried on main is in the sidecar.

**Acceptance:**
1. For a scan with statements, the set of (component, vulnerability, status) claims in the head's sidecar equals the set main put in CycloneDX `vulnerabilities[]` (and in main's sidecar).
2. `--output openvex=<path>` with CycloneDX only → the sidecar is written at `<path>`, and the reference points there.

### US3: Edits keep references true (P2)

1. `sbom edit` dropping components from a CycloneDX document with a D3 reference → the reference is removed and the edit says so, as for SPDX.

## Edge cases

- **`--split`:** each group's CycloneDX document references its group's sidecar, as SPDX's do.
- **`--profile bsi-tr-03183`:** no difference; the rule holds without the profile.
- **The sidecar path collides with a document's path:** rejected, as today for SPDX.
- **`--no-hashes`:** the reference keeps its SHA-256. It identifies the sidecar the document names, as SPDX 2.3's checksum does under `--no-hashes`; it is not a component hash.
- **Signing:** the sidecar is not signed, as today; a signed CycloneDX document's reference carries its hash.

## Requirements

- **FR-001** (D1): `sbom scan`'s CycloneDX output MUST NOT contain a `vulnerabilities` key.
- **FR-002** (D2): A scan with statements MUST write the OpenVEX sidecar when any SBOM format is requested, once per run (per group under `--split`), at the path D2 gives; `--output openvex=` MUST be accepted with any SBOM format.
- **FR-003** (D3): A CycloneDX document of a run that wrote a sidecar MUST reference it with exactly one top-level `externalReferences[]` entry of type `exploitability-statement`, its relative path and its SHA-256.
  - **Standards-native audit (Principle V):** native field; no `waybill:` key is added. Recorded in the mapping doc's F1 row.
- **FR-004** (D4): C193 and C220 MUST be unchanged in all three formats.
- **FR-005** (D5): `sbom edit` MUST remove the CycloneDX reference when it drops or renames components, and report it.
- **FR-006** (D6): Parity F1 MUST read the CycloneDX reference.
- **FR-007** (D7): The public corpus MUST keep each target's sidecar as a golden.
- **FR-008**: Every claim main writes MUST be in the head's sidecar (US2.1); SPDX documents and the sidecar MUST otherwise be unchanged.

## Success criteria

- **SC-001**: 0 of the head's CycloneDX outputs, committed tests and corpus goldens carry `vulnerabilities` (main: 433 committed files).
- **SC-002**: For the backport and declaration fixtures, the head sidecar's claim set equals main's CycloneDX claim set (US2.1).
- **SC-003**: The 5 Nix-closure corpus targets each commit an `openvex.json` golden whose statement count equals main's CycloneDX entry count for that target, modulo the one-entry-per-claim versus one-statement-per-claim shapes (predicted in `measurements/predictions.md`).
- **SC-004**: CycloneDX 1.6 and 1.7 schema validation passes for a statement-bearing scan's document.

## Out of scope

- `sbom enrich --vex-overrides` (maintainer; follow-up issue).
- CSAF output. BSI recommends CSAF; waybill writes OpenVEX, as it does for SPDX.
- Signing the sidecar.
