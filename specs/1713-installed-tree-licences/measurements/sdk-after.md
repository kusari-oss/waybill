# SDK after-run (T023, T025)

ROCm SDK gfx1150 7.14.0a20260612, the local sha256-verified copy (`environment.md`). Base binary from `2fce5c36`; branch binary from `bd36ec61`. Same flags for both: `--offline sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json`, no root named. Checked with `sdk_check.py` against `attribution_predicted.txt`.

## Licences (US1): as predicted

- **35 package components gain licences.** They carry 36 entries: 35 are text (`LicenseRef-`), and 1 is `MIT` from a header (`rocshmem`). 0 carried texts differ from their file, re-read from disk.
- **55 of 55 predicted directories match**; nothing is attached that was not predicted.
- **C264:** `attached` 35; `unattributed` 21 (20 `no-component`, the files of the 19 project-name directories; 1 `not-in-a-package-directory`, `share/doc/NOTICES.txt`).
- **The first run attached 26, and 9 were `several-components`.** A CMake package's versionless `find_package` reference and its versioned record are two entries before the scan's de-duplication, one component after. Attribution now groups candidates by package URL without the version (`attach.rs::identity`). Re-run: 35.
- **Of the 1,189 package components** (the 2,795 others are file-level), 35 carry a licence; at base, 0.

## Sizes

| Format | Base | After | Change |
|---|---:|---:|---:|
| CycloneDX | 19,190,731 | 19,322,949 | +0.69% (+132,218) |
| SPDX 2.3 | 15,789,427 | 16,179,397 | +2.47% (+389,970) |
| SPDX 3 | 21,561,524 | 22,654,652 | +5.07% (+1,093,128) |

SPDX 3 grows most because each `CustomLicense` repeats its text, and the existing per-package licence relationships are each a separate element.

## Root (US3): as predicted

- **Root:** `pkg:generic/rocm@7.14.0a20260612`, with a `vcs` reference `git+https://github.com/ROCm/TheRock@4230b2b5…`, `{"confidence":0.95,"heuristic":"therock-release"}`, and a dependency on TheRock's component.
- **One component is added (`rocm`), and none removed.**

## What else changed: not predicted, explained

3,358 components differ from the base beyond the licences. By field:

| Field | Components | Cause |
|---|---:|---|
| `waybill:orphan-reason` | 3,353 (3,293 `unowned-binary`, 60 `test-data-binary`) | A real root. At base the placeholder root left the graph rootless, so these were unreported. The reasons equal, component for component, those of a base scan given `--root-name rocm-sdk-gfx1150 --root-version 7.14.0a20260612`: 0 of 3,983 differ. |
| `scope`, `waybill:lifecycle-scope`, `-derivation` | 5 | `rocdecode`, `rocjpeg`, `rocprofiler-register`, `rocprofiler-sdk-rocattach`, `rocprofiler-sdk-roctx`. Base marked all five `test` (transitive) with or without a named root, although their libraries ship. Now `required` (FR-019, below). |

**`amd_smi`, found and fixed (FR-019, research R13).**
- With the `rocm` root and before FR-019, `pkg:generic/amd_smi@26.5.0.99999` became development. The root gave spec 1269's transitive scope pass its first `generic` root, and `amd_smi`'s only path from it runs through `amd_smi_example`, an example project marked development.
- A package a runtime file component depends on is now immune. On this run the pass logs `immune_by_shipped_files=6 … assigned=3`. `amd_smi` is `required` here and was at base (unchanged, so not in the table).

## Timing (T025): no measurable change

Three alternating rounds, same machine, nothing else running:

| Arm | real (s) min / median / max | user (s) | sys (s) | peak RSS (MB) |
|---|---|---|---|---|
| base | 52.25 / 52.95 / 53.37 | 68.67 / 68.96 / 69.46 | 44.74 / 46.83 / 47.84 | 2,625–2,631 |
| branch | 52.39 / 52.82 / 53.59 | 68.56 / 68.67 / 69.95 | 46.05 / 46.25 / 47.59 | 2,606–2,737 |

The ranges overlap on every measure.

## Schema validation (T024)

Documents: the SDK's three, and this spec's 13 committed baselines (the SPDX 2.3 ones with the masked `creationInfo` given a valid value).

**CycloneDX**, with spec 1708's `validate.py` under `.venv/spdx3-validate`, against the official schemas and their real `spdx.schema.json`. The 1.6 schema directory holds only 1.6's files; the old one also held a 1.7 `spdx.schema.json` with the same `$id`.
- **1.6:** 14 documents, 1 invalid. It is `brew_forms`, because `HPND-export2-US` is not in the 1.6 enum, as predicted (#1928).
- **1.7:** 14 documents, 0 invalid.
- **Positive control:** `doc_text` with `name` removed from one text licence, leaving neither `id` nor `name`. Rejected by both (`licenses … oneOf`).

**SPDX 2.3**, against the vendored schema: 14 documents, 0 invalid. **Positive control:** the SDK document with one `extractedText` removed is rejected (`'extractedText' is a required property`).

**SPDX 3**, with `spdx3-validate` 0.0.5 (offline wrapper, `--quiet -j`):
- **SDK document:** exit 0, no violations, 216 s. The fixtures' documents are validated in `s1713_us1_output_is_schema_valid` (the validator is installed here).
- **Positive control:** the SDK document with one `CustomLicense`'s `simplelicensing_licenseText` removed is rejected: exit 1, `sh:MinCountConstraintComponent` on `SimpleLicensing/licenseText`.
