# Predictions (spec 1712, written before any production change)

## This spec's trees (`tests/bsi_sha512_deployable_hash.rs`)

Baselines were saved at the base `df5ecc20` (only the test file added). Without the profile there are 5 trees × 6 files. With the profile, the base binary refuses `--profile` (`error: unexpected argument '--profile' found`, status 2) and writes no document.

**US1 (no profile).** Each file component gains exactly one SHA-512 per format, equal to its file's own SHA-512; nothing else changes.

| Tree | File components | SHA-512 gained per format |
|---|---|---|
| `files_all_kinds` | ELF library, ELF program, static library, tar, code object, offload bundle, bitcode, file-tier file | 8 |
| `files_copies` | one folded component (two copies and a link) | 1 |
| `files_odd_paths` | odd-path library, tar, archive member | 3 |
| `lockfile_sha512` | none (npm `integrity` SHA-512 untouched) | 0, byte-identical |
| `no_file_components` | none | 0, byte-identical |

**US2 (profile).** Each profile run writes all three documents, which equal the same tree's US1 output plus the following:
- **CycloneDX:** one `distribution` reference and one `bsi:component:filename` per file component.
- **SPDX 3:** one `software_File` and one `hasDistributionArtifact` per file-level binary. The file-tier component gets none (research R3).
- **All three formats:** C262 = `bsi-tr-03183`.

| Tree | CycloneDX references | SPDX 3 files and relationships | C262 |
|---|---|---|---|
| `files_all_kinds` | 8 | 7 | yes |
| `files_copies` | 1, `url` `opt/waybill-fixture/lib/libwaybill-fixture-c-copy.so.1` (first sorted path) | 1 | yes |
| `files_odd_paths` | 3: `url`s `opt/waybill-fixture/lib/with%20space/libwaybill-fixture-p%2541ct.so.1`, `opt/waybill-fixture/share/waybill-fixture-bundle.tar`, `opt/waybill-fixture/share/waybill-fixture-bundle.tar!/inner/libwaybill-fixture-inner.so.1` | 3 | yes |
| `lockfile_sha512` | 0 | 0 | yes |
| `no_file_components` | 0 | 0 | yes (only change) |

Status 0 for every profile run.

## Committed baselines

- `baselines-predicted.tsv`: 410 files, 788 file components in all. Each file gains exactly its listed number of SHA-512 entries, with the rest equal (`check_sha512_churn.py`). They were counted with `predict_sha512.py`: a `file-sha256` PURL, or a file-tier component (the CycloneDX property, the SPDX 2.3 annotation, or an SPDX 3 `software_File` with a SHA-256).
- `baselines-predicted-unchanged.tsv`: 6 files hold file components but are predicted **not** to change:
  - `golden/cyclonedx/npm.cdx.json` and `golden/spdx-2.3/npm.spdx.json`: `common::normalize` strips `hashes`, `checksums` and `verifiedUsing` before comparing and writing;
  - `pkg_alias_binding/image-baz.cdx.json`: the same normalizer (spec 1711's miss 1);
  - `sbom_edit/full.{cdx,spdx,spdx3}.json`: inputs to the `sbom edit` tests, never written by a scan.
- **Digest baselines** (`*.sha256`): `os_readers_on_trait/rpm.sha256` will change (it holds one unowned ELF, as in spec 1711), checked by dumping its documents. `go-binary-real.sha256` will not (no file component, as in spec 1711).

## SDK

**Without the profile:**
- 2,796 of 2,796 file components gain one SHA-512 per format; no other component changes.
- Size: one CycloneDX SHA-512 entry is about 200 bytes pretty-printed, so roughly 2,796 × 200 B ≈ 560 kB, **+3.0%** for CycloneDX. SPDX 2.3 checksum entries are larger (spec 1711 measured 2.27% for SHA-256), so about **+3.7%**. SPDX 3 about **+2.7%**. These are estimates; the measurement is reported.

**With the profile, additionally:**
- **CycloneDX:** 2,796 references and 2,796 filename properties. Estimated about 350 B each, **+5%** on top.
- **SPDX 3:** 2,692 files and 2,692 relationships. Estimated about 900 B per pair, **+11%** on top.
- C262 in every format.

**Time:** added CPU at most 11.92 GiB at 881 MiB/s, about 14 s on this host (derived). ELF hashing runs on the prepare stage's worker threads and static libraries on up to 8 threads, so the wall-time increase is predicted to be well under 14 s. The prediction is a direction, not a number; the measurement is reported.

## Corpus (no profile)

The 13 goldens with file components change by exactly one SHA-512 on each of their 187 file components, per format; the other 15 are byte-identical. I17's golden matrix: `image-postgres16` reports `file-sha512-missing` until its regenerated golden is committed; n/a elsewhere.
