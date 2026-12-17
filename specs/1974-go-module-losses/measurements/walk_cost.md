# Walk cost (T014)

Each tree has a `go.mod` with an empty `go.sum` at its root. The binaries are main `073ff2c1f` (base) and the branch, both debug builds, offline, with an empty `HOME`. Times are wall-clock seconds, 3 runs each, run in blocks (base, then branch) rather than alternating.

| Tree | base | branch |
|---|---|---|
| plain (only the module) | 0.25, 0.09, 0.09 | 0.09, 0.09, 0.09 |
| 25,000 files under `.venv/lib/site-packages`, 25,000 under `.git/objects` | 0.37, 0.37, 0.36 | 0.37, 0.37, 0.38 |
| 25,000 files under `.tools/vendorish` | 0.97, 0.92, 0.92 | 1.18, 1.18, 1.40 |

- **Excluded names:** `.venv` and `.git` cost the same as before, so the exclusion list holds the walk where it was.
- **Other dot-directories:** an unlisted one is now entered for the Go reader. With 25,000 files the cost is about 0.26 s at the median (0.92 to 1.18). Research R2 measured 2.5–3.5 s for 50,000 files entered by every reader; here only the Go reader enters.

Probe: `walk_cost.sh <work-dir> <base-binary> <branch-binary>`. The trees are synthetic (`d<NNN>/f<N>.txt`).
