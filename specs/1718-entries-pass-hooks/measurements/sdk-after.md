# Spec 1718 T020: SDK timing (SC-006)

**Method:** `waybill-base-1718` (`5d6bb9b0`'s production code) against `waybill-after-1718` (this branch, `0d4f81cf`), both release builds. Each scans the ROCm SDK (gfx1150 `7.14.0a20260612`) with `--offline sbom scan`, three formats, outputs discarded, under `/usr/bin/time -p`. 3 rounds, interleaved, the order alternating each round (`timing.sh`, a bash script with arrays). Each line names the binary that ran, and the summary refuses a line whose label and binary disagree. Nothing else ran meanwhile.

Seconds, min / median / max:

| | Base | Branch |
|---|---|---|
| wall | 52.24 / 52.31 / 57.20 | 52.13 / 52.60 / 53.22 |
| user | 69.06 / 69.08 / 69.78 | 69.09 / 69.26 / 70.05 |
| sys | 46.55 / 47.11 / 47.43 | 45.81 / 45.96 / 47.18 |

**Reading:**
- **Wall:** the ranges overlap. The base's 57.20 s maximum was its first round, the first scan after the build.
- **User:** medians 0.18 s apart, ranges overlap.

**Prediction "within noise": held.** These absolute numbers are lower than spec 1717's (52 s against 59 s wall) on the same SDK. That is a different day and different machine conditions, so the two specs' numbers are not compared with each other.
