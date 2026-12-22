# Quality corpus and bench, base against head (T023), 2026-12-21

## Quality corpus

The local harness (`cargo run -p xtask -- quality --waybill-bin <bin> --no-gate`) on every target, with the base binary (`32bbb97`) and the head's.

- **17 targets measured, 1 unmeasurable in both runs:** `cmake-nlohmann-json`'s local clone fails to fetch (`remote origin already exists`), a cache problem on this machine.
- **Every metric is identical**, base against head, on all 17 (wall time excluded): pkgs, files, edges, nodes with out-edges, depth, flat, graph completeness, sbomqs and `sbom_bytes`. No violations in either run.
- **As predicted:** the harness scans with an isolated `HOME` (`xtask/src/quality/measure.rs` line 73), so the base read no host cargo home either, and the cargo targets (`rust-ripgrep`, `rust-zizmor`) do not move. No band is re-authored.

## Bench

The 12 `benchmark/source-tier` fixtures at the fixtures pin `891f634`, scanned as the bench's default mode does (`--offline`, deep hash on, CycloneDX), with this machine's `HOME`, as the bench inherits the runner's.

| Fixture | Base bytes | Head bytes |
|---|---|---|
| every one of the 12 | — | identical (for example `cargo-workspace-medium` 89,516) |

`cargo-workspace-medium`'s crates are synthetic, so no host registry source matches them. Predicted for CI: no bench change.

## CI on the branch (T028)

Both dispatched on `4a7b0a8` (the PR's commit).

- **Quality corpus** (run 50969376253): on the 17 targets measured both in CI and locally, every metric equals the local head run's (sbomqs excluded: CI's v2.0.6 against local v2.1.1). `cmake-nlohmann-json` is measured in CI only. No violations, so no band moves.
- **Bench** (run 50969379875), against the baseline (main `07be8bf`, run 50877443393): of 53 fixture × mode rows, only `gradle-multi-project-medium`'s four differ (134,816 → 134,797 and 634,689 → 634,632), which is spec 1987's C147 change, already on main. Every cargo row and every other row is byte-identical (`cargo-workspace-medium` 89,516 and 439,154). No regression at 25%.
