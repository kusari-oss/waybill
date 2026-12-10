# Research: BSI TR-03183-2's hash of the deployable component

Code facts are at `main` `df5ecc20`. TR text is BSI TR-03183-2 v2.1.0 (2025-08-20), read from the PDF on 2026-12-09.

## R1. Where file components are hashed

**Measured.** Every component that is a file waybill hashes itself gets its digest at one of five sites:

| Kind | Site | How the bytes are read |
|---|---|---|
| ELF, Mach-O, PE, GPU code objects | `binary/mod.rs` prepare stage, `p.sha256 = sha256_hex(&bytes)` | whole file, already in memory |
| LLVM bitcode, offload bundles | same function, device-code branch | whole file, in memory |
| static libraries | `binary/mod.rs::hash_files` → `entry::sha256_file` | streamed, up to 8 threads |
| archives (spec 1683) | `binary/mod.rs`, `entry::sha256_file` | streamed, serial |
| file-tier files | `file_tier/walker.rs::streaming_sha256_hex` | streamed |

Members of an opened archive go through the same sites in their sub-scan.

**Decision.**
- Each site computes SHA-256 and SHA-512 in the same pass.
  - For bytes in memory: `entry::digests(&bytes) -> FileDigests { sha256, sha512 }`.
  - For streamed files: `entry::digest_file(path)`, which updates both hashers per chunk.
  - The file tier's streaming function does the same.
- The builders take both digests and set `hashes: vec![sha256, sha512]`: `make_file_level_component_hashed`, `make_device_code_component`, `make_static_library_component`, `make_archive_component`, and the file-tier entry's `ContentHash` list.
- The PURL, `CopyFold`'s key and the file tier's coverage index stay SHA-256-only.

**Rejected:** hashing SHA-512 in a second pass, which FR-002 forbids, and hashing at emission time, which would mean a second read.

## R2. The emitters already write SHA-512

**Measured.**
- CycloneDX derives `alg` from `HashAlgorithm`'s display. `Sha512` becomes `SHA-512`: `pants-example-javascript`'s npm `integrity` values already appear that way.
- SPDX 2.3 maps `Sha512` to `SHA512` (`generate/spdx/packages.rs:38`).
- SPDX 3 maps it to `sha512` (`generate/spdx/v3_packages.rs:411`).

**Decision:** no emitter change for FR-001 to FR-005 and FR-008. `--no-hashes` (`include_hashes`) already removes every hash.

## R3. SPDX 3: what `hasDistributionArtifact` allows, and file-tier components

**Measured.** The SPDX 3.0.1 model (`scripts/spdx3-validate-offline/resources/3.0.1/spdx-model.ttl`, line 944) defines it as "The `from` Element is distributed as an artifact in each `to` Element (e.g. an RPM or archive file)". Neither end is restricted to a type.
- A file-level binary component is a `software_Package` in SPDX 3, with its PURL.
- A file-tier component is already a `software_File`.

**Decision.**
- **Binaries, static libraries, archives:** under the profile, each such `software_Package` is the `from` of one `hasDistributionArtifact` (completeness `complete`). The `to` is a new `software_File` element carrying the filename, both digests in `verifiedUsing`, and `creationInfo`, as the TR's example shows.
- **File-tier components:** no second element. The component is itself the deployable file, already carrying its name, and with US1 both digests. A relationship from a file to a copy of itself would say nothing.
- **IRIs:** the new file's and relationship's IRIs are derived deterministically from the package's spdxId, with the existing `hash_prefix` helper (spec 1069).

**Rejected:** adding a `software_File` for file-tier components too. That would put two elements for one file into a graph.

## R4. CycloneDX: the `distribution` reference and its `url`

**Measured.**
- `externalReference` requires `url` and `type` in the 1.6 and 1.7 schemas.
- `url` is an `iri-reference` or a BOM-Link.
- The TR's example omits it, which would make the document invalid.
- `ExternalReference` in `waybill-common` has no `hashes` field. Its entries also become SPDX 2.3 and SPDX 3 `externalRef`s.

