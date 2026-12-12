# Timing (T018, SC-006)

**Method:** `timing.sh` ran `waybill-base-1719` (`d94b93ab`'s production code) against `waybill-after-1719` (this branch, `8f0f511b`), both release builds, with nothing else running.
- **Targets:** the ROCm SDK (gfx1150 `7.14.0a20260612`, the local copy specs 1712–1718 used), and the stub closure project from `tests/command_passes.rs`'s `emit_closure_tree`, with `--nix-closure`.
- **Command:** three formats under `/usr/bin/time -p`.
- **Rounds:** 3 per target, the order alternating each round. Each line names the binary that ran.

| Target | Binary | real (s) | user (s) | sys (s) |
|---|---|---|---|---|
| SDK | base | 57.16, 52.55, 52.20 (median 52.55) | 69.24, 68.95, 68.65 | 45.46, 45.09, 45.21 |
| SDK | after | 52.92, 52.33, 52.18 (median 52.33) | 69.08, 68.59, 68.48 | 45.25, 45.84, 45.00 |
| closure (stub) | base | 0.86, 0.57, 0.57 (median 0.57) | 0.04, 0.04, 0.04 | 0.07, 0.05, 0.04 |
| closure (stub) | after | 0.57, 0.58, 0.58 (median 0.58) | 0.04, 0.05, 0.05 | 0.05, 0.06, 0.06 |

**Prediction "within noise": held.** The ranges overlap except each target's first base round, which ran first and cold (57.16 s, 0.86 s). The closure scans were real, as checked on the last run's output: the closure classified, 10 components appended, 16 written. The stub `nix` runs in child processes, so waybill's own user time is small.
