# The three places at `4223f04e` (FR-001, FR-002)

Each list was re-derived from the code at `4223f04e` by checking the earlier specs' steps against current line numbers. Steps the earlier lists missed are marked **new**.

**Classes** (FR-002):
- **pass**: edits entries or components that several catalogers produced;
- **join**: merges one cataloger's result into the set at a fixed point;
- **copy**: moves a fact or value into a named field or a local;
- **entry order**: takes entries by identifier to keep the order of the one-by-one era;
- **other**: configuration, logging, emission.

A log line that reports a pass's outcome belongs to that pass.

## 1. The central reader function (`package_db::read_all_with`, `package_db/mod.rs`)

Spec 1697's steps 1 to 7 are unchanged at `4223f04e`: `os-release`, the dispatcher, 35 takes, `finish`, the 16 fact-to-field copies, the claims, the failures. Spec 1703 added only the deselected set to the context. The pass region, in order:

| Line | Step | Class |
|---|---|---|
| 2265 | G3 `apply_go_linked_filter`: tags go.sum entries a Go binary's BuildInfo does not list | pass |
| 2275 | G4 `apply_go_production_set_filter`: test-only Go imports tagged dev, dropped without `--include-dev` | pass |
| 2293 | G5 `apply_go_main_module_filter`: the project's own Go main modules dropped from the dependency list | pass |
| 2301 | Part C `apply_go_mod_why_classification`: `go mod why` build-graph classification; sets `diagnostics.go_mod_why` | pass (calls `go`) |
| 2309 | Part B `apply_go_build_inclusion_unknown_markers` | pass, **new** (not in spec 1697) |
| ~2316 | the `go-mod-why` summary INFO line | log of Part C, **new** |
| ~2340 | the "no Go binary found" INFO hint | log of G3's input, **new** |
| 2384 | `dedup_installed_db_over_archive_file` | pass |
| 2389 | `cmake::fetches::merge_into_existing` | pass |
| 2392 | CMake search evidence joined onto the entries it names | pass, **new** (was folded into spec 1697's step 10) |
| 2399–2405 | six CMake diagnostics fields from `cmake_fetches` | copy (after the merge reads it) |

**Passes: 9** (G3, G4, G5, Part C, Part B, de-duplication, CMake merge, search evidence, plus the two logs, which fold into G3 and Part C). The six CMake copies stay where they are.

## 2. The scan's outer function (`scan_fs::scan_path_with`, `scan_fs/mod.rs`)

Spec 1699's 20 steps, unchanged at `4223f04e`, at these anchors: `read_all_for_scan` 724, `installed_lib::resolve::resolve` 862, `library_identity::reconcile*` 873–876, `owned::attach` 880, `apply_lifecycle_scope_to_edges` 1794, the m191 reconciliation 1804, canonicalisation 1815/1848, `pants_go::enrich` 1826. Classes as spec 1699 gave them: 4, 6, 8 and 9 are the binary tier's joins (`BinaryJoin`); 7 and 10 to 19 are passes. These move in part 2.

## 3. The scan command (`scan_cmd::execute`, `cli/scan_cmd.rs`)

Spec 1701's 26 steps, unchanged in content. Spec 1703 added the selection at the top, so everything after it moved down about 45 lines:

| Step | Line at `4223f04e` |
|---|---|
| `mark_uncontained` | 4179 |
| `reconcile_design_source_tiers` | 4420 |
| `apply_tier_filter` (first) | 4440 |
| `apply_scope_filter` | 4785 |
| `ClosureCompilers::from_closure` | 4922 |
| `stack_compiler::apply` | 4947 |
| `nhp::enrich` | 4969 |
| the closure's join (`emit::components` to `closure::graph::relationships`) | 5196–5400 |
| `fill_missing_cpes` | 5470 |
| **the resolved phase** (`run_resolved`) | 5978 |
| `lost_reader_status` | 5993 |
| `classify_orphans_pre_emit` | 6176 |
| `emit_split` | 6553 |

The fixed points are unchanged: `ClosureJoin` after `nhp::enrich`, and `ResolvedPhase` after the propagation and before the CI- and test-scope passes. These move in part 3.
