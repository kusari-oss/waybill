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

A is the base commit's binary, B the branch's; 5 alternating runs each, the same session as nothing else.

| Tree | A (base): min / median / max | B (branch): min / median / max |
|---|---|---|
| repo | 0.170 / 0.172 / 0.173 | 0.171 / 0.172 / 0.237 |
| bins | 0.793 / 0.795 / 0.856 | 0.769 / 0.807 / 0.809 |

The branch's median is 0.172 s on repo (base in this session 0.172; base range above 0.175 to 0.287) and 0.807 s on bins (base in this session 0.795; base range above 0.818 to 0.885). On both trees it is at or below the base's range from the base-against-base run, and within 2% of the base's median in the same session, which is less than the spread between the two sessions' base medians (0.826 against 0.795 on bins). No slowdown was measured. The criterion is met; ten runs were not needed.
