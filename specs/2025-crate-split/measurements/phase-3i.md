# Phase 3i: waybill-ruby (2026-12-31)

All runs were on the same 18-core Mac, at 58de949 against main (da6f787), with main in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each. Each round included a one-line edit to the RubyGems reader: `WAYBILL_BASELINE_EDIT=waybill-ruby/src/gem.rs` on the branch and `waybill-cli/src/scan_fs/package_db/gem.rs` on main. Then the same 3-job clean build ran three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 80, 78, 79 s | 80, 81, 82 s | 79, 80, 80 s | 78, 79, 80 s |
| Clean build, all cores | 49, 50, 49 s | 49, 49, 49 s | 47, 48, 47 s | 47, 47, 47 s |
| Largest rustc, 3 jobs | 3.11, 2.93, 2.87 GB | 3.17, 3.10, 3.03 GB | 3.22, 3.15, 3.23 GB | 3.18, 3.17, 3.18 GB |
| Largest rustc, all cores | 3.13, 2.96, 2.97 GB | 3.34, 3.12, 3.01 GB | 3.57, 3.62, 3.69 GB | 3.50, 3.80, 3.76 GB |
| One-line gem edit | 19, 19, 19 s (`waybill-ruby`, then `waybill`) | 19, 16, 17 s (`waybill`) | 20, 19, 19 s | 19, 18, 17 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 80, 79, 80 s | 79, 80, 80 s |
| Largest rustc | 3.17, 3.17, 3.18 GB | 3.22, 3.22, 3.23 GB |

**Reading:**
- **Clean builds do not separate.** With 3 jobs, `baseline.sh` gave 78–80 s against 78–82 s, and the pairs 79–80 s against 79–80 s. With all cores, 47–50 s against 47–49 s.
- **The largest compile does not get smaller.** With 3 jobs, `baseline.sh` gave 2.87–3.23 GB against 3.03–3.18 GB, which overlap. In the pairs the branch was larger in every run, 3.22–3.23 GB against 3.17–3.18 GB. With all cores the ranges overlap (2.96–3.69 GB against 3.01–3.80 GB). The reader moved out is 3.7k lines, the smallest move so far.
- **The gem edit is up to 2 s slower:** medians 19 and 19 s against 17 and 18 s. It recompiles `waybill-ruby`, then the binary.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). The 65 gem tests are in `waybill-ruby`, and the 4 slug tests in `waybill-catalog`.
