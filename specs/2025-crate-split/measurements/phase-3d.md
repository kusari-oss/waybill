# Phase 3d: waybill-nix (2026-12-30)

On the same 18-core Mac, at 35144c1 against main (2251296), in a worktree. `baseline.sh` ran four times, alternating: branch, main, branch, main (the columns below, in that order), three runs each, with the one-line edit on the Nix reader (`WAYBILL_BASELINE_EDIT=waybill-nix/src/nix/mod.rs` on the branch, `waybill-cli/src/scan_fs/package_db/nix/mod.rs` on main). Then `interleave.sh` ran three alternating pairs of the 3-job clean build.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 75, 77, 92 s | 89, 83, 84 s | 80, 85, 80 s | 80, 82, 80 s |
| Clean build, all cores | 58, 55, 55 s | 57, 57, 59 s | 52, 52, 52 s | 57, 57, 56 s |
| Largest rustc, 3 jobs | 3.78, 3.82, 3.56 GB | 3.80, 3.80, 3.86 GB | 3.71, 3.26, 3.49 GB | 4.27, 4.08, 3.57 GB |
| Largest rustc, all cores | 3.92, 3.49, 3.56 GB | 4.69, 4.23, 4.23 GB | 4.05, 3.69, 3.68 GB | 4.17, 4.20, 4.28 GB |
| One-line Nix edit | 23, 21, 26 s (`waybill-nix`, then `waybill`) | 22, 20, 20 s (`waybill`) | 22, 20, 20 s | 21, 19, 20 s |

`interleave.sh`, 3 jobs, alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 83, 84, 83 s | 79, 81, 76 s |
| Largest rustc | 4.47, 3.97, 3.94 GB | 3.62, 3.82, 3.56 GB |

**Reading:**
- **Clean builds are a little faster.** Alternating, the 3-job builds' medians are 79 s against 83 s, and each branch run is below each main run. With all cores, the branch medians are 55 and 52 s against main's 57 and 57 s.
- **The largest compile is smaller.** With all cores, every branch figure is below every main figure (3.49–4.05 GB against 4.17–4.69 GB). With 3 jobs the alternated runs separate (3.56–3.82 GB against 3.94–4.47 GB), but `baseline.sh`'s do not quite: main's 3.57 GB is below the branch's 3.78 and 3.82 GB.
- **Main's own largest compile fell after phase 3c landed:** 3.57–4.47 GB here against 4.64–4.78 GB at 3211490 (phase 3c).
- **The Nix edit is up to 3 s slower:** medians 23 and 20 s against main's 20 and 20 s. It recompiles `waybill-nix`, then the binary.
- **One 3-job run, the first pair's third (92 s), is the slowest of either arm**; the medians do not rest on it.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both): the 755 Nix and Haskell tests are 729 in `waybill-nix`, 16 in `waybill-cli`'s `nix_contents_tests` and 10 in `scan_fs::flake_attach`; the 23 `macho` tests are in `waybill-catalog`.
