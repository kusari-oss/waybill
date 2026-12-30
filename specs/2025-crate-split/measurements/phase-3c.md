# Phase 3c: waybill-go (2026-12-30)

On the same 18-core Mac, at fe49ffd against main (3211490), in a worktree. `baseline.sh` ran four times, alternating: branch, main, branch, main (the columns below, in that order), three runs each, with the one-line edit on the Go reader (`WAYBILL_BASELINE_EDIT=waybill-go/src/golang/legacy.rs` on the branch, `waybill-cli/src/scan_fs/package_db/golang/legacy.rs` on main). Then `interleave.sh` ran three alternating pairs of the 3-job clean build.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 86, 84, 85 s | 84, 82, 87 s | 79, 82, 82 s | 77, 78, 78 s |
| Clean build, all cores | 55, 56, 56 s | 59, 60, 58 s | 54, 54, 54 s | 53, 55, 54 s |
| Largest rustc, 3 jobs | 4.09, 4.30, 4.41 GB | 4.64, 4.64, 4.73 GB | 4.42, 4.42, 4.42 GB | 4.64, 4.64, 4.72 GB |
| Largest rustc, all cores | 4.68, 4.23, 4.31 GB | 5.24, 5.31, 5.33 GB | 5.03, 5.05, 5.17 GB | 5.31, 5.52, 5.37 GB |
| One-line Go edit | 23, 22, 21 s (`waybill-go`, then `waybill`) | 19, 19, 20 s (`waybill`) | 22, 21, 19 s | 20, 18, 17 s |

`interleave.sh`, 3 jobs, alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 78, 79, 81 s | 79, 77, 81 s |
| Largest rustc | 4.64, 4.64, 4.78 GB | 4.42, 4.42, 4.42 GB |

**Reading:**
- **Clean builds don't change.** Alternating, the 3-job builds match pair for pair (medians 79 s and 79 s). With all cores the first branch runs were 2–5 s faster than the first main runs, and the second matched the second within 1 s.
- **The largest compile is smaller in every run:** every branch figure is below every main figure on the same row. By medians, 0.2–0.3 GB less with 3 jobs (alternating: 4.42 GB against 4.64 GB) and 0.3–1.0 GB less with all cores. Phase 3b's peaks did not separate from main's once alternated; these do.
- **The Go edit is about 3 s slower** (medians 21–22 s against 18–19 s): it recompiles `waybill-go`, then the binary, as each family crate so far has.
- **The two `baseline.sh` pairs moved 4–7 s between them** (3-job main 82–87 s, then 77–78 s, one branch run between them), more than any difference between the arms. Only alternating separates the change from that drift.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both): the 334 Go tests, the 16 `graph_resolver` integration tests (10 in `waybill-go`, 6 in `waybill-cli`'s `go_fixture_tests`), and the 22 `copyright` and 11 licence-text tests now in `waybill-catalog`.
