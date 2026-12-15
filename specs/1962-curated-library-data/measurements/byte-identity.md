# T008: identifications unchanged with the embedded snapshot (FR-004, SC-002)

Run at the T006 working tree (branch `1962-curated-library-data`, parent `8805578d`), macOS arm64, `cargo nextest run -p waybill --no-fail-fast --color never`, default features. The committed baselines were not regenerated: each suite compares against the files as they are on `main`.

| Suite | Tests passed |
|---|---|
| cdx_regression | 11 |
| spdx_regression | 11 |
| spdx3_regression | 11 |
| library_identity (spec 1645) | 10 |
| version_string_boundary (spec 1643) | 26 |
| version_string_anchored (spec 1644) | 25 |
| version_string_static (spec 1647) | 10 |
| merged_binary_evidence (spec 1646) | 7 |
| binary_kind_technique (spec 1648) | 8 |
| defined_symbol_fingerprints (spec 1688) | 10 |
| bundled_fingerprints (spec 1685) | 12 |
| scan_binary | 25 |
| self_scan_guards | 1 |
| shipped_binaries_complete (spec 1709) | 35 |
| llvm_runtime_ownership (spec 1710) | 37 |
| listed_binary_ownership (spec 1714) | 23 |
| python_owned_binaries (spec 1536) | 22 |
| installed_lib_us3 | 2 |
| orphan_explanations | 21 |
| closure_binary_contents (spec 1378) | 13 |
| binary_source_binding_regression | 4 |
| fingerprints_v1_regression | 2 |
| cataloger_documents (spec 1957) | 23 |
| joined_entry_passes (spec 1718) | 11 |
| **Total** | **360 passed, 0 failed, 2 skipped** |

The unit tests of the engine and its users (`scan_fs::binary`, `scan_fs::library_identity`, `generate::cpe`): 620 passed, 0 failed.

## What these runs prove

- **The 18 libraries' positive controls hold.** The `version_string_*` suites carry each library's identifications from specs 1643, 1644 and 1647, and the unit tests carry each library's positive and negative banner cases, now generated over the catalog (`s1643_every_entry_follows_its_class`, `s1643_census_agrees_with_the_scanner`, `s1962_every_entry_passes_its_generated_checks`).
- **The self-scan guard is a real check here.** With the snapshot embedded as plain JSON, `self_scan_guards` failed: zlib's sample `" deflate 1.3.1 Copyright …"` follows a JSON quote, which the anchored boundary accepts, so waybill identified `pkg:generic/zlib@1.3.1` in itself. `build.rs` now stores each snapshot file with every byte inverted (`decode::snapshot_files` inverts it back; `s1962_the_embedded_snapshot_is_the_directory` checks both directions), and the guard passes.
- **The full set of committed baselines is not covered here.** The pre-PR gate (T029) runs every suite. The public-corpus goldens are `#[ignore]`d locally and run in the corpus workflow dispatched with the PR (T030).
