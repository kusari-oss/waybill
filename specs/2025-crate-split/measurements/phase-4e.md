# Phase 4e: waybill-oci folds into waybill-scan (2027-01-01)

All runs were on the same 18-core Mac, with the branch against main (4ab9d3e) in a worktree. `edit-rebuild.sh` made a one-line edit to the image reference parser, `waybill-scan/src/oci_pull/reference.rs` on the branch and `waybill-oci/src/oci_pull/reference.rs` on main, twice per arm, alternating branch, main, branch, main. Then `interleave.sh` ran the 3-job clean build three times per arm, in alternating main/branch pairs. This phase moves no code between layers, so `baseline.sh` did not run.

| | branch | main | branch | main |
|---|---|---|---|---|
| One-line reference-parser edit | 23, 22, 22 s (`waybill-scan`, `waybill`) | 21, 21, 22 s (`waybill-oci`, `waybill`) | 23, 23, 23 s | 23, 23, 23 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 140, 94, 95 s | 137, 95, 89 s |
| Largest rustc | 2.35, 2.53, 2.36 GB | 2.28, 2.31, 2.62 GB |

**Reading:**
- **An edit to the image pull costs the same:** medians 22 and 23 s against 21 and 23 s. It recompiles `waybill-scan` in place of `waybill-oci`, then the binary.
- **Clean builds and the largest compile are about the same.** The first pair was slow on both arms (140 and 137 s); the other two are 94–95 s against 89–95 s. The largest rustc is 2.28–2.62 GB against 2.35–2.53 GB.
- **The tests are the same,** by name (`cargo nextest list`, 10,822 on both). `waybill-oci`'s 128 now run in `waybill-scan`, 1,177 in all.
