# After the change (spec 1687)

**Date:** 2026-12-04. Measured in CI only. **waybill:** branch `ebd44cca` against `main` `d2c19bbd`.

## SDK: `measure-full`

**Run:** 47257367274 (`kusari-sandbox/waybill-fixture-therock-sdk`). **Join:** `join_after.py nested.json <run dir>`.

**Per file, T002's prediction against what the branch emits:**

| File | Bundled after | Prediction |
|---|---|---|
| `bin/rdcd` | abseil-cpp, boringssl, grpc, protobuf, re2 | **match** |
| `lib/librdc_client.so.1.3` | abseil-cpp, boringssl, grpc, protobuf, re2 | **match** |
| `lib/rocprofiler-systems/libgotcha.so.2.4.2` | gotcha, timemory | **match** |

| Criterion | Result |
|---|---|
| **SC-001** | **Met.** `bin/rdcd` and `lib/librdc_client.so.1.3` each carry `pkg:generic/boringssl`, versionless, with C254 `"boringssl-with-bazel"`. Before: nothing named BoringSSL or SSL. |
| **SC-002** | **Met.** C228 `components` 565 → 574, exactly the 9 predicted trees; `binaries` 491 and `excluded` 15 are unchanged. By purl, 3 are new (`pkg:generic/boringssl`, `protobuf`, `re2`). Two existing versionless purls gained the new files as source files: `abseil-cpp` gained `rdcd` and `librdc_client.so.1.3`, and `gotcha` gained `libgotcha.so.2.4.2`, as the deduplicator merges equal purls. Nothing was removed, and no change falls outside the prediction. |
| **SC-004** | **Met.** The three branch runs are identical once serial and timestamp are masked (sha256 prefix `c42bfdc715ed2f44`). |

**Scan time** (not a criterion): `main` 25.34–25.48 s, branch 25.09–25.15 s, within run-to-run noise.

**FR-004 follow-up:** #1820, on joining bundled trees to the installed records of the same library (protobuf 31.1.0, absl 20250512, re2 9.0.0 on the SDK).

## Corpus: `public-corpus.yml`

**Run:** 47257371424, `scanned commit: ebd44ccae637811050d4a16604362cb4719f4ce7` (the branch head), `test result: ok. 38 passed; 0 failed`.

**SC-003: met.** All 87 regenerated files are byte-identical to the committed ones, as T003 predicted (0 changes).
