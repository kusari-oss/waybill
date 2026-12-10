# Spec 1715 T023–T025: the SDK after the change

**Binary.** `target/release/waybill-after-1715`, built at `06f98b17`.

**Scan.** The same SDK and command as T001, without `--root-name`, with `NO_COLOR=1 RUST_LOG=info,waybill::test_scope::naming=debug`.

**Comparison.** `compare_events.py` matches the scan's own debug events (path, namer, arm) against `predicted-reach.tsv` file by file. `check_scope_diff.py` compares the three documents with T001's, with serial numbers, timestamps and tool versions masked.

## Against `predictions.md`

| ID | Predicted | Measured | Held |
|---|---|---|---|
| SC-001 | 58 catch_tests components `named-by-test`, `kernel_composite_test.code` among them through `testhipModuleLoadUnloadFunc_exe` | 58, the same files | yes |
| SC-002 | 270 rocrtst files, 246 components, through `rocrtst64`'s segment `rocrtst` | 270 files, 246 components, every one by `bin/rocrtst64` and `source-segment:rocrtst` | yes |
| `named-by-test` | 304 components, 328 `scoped` events | 304 components, 328 events. None predicted but not scoped, none scoped but not predicted, 0 arm differences, 0 namer differences | yes |
| FR-007 | 30 `not-named` | 30 events, the same paths | yes |
| SC-004 | 68 `installed-example-directory` | **67**: `share/rocprofiler-systems/examples/roctx` is held | **no** |
| `named-by-example` | 0 | 0 | yes |
| SC-005 | `kept-runtime` empty | **1**: `{"by":"lib/librocprof-sys.so","path":"share/rocprofiler-systems/examples/roctx"}` | **no** |
| Other components | no other change | `check_scope_diff.py`: 371 scoped (304 + 67), and every other part of all three documents identical to the base | yes |

## Why `roctx` is held

`lib/librocprof-sys.so` is a runtime library. Its string region carries `roctx` as a whole string (the probe, `committed-runtime.tsv`), and its compiled-source segments include `rocprofiler-systems`. The example sits in `share/rocprofiler-systems/examples/`, so under FR-003's relation the runtime library names it, and FR-004 holds it.

The string is most likely the name of the ROCtx API the library supports, not a reference to the example program; that is inference, not measured. The example is called `roctx` after the API it demonstrates. Holding it is the conservative outcome (Principle III), and it is visible in C226's `kept-runtime`.

**Why the prediction missed it.** Research R7's check "0 runtime programs name a sample" grepped the runtime probe's output for two name patterns (`sample_hipblaslt`, `hipMallocConcurrencyMproc`), not for all 68 sample names, so it could not have seen this. `predict_reach.py` models only the naming closure, not FR-006's hold.

## Sizes (SC-008)

| Format | Base | After | Change |
|---|---|---|---|
| CycloneDX | 20,049,898 | 20,140,992 | +0.45% |
| SPDX 2.3 | 16,169,900 | 16,388,681 | +1.35% |
| SPDX 3 | 23,145,545 | 23,500,410 | +1.53% |

**Prediction failed:** it was +0.2% or less for each format. It priced the CycloneDX properties alone (about 120 bytes per component). Each of the 371 components grows by about 245 bytes in CycloneDX, about 590 in SPDX 2.3 and about 960 in SPDX 3. SPDX carries C42 and C62 as one annotation envelope each per component. SPDX 3 also adds the component to a `LifecycleScopedRelationship` and records its purposes.

## Schema validation (T024)

**Documents:** the SDK's three from the after-run, and this spec's 9 committed baselines per format.

- **CycloneDX,** with spec 1708's `validate.py` (`.venv/spdx3-validate` interpreter), against the official schemas and their real `spdx.schema.json`:
  - **1.6:** 10 documents, 0 invalid.
  - **1.7:** 10 documents, 0 invalid.
  - **Positive control:** `examples` with `name` deleted from its components. Rejected by both (`'name' is a required property`).
- **SPDX 2.3,** against the vendored `tests/fixtures/schemas/spdx-2.3.json`:
  - 10 documents, 0 invalid. A masked `creationInfo` string is replaced by a valid object.
  - **Positive control:** a package without `SPDXID` is rejected (`'SPDXID' is a required property`).
- **SPDX 3,** with `spdx3-validate` 0.0.5 through `scripts/spdx3-validate-offline/run.py --quiet -j`:
  - **SDK document:** exit 0, 239 s.
  - **The 9 baselines:** exit 0 each.
  - **Positive control:** the SDK document with one `LifecycleScopedRelationship`'s `to` removed. Rejected: exit 1, `MinCountConstraintComponent`.

## Timing (T025)

The base (`waybill-base-1715`) and branch (`waybill-after-1715`) release binaries on the SDK, alternating, 3 rounds each, outputs discarded, `/usr/bin/time -p`. Seconds, min / median / max:

| | Base | Branch |
|---|---|---|
| wall | 51.85 / 52.02 / 55.60 | 52.00 / 52.47 / 54.56 |
| user | 68.53 / 68.59 / 68.63 | 68.81 / 69.13 / 69.74 |
| sys | 46.14 / 46.29 / 47.19 | 45.51 / 47.28 / 47.81 |

- **Wall and sys:** the ranges overlap.
- **User:** the branch's minimum is above the base's maximum, a median rise of 0.54 s (0.8%). It is the cost of reading names from each string region and running the closure. The prediction "within noise" holds for wall time, not for user time.
