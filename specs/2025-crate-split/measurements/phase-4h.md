# Phase 4h: the document writers join waybill-sbom (2027-01-02)

All runs were on the same 18-core Mac, with the branch (c4e6523) against main (4df46d6) in a worktree. `baseline.sh` ran four times, alternating branch, main, branch, main (the four columns below, in that order), three runs each, with a one-line edit to the CycloneDX builder: `WAYBILL_BASELINE_EDIT=waybill-sbom/src/generate/cyclonedx/builder.rs` on the branch and `waybill-cli/src/generate/cyclonedx/builder.rs` on main. Then `edit-rebuild.sh` made a one-line edit to the Helm reader (`waybill-helm/src/helm.rs`) and to the binding hash (`waybill-sbom/src/binding/hash.rs`), the same file on both arms, twice per arm, alternating branch and main. Then `interleave.sh` ran the 3-job clean build three times per arm, in alternating main/branch pairs.

`waybill-cli/src` is 49,354 lines on the branch against 90,649 on main; `waybill-sbom/src` is 55,350 against 13,998.

| | branch, first | main, first | branch, second | main, second |
|---|---|---|---|---|
| Clean build, 3 jobs | 93, 85, 79 s | 77, 79, 79 s | 78, 78, 78 s | 76, 77, 77 s |
| Clean build, all cores | 44, 45, 45 s | 42, 44, 43 s | 43, 43, 43 s | 43, 43, 43 s |
| Largest rustc, 3 jobs | 2.67, 2.67, 2.67 GB | 2.67, 2.67, 2.67 GB | 2.67, 2.67, 2.68 GB | 2.67, 2.67, 2.67 GB |
| Largest rustc, all cores | 3.22, 3.22, 3.21 GB | 3.30, 3.29, 3.30 GB | 3.21, 3.27, 3.27 GB | 3.30, 3.29, 3.29 GB |
| One-line builder edit | 13, 13, 13 s (`waybill-sbom`, then `waybill`) | 13, 12, 13 s (`waybill`) | 14, 13, 13 s | 14, 12, 13 s |

The Helm and binding edits, alternating:

| | branch | main | branch | main |
|---|---|---|---|---|
| One-line Helm edit | 16, 15, 15 s (`waybill-helm`, `waybill-scan`, `waybill-sbom`, `waybill`) | 16, 16, 15 s (`waybill-helm`, `waybill-scan`, `waybill`) | 16, 15, 15 s | 16, 16, 15 s |
| One-line binding edit | 14, 14, 13 s (`waybill-sbom`, `waybill`) | 15, 13, 14 s (the same two) | 15, 14, 14 s | 15, 14, 14 s |

The 3-job clean build, three alternating pairs:

| | main | branch |
|---|---|---|
| Clean build | 81, 78, 79 s | 81, 83, 79 s |
| Largest rustc | 2.98, 2.67, 2.67 GB | 2.67, 2.77, 2.67 GB |

Peak memory of the compiles that changed, and the largest, over all 15 clean builds per arm (lowest, median, highest):

| | branch | main |
|---|---|---|
| `it` (integration tests) | 2.67, 2.68, 3.27 GB | 2.67, 2.67, 3.30 GB |
| `waybill`'s unit-test build | 2.41, 2.45, 2.53 GB | 2.55, 2.59, 2.65 GB |
| `waybill`, the binary | 2.45, 2.50, 2.55 GB | 2.46, 2.51, 2.56 GB |
| `waybill`'s library | 0.19, 0.19, 0.19 GB | 0.13, 0.14, 0.14 GB |
| `waybill`'s library, unit-test build | 0.48, 0.48, 0.48 GB | 0.16, 0.16, 0.16 GB |
| `waybill-sbom` | 0.66, 0.66, 0.78 GB | 0.33, 0.33, 0.33 GB |
| `waybill-sbom`'s unit-test build | 1.27, 1.44, 1.53 GB | 0.38, 0.38, 0.41 GB |

**Reading:**
- **Nothing a developer waits on changed.** The builder edit, medians 13 and 13 s against 13 and 13 s; it now recompiles `waybill-sbom`, then the binary, where main recompiles only the binary. Helm, 15 and 15 s against 16 and 16 s, now through `waybill-sbom` too; the binding edit, 14 and 14 s against 14 and 14 s.
- **Clean builds do not change.** In the pairs, 79–83 s against 78–81 s; with all cores, 43–45 s against 42–44 s. The branch's first two 3-job runs (93 and 85 s) are the slowest of either arm; its other seven are 78–83 s.
- **The binary's compile does not shrink,** though 41k lines left it: 2.50 against 2.51 GB. Its unit-test build is 0.14 GB lower (2.45 against 2.59 GB), by the 633 tests that moved. `waybill-sbom`'s unit-test build, which now holds them, peaks at 1.44 GB.
- **The largest compile, `it`, is the same** with 3 jobs (2.67–2.68 GB both) and slightly lower with all cores (3.21–3.27 against 3.29–3.30 GB).
- **The library and its unit-test build are larger** (0.19 against 0.14 GB; 0.48 against 0.16 GB). Why is not established: the library's source did not change; it re-exports `binding` and `parity` from `waybill-sbom`, which is now four times the size.
- **The tests are the same,** by name (`cargo nextest list`, 10,823; against 4g's list plus #2272's one test). 633 moved from the binary's unit tests (1,323 to 690) into `waybill-sbom` (227 to 860).
