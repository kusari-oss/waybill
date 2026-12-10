# Contract: BSI TR-03183-2 placement (`--profile bsi-tr-03183`)

This is the TR's own mapping (§8.2, Table 9). It is native for this purpose (Principle V). It is not a `waybill:` field.

## CycloneDX 1.6 / 1.7, each file component

```json
"externalReferences": [{
  "type": "distribution",
  "url": "lib/libwaybill-fixture.so.1",
  "hashes": [{"alg": "SHA-512", "content": "<128 hex>"}]
}],
"properties": [{"name": "bsi:component:filename", "value": "libwaybill-fixture.so.1"}]
```

- **`url`:** required by the CycloneDX schema, but omitted in the TR's example. It is the deployable path relative to the scan root, with characters an IRI disallows percent-encoded (research R4).
- **One `distribution` reference per component.** Its `hashes` hold the SHA-512 only. The component's own `hashes` carry SHA-256 and SHA-512.
- **`--no-hashes`:** the reference keeps `url` and omits `hashes`. The filename property stays.

## SPDX 3.0.1, each file-level binary component (`software_Package`)

```json
{"type": "software_File", "spdxId": "<derived>", "name": "libwaybill-fixture.so.1",
 "verifiedUsing": [{"type": "Hash", "algorithm": "sha256", "hashValue": "…"},
                   {"type": "Hash", "algorithm": "sha512", "hashValue": "…"}],
 "creationInfo": "…"},
{"type": "Relationship", "spdxId": "<derived>", "from": "<package>", "relationshipType": "hasDistributionArtifact",
 "to": ["<file>"], "completeness": "complete", "creationInfo": "…"}
```

- **File-tier components** are already `software_File` elements, with their name and both digests. They get no second element.
- **`--no-hashes`:** the file is emitted without `verifiedUsing`.

## SPDX 2.3

Not mapped by the TR. Only the SHA-512 checksum is added, and it is added with or without the profile.

## Never

- **Components that are not files waybill hashed** get no placement (§3.2.1, §3.2.2): packages from databases, lockfiles or manifests, and identities inside a binary.
