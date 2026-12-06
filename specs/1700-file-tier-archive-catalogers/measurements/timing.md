# Timing (FR-005, FR-015)

Run by `timing.sh`: release builds, alternating A and B, five runs each after one uncounted warm-up, wall-clock seconds, on the host in `environment.md`.

## Trees

| Tree | Built by | Flags | What dominates |
|---|---|---|---|
| `dir` | `timing.sh --synthetic-dir <dir> 10000` (20,000 files in 50 directories) | `--file-inventory full` | the scan-site file tier's walk (every script and text file is read and hashed) |
| `many` | `timing.sh --synthetic-tar <dir> 4000` (one tar, 4,000 scripts) | `--file-inventory orphan` | the descent: extraction, the member's scan, the member's file tier (4,000 file-tier components, `members_scanned=4000`) |

Both scans were checked once for exit status 0 and for the file tier's and the descent's INFO lines, so a fast failure cannot pass as a fast scan.

**Not used: the largest cached corpus checkout** (`f12f3d8…`, 6,479 files). Its file tier looks at 226 files (`node_modules/` is excluded), so it measures nothing this spec moves.

## Base against base (the run-to-run spread)

| Tree | A | B |
|---|---|---|
| `dir` | min 1.505, median 1.511, max 1.632 | min 1.503, median 1.522, max 1.539 |
| `many` | min 0.713, median 0.720, max 0.754 | min 0.719, median 0.724, max 0.744 |

**Criterion (FR-015)**: the branch's median lies within the base's minimum-to-maximum range: `dir` 1.503–1.632, `many` 0.713–0.754.

## Base against branch (T039)

**The host changed between phase 2 and T039.** At T039 the load average was about 10 (`uptime`: 9.83, 9.88, 9.13), and the base binary itself ran about 60% slower than in phase 2 (`dir` median 1.511 s, then 2.446 s). So the phase-2 range is not a fair yardstick, and every comparison below is base against branch alternating within one run, with a base-against-base run in the same conditions for the spread.

| Run | Tree | Base (A) | Branch (B) | Branch median in base range? |
|---|---|---|---|---|
| 1 | `dir` | 2.430 / 2.446 / 2.684 | 2.434 / **2.437** / 2.849 | yes |
| 1 | `many` | 1.199 / 1.229 / 1.289 | 1.202 / **1.225** / 1.283 | yes |
| 2 | `dir` | 2.186 / 2.358 / 2.694 | 1.931 / **2.315** / 2.474 | yes |
| 2 | `many` | 0.875 / 1.050 / 1.131 | 0.847 / **0.933** / 1.051 | yes |

Each cell shows min / median / max seconds, n = 5. Base against base in the same conditions, between the two runs:

| Tree | A | B |
|---|---|---|
| `dir` | 2.332 / 2.436 / 2.834 | 2.339 / 2.395 / 2.830 |
| `many` | 1.161 / 1.184 / 1.210 | 1.156 / 1.163 / 1.172 |

**FR-015 holds.** In every alternating run, the branch's median lies within the base's range for that run. The branch is never slower by more than the base-against-base spread: the base's own two arms differ by up to 0.041 s on `dir` and 0.021 s on `many`. The branch's lower medians in run 2 lie within the noise of a loaded host; they are not claimed as a speed-up.
