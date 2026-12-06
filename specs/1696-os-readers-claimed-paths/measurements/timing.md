# Timing (plan: the running claim union replaces sets built in place)

Tree: `python3 -I -B timing-tree.py <dir>`: a dpkg database of 5,000 packages, each owning 20 files (100,000 claimed paths). Debug binary, `--offline --no-deep-hash`, one format, same machine, four consecutive runs.

## At the base commit (`d3793c98`)

| Run | Wall time (s) |
|---|---|
| 1 | 11.39 |
| 2 | 11.17 |
| 3 | 11.11 |
| 4 | 11.46 |

Median 11.28 s, range 11.11 to 11.46 s. 5,000 components.

## On the branch

Filled in at T027. Pass when the median lies within the base range, otherwise the difference is explained here.