**Decision.**
- The CycloneDX builder writes the reference itself, under the profile: `{"type": "distribution", "url": <path>, "hashes": [{"alg": "SHA-512", "content": …}]}`, plus the property `bsi:component:filename`. It is not added to the shared model, so neither SPDX format sees it.
- `url` is the file's path relative to the scan root, `/`-separated. A relative reference is a valid `iri-reference`, and waybill knows no download location (§3.2.1 and Table 3 describe the file "on a mass storage device").
  - Characters an IRI does not allow (space, controls, `"<>\^`{|}`, and `%` itself) are percent-encoded.
  - `!` in an archive member's `<archive>!/<member>` is a valid sub-delimiter and stays.
- The reference's `hashes` hold the SHA-512 only, as the TR maps it. The component's own `hashes` keep both.

**Rejected:**
- A `file:` URI: it would need an absolute host path, which waybill never writes.
- An empty or placeholder `url`: invalid, or a false location.

## R5. Which path, when a component has several

**Measured.** A file-level component lists every path it stands for in `evidence.source_file_paths`, sorted (spec 1709's fold and spec 1681's links). The first is the copy discovery kept.

**Decision.** The deployable path is the first entry of the component's sorted source paths. The filename is that path's last segment. For a file-tier component, the first of its sorted `waybill:file-paths`. The same choice is used in every format (FR-009).

## R6. The profile flag

**Measured.**
- No `--profile` exists on any command.
- Spec 1708's `--cyclonedx-version` is a clap `ValueEnum` with `env = "WAYBILL_CYCLONEDX_VERSION"`, carried on `ScanArtifacts` (which `narrow` clones into every split document) and copied into the emitters' configs.

**Decision.**
- `sbom scan --profile <name>`, `env = "WAYBILL_PROFILE"`, a `ValueEnum` with one value, `bsi-tr-03183`. clap refuses any other name before the scan runs and lists the known one (exit 2).
- Carried as `ScanArtifacts.profile: Option<Profile>`, into a `bsi: bool` on the CycloneDX and SPDX 3 configs, and into the C262 writer.
- `sbom generate` and `trace run` do not take it in this spec: they report no file components.

## R7. The profile annotation (clarification 2)

**Decision.** A new row, **C262 `waybill:profile`**, document scope, in all three formats, present only with the profile. Value: the profile's name, `bsi-tr-03183`.
- A single string: one profile is selectable today. A future multi-profile flag would change it to a sorted JSON array, and the row says so.
- Written like the other document-scope rows (C256 is the precedent). It has a parity extractor in each format.
- It claims no conformance (FR-011a). The mapping row says what it means and what it does not, and points to #1926.

## R8. `--no-hashes` with the profile

**Decision.** `--no-hashes` removes hashes and nothing else, as it does today.
- With the profile, the `distribution` reference keeps its `url` and loses its `hashes`.
- `bsi:component:filename` stays.
- SPDX 3's distribution file keeps its name and carries no `verifiedUsing`.

The TR's filename is a separate required field from its hash, so removing one should not remove the other.

## R9. Invariant I17 (FR-012)

**Decision.** I17 adds two violation kinds:
- `file-sha512-missing`: a `file-sha256` component without exactly one SHA-512, or whose SHA-512 differs between formats.
- `file-placement-disagrees`: where a `distribution` reference or SPDX 3 distribution file exists, it carries a SHA-512 other than the component's.

The precondition is unchanged. On the corpus, which scans without the profile, the second kind is n/a in practice.

File-tier components have no PURL, so they are outside I17's population. The new test asserts their SHA-512 directly.

## R10. CISA recipes and documentation (FR-013, FR-014)

- **CISA recipes:** row 13's recipe already groups hashes by algorithm, so it shows `SHA-512` without change. Row 12's text gains the SDK share after the change.
- **Mapping doc:** a short section, "BSI TR-03183-2 profile". It gives the `distribution` reference, `bsi:component:filename` and `hasDistributionArtifact` as the TR's own mapping (Principle V), and states the `url` deviation from the TR's example (R4). It also says what the profile does not deliver (#1926, #1907).
- **Gates:** the property-name gates (`mapping_doc_bidirectional`, `sbom_format_mapping_coverage`) check only `waybill:` names on scans without the profile, so `bsi:component:filename` trips neither.

## R11. Predictions to make before running (FR-016)

| Target | Prediction to record |
|---|---|
| SDK, no profile | 2,796 file components gain one SHA-512 each, in every format; no other component changes. Sizes measured. Estimate: each entry is about 200 bytes, so roughly +3% per format. |
| SDK, profile | Additionally, 2,692 `distribution` references and filename properties in CycloneDX (file-sha256 components), and 2,692 `software_File` + 2,692 relationships in SPDX 3. File-tier components get the CycloneDX placement but no SPDX 3 element (R3), so CycloneDX gets 104 more references than SPDX 3 gets files. Sizes measured. |
| Corpus | The 13 goldens with file components change by one SHA-512 on each of their 187 components, in each format; the other 15 are byte-identical. |
| Committed baselines | Every baseline with a file component gains SHA-512 entries. The count per file is computed before regenerating (`measurements/baselines-predicted.tsv`, the spec 1711 method). |
| Time | CPU on this host up to 11.92 GiB at the probe's 881 MiB/s (about 14 s, derived). Wall time measured over 3 alternating runs. |

## R13. Pants shell scripts (found at implementation)

**Measured.** `pants_shell/component_emit.rs` hashes each shell script a BUILD file owns and makes `pkg:generic/<script>@<first 12 hex of its SHA-256>` (tier `source`). This is a seventh hashing site that R1 missed.

**Decision.** The script gains its SHA-512 from the same read (FR-001: a file waybill hashes itself). It gets no BSI placement: it is a script in a source tree, not a deployable file. 0 such components occur in the committed baselines, the corpus or the SDK.

## R14. The artifact walker (found at implementation)

**Measured.** `scan_fs/walker.rs` (milestone 003) hashes artifact files on disk (`.deb`, `.whl`, `.jar`, `.crate`, `.tgz`, `.zip`, …) and `scan_fs/mod.rs` turns each into a package component (`pkg:pypi/…`, `pkg:npm/…`) carrying that file's SHA-256. That file is the package's deployable form, the TR's own example (§8.1.7, Table 7: an rpm package is an archive). A positive control (a `.whl` on disk) produced `pkg:pypi/waybill-fixture@1.0.0`; the SDK and the corpus hold 0 such components. Trace mode shares the walker.

**Decision.**
- The walker computes both digests in one read. `HashedArtifact.sha512` is a new field that only `sbom scan` reads, so trace output is unchanged.
- The component carries both digests and the internal key `waybill:deployable-artifact`. That key is filtered by `root_selector::is_internal_emission_key` and never emitted, and it tells `generate::bsi::deployable` that the component's source path is its deployable file. Under the profile it gets the placement as a package: a CycloneDX `distribution` reference, and an SPDX 3 `hasDistributionArtifact` file.

## R12. Agent context

`update-agent-context.sh` is not run. CLAUDE.md is written by hand at close-out.
