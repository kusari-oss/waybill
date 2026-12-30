# Phase 3e: waybill-python (2026-12-30)

All runs were on the same 18-core Mac, at c26e18e against main (dc4eb09), with main in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each. Each round included a one-line edit to the pip reader: `WAYBILL_BASELINE_EDIT=waybill-python/src/pip/mod.rs` on the branch and `waybill-cli/src/scan_fs/package_db/pip/mod.rs` on main. Then the same 3-job clean build ran three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 84, 81, 79 s | 82, 91, 82 s | 89, 83, 83 s | 94, 88, 87 s |
| Clean build, all cores | 52, 51, 51 s | 55, 56, 59 s | 53, 53, 56 s | 56, 57, 56 s |
| Largest rustc, 3 jobs | 2.99, 3.30, 3.24 GB | 3.81, 3.47, 3.62 GB | 3.13, 3.28, 3.39 GB | 3.50, 3.72, 3.43 GB |
| Largest rustc, all cores | 3.73, 3.59, 3.62 GB | 3.67, 3.75, 3.76 GB | 3.46, 3.43, 3.67 GB | 3.87, 3.70, 3.73 GB |
| One-line pip edit | 21, 19, 21 s (`waybill-python`, then `waybill`) | 20, 20, 20 s (`waybill`) | 24, 21, 22 s | 21, 20, 20 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 91, 92, 81 s | 87, 82, 80 s |
| Largest rustc | 3.63, 3.80, 3.81 GB | 3.32, 3.57, 3.57 GB |

**Reading:**
- **The largest compile is smaller with 3 jobs.** Within each set of runs, every branch figure is below every main figure: `baseline.sh` gave 2.99–3.39 GB against 3.43–3.81 GB, and the pairs gave 3.32–3.57 GB against 3.63–3.81 GB. With all cores the ranges overlap: 3.43–3.73 GB against 3.67–3.87 GB.
- **Clean builds:**
  - all cores: every branch run took 51–56 s and every main run 55–59 s; medians 51 and 53 s against 56 and 56 s;
  - 3 jobs: `baseline.sh`'s medians are 81 and 83 s against 82 and 88 s, and its ranges overlap. In the alternating pairs, each branch run is below the main run it was paired with (medians 82 against 91 s).
- **The pip edit is up to 2 s slower:** medians 21 and 22 s against 20 and 20 s. It recompiles `waybill-python`, then the binary.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). The 361 pip and Pants tests are in `waybill-python`, and the 15 `name_validation` tests are in `waybill-catalog`.
