# Phase 4d: resolution joins waybill-scan (2027-01-01)

All runs were on the same 18-core Mac, with the branch against main (b36d752) in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each, with a one-line edit to the de-duplicator: `WAYBILL_BASELINE_EDIT=waybill-scan/src/resolve/deduplicator.rs` on the branch and `waybill-cli/src/resolve/deduplicator.rs` on main. Then `edit-rebuild.sh` made a one-line edit to the Helm reader (`waybill-helm/src/helm.rs`) and to the binary tier's version-string scanner (`waybill-scan/src/binary/version_strings.rs`), the same file on both arms, twice per arm, alternating branch and main. Then `interleave.sh` ran the 3-job clean build three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 88, 89, 88 s | 88, 94, 93 s | 88, 88, 88 s | 90, 90, 95 s |
| Clean build, all cores | 51, 48, 48 s | 48, 47, 46 s | 47, 50, 61 s | 55, 54, 49 s |
| Largest rustc, 3 jobs | 2.68, 2.54, 2.43 GB | 2.57, 2.54, 2.23 GB | 2.55, 2.58, 2.48 GB | 2.46, 2.58, 2.37 GB |
| Largest rustc, all cores | 2.63, 2.63, 2.59 GB | 2.57, 2.79, 2.82 GB | 2.74, 2.69, 2.64 GB | 2.45, 2.64, 2.79 GB |
| One-line de-duplicator edit | 21, 23, 21 s (`waybill-scan`, then `waybill`) | 20, 17, 18 s (`waybill`) | 22, 22, 21 s | 19, 18, 18 s |

The Helm and binary-tier edits, alternating:

| | branch | main | branch | main |
|---|---|---|---|---|
| One-line Helm edit | 23, 23, 22 s (`waybill-helm`, `waybill-scan`, `waybill`) | 25, 22, 22 s (the same three) | 23, 23, 23 s | 26, 23, 24 s |
| One-line binary-tier edit | 22, 23, 24 s (`waybill-scan`, `waybill`) | 23, 23, 22 s (the same two) | 23, 23, 21 s | 24, 23, 24 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 94, 92, 94 s | 92, 94, 93 s |
| Largest rustc | 2.39, 2.38, 2.38 GB | 2.41, 2.26, 2.30 GB |

**Reading:**
- **The largest compile is about the same.** With 3 jobs, 2.43–2.68 GB against 2.23–2.58 GB; in the pairs the branch was lower twice (2.26 and 2.30 against 2.38 GB) and higher once (2.41 against 2.39 GB). With all cores, 2.59–2.74 GB against 2.45–2.82 GB. All overlap.
- **Clean builds do not get faster.** In the pairs, 92–94 s against 92–94 s. With 3 jobs, 88–89 s against 88–95 s; with all cores, 47–61 s against 46–55 s.
- **An edit to resolution is 3–4 s slower:** medians 21 and 22 s against 18 and 18 s. It now recompiles `waybill-scan`, then the binary, as the binary-tier edit did in phase 4c.
- **Edits already inside `waybill-scan`, and reader edits, cost the same:** binary tier, medians 23 and 23 s against 23 and 24 s; Helm, 23 and 23 s against 22 and 24 s. Both arms recompile the same crates. Why a larger `waybill-scan` does not show is inference: the binary it feeds is smaller by what moved.
- **The times are not comparable with phase 4c's.** The Helm edit took 20 s on both arms there and 22–26 s on both here, on the same machine.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). 1,049 are now in `waybill-scan`, against 691 on main.
