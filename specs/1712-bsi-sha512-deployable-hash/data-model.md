# Data model: spec 1712

## FileDigests (new, internal)

`binary::entry::FileDigests { sha256: String, sha512: String }`, lowercase hex. One per file read, from one pass (FR-002).
- `entry::digests(&[u8])` covers bytes already in memory (ELF, Mach-O, PE, device code).
- `entry::digest_file(&Path)` covers streamed files (static libraries, archives).
- The file tier's streaming function returns the same pair.

## File component (changed)

| Field | Before | After |
|---|---|---|
| `purl` | `pkg:generic/<file>?file-sha256=<hex>` | unchanged |
| `hashes` | `[SHA-256]` | `[SHA-256, SHA-512]`, same file, same read |

File-tier entry: `FileTierEntry.sha512_hex` added; its `ContentHash` list gains the SHA-512.

Invariant: a file component carries exactly one SHA-256 and exactly one SHA-512, both of its own bytes.

## Profile (new)

`cli::Profile` is a `ValueEnum` with one value, `BsiTr03183`, spelled `bsi-tr-03183`.
- Set by `sbom scan --profile <name>` or `WAYBILL_PROFILE`.
- `ScanArtifacts.profile: Option<Profile>`, inherited by split documents.
- Emitter configs gain `bsi: bool`.

## Deployable path (derived at emission)

For a file component: the first entry of its sorted source paths (`evidence.source_file_paths`); for a file-tier component, its sorted `waybill:file-paths`. Root-relative, `/`-separated.
- **filename:** the last path segment;
- **url:** the path with characters an IRI disallows percent-encoded.

## Emitted, only with the BSI profile

- **CycloneDX component:**
  - `externalReferences += {type: "distribution", url: <url>, hashes: [{alg: "SHA-512", content}]}` (`hashes` omitted under `--no-hashes`);
  - `properties += {name: "bsi:component:filename", value: <filename>}`.
- **SPDX 3, file-level binary component (a `software_Package`):**
  - `+ software_File {spdxId: <derived>, name: <filename>, verifiedUsing: [sha256, sha512], creationInfo}` (`verifiedUsing` omitted under `--no-hashes`);
  - `+ Relationship {from: <package>, relationshipType: hasDistributionArtifact, to: [<file>], completeness: complete}`.
- **SPDX 3, file-tier component:** none. It is itself the file.
- **SPDX 2.3:** none.
- **Document scope:** C262 `waybill:profile` = `bsi-tr-03183`, in all three formats.

## Unchanged

- **OS packages and lockfile, manifest or registry packages:** their hashes stay as they are (FR-004). This includes npm SHA-512 from `integrity`.
- **Identities without a file of their own:** soname stand-ins, bundled trees, version strings and fingerprints.
