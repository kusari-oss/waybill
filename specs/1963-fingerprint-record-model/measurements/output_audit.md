# Output audit: where a possible, unconcluded identity can go (spec 1963 T013)

The audit Principle V requires for clarification 1's ambiguous shape: one component that keeps its file-level identity and lists each remaining candidate with a confidence. For each format: what each candidate field asserts, read from the format's own text in the vendored schemas (`waybill-cli/tests/fixtures/schemas/`). The commands are at the end.

## CycloneDX 1.6 and 1.7 (identical text in both)

| Field | The schema's own words | What it would assert |
|---|---|---|
| `evidence.identity` | "Evidence that substantiates the identity of a component. The identity may be an object or an array of identity objects. … Arrays were introduced in v1.6. It is recommended that all implementations use arrays" | A list of independent pieces of identity evidence. Nothing limits it to one per `field`. |
| `identity[].field` | "The identity field of the component which the evidence describes." | Which field the entry is about: `purl` for a candidate package URL. |
| `identity[].confidence` | "The overall confidence of the evidence from 0 - 1" | How strongly this entry's evidence supports its value. |
| `identity[].concludedValue` | "The value of the field (cpe, purl, etc) that has been concluded based on the aggregate of all methods (if available)." | The value *this entry's* methods conclude. The aggregation is over the entry's own `methods`, not across entries. |
| `identity[].methods[]` | `technique` (closed list, including `binary-analysis`, `hash-comparison`, `filename`), `confidence` ("specific to the technique used"), `value` ("The value or contents of the evidence") | What was observed: for a fingerprint, the symbols, banner or soname that matched. |
| component `purl` | (the component's identity) | The identity. |

**Finding.** The component's own `purl` is what presents an identity. An identity entry concludes only from its own methods, and the schema allows several. So "one component, file-level `purl`, one `identity[]` entry per candidate with `field: purl`, a `concludedValue`, a `confidence` below 1, and its methods" puts each candidate in a native field without presenting any as *the* identity. Clarification 1's "nothing is concluded" applies to the component, which is what holds here.

**Limits the format does not resolve:**
- No field says that two entries are alternatives rather than two independent findings.
- `confidence` is the only signal of how sure each entry is, and the text does not say what a consumer should do with several.

How consumers treat several entries is FR-011's optional, private measurement; the note records only what the shape needs from it.

**What waybill emits today.** A binary-tier component's `evidence.identity[0]` is `{field: "purl", confidence: 0.85, methods: [{technique: "binary-analysis", confidence: 0.85}]}`, with no `concludedValue` (committed golden `waybill-cli/tests/fixtures/version_string_boundary/b1-golden/cdx.json`, component `pkg:generic/expat@2.7.5`). C333 adds `tools` when the identity corpus was used. A candidate list must keep that entry, or say why it replaces it.

## SPDX 2.3

| Field | The schema's own words | What it would assert |
|---|---|---|
| `externalRefs[]` (`PACKAGE-MANAGER`/`purl`, `SECURITY`/`cpe23Type`) | fields `comment`, `referenceCategory` (`OTHER`, `PERSISTENT-ID`, `SECURITY`, `PACKAGE-MANAGER`), `referenceLocator`, `referenceType` | That the package *is* the referenced package. There is no confidence and no "possible". Two `purl` references on one package would assert two identities. |
| `comment` | free text | Not machine-readable. |
| `annotations[]` | free text, `annotationType` `REVIEW`/`OTHER` | A statement about the package, with no structure. |

The schema has no confidence field anywhere: `confidence` occurs 0 times in `spdx-2.3.json`.

**Finding: no native field.** A candidate list needs a `waybill:` annotation row, as C333 does for its native CycloneDX counterpart. The row's Principle V justification clause names the missing field: SPDX 2.3 has no field for a possible, unconcluded identity, and no confidence.

## SPDX 3.0.1

| Field | The schema's own words | What it would assert |
|---|---|---|
| `software_packageUrl` | (one value) | The identity. |
| `externalIdentifier[]` | properties `comment`, `externalIdentifierType` (11 values: `cpe22`, `cpe23`, `cve`, `email`, `gitoid`, `other`, `packageUrl`, `securityOther`, `swhid`, `swid`, `urlScheme`), `identifier`, `identifierLocator`, `issuingAuthority` | An identifier of this element. There is no confidence, and no "possible". |
| `Relationship` | 59 types, e.g. `hasVariant`, `descendantOf`, `ancestorOf`, `other` | Each relates two elements that both exist in the document. A candidate is not an element, and no type means "may be". |
| `Annotation` | `annotationType` (`other`, `review`), `statement`, `contentType`, `subject` | A statement about the subject. |

The schema has no confidence field: `confidence` occurs 0 times in `spdx-3.0.1.json`.

**Finding: no native field.** A candidate list needs the same `waybill:` row, carried as an `Annotation` (milestone 071's envelope), with the same justification clause.

## Commands

```sh
python3 -I -B specs/1963-fingerprint-record-model/measurements/output_audit.py > specs/1963-fingerprint-record-model/measurements/output_audit.txt
```

`output_audit.txt` holds the script's output, from which every quotation, list and count above is taken.
