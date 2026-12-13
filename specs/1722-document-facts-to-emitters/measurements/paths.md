# Each fact's path at `ef567b5b` (T001)

**Sources:**
- `sites/moved-names.txt`: every line in `waybill-cli/src` and `waybill-cli/tests` naming a moved field, setter or function (207 lines, searched by every name).
- `sites/production-lines.md`: the production lines grouped by fact.
- `sites/test-code-hits.txt`: the 47 lines inside test modules.

A line counts as test code when it follows the first `#[cfg(test)]` that opens a `mod`. The first version of the split used the first `#[cfg(test)]` of any kind. That misread `scan_fs/package_db/mod.rs`, whose early `#[cfg(test)]` marks single items, as all test code (0 production lines). It was redone.

## The path, per fact (research R1, confirmed)

**Every row fact** takes the same hops:
1. `read_all` sets a `ScanDiagnostics` field;
2. `scan_path_with` copies it to a local, then to `ScanResult`;
3. the archive merge applies its rule;
4. `execute` destructures it from the `ScanResult` and builds `ScanArtifacts` with it;
5. `cyclonedx/mod.rs` calls a `with_*` setter, `CycloneDxBuilder` holds the value, and `MetadataExtras` borrows it;
6. each of the three emitters writes its block.

| Fact | Differs from that path in |
|---|---|
| C229 | Its `ScanDiagnostics` field is `cmake_declared_downloads`; `ScanResult` and `ScanArtifacts` call it `declared_downloads`. |
| C222 | `scan_path_with` renders it to its wire string. The merge sums that string; `ScanArtifacts` borrows `&str`. |
| Gradle | — |
| Pants | `read_all` merges the parts (`RESOLVE_PART`, `KeepAll`) into the summary before the field. |
| Divergences | Never reaches `ScanArtifacts`. `execute` reads it for the collision check (`scan_cmd.rs` 4673–4677) and turns it into a row there. |
| Haskell | Goes through `PreJoinState.haskell_parse_summary`: `pass:project-discovery` reads `root_declared_member_dirs` (`pre_join_passes.rs` 966) and amends C200 (998). Each format's graph completeness reads `hpack_unread`. |

Exact lines: `sites/production-lines.md`.

## R3, confirmed: each fact's rows are contiguous in every format

| Fact | CycloneDX (`metadata.rs`) | SPDX 2.3 (`annotations.rs`) | SPDX 3 (`v3_annotations.rs`) |
|---|---|---|---|
| C222 | 565 | 701 | 714 |
| C229 | 618 | 741 | 754 |
| Pants | 1205 | 1029 | 1001 |
| Haskell (C162, then C200 when set) | 1231 | 1050 | 1018 |
| Gradle (the tier, then the fallback reason when set) | 1383 | 1184 | 1128 |

Each line starts one block: one `if let Some(..)` with no other row inside it.

## R2, confirmed on committed baselines

`last_four_readers/pants-pex.spdx.json`'s `waybill:resolve-ownership` envelope value is a JSON object; its CycloneDX twin holds the same object as a compact string. Both SPDX emitters pass `as_wire_value()`. Every other moved row is passed as `json!(string)`: C222 and C229 in both SPDX emitters, `skipped_entries.to_string()` for C162, `v.to_string()` for C200, and the tier string and fallback reason for Gradle.

## The reader root anchors (R9, confirmed)

- **Written by:** `pass:reader-root-anchors` (`pre_join_passes.rs` 859–899), through `install_reader_root_anchors`, which returns a guard.
- **The guard:** the state's `reader_anchor_guard` (resource `ReaderAnchorGuard`, `catalog/passes.rs` 255), held by `execute` until it returns (`scan_cmd.rs` 4415, 4451).
- **Read by:** `current_root_anchors()` at four places: `cyclonedx/dependencies.rs` 81, `spdx/document.rs` 746, `spdx/v3_document.rs` 754, `graph_completeness/mod.rs` 293.

## Tests that name a moved name (feeds T003)

- **Five test helpers** set the five `ScanArtifacts` fields to `None`: `spdx/{mod,packages,relationships,document}.rs` and `openvex/mod.rs`.
- **`cli/pre_join_passes.rs`:**
  - `empty()` sets `haskell_parse_summary` and `reader_anchor_guard`;
  - the guard test, 2431–2437, asserts the reader guard exists and that `current_root_anchors()` holds the anchor until the guard drops.
- **`supplement/mod.rs` 172–188:** the reader-cell tests.
- **`graph_completeness/mod.rs` 1373:** installs reader anchors.
- **`scan_fs/package_db/mod.rs` 4660–4872:** spec 1690's tests that `read_all` sets the Haskell, Pants and Gradle summaries exactly when produced. **T007 extends these to read the set,** adding C222, C229 and divergences, rather than writing a second set of tests.
- **`tests/cataloger_reachability.rs` 851, 913:** spec 1720's control. A needle and a base line, both unaffected.
- **`archive/merge.rs`:** its tests name none of the moved fields. T014's checks of summing and counting are new.

## T002's cases, at the base

**`archive-members`:**
- **Summed across the parent and the member:** C222 (`no-repository-data` 2: neither tree is a git repository, so each `.gitmodules` entry is skipped with that reason) and C229 (`read` 2, `not-classified` 2).
- **Dropped and counted:** `summaries_not_merged=4`, measured from the merge's DEBUG lines: `haskell_parse_summary`, `gradle_scan_summary`, `pants_resolve_summary`, `divergence_records`. `MEMBER_PARENT_ONLY` holds that count.

Found while building it:
- **`members_scanned` counts the member's files** (8), not archives.
- **The Pants JVM reader finds lockfiles relative to the scan root.** With the member's files under a `member/` prefix in the tar it found none, and only three values were dropped. They now sit at the tar's root.

**`split`:**
- **A `.cabal` or Gradle project alone gives `--split=directory` no boundaries,** and it falls back to one document written outside `--output-dir`. Two crates give boundaries.
- **Three split documents** (`waybill-fixture-a.cargo`, `-b.cargo`, `-hs.hackage`), each carrying C162, the Gradle tier, the Pants row and C222.

**`anchors-with-supplement`:**
- **The root depends on both anchors:** the submodule (`pkg:github/waybill-org/waybill-fixture-dep@…`) and the supplement's (`pkg:github/waybill-fixture/vendored@v2.3.4`).
- **The git fixture's commit hashes depend on the clock,** and the SPDX IDs hash the PURL, which holds the pinned commit. Masking the commit text could not stabilise the IDs. So the test fixes `GIT_AUTHOR_DATE` and `GIT_COMMITTER_DATE` in its own process (nextest runs each test in its own process), and the shared fixture is unchanged.
