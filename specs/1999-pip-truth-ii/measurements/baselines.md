# Baselines and census (T001–T004)

Main `a1e1f7d`, debug build, macOS arm64, 2026-12-23. Main's CI at `a1e1f7d`: `success`.

- **Suite on main:** spec 1998's gate ran on main plus spec 1998 only, so its count isn't main's: `12054 tests run: 12054 passed, 63 skipped`. This branch's own gate is the baseline for this branch.
- **#2103:** no committed document carries C151 `distribution name not in the requirement`. Tests naming it: `tests/truthful_identities.rs`, and unit tests in `pip/requirements_txt.rs`, `pip/direct_reference.rs`, `resolve/deduplicator.rs`.
- **#2110:** no `-e`/`--editable` line in any committed fixture, nor in any of the 67 `*requirements*.txt` files in the public-corpus and quality-corpus clones.
- **#1551, reconciler:** the main binary's DEBUG line `reconcile_design_source_tiers: matched design → source`, over the 18 quality targets: **0 matches** in every target. Positive control: a `requirements.txt` with `waybill-fixture-pad>=1.0` beside a `uv.lock` pinning 1.2.0 logs 1 match and drops the range on main. (The first control, the issue's CMake tree, never reaches the reconciler: see below.)
- **#1551, CMake (R7.1):** on main, a `find_package` naming a fetched package is paired into the fetch in the reader (spec 1614 R7.1). Its file joins the fetch's evidence, and its requirement is dropped.
  - C237 `paired.fetch` > 0 in the quality targets: python-pytorch only, 1 pairing: `find_package(NCCL REQUIRED)`, with no version.
  - Committed documents: `cataloger_pass_hooks/cmake.*` only, 1 pairing: `find_package(waybill-fixture-rr-a CONFIG)`, with no version.
