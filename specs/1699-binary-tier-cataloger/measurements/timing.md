# Timing (FR-004, FR-013)

`timing.sh <A> <B> <runs> <tree>…` alternates the two binaries and reports minimum, median and maximum wall-clock seconds. Release builds, one uncounted warm-up run per tree, host as in `environment.md`.

Trees:

- **repo**: the largest cached corpus checkout by file count (6,450 files outside `.git`). The cached corpus targets are source repositories with few compiled files, so this tree measures the tier's probe of every file, not its analysis.
- **bins**: 2,000 distinct copies of a system binary in 50 directories (`timing.sh --synthetic`), where the binary tier is nearly all of the scan.

## Base against base (the run-to-run spread)

Both columns are the base commit's binary; 5 alternating runs each.

| Tree | A: min / median / max | B: min / median / max |
|---|---|---|
| repo | 0.175 / 0.176 / 0.187 | 0.177 / 0.177 / 0.287 |
| bins | 0.822 / 0.826 / 0.885 | 0.818 / 0.821 / 0.835 |

Range of the base over all ten runs: repo 0.175 to 0.287 s; bins 0.818 to 0.885 s.

## Base against branch

(Filled in after the change.)
