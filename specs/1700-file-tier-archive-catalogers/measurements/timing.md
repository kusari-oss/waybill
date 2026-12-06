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

## Base against branch

(T039)
