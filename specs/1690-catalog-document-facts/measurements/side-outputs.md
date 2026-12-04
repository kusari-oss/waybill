# Side outputs (spec 1690, FR-001)

**Read from the code at `main` `e0372ed1` (0.20.1), 2026-12-04, before any change.**

## haskell

- **Output:** `finalize(rootfs, paths, _include_dev, exclude_set) -> (Vec<PackageDbEntry>, Option<HaskellParseSummary>)`. The type derives `Debug, Clone, PartialEq, Eq, Default`; no serde.
- **Written:** the walker pass sets `diagnostics.haskell_parse_summary`.
- **Read after `read_all`:** `scan_path` copies it to `ScanResult`; `cli/scan_cmd.rs` reads its `root_declared_member_dirs` for project discovery and then calls `amend_scope_dropped` on it; the three emitters read it.
- **Rows:** C-rows `waybill:cabal-entries-skipped` and `waybill:hpack-read-outcome` (C200).
- **Archive merge:** parent only.
- **Class:** document fact, also read and amended by later steps. Those steps are downstream of the readers' result and are not edited (spec FR-009).
- **Committed goldens carrying the rows:** 43 files (`cabal-entries-skipped`), 27 (`hpack-read-outcome`), all under `public_corpus/`.

## pants_jvm

- **Output:** `finalize(marker, scan_root) -> (Vec<PackageDbEntry>, Option<ResolveSummaryPart>)`. `Debug, Clone, PartialEq, Eq`; no serde.
- **Written:** `SharedPilotOutput.pants_jvm_resolve_part`; `read_all` chains the pants reader's own part in front of it and calls `PantsResolveSummary::merge`, into `diagnostics.pants_resolve_summary`.
- **`merge` is order-independent:** it extends two name lists with each part's names (qualified by the part's namespace), adds two counts, then sorts and dedups both lists.
- **Rows:** `waybill:resolve-ownership` (C161); `waybill:document-resolve` (C163) is derived from it.
- **Archive merge:** parent only (of the merged summary).
- **Class:** document fact.
- **Committed goldens carrying C161:** 15 files.

## gradle

- **Output:** `finalize(paths, rootfs, _exclude_set, &mut ScanDiagnostics) -> Vec<PackageDbEntry>`. `GradleScanSummary` derives `Debug, Clone`.
- **Written:** once, at the end of `finalize` (`gradle/mod.rs:360`), only when at least one project contributed a tier or at least one fallback was recorded. A tree with no Gradle project leaves the field `None`. That is the only use of `diagnostics` in `finalize`.
- **Rows:** `waybill:gradle-resolution-tier` (C146), `waybill:gradle-fallback-reason` (C147).
- **Archive merge:** parent only.
- **Class:** document fact.
- **Committed goldens carrying the rows:** none. Covered by synthetic trees (`tests/catalog_facts_byte_identity.rs`, `tests/gradle_options_context.rs`); the row appears with a lockfile and no flag (`lockfile-only`).

## git_submodule (out of the slice)

- **Output:** `finalize(marker, scan_root) -> (Vec<PackageDbEntry>, Option<SubmoduleCoverage>, SubmoduleDirs)`.
- **`SubmoduleDirs` is an input to other code:** `cmake::finalize` in the same walker pass, and `cmake_search_pair::pair`, `cmake::projects::mark_vendored` and `declared_attach::OwnerIndex::build` (twice) in `scan_path`.
- **Why out:** carrying an input from one cataloger to another is slice 2c's declared-inputs mechanism, where cmake moves too. Coverage alone (a counts fact, the archive merge adds counts) could have moved; the directories cannot without a side door around the interface.

## Nothing found that the feature cannot carry

All three readers' side outputs are single summaries. The stop rule did not apply.

## After the change

- **`SharedPilotOutput` (SC-008):** 24 fields before; `haskell`, `pants_jvm`, `pants_jvm_resolve_part` and `gradle` removed: 20.
- **A new fact needs (SC-005):** the synthetic catalogers and their three declarations live in `scan_fs/catalog/testing.rs` (test-only) and reach `read_all`'s result through `read_all_with(ctx, catalogers, declared_facts)` with **no production file edited**. A real fact needs a `static` declaration in its module and one line in `DECLARED_FACTS`.
- **gradle's dead entry points removed:** `gradle::read` and `gradle::build_and_run` (both `#[allow(dead_code)]`, no caller) took `&mut ScanDiagnostics` and would have kept the old signature alive.
- **An ordering wart seen while testing, not caused by this change:** two `read_all` calls on one tree returned one `.cabal` file's dependency entries in different orders (1 of 3 runs). Components are sorted before emission, so no document shows it; the `read_all`-level tests that compare two runs entry by entry use a tree without Haskell.

## Follow-ups recorded

- #1834: https://github.com/kusari-oss/waybill/issues/1834#issuecomment-7425731954
- #1483: https://github.com/kusari-oss/waybill/issues/1483#issuecomment-7425732333
- #1833: https://github.com/kusari-oss/waybill/issues/1833#issuecomment-7425732678
