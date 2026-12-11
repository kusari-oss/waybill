# Spec 1717 T021: SDK timing (SC-006)

**Method:** `waybill-base-1717` (`e361764e`'s production code plus the T002 DEBUG event) against `waybill-after-1717` (this branch, `9ada5baf`). Both scanned the ROCm SDK (gfx1150 `7.14.0a20260612`), `--offline sbom scan`, three formats, outputs discarded, under `/usr/bin/time -p`.
- **Rounds:** 3, interleaved, with **the order alternating each round** (`scripts/timing.sh`).
- **Validity:** each line records the binary that ran, and the summary refuses a line whose label and binary disagree.

A first attempt was discarded unread: its zsh loop did not split the order list, so it ran only the base binary.

Seconds, min / median / max:

| | Base | Branch |
|---|---|---|
| wall | 59.28 / 59.41 / 59.64 | 58.42 / 58.95 / 59.59 |
| user | 76.58 / 76.68 / 76.70 | 76.53 / 76.57 / 76.94 |
| sys | 51.09 / 52.20 / 54.36 | 49.64 / 50.29 / 51.88 |

**Reading:**
- **Wall and user:** the ranges overlap.
- **Wall medians:** 0.46 s apart. That is consistent with the 351 ms fallback walk the base ran on the SDK (`fallback-walk.md`), but inside the spread.
- **Sys:** varies by up to 3.3 s within one binary.

**Prediction "within noise":** held. No speed-up is claimed.
