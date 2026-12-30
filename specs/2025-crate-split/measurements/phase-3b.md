# Phase 3b: waybill-jvm (2026-12-29)

`baseline.sh`, on the same 18-core Mac, three runs each, with the one-line edit on the Maven reader: `WAYBILL_BASELINE_EDIT=waybill-jvm/src/maven.rs` on the branch, and `waybill-cli/src/scan_fs/package_db/maven.rs` on main (cc44120), in a worktree. The branch was measured, then main, then the branch again. After that, `interleave.sh` alternated main and the branch for the 3-job clean build only: the same `cargo clean` and `cargo test --workspace --no-run -j 3` under `rss-wrap.sh` that `baseline.sh` runs. The first three pairs came from a first copy of it with the paths written in, which ran the same commands; the fourth from the committed script.

Measured at 3eb53ab. The review fix after it moves the two scope-merge functions, about 55 lines, from `waybill-common` to `waybill-catalog`; it was not measured again.

| | main (cc44120) | phase 3b, first (straight after the pre-PR gate) | phase 3b, second (after main) |
|---|---|---|---|
| Clean build, 3 jobs | 78, 76, 79 s | 86, 91, 120 s | 84, 83, 83 s |
| Clean build, 3 jobs, interleaved | 82, 83, 87, 83 s | 84, 86, 84, 88 s | |
| Clean build, all cores | 60, 58, 57 s | 68, 68, 66 s | 56, 56, 56 s |
| Largest rustc, 3 jobs | 5.14, 4.89, 4.87 GB | 4.48, 4.65, 3.86 GB | 4.64, 4.81, 4.65 GB |
| Largest rustc, 3 jobs, interleaved | 5.23, 4.52, 4.87, 4.51 GB | 5.15, 4.64, 4.59, 3.78 GB | |
| Largest rustc, all cores | 5.44, 5.13, 5.57 GB | 4.56, 4.47, 5.06 GB | 4.61, 5.17, 5.37 GB |
| One-line Maven edit | 18, 18, 17 s (recompiles `waybill`) | 23, 23, 22 s (`waybill-jvm`, then `waybill`) | 24, 22, 21 s |

One `cargo test --workspace --no-run -j 3 --timings` each, back to back: main 82.9 s, the branch 83.5 s. On both, the binary's unit-test build is the critical path: it starts 10–12 s in and runs 70–73 s, beside `it` (43–44 s) and the binary (52–55 s). `waybill-jvm` compiles in 2.7 s, and its unit tests in 5.1 s, before the binary's builds start.

**Reading:**
- **Clean builds are about 2 s slower with 3 jobs, inside the noise.** Interleaved, with 3 jobs, the medians are 83 s (main) and 85 s (branch): the branch was 2–5 s slower in three of the four pairs and 3 s faster in one. With all cores, the second branch run, 56 s, is within main's 57–60 s.
- **Order moved the figures more than the change did.** The first branch runs, straight after the pre-PR gate, were 6–44 s slower, and the second run's 3-job figure was still 4–8 s slower than main's, measured 20 minutes before it. Only alternating the two arms separated them. Later phases should interleave.
- **Peak memory doesn't change measurably.** The baseline runs suggested a smaller peak, but interleaved the two arms overlap (4.5–5.2 GB against 3.8–5.2 GB). The largest compile is still the binary's unit-test build, which this phase shrinks by 19,367 of its lines.
- **The Maven edit is 3–7 s slower** (median 22.5 s against 18 s), in six runs at two times, against main's three. It recompiles `waybill-jvm`, then the binary, as phases 2b and 3a found for theirs. These runs were not interleaved.
- **The tests are the same,** checked by name (`cargo nextest list`, main 10,827, the branch 10,822): all 249 JVM tests are there, and the five fewer are `EnvGuard`'s, which ran twice on main (in the library's and the binary's unit tests) and now run once, in `waybill-catalog`.
