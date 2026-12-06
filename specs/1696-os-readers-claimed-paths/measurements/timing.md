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

Four consecutive runs of the branch binary alone, right after it was built: 19.75, 12.28, 12.08, 14.42 s. That is outside the base range above, so the two were compared properly: the base commit built in a second worktree, and the two binaries run alternately on the same tree, five times each.

| Pair | Base (s) | Branch (s) |
|---|---|---|
| 1 | 18.10 | 16.11 |
| 2 | 16.33 | 18.75 |
| 3 | 19.84 | 19.28 |
| 4 | 19.07 | 19.25 |
| 5 | 18.52 | 19.73 |

Base: median 18.52 s, range 16.33 to 19.84 s. Branch: median 19.25 s, range 16.11 to 19.73 s.

**Reading.** The machine was slower for both binaries in this session than when the base-only numbers were taken (16 to 20 s against 11 s), so the base-only table is not a reference for the branch. In the alternating runs the ranges overlap almost entirely, each binary is the faster one in some pairs, and the medians differ by 0.7 s where one binary's own runs spread over 3.5 s. No difference between the two is shown at this resolution. The criterion "the branch median lies within the base range" holds for the alternating runs (19.25 within 16.33 to 19.84).

The two documents (5,000 components) are identical apart from the serial number and timestamp.

What the change adds on this tree, by reading the code: one copy of the 100,000 claimed paths (an accepted output's OS claims go into both running unions).
