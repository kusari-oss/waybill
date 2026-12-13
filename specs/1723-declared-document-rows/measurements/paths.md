# Each fact's path at the base (T001)

Measured at `c0b2bb3d`. Every name was searched across `waybill-cli/src` and `waybill-cli/tests`: 503 lines in 31 files, saved whole in `sites/all-hits.txt`.

## Writers and archive rules

| Fact | Written at | Archive rule (`archive/merge.rs`) |
|---|---|---|
| CMake fetch coverage | `read_all` after the entry passes: `diagnostics.cmake_fetch_coverage = cmake_fetches.wire()` (`package_db/mod.rs:2292`) | `counts` (sum), :263 |
| CMake build-tree coverage | the same place, :2294; edited by the component pass's C246 compile-edge step (`component_passes.rs:177`) | `counts`, :264 |
| CMake find coverage | the same place, typed (`(finds.read > 0).then_some(finds)`), :2296; edited by `cmake_search_pair::pair` (`component_passes.rs:129`); rendered `wire()` into `ScanResult` (`scan_fs/mod.rs:1702`) | `counts`, :265, **which never sums it** (below) |
| `go mod why` status | `pass:go-mod-why`: `s.diagnostics.go_mod_why = s.go_mod_why.status()` (`entry_passes.rs:189`) | parent only, :279 |
| Go transitive coverage | `read_all` from `golang::SIGNALS` (:2004) | parent only, :276 |
| go.sum fallback count | :2012, `Some(...)` when the Go reader ran; `gosum_fallback_count` → `go_transitive_fallback_count` in `scan_path_with` (:750) | parent only, :277 |
| Go cache warming | :2019 | parent only, :278 |
| Go workspace mode | :2022 | parent only, :280 |
| Go toolchains | :2028 | union, member paths through `mount.path` (:227–232) |
| os-release missing fields | `read_all`, two `record_missing_os_release_field` calls (:1776, :1779) | dropped, not counted (:288) |
| Helm extraction mode | :2091 (`helm::EXTRACTION_MODE`) | parent only, :282 |
| Maven coordinate | :2095 (`maven::SCAN_TARGET_COORD`), on `DbScanResult`; removed by `pass:scan-target-coord` (`component_passes.rs:291`, `maybe_suppress_scan_target_coord`) | parent only, :283 |

## Emitter blocks

Line numbers are those at the base.

| Fact | CycloneDX (`metadata.rs`) | SPDX 2.3 (`annotations.rs`) | SPDX 3 (`v3_annotations.rs`) |
|---|---|---|---|
| fetch coverage (C231) | 597 | 745 | 758 |
| build-tree coverage (C246) | 601 | 749 | 762 |
| find coverage (C237) | 605 | 753 | 766 |
| `go mod why` (C195, C196) | 616 | 762 | 775 |
| os-release fields (C22) | 710 | 853 | 861 |
| cache warming, failed (C119) | 1038 | 945 | 922 |
| toolchains (C136) | 1075 | 1074 | 1037 |
| cache warming, mode (C118) | 1131 | 979 | 948 |
| transitive coverage (C110, C111) | 1142 | 987 | 959 |
| fallback count (C117) | 1160 | 1006 | 978 |
| workspace mode (C112) | 1208 | 1055 | 1027 |
| Helm mode (C123) | 1224 | 1116 | 1078 |

**Contiguity (R3), confirmed:** every fact's rows are one block, except cache warming's, whose C119 and C118 are at two positions in all three formats.

**The CMake order:** the three CMake coverages are adjacent, in the order fetch, build tree, find. The C230 Python-owned row, a pass-computed value, follows them.

## Other readers

| Fact | Reader |
|---|---|
| fallback count | the advisory log in `scan_cmd.rs` (`AdvisoryContext`, :5457) |
| Maven coordinate | the component pass that suppresses it, `pre_join_passes.rs` (:427, :1737), `command_passes.rs` (:253, :298, :927), `scan_cmd.rs` (6 sites), CycloneDX (`mod.rs:277` passes it to the builder, `metadata.rs` root logic), SPDX 2.3 (`document.rs:515`, `:679`, `:727`, `annotations.rs:904`), SPDX 3 (`v3_document.rs:594`, `:617`, `:694`, `v3_annotations.rs:909`), graph completeness (`DocumentSubject`), the orphan classifier, OpenVEX |

**Decision:** for the coordinate, the functions that take `Option<&ScanTargetCoord>` (root selection, orphan classification, graph completeness's subject) keep their parameter. Only their callers read it from the set.

## R11: what depends on the coordinate

**Method:** drop it where `read_all` resolves it, once, on a copy restored with `cp`, then run the full suite.

**Result:** one failure in 11,156 tests, the unit test `scan_fs::package_db::catalog_tests::the_moved_readers_other_results_reach_the_result`. **No committed document depends on it.** So the suite gains the `maven-coordinate` case: a JAR at `target/<artifactId>-<version>.jar` that the JAR walker takes as the scan target.

## The cases at the base

Every planned value is present, in all three formats:
- **`go-signals`:** C112, C136, C119 (`go-binary-absent`), C118 (`per-workspace`), C110, C117, C195.
- **`cmake-coverages`:** C231, C237, C246 with `compile-edges`.
- **`maven-coordinate`:** the coordinate as `metadata.component`.
- **`archive-members`:** C136 lists `waybill-fixture-member.tar!/goroot`.

**`archive-members`, `summaries_not_merged` = 8:**
- **Seven DEBUG lines** (`archive sub-scan value not merged`): `go_transitive_coverage`, `go_transitive_fallback_count`, `go_cache_warming`, `go_mod_why`, `go_workspace_mode`, `helm_extraction_mode`, `scan_target_coord`.
- **The eighth is the find coverage, with no DEBUG line.** Its wire form has an array (`"in-tree":[]`), so `sum_counts` returns `None`, `counts` keeps the parent's value and counts the member's. **Found:** across archive members, the merge never sums C237. The member's coverage is always dropped and counted. Moving the fact must keep this (T017).
- **The os-release fields** are dropped and not counted.

## Found: the operator's build tree is read again by a member's scan

**What happens.** `--cmake-build-tree` reaches the CMake reader through `WAYBILL_CMAKE_BUILD_TREES`. A member's scan inherits that variable, so a member holding a CMake project reads the same build tree, and the merge sums the two C246 records.

**Measured:** one build tree, with and without a member `.tar` holding a `CMakeLists.txt`, the same paths otherwise:

| | `build-trees` | `build-dirs` | `compile-edges` |
|---|---|---|---|
| without the member | 1 | 1 | 2 |
| with the member | 2 | 2 | 2 |

**Consequence.** This predates spec 1723, and moving the fact keeps it (a `Sum`). The `archive-members` case therefore holds no build tree. Filed as #1979, with the C237 finding above.
