# Phase 3j: waybill-beam (2026-12-31)

All runs were on the same 18-core Mac, at 3a43c42 against main (1578b5b), with main in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each. Each round included a one-line edit to the Erlang reader: `WAYBILL_BASELINE_EDIT=waybill-beam/src/erlang.rs` on the branch and `waybill-cli/src/scan_fs/package_db/erlang.rs` on main. Then the same 3-job clean build ran three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 77, 77, 77 s | 84, 84, 81 s | 89, 88, 85 s | 75, 76, 80 s |
| Clean build, all cores | 46, 46, 47 s | 53, 56, 55 s | 47, 48, 48 s | 50, 47, 46 s |
| Largest rustc, 3 jobs | 3.13, 3.10, 3.08 GB | 3.11, 3.11, 3.11 GB | 3.04, 2.83, 2.95 GB | 3.11, 3.11, 3.11 GB |
| Largest rustc, all cores | 3.16, 3.59, 3.27 GB | 3.45, 3.35, 3.35 GB | 3.17, 2.98, 3.05 GB | 3.26, 3.54, 3.41 GB |
| One-line Erlang edit | 19, 27, 27 s (`waybill-beam`, then `waybill`) | 19, 17, 17 s (`waybill`) | 20, 18, 18 s | 17, 16, 17 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 78, 87, 88 s | 95, 87, 92 s |
| Largest rustc | 3.11, 3.00, 3.07 GB | 2.96, 2.86, 2.85 GB |

**Reading:**
- **The largest compile is smaller in the pairs.** In each alternating pair the branch's largest rustc was smaller, 2.85–2.96 GB against 3.00–3.11 GB. In `baseline.sh` the ranges just overlap (2.83–3.13 GB against 3.11 GB in all six runs). With all cores they overlap (2.98–3.59 GB against 3.26–3.54 GB).
- **Clean builds do not get faster.** With 3 jobs, `baseline.sh` gave 77–89 s against 75–84 s. In the pairs the branch was as slow or slower each time (95 against 78 s, 87 against 87 s, 92 against 88 s). With all cores, 46–48 s against 46–56 s.
- **The Erlang edit is slower:** medians 27 and 18 s against 17 and 17 s. It recompiles `waybill-beam`, then the binary. Two of the first round's runs took 27 s; the second round's took 1 to 2 s longer than main's.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). The 44 Erlang and Elixir unit tests are in `waybill-beam`.
