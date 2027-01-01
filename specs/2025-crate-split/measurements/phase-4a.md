# Phase 4a: waybill-oci (2027-01-01)

All runs were on the same 18-core Mac, at 9a136f8 against main (310f937), with main in a worktree. Both arms ran this phase's `baseline.sh` and `interleave.sh`, which clean every workspace member: `waybill-oci` depends on neither `waybill` nor `waybill-common`, so cleaning only those (as before) would have left it compiled on the branch. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each. Each round included a one-line edit to the image reference parser: `WAYBILL_BASELINE_EDIT=waybill-oci/src/oci_pull/reference.rs` on the branch and `waybill-cli/src/scan_fs/oci_pull/reference.rs` on main. Then the same 3-job clean build ran three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 89, 89, 83 s | 86, 88, 83 s | 80, 81, 85 s | 86, 87, 88 s |
| Clean build, all cores | 49, 46, 46 s | 47, 47, 47 s | 47, 48, 48 s | 49, 50, 49 s |
| Largest rustc, 3 jobs | 2.73, 2.86, 2.76 GB | 2.84, 2.98, 2.98 GB | 3.01, 2.95, 3.00 GB | 2.98, 3.03, 2.98 GB |
| Largest rustc, all cores | 3.21, 2.86, 2.88 GB | 2.99, 3.00, 3.40 GB | 3.38, 3.39, 3.35 GB | 3.28, 3.44, 3.43 GB |
| One-line reference edit | 19, 18, 18 s (`waybill-oci`, then `waybill`) | 16, 16, 17 s (`waybill`) | 22, 20, 19 s | 19, 17, 17 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 85, 85, 82 s | 85, 83, 87 s |
| Largest rustc | 2.98, 2.98, 2.98 GB | 2.93, 2.93, 2.93 GB |

**Reading:**
- **The largest compile is slightly smaller in the pairs:** 2.93 GB against 2.98 GB in each. In `baseline.sh` the ranges overlap (2.73–3.01 GB against 2.84–3.03 GB with 3 jobs; 2.86–3.39 GB against 2.99–3.44 GB with all cores).
- **Clean builds do not get faster.** With 3 jobs, 80–89 s against 83–88 s, and in the pairs 83–87 s against 82–85 s. With all cores, 46–49 s against 47–50 s.
- **The reference edit is slower:** medians 18 and 20 s against 16 and 17 s. It recompiles `waybill-oci`, then the binary.
