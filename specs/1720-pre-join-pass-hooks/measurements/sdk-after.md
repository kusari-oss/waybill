# Timing (T021, SC-007)

**Method:** `timing.sh` ran `waybill-base-1720` (`9620aa56`'s production code) against `waybill-after-1720` (this branch, production code as committed at `f9621a04`), both release builds, with nothing else running.
- **Targets:** the ROCm SDK (gfx1150 `7.14.0a20260612`, the local copy specs 1711–1719 used); and the stub closure project from `tests/command_passes.rs`'s `emit_closure_tree`, with `--nix-closure`.
- **Command:** three formats under `/usr/bin/time -p`.
- **Rounds:** 3 per target and set, alternating order. Set 1 starts round 1 with the base; set 2 starts it with the branch. Each line names the binary that ran (`timing-set1.txt`, `timing-set2.txt`).

| Set | Target | Binary | real (s) | median | user (s) |
|---|---|---|---|---|---|
| 1 | SDK | base | 59.10, 61.22, 61.37 | 61.22 | 70.85, 74.22, 74.51 |
| 1 | SDK | branch | 54.84, 58.39, 57.79 | 57.79 | 70.52, 71.61, 69.58 |
| 2 | SDK | base | 53.60, 52.67, 55.71 | 53.60 | 70.45, 68.71, 71.23 |
| 2 | SDK | branch | 56.21, 53.27, 53.51 | 53.51 | 73.29, 69.20, 70.04 |
| 1 | closure (stub) | base | 1.00, 0.63, 0.67 | 0.67 | 0.04, 0.04, 0.02 |
| 1 | closure (stub) | branch | 0.64, 0.64, 0.66 | 0.64 | 0.03, 0.03, 0.03 |
| 2 | closure (stub) | base | 0.56, 0.55, 0.57 | 0.56 | 0.03, 0.03, 0.04 |
| 2 | closure (stub) | branch | 0.61, 0.57, 0.56 | 0.57 | 0.03, 0.04, 0.04 |

**Set 1's SDK gap was not the change.**
- **Set 1:** the branch was about 3.4 s faster, and the ranges did not overlap. Nothing in the change can make a scan faster.
- **Not skipped work:** one SDK scan with each binary gave identical SPDX 2.3 and SPDX 3 documents. The CycloneDX documents are equal once the random `serialNumber` is removed (spec 1708).
- **Order reversed:** with the branch first, set 2's ranges overlap, and the medians are 53.60 s base against 53.51 s branch.
- **The machine drifted:** both binaries ran about 5 s faster in set 2 than in set 1, so set 1's gap was machine state.

**Prediction "within noise": held on set 2.** Set 1's gap did not reproduce. The closure scans are within noise in both sets, apart from the cold first base run of set 1 (1.00 s).
