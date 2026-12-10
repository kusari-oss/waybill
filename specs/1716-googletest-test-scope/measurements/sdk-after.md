# Spec 1716 T014–T017: the SDK after the change

**Binary:** `target/release/waybill-after-1716`, built at `44a2e2d3`.

**Scan:** the same SDK and command as the base, with `NO_COLOR=1 RUST_LOG=info,waybill::test_scope::framework_library=debug`.

**Comparison:** `check_scope_diff.py` against the base documents, with serial numbers, timestamps and tool versions masked.

## The scan's own events (the probe, FR-009)

```text
path=share/rdc/rdctst_tests/libgtest.so framework=googletest beside_test=true owner=none held_by=- decision="scoped"
path=share/rdc/rdctst_tests/libgtest_main.so framework=googletest beside_test=true owner=none held_by=- decision="scoped"
```

They are the two libraries `base.md` predicted, with the signal values research R2 measured from the documents.

## Against `predictions.md`

| ID | Predicted | Measured | Held |
|---|---|---|---|
| SC-001 | the pair `test-framework-library` | `libgtest.so.1.14.0` and `libgtest_main.so.1.14.0`: scope `excluded`, C62 `test-framework-library` | yes |
| SC-002 | 446 googletest copies `inherited` | 446, all `excluded`, `inherited` | yes |
| SC-002 | abseil-cpp, fmt and ptl unchanged | 0 of 62, 0 of 28 and 0 of 16 copies scoped | yes |
| C226 | `scoped.test-framework-library` 2; `runner-evidence` unchanged | 2; `googletest` `{already-scoped: 437, library: 2, scoped: 8}`, unchanged | yes |
| C226 | "no `kept-runtime`" | the key holds spec 1715's `roctx` entry, unchanged; this spec adds none | yes, for what this spec adds; the prediction's wording ignored the existing entry |
| Other components | none changed | `check_scope_diff.py`: 3 scoped PURLs (the pair and googletest), every other part of all three documents identical | yes |

## Sizes (SC-006)

| Format | Base | After | Change | Predicted |
|---|---|---|---|---|
| CycloneDX | 20,140,992 | 20,273,055 | +132,063 (+0.66%) | about +110 KB (+0.55%) |
| SPDX 2.3 | 16,388,681 | 16,390,468 | +1,787 | about +2 KB |
| SPDX 3 | 23,500,410 | 23,503,269 | +2,859 | about +3 KB |

**CycloneDX came in 20% above the estimate.** The estimate used spec 1715's cost per scoped component (about 245 bytes). Here each of 448 components grows by about 295 bytes.
- **Cause, not measured:** the 446 copies are nested components, so their added lines carry deeper indentation in the pretty-printed document. That is a likely contributor; it is inference.
- **SPDX:** both formats hold googletest's copies as one package, so they change by 3 packages.

## Validity (T016, SC-005)

Checked documents: the SDK after-run's three, plus this spec's 21 baselines (7 trees × 3 formats). Each check has a positive control: a copy of a valid document broken on purpose, which must be rejected.

| Check | Documents | Invalid | Positive control |
|---|---|---|---|
| CycloneDX 1.6 schema | 8 (SDK + 7 trees) | 0 | `rdctst_shape` with every component's `name` removed: rejected |
| CycloneDX 1.7 schema (as 1.7) | 8 | 0 | the same document: rejected |
| SPDX 2.3 schema | 8 | 0 | `rdctst_shape` with one package's `SPDXID` removed: rejected (`'SPDXID' is a required property`) |
| `spdx3-validate` 0.0.5 (offline) | 8; the SDK took 249 s | 0 (exit 0 each) | the SDK document with one `LifecycleScopedRelationship`'s `to` removed: exit 1, one `MinCountConstraintComponent` |

## Timing (T017, SC-006)

**Method:** the base (`waybill-after-1715`) and branch (`waybill-after-1716`) release binaries on the SDK, outputs discarded, `/usr/bin/time -p`. Seconds, min / median / max.

**Set 1:** 3 rounds, base first in each round.

| | Base | Branch |
|---|---|---|
| wall | 62.43 / 62.85 / 65.31 | 59.39 / 60.74 / 61.62 |
| user | 77.57 / 77.86 / 78.53 | 77.92 / 77.96 / 79.28 |
| sys | 51.12 / 51.34 / 52.33 | 43.76 / 46.45 / 50.06 |

The branch adds work, yet set 1 had its wall time below every base run. Its sys time also varied by 6.3 s between runs of the same binary.

**Set 2:** 3 more rounds, branch first. This changes one variable, the order.
- **Prediction:** if order caused the gap, it moves to the base.
- **Result:** it did not move; the gap vanished.

| | Base | Branch |
|---|---|---|
| wall | 60.43 / 60.50 / 62.31 | 60.00 / 60.63 / 61.40 |
| user | 77.25 / 77.59 / 77.78 | 77.24 / 77.71 / 77.77 |
| sys | 50.11 / 52.28 / 52.56 | 49.17 / 50.03 / 50.54 |

**Reading:**
- **Set 2:** every range overlaps.
- **Set 1:** order does not explain its gap. The base runs in set 1 were slower than in set 2 (62.4–65.3 s against 60.4–62.3 s), so the host's state likely moved during set 1; that is inference.
- **User time:** the measure of the added work. It overlaps in both sets; pooled over 6 runs each, the medians differ by 0.16 s (77.69 against 77.85, 0.2%).
- **Prediction:** "within noise" holds for user and wall time. No speed-up is claimed.
