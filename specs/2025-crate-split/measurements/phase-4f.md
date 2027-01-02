# Phase 4f: the scan itself joins waybill-scan (2027-01-01)

All runs were on the same 18-core Mac, with the branch (015fe50) against main (c5d0b72) in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each, with a one-line edit to the walker: `WAYBILL_BASELINE_EDIT=waybill-scan/src/scan_fs/walker.rs` on the branch and `waybill-cli/src/scan_fs/walker.rs` on main. Then `edit-rebuild.sh` made a one-line edit to the Helm reader (`waybill-helm/src/helm.rs`) and to the CycloneDX builder (`waybill-cli/src/generate/cyclonedx/builder.rs`), which stays in the binary, the same file on both arms, twice per arm, alternating branch and main. Then `interleave.sh` ran the 3-job clean build three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 85, 89, 93 s | 83, 83, 93 s | 92, 92, 97 s | 94, 101, 94 s |
| Clean build, all cores | 58, 59, 58 s | 47, 53, 53 s | 50, 50, 54 s | 52, 50, 52 s |
| Largest rustc, 3 jobs | 2.51, 2.28, 2.12 GB | 2.57, 2.33, 2.35 GB | 2.89, 2.53, 2.38 GB | 2.83, 2.74, 2.58 GB |
| Largest rustc, all cores | 2.80, 2.81, 2.78 GB | 2.79, 2.51, 2.87 GB | 2.95, 2.83, 2.96 GB | 2.65, 2.74, 2.46 GB |
| One-line walker edit | 21, 20, 19 s (`waybill-scan`, then `waybill`) | 17, 17, 17 s (`waybill`) | 22, 21, 20 s | 19, 19, 18 s |

The Helm and builder edits, alternating:

| | branch | main | branch | main |
|---|---|---|---|---|
| One-line Helm edit | 23, 21, 21 s (`waybill-helm`, `waybill-scan`, `waybill`) | 23, 24, 21 s (the same three) | 22, 20, 20 s | 21, 21, 21 s |
| One-line builder edit | 17, 15, 15 s (`waybill`) | 19, 17, 18 s (`waybill`) | 16, 15, 15 s | 19, 16, 17 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 89, 90, 89 s | 92, 90, 95 s |
| Largest rustc | 2.58, 2.57, 2.65 GB | 2.57, 2.54, 2.61 GB |

Peak memory of the three largest compiles, over all 15 clean builds per arm (lowest, median, highest):

| | branch | main |
|---|---|---|
| `it` (integration tests) | 2.05, 2.61, 2.96 GB | 2.09, 2.55, 2.87 GB |
| `waybill`'s unit-test build | 2.05, 2.30, 2.54 GB | 2.12, 2.52, 2.83 GB |
| `waybill-scan`'s unit-test build | 1.71, 1.97, 2.16 GB | 1.29, 1.38, 1.41 GB |
| `waybill` (the binary) | 1.97, 2.27, 2.46 GB | 1.87, 2.29, 2.41 GB |

**Reading:**
- **An edit that stays in the binary is 2–3 s faster:** the builder edit, medians 15 and 15 s against 18 and 17 s. It recompiles only `waybill` on both arms, and that crate is smaller by what moved. This is the first phase in which a binary-only edit is cheaper.
- **An edit to the scan is 2–3 s slower:** the walker edit, medians 20 and 21 s against 17 and 19 s. It now recompiles `waybill-scan`, then the binary, as resolution edits did in phase 4d.
- **Reader edits cost the same:** Helm, medians 21 and 20 s against 23 and 21 s. Both arms recompile the same three crates.
- **The binary's unit-test build is smaller, `waybill-scan`'s larger,** by about what moved: medians 2.30 against 2.52 GB, and 1.97 against 1.38 GB. The largest single compile is now `it` on both arms, and it did not change (2.61 against 2.55 GB, overlapping). The binary itself did not get smaller (2.27 against 2.29 GB); why is inference: it instantiates the generic code of the crates below it, including what moved.
- **Clean builds do not get faster.** In the pairs, 90–95 s against 89–90 s. With 3 jobs, 85–97 s against 83–101 s; with all cores, 50–59 s against 47–53 s. The branch's first all-core runs (58–59 s) are the slowest of either arm; its second (50–54 s) overlap main's.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). 1,797 are now in `waybill-scan`, against 1,177 on main; the binary's unit tests are 1,323, against 1,943.
