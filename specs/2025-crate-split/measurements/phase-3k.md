# Phase 3k: seven reader crates (2026-12-31)

Helm, Composer, CocoaPods, Dart, Swift, Conan and vcpkg move into seven crates, one PR each (phase 3k, 1 of 7 to 7 of 7). They were measured once, together: all seven moved, at 879334d (the branch of #2255, which was split into one PR per crate) against main (0ae13c4). Each PR cites this measurement rather than measuring again. All runs were on the same 18-core Mac, with main in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each. Each round included a one-line edit to the Helm reader: `WAYBILL_BASELINE_EDIT=waybill-helm/src/helm.rs` on the branch and `waybill-cli/src/scan_fs/package_db/helm.rs` on main. Then the same 3-job clean build ran three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 111, 112, 108 s | 92, 95, 94 s | 98, 113, 123 s | 96, 99, 91 s |
| Clean build, all cores | 57, 55, 54 s | 56, 56, 55 s | 65, 63, 62 s | 54, 55, 54 s |
| Largest rustc, 3 jobs | 2.98, 2.90, 2.78 GB | 3.08, 2.94, 2.80 GB | 2.84, 2.80, 2.98 GB | 2.94, 2.89, 3.03 GB |
| Largest rustc, all cores | 3.28, 2.87, 3.02 GB | 3.38, 3.13, 2.98 GB | 2.98, 3.20, 3.05 GB | 3.50, 3.17, 3.09 GB |
| One-line Helm edit | 22, 21, 21 s (`waybill-helm`, then `waybill`) | 21, 20, 19 s (`waybill`) | 25, 22, 22 s | 20, 19, 20 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 93, 81, 84 s | 91, 85, 83 s |
| Largest rustc | 2.79, 3.08, 2.98 GB | 2.83, 2.83, 2.78 GB |

**Reading:**
- **The largest compile does not get smaller.** With 3 jobs, `baseline.sh` gave 2.78–2.98 GB against 2.80–3.08 GB, and the pairs 2.78–2.83 GB against 2.79–3.08 GB; in the first pair the branch was larger. With all cores, 2.87–3.28 GB against 2.98–3.50 GB. All overlap.
- **Clean builds do not get faster.** With 3 jobs, in `baseline.sh` five of the branch's six runs were slower than any of main's (98–123 s against 91–99 s), but in the alternating pairs the two do not separate (83–91 s against 81–93 s). With all cores, 54–65 s against 54–56 s.
- **The Helm edit is 1 to 2 s slower:** medians 21 and 22 s against 20 and 20 s. It recompiles `waybill-helm`, then the binary.
- **This machine was slower during these runs than in phase 3j's.** Main's 3-job clean builds took 91–99 s here against 75–84 s in phase 3j's runs, about an hour and a half earlier, on a tree that differs by one PR. The cause is inference: the host was busier.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). The 129 unit tests of the seven readers are in the seven crates.
