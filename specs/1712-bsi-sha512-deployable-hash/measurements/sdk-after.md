# SDK after-run (spec 1712, T022 and T023)

Binaries:
- `target/release/waybill-base-1712`: the base `df5ecc20`.
- `target/release/waybill-1712`: the branch at `c43139ed`.

Command: `waybill --offline sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json`, with `--profile bsi-tr-03183` added for the profile arm. All runs exit 0.

Same SDK copy and host as `environment.md`. Checks by `sdk_check.py`, with base, branch and profile from round 1. Timestamps, serial numbers and `annotationDate` are masked. Document IRIs are deterministic across runs (checked).

## Against `predictions.md`

| Prediction | Measured |
|---|---|
| 2,796 of 2,796 file components gain one SHA-512 per format; nothing else changes | **2,796** SHA-512 gained in each format. With every SHA-512 removed, branch equals base in all three formats. CycloneDX: 2,796 file components with exactly one SHA-512, and 0 other components with one. |
| Profile, CycloneDX: 2,796 references and 2,796 filename properties | **2,796** `distribution` references with a SHA-512, **2,796** `bsi:component:filename`, and 2,796 references whose SHA-512 equals the component's |
| Profile, SPDX 3: 2,692 files and 2,692 relationships; file-tier components get none | **2,692** `hasDistributionArtifact`, all `completeness: complete`, to **2,692** `software_File`s whose `verifiedUsing` equals the package's. The **104** file-tier `software_File`s each carry one SHA-512 and get no relationship. |
| C262 in every format | `bsi-tr-03183` in CycloneDX, SPDX 2.3 and SPDX 3 |
| Profile output = plain output + placement | With the placement and C262 removed, the profile documents equal the branch's, in all three formats |

**SC-001, against the files themselves:** each of the 2,796 references' `url` was percent-decoded and the file at that path under the SDK root was hashed again (Python `hashlib`, independent of waybill). SHA-256 or SHA-512 differing: **0 of 2,796**. The SDK holds no archive member as a component, so none was skipped.

## Sizes (SC-006)

| Format | Base | Branch | Profile |
|---|---|---|---|
| CycloneDX | 18,628,735 | 19,190,731 (**+3.02%**; predicted ≈ +3.0%) | 20,637,872 (**+7.54%** over branch; predicted ≈ +5%) |
| SPDX 2.3 | 15,196,675 | 15,789,427 (**+3.90%**; predicted ≈ +3.7%) | 15,789,683 (+256 B: C262 only) |
| SPDX 3 | 20,907,260 | 21,561,524 (**+3.13%**; predicted ≈ +2.7%) | 24,676,941 (**+14.45%** over branch; predicted ≈ +11%) |

The size predictions were per-entry estimates and came out low for the profile: a CycloneDX reference with its `url` and filename property averages about 518 B, against the 350 B estimated, and an SPDX 3 file and relationship pair about 1,157 B, against 900 B. The counts were exact.

## Schema validation (SC-005)

- **CycloneDX:** the branch and profile documents validate against the official CycloneDX 1.6 schema, fetched from `CycloneDX/specification` branch `1.6` (`bom-1.6.schema.json`, with the real `spdx.schema.json` and `jsf-0.82.schema.json`, not stubs). Run with spec 1708's `validate.py` under `.venv/spdx3-validate`: 2 documents, 0 invalid. **Positive control:** the profile document with one `url` removed from a `distribution` reference is rejected (`'url' is a required property`). That is the TR example's omission this spec works around.
- **SPDX 3:** `spdx3-validate` 0.0.5 (offline wrapper, `--quiet -j`) passes the branch and profile documents: exit 0, no violations, 195 s and 238 s. **Positive control:** the profile document with one `hasDistributionArtifact`'s `completeness` set to `bogus` is rejected (exit 1, `'bogus' is not one of ['complete', 'incomplete', 'noAssertion']`).

## Timing (T023, SC-003)

Three alternating rounds of base, branch and profile, then three of `no512` and branch. `no512` is the branch with only the SHA-512 computation removed: every SHA-512 field is filled with 128 zeros, and reads, buffers and output shape are unchanged. It isolates the cost of computing SHA-512. The source was restored with a copy, compared byte for byte, and showed no diff against the commit. `/usr/bin/time -l`, seconds, as min / median / max:

| Arm | Wall | User | Sys | `prepare_wall_ms` |
|---|---|---|---|---|
| base | 42.92 / 43.28 / 48.08 | 48.15 / 48.41 / 48.80 | 52.84 / 57.58 / 58.08 | 8508 / 8668 / 9009 |
| branch | 51.49 / 51.58 / 51.72 | 68.64 / 68.83 / 68.92 | 45.38 / 46.36 / 46.69 | 11460 / 11496 / 11668 |
| profile | 51.31 / 51.43 / 51.45 | 68.51 / 68.69 / 68.83 | 45.76 / 46.37 / 46.47 | 11451 / 11565 / 11567 |
| no512 | 42.37 / 42.83 / 46.33 | 47.85 / 48.14 / 48.60 | 53.21 / 54.69 / 56.95 | 8357 / 8509 / 8984 |
| branch (2nd set) | 51.34 / 51.73 / 52.28 | 68.95 / 68.95 / 69.04 | 45.47 / 45.91 / 46.17 | 11476 / 11505 / 11742 |

**Attributed to computing SHA-512** (medians, branch's second set against `no512`): user **+20.8 s**, sys **−8.8 s**, user + sys **+12.4 s**, wall **+8.9 s** (+21%), prepare stage **+3.0 s**. The profile costs nothing measurable beyond that.

- **Theory tested and rejected.** I first guessed that the system-time drop came from the read buffer: the old streaming path used `io::copy`'s 8 KiB buffer, the new one 64 KiB. `no512` has the 64 KiB buffer and its system time (53–57 s) matches the base's, so the buffer is not the cause. The drop goes with the SHA-512 work itself. *Inference, not measured:* while hashing, threads spend less time contending in the kernel on reads. Bytes read are the same in both arms.
- **Bytes hashed:** 2,842 regular-file paths behind the 2,796 file components, **11.92 GiB** (copies are small; links are not read).
- **Against SC-003.** SC-003's example ceiling, "11.92 GiB at 881 MiB/s adds at most about 14 s of CPU", uses the probe's single-threaded figure. Measured user CPU for SHA-512 is **20.8 s, 1.75 s/GiB**, which **exceeds that example** (1.14 s/GiB at the probe's 896 MiB/s, re-run today). Total CPU, user + sys, rose 12.4 s, within it.
  - The host has two core classes. The same probe pinned to the efficiency cores (`taskpolicy -c background`, which also lowers their clock) hashes SHA-512 at 214–272 MiB/s, 3.8–4.8 s/GiB.
  - The measured 1.75 s/GiB lies between the two classes' costs. *Inference:* the scan's hashing threads run mostly on performance cores, partly on efficiency cores. Neither the core mix nor the frequency was measured.
  - SC-003's statement, "the measured cost of SHA-512 per GiB hashed on the measuring host", is met if "the measuring host" includes both core classes. It is not met against the single-core figure the example quotes. This is reported, not resolved here.
- **Wall time:** +8.9 s of a 42.8 s scan (median), 0.75 s per GiB hashed.

These runs differ from spec 1709's `sdk_timing.sh`: three formats rather than CycloneDX only, and no `--root-name`, so the numbers compare across arms here, not with spec 1709's.
