# Phase 3h: waybill-dotnet (2026-12-31)

All runs were on the same 18-core Mac, at 17186af against main (5491236), with main in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each. Each round included a one-line edit to the NuGet reader: `WAYBILL_BASELINE_EDIT=waybill-dotnet/src/nuget/mod.rs` on the branch and `waybill-cli/src/scan_fs/package_db/nuget/mod.rs` on main. Then the same 3-job clean build ran three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 81, 85, 82 s | 80, 89, 86 s | 82, 91, 88 s | 83, 81, 85 s |
| Clean build, all cores | 48, 47, 46 s | 56, 49, 49 s | 52, 50, 50 s | 50, 50, 50 s |
| Largest rustc, 3 jobs | 3.17, 3.02, 3.03 GB | 3.21, 3.21, 3.21 GB | 3.18, 3.17, 3.10 GB | 3.21, 3.21, 3.21 GB |
| Largest rustc, all cores | 3.23, 3.15, 3.46 GB | 3.71, 3.60, 3.63 GB | 3.24, 3.27, 3.19 GB | 3.25, 3.70, 3.74 GB |
| One-line NuGet edit | 18, 18, 18 s (`waybill-dotnet`, then `waybill`) | 20, 18, 18 s (`waybill`) | 22, 20, 20 s | 22, 19, 19 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 85, 82, 82 s | 84, 84, 84 s |
| Largest rustc | 3.18, 3.12, 3.21 GB | 3.14, 3.17, 3.10 GB |

**Reading:**
- **The largest compile with 3 jobs is smaller in `baseline.sh`, not in the pairs.** In `baseline.sh` every branch run was 3.02–3.18 GB and every main run 3.21 GB. The pairs gave 3.10–3.17 GB against 3.12–3.21 GB, which overlap. With all cores the ranges overlap (3.15–3.46 GB against 3.25–3.74 GB).
- **Clean builds do not separate.** With 3 jobs, `baseline.sh` gave 81–91 s against 80–89 s, and the pairs 84 s each against 82–85 s. With all cores, 46–52 s against 49–56 s (medians 47 and 50 s against 49 and 50 s).
- **The NuGet edit takes the same time:** medians 18 and 20 s against 18 and 19 s. It recompiles `waybill-dotnet`, then the binary.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). The 113 NuGet tests are in `waybill-dotnet`.
