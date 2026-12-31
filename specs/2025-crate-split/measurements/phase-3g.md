# Phase 3g: waybill-cargo (2026-12-30)

All runs were on the same 18-core Mac, at dabba8f against main (4b53df8), with main in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each. Each round included a one-line edit to the Cargo reader: `WAYBILL_BASELINE_EDIT=waybill-cargo/src/cargo.rs` on the branch and `waybill-cli/src/scan_fs/package_db/cargo.rs` on main. Then the same 3-job clean build ran three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 82, 83, 82 s | 78, 79, 87 s | 86, 85, 86 s | 84, 82, 80 s |
| Clean build, all cores | 50, 49, 49 s | 55, 61, 50 s | 54, 52, 48 s | 53, 52, 52 s |
| Largest rustc, 3 jobs | 3.25, 3.26, 3.25 GB | 3.31, 3.32, 3.30 GB | 3.05, 3.25, 3.21 GB | 3.32, 3.31, 3.30 GB |
| Largest rustc, all cores | 3.63, 3.71, 3.72 GB | 3.32, 3.14, 3.82 GB | 3.47, 3.18, 3.81 GB | 3.75, 3.85, 3.52 GB |
| One-line Cargo edit | 19, 19, 20 s (`waybill-cargo`, then `waybill`) | 19, 16, 17 s (`waybill`) | 21, 20, 26 s | 20, 18, 17 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 92, 100, 89 s | 115, 99, 84 s |
| Largest rustc | 3.30, 3.30, 3.30 GB | 3.21, 3.15, 3.25 GB |

**Reading:**
- **The largest compile with 3 jobs is smaller.** Every branch run was 3.05–3.26 GB and every main run 3.30–3.32 GB, in `baseline.sh` and in the pairs. With all cores the ranges overlap (3.18–3.81 GB against 3.14–3.85 GB).
- **Clean builds do not separate.** With 3 jobs, `baseline.sh` gave 82–86 s against 78–87 s, and the pairs 84–115 s against 89–100 s. With all cores, 48–54 s against 50–61 s (medians 49 and 52 s against 55 and 52 s).
- **The Cargo edit is up to 3 s slower:** medians 19 and 21 s against 17 and 18 s. It recompiles `waybill-cargo`, then the binary.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). The 106 Cargo tests are in `waybill-cargo`, and the 21 `registry`, `sbom_path` and `host_cache_facts` tests are in `waybill-catalog`.
