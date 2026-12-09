# Implementation Plan: BSI TR-03183-2's hash of the deployable component

**Branch**: `1712-bsi-sha512-deployable-hash` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1712-bsi-sha512-deployable-hash/spec.md`

## Summary

**US1, always on.** Each of the five sites that hash a file component computes SHA-256 and SHA-512 in the same pass: bytes in memory for ELF and device code, streamed reads for static libraries, archives and file-tier files. Both digests go into the component's hashes, which every emitter already writes, SHA-512 included (research R1, R2).

**US2, only under the new `sbom scan --profile bsi-tr-03183`.**
- **CycloneDX:** the TR's `distribution` reference, with a schema-valid relative `url` the TR's example omits, plus `bsi:component:filename`.
- **SPDX 3:** a `hasDistributionArtifact` `software_File` for each file-level binary. File-tier components are already files and get no second element.
- **Every format:** new row C262 `waybill:profile` records that the profile was requested, without claiming conformance (R3–R8).

**US3.** I17 is extended to SHA-512 and to placement consistency. The docs state what the profile does not deliver (#1926).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `sha2` 0.10.9 (`Sha512` is in the same crate), `waybill_common::types::hash::{ContentHash, HashAlgorithm::Sha512}`, `clap` (`ValueEnum`, `env`), `serde_json`, and the SPDX 3 `hash_prefix` IRI helper. **Zero new Cargo dependencies** (FR-018).
**Storage**: N/A; in process per scan.
**Testing**:
- `cargo nextest` plus doctests.
- New test `tests/bsi_sha512_deployable_hash.rs`, with baselines saved at the base (`WAYBILL_UPDATE_BSI_SHA512_DEPLOYABLE_HASH`).
- CycloneDX 1.6/1.7 schema validation and `spdx3-validate` on profile output.
- I17 unit tests and mutations.
**Target Platform**: Linux, macOS, Windows hosts.
**Project Type**: CLI.
**Performance Goals**: SC-003. Added CPU is at most the cost of SHA-512 per GiB hashed on the measuring host; the probe measured 881 MiB/s on aarch64. Wall time is measured over 3 alternating runs.
**Constraints**:
- FR-002: no file is read twice.
- FR-015: byte-identical output on trees with no file component.
- Every changed baseline predicted per file before regenerating. 397 committed baselines contain file components (`measurements/baselines-with-file-components.tsv`, to be refined per format at T00x).
**Scale/Scope**: SDK 2,796 file components, 11.92 GiB hashed; corpus 187 components in 13 goldens.

## Constitution Check

| Principle | Assessment |
|---|---|
| I. Pure Rust, statically linked | Pass. `sha2` already provides SHA-512. |
| III. Fail closed | Pass. An unknown profile is refused before the scan. A file that can't be read is still reported as it is today. |
| IV. Type-driven correctness | Pass. `FileDigests` carries both digests together, so a builder cannot get one without the other. `Profile` is a closed enum. Matches stay exhaustive. |
| V. Specification compliance | Pass. SHA-512 goes in each format's native hash field. The BSI placement is the TR's own mapping, documented as such. The one deviation is a CycloneDX `url`, required by the schema and absent from the TR's example, and it keeps the document valid. Schema validation and `spdx3-validate` cover profile output. |
| VII. Test isolation | Pass. Synthetic `waybill-fixture-*` trees only. |
| IX. Accuracy | Pass. A digest is only ever of the component's own bytes, from the same read as its SHA-256. No placement on components that are not files (§3.2.1, §3.2.2). |
| X. Transparency | Pass. C262 says the profile was requested and claims no conformance. The docs name #1926 as the part not delivered. |
| VI, II, XI, XII | N/A or unchanged. |

Re-check after Phase 1: unchanged.

## Project Structure

### Documentation

```text
specs/1712-bsi-sha512-deployable-hash/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/{bsi-placement.md, c262-profile.md, i17-sha512.md}
├── measurements/
│   ├── hashbench/                              # SHA-256 vs SHA-512 probe (text files)
│   ├── baselines-with-file-components.tsv      # scope of baseline churn
│   └── (implementation) base.md, predictions.md, goldens.md, sdk-after.md, mutations.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code

```text
waybill-cli/src/scan_fs/binary/entry.rs            # FileDigests, digests(), digest_file(); builders take both
waybill-cli/src/scan_fs/binary/mod.rs              # prepare stage, hash_files, archives use the pair
waybill-cli/src/scan_fs/file_tier/{walker.rs,mod.rs}  # streaming pair; FileTierEntry.sha512_hex
waybill-cli/src/cli/scan_cmd.rs                    # --profile / WAYBILL_PROFILE; ScanArtifacts.profile
waybill-cli/src/generate/cyclonedx/{builder.rs,metadata.rs}  # distribution ref, bsi:component:filename, C262
waybill-cli/src/generate/spdx/{v3_packages.rs,v3_document.rs,annotations.rs,v3_annotations.rs}  # hasDistributionArtifact file; C262
waybill-cli/src/parity/extractors/{mod,cdx,spdx2,spdx3}.rs  # C262
waybill-cli/tests/bsi_sha512_deployable_hash.rs    # new
waybill-cli/tests/corpus_harness_195/invariants/checks/file_hash_present.rs  # I17 extended
docs/reference/sbom-format-mapping.md              # C262; "BSI TR-03183-2 profile" section
docs/reference/sbom-invariants.md                  # I17 text
docs/cisa-2026-coverage.md                         # rows 12–13 share
CHANGELOG.md, CLAUDE.md
```

## Order of work

1. **Base.** Save the new test's baselines at `df5ecc20`. Write `predictions.md`: per tree, and for each committed baseline in the TSV, the SHA-512 count per format. Record SDK sizes and timing at the base.
2. **US1.** `FileDigests` at the five sites; builders. Regenerate the affected suites and check each file against the predictions with spec 1711's `check_baseline_churn.py`, extended to SHA-512.
3. **US2.** `--profile`, then CycloneDX placement, SPDX 3 file and relationship, and C262 with its extractors. Schema validation and `spdx3-validate`. Default output is byte-identical to US1's (the profile is off).
4. **US3.** Extend I17, then update the docs.
5. **Measure.** SDK without and with the profile: counts and sizes. Timing: 3 runs alternating base and branch.
6. **Finish.** Mutations, then the gate, then the corpus regen. The 13 goldens are predicted, and their regenerated files are committed with the code before a final confirming run at the PR head. Every task is ticked before that final dispatch.

## Complexity Tracking

None.
