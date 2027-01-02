# Phase 4g: the document layer's crate, waybill-sbom, starts (2027-01-01)

All runs were on the same 18-core Mac, with the branch (d682d35) against main (10721c5) in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each, with a one-line edit to the binding hash: `WAYBILL_BASELINE_EDIT=waybill-sbom/src/binding/hash.rs` on the branch and `waybill-cli/src/binding/hash.rs` on main. Then `edit-rebuild.sh` made a one-line edit to the Helm reader (`waybill-helm/src/helm.rs`) and to the CycloneDX builder (`waybill-cli/src/generate/cyclonedx/builder.rs`), the same file on both arms, twice per arm, alternating branch and main. Then `interleave.sh` ran the 3-job clean build three times per arm, in alternating main/branch pairs.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 79, 80, 80 s | 87, 82, 82 s | 80, 82, 82 s | 96, 97, 101 s |
| Clean build, all cores | 47, 48, 47 s | 46, 47, 45 s | 47, 47, 46 s | 55, 52, 50 s |
| Largest rustc, 3 jobs | 2.67, 2.67, 2.67 GB | 2.99, 2.69, 2.69 GB | 2.76, 2.67, 2.67 GB | 2.81, 2.69, 2.69 GB |
| Largest rustc, all cores | 3.34, 3.31, 3.31 GB | 3.20, 3.19, 3.19 GB | 3.31, 3.31, 3.31 GB | 3.19, 3.21, 3.21 GB |
| One-line binding edit | 15, 15, 15 s (`waybill-sbom`, then `waybill`) | 14, 14, 14 s (`waybill`) | 15, 15, 14 s | 17, 15, 15 s |

The Helm and builder edits, alternating:

| | branch | main | branch | main |
|---|---|---|---|---|
| One-line Helm edit | 19, 17, 18 s (`waybill-helm`, `waybill-scan`, `waybill`) | 20, 16, 18 s (the same three) | 17, 16, 17 s | 18, 17, 17 s |
| One-line builder edit | 14, 15, 14 s (`waybill`) | 14, 14, 15 s (`waybill`) | 15, 14, 14 s | 14, 14, 13 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 83, 84, 84 s | 87, 83, 84 s |
| Largest rustc | 2.69, 2.69, 2.69 GB | 2.73, 2.67, 2.67 GB |

Peak memory of the compiles that changed, and the largest, over all 15 clean builds per arm (lowest, median, highest):

| | branch | main |
|---|---|---|
| `it` (integration tests) | 2.67, 2.67, 3.34 GB | 2.69, 2.69, 3.21 GB |
| `waybill`'s unit-test build | 2.55, 2.60, 2.65 GB | 2.59, 2.60, 2.67 GB |
| `waybill`'s library | 0.14, 0.14, 0.14 GB | 0.33, 0.33, 0.36 GB |
| `waybill-sbom`'s unit-test build | 0.38, 0.38, 0.40 GB | (no such crate) |

**Reading:**
- **Nothing a developer waits on changed.** The binding edit, medians 15 and 15 s against 14 and 15 s; it now recompiles `waybill-sbom`, then the binary. Helm, 18 and 17 s against 18 and 17 s; builder, 14 and 14 s against 14 and 14 s.
- **Clean builds do not change.** In the pairs, 83–87 s against 83–84 s; with all cores, 46–48 s against 45–55 s. Main's second 3-job series (96–101 s) is the slowest of either arm; its first (82–87 s) overlaps the branch's (79–82 s).
- **The library is smaller** (0.14 against 0.33 GB), by the two modules that moved; `waybill-sbom`'s unit-test build, which now holds their 227 tests, peaks at 0.38 GB. The binary's unit-test build does not change (2.60 against 2.60 GB).
- **The largest compile, `it`, is 0.1 GB higher with all cores** (3.31 GB in 5 of 6 branch runs, against 3.19–3.21 GB), and the same with 3 jobs (2.67 against 2.69 GB). Why is not established: `it` links the library, whose source moved but did not change.
- **The times are not comparable with phase 4f's.** The same builder edit took 15–18 s there and 13–15 s here, on the same machine.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). 227 are now in `waybill-sbom`, the library's unit tests on main.
