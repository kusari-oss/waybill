# Phase 4c: waybill-scan, started with the binary tier (2027-01-01)

All runs were on the same 18-core Mac, with the branch against main (b9cf751) in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each, with a one-line edit to the binary tier's version-string scanner: `WAYBILL_BASELINE_EDIT=waybill-scan/src/binary/version_strings.rs` on the branch and `waybill-cli/src/scan_fs/binary/version_strings.rs` on main. Then `edit-rebuild.sh` (this phase's: `baseline.sh`'s edit rebuild alone, for any file) made a one-line edit to the Helm reader, `waybill-helm/src/helm.rs` on both arms, alternating branch, main, branch, main. Then `interleave.sh` ran the 3-job clean build three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 92, 92, 94 s | 84, 81, 79 s | 86, 81, 80 s | 80, 80, 81 s |
| Clean build, all cores | 51, 47, 46 s | 46, 47, 48 s | 43, 44, 43 s | 47, 47, 53 s |
| Largest rustc, 3 jobs | 2.75, 2.54, 2.73 GB | 2.81, 2.66, 2.83 GB | 2.83, 2.63, 2.68 GB | 2.87, 2.88, 2.87 GB |
| Largest rustc, all cores | 2.61, 2.79, 2.68 GB | 2.94, 2.80, 2.79 GB | 3.00, 3.08, 3.07 GB | 2.91, 3.00, 2.90 GB |
| One-line binary-tier edit | 20, 21, 20 s (`waybill-scan`, then `waybill`) | 17, 17, 17 s (`waybill`) | 20, 21, 20 s | 20, 17, 17 s |

The Helm edit, alternating:

| | branch | main | branch | main |
|---|---|---|---|---|
| One-line Helm edit | 20, 20, 20 s (`waybill-helm`, `waybill-scan`, `waybill`) | 20, 20, 21 s (`waybill-helm`, `waybill`) | 21, 20, 18 s | 22, 19, 20 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 83, 84, 83 s | 85, 84, 83 s |
| Largest rustc | 2.82, 2.76, 2.83 GB | 2.85, 2.69, 2.69 GB |

**Reading:**
- **The largest compile is about the same.** With 3 jobs, 2.54–2.83 GB against 2.66–2.88 GB; in the pairs the branch was lower twice (2.69 against 2.76 and 2.83 GB) and higher once (2.85 against 2.82 GB). With all cores, 2.61–3.08 GB against 2.79–3.00 GB. All overlap.
- **Clean builds do not get faster.** In the pairs, 83–85 s against 83–84 s. The branch's first three 3-job runs (92–94 s) were its slowest; its second three (80–86 s) overlap main's (79–84 s). With all cores, 43–51 s against 46–53 s.
- **An edit inside `waybill-scan` is 3 s slower:** medians 20 and 20 s against 17 and 17 s. It recompiles `waybill-scan`, then the binary.
- **A reader edit costs the same:** medians 20 and 20 s against 20 and 20 s. It recompiles the reader, `waybill-scan` and the binary on the branch, the reader and the binary on main. Why `waybill-scan`'s rebuild does not show is inference: the binary it feeds is smaller by what moved.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). 691 are now in `waybill-scan`, and the six of the submodule identity in `waybill-catalog`.
