# Phase 3f: waybill-cmake (2026-12-30)

All runs were on the same 18-core Mac, at faa03fe against main (d665d45), with main in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each. Each round included a one-line edit to the CMake reader: `WAYBILL_BASELINE_EDIT=waybill-cmake/src/cmake.rs` on the branch and `waybill-cli/src/scan_fs/package_db/cmake.rs` on main. Then the same 3-job clean build ran three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 75, 75, 76 s | 77, 85, 81 s | 82, 81, 80 s | 85, 93, 84 s |
| Clean build, all cores | 48, 50, 49 s | 51, 52, 52 s | 50, 50, 48 s | 54, 53, 53 s |
| Largest rustc, 3 jobs | 3.30, 3.31, 3.30 GB | 3.58, 3.57, 3.57 GB | 3.31, 3.32, 3.32 GB | 3.50, 3.28, 3.35 GB |
| Largest rustc, all cores | 3.25, 3.65, 3.42 GB | 3.46, 3.65, 4.06 GB | 3.38, 3.44, 3.62 GB | 3.77, 3.42, 3.47 GB |
| One-line CMake edit | 19, 19, 19 s (`waybill-cmake`, then `waybill`) | 23, 19, 18 s (`waybill`) | 22, 22, 25 s | 20, 19, 19 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 81, 121, 109 s | 88, 100, 89 s |
| Largest rustc | 3.50, 2.95, 3.22 GB | 3.32, 2.99, 3.15 GB |

**Reading:**
- **Clean builds with all cores are faster:** every branch run took 48–50 s and every main run 51–54 s (medians 49 and 50 s against 52 and 53 s).
- **Clean builds with 3 jobs:** `baseline.sh`'s medians are 75 and 81 s against 81 and 85 s, and its ranges overlap (75–82 s against 77–93 s). The alternating pairs were noisy: main's second and third runs took 121 and 109 s against 81 s for its first, and the pairs do not separate the arms.
- **The largest compile does not separate.** With 3 jobs `baseline.sh` gave 3.30–3.32 GB against 3.28–3.58 GB, and the pairs 2.99–3.32 GB against 2.95–3.50 GB; with all cores 3.25–3.65 GB against 3.42–4.06 GB.
- **The CMake edit is up to 3 s slower:** medians 19 and 22 s against 19 and 19 s. It recompiles `waybill-cmake`, then the binary.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). The 197 CMake tests are in `waybill-cmake`, and the 7 `also_detected` and `sum_counts` tests are in `waybill-catalog`.
