# The scan's outer function at `e361764e` (FR-001, T001)

**Function:** `scan_fs::scan_path_with`, `waybill-cli/src/scan_fs/mod.rs`, lines **467** (signature) to **2047** (closing `}` after `Ok(ScanResult { … })`), 1,581 lines.

**How the list was made:** the function was read line by line in this branch's working tree, whose `scan_fs/mod.rs` equals `e361764e`'s (`git diff e361764e -- waybill-cli/src/scan_fs/mod.rs` is empty). Every function it calls in the entries and components stages was read at its definition, to fill in reads, writes and failure paths. Line numbers are this file's. Nothing was run.

**Classes** (FR-001, as spec 1704's):
- **pass**: edits entries, components or relationships that several catalogers produced;
- **join**: merges one cataloger's result into the set at a fixed point. Rule used here: a step whose input includes a cataloger's result that is not yet in the set (a fact, or entries held apart) is a join; a step that works only on the set, and on values derived from it, is a pass. This matches spec 1699's classes for the steps it listed;
- **copy**: moves a fact or value into a named field or a local;
- **entry order**: takes entries by identifier or splices them by index to keep an order;
- **conversion or reading**: turns entries into components, reads files from the tree, or emits edges during conversion;
- **other**: configuration, logging, emission, result assembly. **Derivation** marks an "other" step that computes a value from the set without editing it. R1's decision treats two such steps in the components stage as passes that write a result resource.

A log line that reports a step's outcome belongs to that step.

Lines 700–1753 run only when `read_package_db` is true (`if read_package_db {`). With `--no-package-db`, the function goes straight from the artifact walk to the components stage. That stage then sees only the artifact-walk components and no relationships, and every value copied out of the dispatcher keeps its default (empty submodule directories, `cmake_find_coverage: None`, an empty BUILD-file list).

## 1. Before the binary join (467–842)

| Line | Step | Class | Reads | Writes |
|---|---|---|---|---|
| 468–480 | Canonicalize the root; the given path is kept on failure | other | `root` | `root` |
| 486 | `walker::walk_and_hash(root, None, size_cap, exclude_set)`: walks the tree, hashes artifact files | conversion or reading | tree, `size_cap`, `exclude_set` | `artifacts` |
| 487, 492, 495–600 | Artifact loop: `resolve_path_with_context` makes one `ResolvedComponent` per recognised file (technique `FilePathPattern`, tier `analyzed`, SHA-256 and SHA-512, internal `DEPLOYABLE_ARTIFACT_KEY`). An unhashed file over the size cap gets a WARN (#1528) | conversion | `artifacts`, `deb_codename`, `root` | `components`, `unresolved_declared_dep_count = 0` |
| 606–699 | 35 `let` statements, mostly locals for what the dispatcher returns (`relationships`, `inventory_evidence`, coverage strings, Go/Helm/pants/Haskell/Gradle summaries, `cataloger_failures`, `pants_go_build_files`, `archives`, …), plus `xeco_enabled` (next row) and the `xeco_report` default at 670 | other (bindings) | — | locals |
| 666–668 | `xeco_enabled` from `WAYBILL_EXPERIMENTAL_CROSS_ECOSYSTEM_EDGES` | other (configuration) | environment | `xeco_enabled` |
| 700 | `if read_package_db {`: gates 701–1753 | other | `read_package_db` | — |
| 706–723 | Sets `WAYBILL_DEEP_HASH`, `WAYBILL_MAX_RPM_BYTES`, `WAYBILL_RPM_DISTRO` in the process environment; `let _ = deb_codename` | other (configuration) | `deep_hash`, `max_rpm_bytes`, `rpm_distro` | process environment |
| 726–734 | `gradle_options_from_env`, `rpm_config_from_env`, `go_options_from_env`, `helm_options_from_env`, `include_test_binaries_from_env` | other (configuration) | environment | option locals |
| 735–759 | `package_db::read_all_for_scan(&CatalogContext { … })?` (with `offline_from_env()`, `include_vendored_from_env()` inline): every reader, the entry passes, then the binary tier | other (cataloger dispatch; returns `Result`, `?`) | context | `scan_result` |
| 763–768 | `debug_assert!` that no cataloger returned components, relationships or untaken facts | other | `scan_result` | — |
| 769–806 | 23 copies out of `scan_result`: `os_release_missing_fields`, `git_submodule_coverage` (`wire()`), `git_submodule_dirs` (take), `cmake_links` (take), `cmake_compile_edges` (take), `declared_downloads`, `cmake_fetch_coverage`, `cmake_build_tree_coverage`, `cmake_find_coverage`, `go_transitive_coverage`, `go_transitive_fallback_count`, `go_cache_warming`, `go_mod_why`, `go_workspace_mode`, `go_toolchains_detected`, `helm_extraction_mode`, `pants_resolve_summary`, `haskell_parse_summary`, `gradle_scan_summary`, `scan_target_coord`, `divergence_records`, `cataloger_failures`, `pants_go_build_files` (take) | copy | `scan_result` | those locals |
| 807–814 | Moves: `db_entries`, `os_claimed_paths`, `os_claimed_inodes` (unix), `installed_lib_records`, `licence_files`, `licence_coverage.homebrew` | copy | `scan_result` | locals |
| 815 | `binary_start = db_entries.len()` | entry order | `db_entries` | `binary_start` |
| 821–841 | The binary tier's result taken apart. `installed_tree` comes from its test-input outcome, else `binary::installed_tree(scan_mode, &installed_lib_records, root, &OsClaims)` when the tier did not run. Also `binary_test_inputs_skipped`, `embedded_findings`, `owned_binaries` | copy (derivation when the tier did not run) | `scan_result.binary_tier`, records, OS claims, `root`, `scan_mode` | locals |
| 842 | `db_entries.extend(binary_tier.entries)`: **the binary join** | join | binary tier's entries | `db_entries` |

## 2. The entries stage (843–973), part 2b's subject

"vs spec" compares against the candidate list in the spec's Context, which lists steps that edit shared state.

| Line | Step | Class | Reads | Writes | vs spec |
|---|---|---|---|---|---|
| 843–844 | `archives = binary_tier.archives`; `archive_entries = take(&mut archives.components)`, held for 966 | copy | binary tier's archives | `archives`, `archive_entries` | |
| 846–856 | C228 `bundled_source_trees`: binaries with bundled trees, `bundled_components()` count, exclusions | copy (summary of one fact) | `embedded_findings` | `bundled_source_trees` | |
| 857–863 | INFO line for binaries skipped under test-input directories | other (log of the binary tier's skip) | `binary_test_inputs_skipped` | — | |
| 869–882 | `installed_lib::resolve::resolve(installed_lib_records, root, &claims, &db_entries[binary_start..], &embedded_findings)` | join | installed-library records (fact), `root`, OS claims, the binary tier's entries, `embedded_findings` | `resolved` (`entries`, `coverage`, `file_attributions`, `tests`); `coverage` local | listed |
| 883 | `db_entries.splice(binary_start..binary_start, resolved.entries)`: the records go in ahead of the binary entries | entry order | `resolved.entries`, `binary_start` | `db_entries` | listed |
| 886 | `library_identity::reconcile(&mut db_entries, false)` (return value unused) | pass | `db_entries` | `db_entries` | listed |
| 889 | `library_identity::reconcile_fingerprints(&mut db_entries)` (return value unused) | pass | `db_entries` | `db_entries` | listed |
| 894–895 | `installed_lib::resolve::file_package_owners(&db_entries, &resolved.file_attributions)` | other (derivation) | `db_entries`, `resolved.file_attributions` | `file_owners`, `file_containment` | listed |
| 896–898 | `coverage.file_package_containment = file_containment` | copy | `file_containment` | `coverage` | |
| 901 | `therock::join::join(&mut db_entries, &embedded_findings, root)` | join | `db_entries`, `embedded_findings`, `root` | `db_entries`, `therock` (outcome, `sysdeps_owners`) | listed |
| 902 | `installed_library_coverage = coverage.map(|c| c.wire())` | copy | `coverage` | `installed_library_coverage` | |
| 905 | `installed_lib::resolve::join_bundled(&mut db_entries, root)`; logs its own INFO, return value unused | pass | `db_entries`, `root` | `db_entries` | listed |
| 908–909 | `binary::owned::attach(&mut db_entries, &owned_binaries)` → C230 | join | `db_entries`, `owned_binaries` | `db_entries`, `python_owned_binaries` | listed |
| 913–928 | `installed_lib::vendored::vendored_owners(&mut db_entries, &embedded_findings, &mut file_owners, root)`, and its INFO line | join | `db_entries`, `embedded_findings`, `file_owners`, `root` | `db_entries`, `file_owners` | listed |
| 931–933 | TheRock's `sysdeps_owners` added to `file_owners` (`or_insert`) | copy | `therock` | `file_owners` | |
| 938–949 | `installed_lib::contain::contain_listed(&mut db_entries, &file_owners, root)`, and its INFO line | pass | `db_entries`, `file_owners`, `root` | `db_entries` (adds copies) | listed |
| 954 | `licence_files::attach::attach(&mut db_entries, licence_files, root)`, merged into `licence_coverage` | join | `db_entries`, `licence_files` (fact), `root` | `db_entries`, `licence_coverage` | listed |
| 955–962 | `test_scope_inputs = test_scope::Inputs { installed_tree, declarations: resolved.tests, os_claimed_paths, os_claimed_inodes, include_test_binaries }` | copy | those locals | `test_scope_inputs` | |
| 966 | `db_entries.extend(archive_entries)`: the archives' own file components, last | join | `archive_entries` | `db_entries` | **new** |
| 973 | `inventory_evidence::inventory_evidence(&db_entries)` (spec 1677) | other (derivation) | `db_entries` | `inventory_evidence` | (not an edit) |

Counts: 4 passes, 6 joins, 1 entry order, 6 copies, 3 other (20 rows).

## 3. The conversion (975–1752)

All of it runs inside `if read_package_db`. Its two log steps sit later in the function, at 1949–1970 (section 4).

| Lines | Sub-step | Class | Reads | Writes |
|---|---|---|---|---|
| 982–1159 | Name indexes for edge emission: flat `name_to_purl`; resolve-scoped `scoped_name_to_purl` (#910, via `pants_resolve::read_single`); lock-scoped, using `lock_scope::LockScopes::new` at 1033 (spec 1676); and the case-folded twin of each (spec 1669). Extra keys: maven `group:artifact` (all three), and `name version` for cargo, npm and golang (flat) | conversion (edge emission) | `db_entries` | 6 maps, `lock_scopes` |
| 1168 | `apk::read_file_lists(root)` | reading | apk installed database | `apk_file_lists` |
| 1174 | `rpm::read_file_lists(root)` | reading | rpmdb | `rpm_file_lists` |
| 1182–1214 | `manifest_sha_cache` seeded with each entry's `file-sha256=` qualifier when its file is ≤ 256 MiB (one `fs::metadata` per such entry); INFO `hash cache: seeded= reused=` | reading | `db_entries`, file metadata | `manifest_sha_cache` |
| 1223–1250 | Cross-ecosystem sibling and candidate ecosystem sets (empty unless `xeco_enabled`) | conversion (edge emission) | `db_entries`, `name_to_purl` | two sets |
| 1268–1307 | Deep hashing, parallel, only when `deep_hash` and some dpkg, apk or rpm entry: `file_hashes::hash_package_files` (dpkg), `hash_apk_package_files`, `hash_rpm_package_files` | reading | `db_entries`, `root`, file lists | `precomputed_pkg_hashes` |
| 1315–1316 | `emitted_purls` (spec 1530, full-PURL `depends`) | conversion | `db_entries` | set |
| 1338–1344 | Per entry, licences: dpkg uses `copyright::read_copyright(root, name)`; any other entry keeps its own | reading | tree, entry | `licenses` |
| 1353–1406 | Per entry, occurrences and hashes. dpkg, apk, rpm: the precomputed deep hash, else `hash_md5sums_only`, `hash_apk_db_only` or `hash_rpm_db_only`. Every other entry: `manifest_occurrence` for `source_path` and each `extra_source_paths` (cached SHA-256) | reading | tree, `precomputed_pkg_hashes`, `manifest_sha_cache` | `occurrences`, `component_hashes` |
| 1411, 1421–1426 | `entry.hashes` appended; deb, apk and rpm licences also written as concluded | conversion | entry | hashes, concluded licences |
| 1427 | `census_entry_technique(entry)`: DEBUG census, only when `waybill::version_census` is enabled | other (log) | entry | — |
| 1428–1505 | `components.push(ResolvedComponent { … })`: `entry_technique`, confidence 0.85, normalised source paths, `supplier_from_purl`, `sanitize_declared_text` on ranges, `external_refs_from_purl`, every other field copied from the entry; `this_component_idx` | conversion | entry, `root` | `components` |
| 1539–1556 | Per entry, the lookup context: `dep_lookup_ecosystem` (m867), `dep_scope` (#910), `dep_lock` (spec 1676) | conversion (edge emission) | entry, `lock_scopes` | locals |
| 1557–1731 | Per declared name. An exact PURL (spec 1530) gives an edge. Otherwise the lookup order is resolve scope, then lockfile, then flat (each exact, then folded), and a hit gives a `DependsOn` edge (`package-database-depends`, no self-loop). Failing that, with the flag on a generic requirer, the cross-ecosystem fallback runs `tie_break::resolve_cross_ecosystem`: edges `cross-ecosystem-bridge` / `-ambiguous`, and `xeco_report` updated. A name still unmatched is recorded as unresolved | conversion (edge emission) | indexes, `emitted_purls`, cross-ecosystem sets | `relationships`, `xeco_report`, `unresolved_here` |
| 1732–1751 | C115 `waybill:unresolved-declared-dep` on the component just pushed (string, or JSON array for several); `unresolved_declared_dep_count` incremented | conversion | `unresolved_here` | `components[this_component_idx]`, count |

## 4. The components stage (1755–2046)

"R1" gives each step's standing against research R1: ✓ (agrees), **correction**, or **new**.

| # | Line | Step | Class | Reads | Writes | Can fail | R1 |
|---|---|---|---|---|---|---|---|
| 1 | 1773 | `apply_go_cache_zip_filter(&mut components)`; INFO line inside | pass | components (golang, tier, source paths) | components (retain) | no | ✓ |
| 2 | 1788 | `nix::attach_inputs_to_projects(&components, &mut relationships)` | pass | components (flake inputs carrying `ROOT_INPUT_KEY`, main modules) | relationships (push `DependsOn`) | no. An input no single project owns stays unattached, with a DEBUG line; this is designed behaviour | ✓ |
| 3 | 1803–1804 | `cmake_search_pair::pair(&mut components, &git_submodule_dirs, cmake_find_coverage.as_mut())` | pass | components, `git_submodule_dirs`, **`cmake_find_coverage`** (`searched`, `built_in_tree`, `declarations`) | components (absorbs projects and paired searches; C57; also-detected S8/S9), `search_pairings`, `search_rewrites`, `cmake_find_coverage` | no | **correction**: also reads the find coverage. With `None` it absorbs projects and returns no pairings |
| 4 | 1807 | `cmake::projects::mark_vendored(&mut components, &git_submodule_dirs, root)` | pass | components, `git_submodule_dirs`, `root` | components (C241 `submodule-boundary`) | no | ✓ |
| 5 | 1808–1865 | The owner-edge block (5a–5m below) | pass | components, relationships, **`git_submodule_dirs`**, `root`, `scan_mode`, `cmake_compile_edges`, `search_rewrites`, `cmake_links`, `search_pairings` | relationships, components (scope, C122, C235, C236, C62), `cmake_build_tree_coverage` | no `Result`. One silent branch: 5f below | **correction**: also reads `git_submodule_dirs` (5b) |
| 6 | 1867 | `apply_lifecycle_scope_to_edges(&components, &mut relationships)`: three passes over `lifecycle_scope`, `build_inclusion`, `artifact_presence`; INFO lines inside | pass | components | relationships (types) | no | ✓ |
| 7 | 1869 | `let components = deduplicate(components)` | pass | components | components | no | ✓ |
| 8 | 1876–1877 | `crate::resolve::reconciler::reconcile_design_source_tiers(components, &mut relationships)` | pass | components, relationships | components, relationships | no | ✓ |
| 9 | 1894–1904 | `pants_go::enrich(root, exclude_set, &mut components, precomputed)`. An empty `pants_go_build_files` becomes `None` (1894–1898), which makes `enrich` walk the tree (`pants_common::discover_build_files`). The list is the `pants_go::BUILD_FILES` fact, resolved with `unwrap_or_default()` (`package_db/mod.rs:1928`), so a missing fact also means a walk | pass | components, `pants_go_build_files`, `root`, `exclude_set`; the tree (`pants.toml` presence, each BUILD file, the walk) | components (`waybill:pants-target`) | no `Result`. An unreadable BUILD file, or a target that fails to parse, is skipped with a WARN and counted in the INFO summary; the document does not record it | ✓ (the tree reads added here) |
| 10 | 1921 | `canonicalize_source_files_by_purl(&mut components)` | pass | components | components (`source_file_paths`) | no | ✓ |
| 11 | 1925–1927 | `c.cpes = synthesize_cpes(c)` for every component (overwrites) | pass | components | components (`cpes`) | no | ✓ |
| 12 | 1934–1935 | `let scan_target_coord = maybe_suppress_scan_target_coord(&components, scan_target_coord)`; DEBUG line inside | pass (result) | components, `scan_target_coord` | `scan_target_coord` | no | ✓ |
| 13 | 1944 | `tag_main_modules_with_workspace_root(&mut components, root)` | pass | components, `root`; the tree (`canonicalize` of each main module's directory) | components (internal `waybill:is-workspace-root`) | no. A `canonicalize` failure gives `false`, as documented | ✓ (the tree reads added here) |
| 14 | 1975–1988 | Root anchors. A second `OwnerIndex::build` over the final components, then `declared_attach::attach`, `cmake_fetch_attach::attach`, `cmake_link_attach::attach`, `cmake_search_pair::attach`, `enclose_projects` and `workspace_root_anchors`. Only their root anchors are kept; the edges they compute are discarded | pass (result) | components, relationships, **`git_submodule_dirs`**, `root`, `scan_mode`, `cmake_links`, `search_pairings` | `declared_root_anchors`, `non_runtime_declared_anchors` | no | **correction**: also reads `git_submodule_dirs` (1976) |

**Not passes:**

| Line | Step | Class | Reads | Writes | Can fail | R1 |
|---|---|---|---|---|---|---|
| 1949–1960 | When `xeco_enabled`: `xeco_report.recompute_summary()`, the INFO `cross-ecosystem edges` line, `xeco_report.unresolved.sort()`, and the report moved into `cross_ecosystem_edges_report` | copy and log, of the conversion's cross-ecosystem matching | `xeco_enabled`, `xeco_report` | `cross_ecosystem_edges_report` | no | **correction**: not only a log. It finalises a result field. It reads nothing a pass writes |
| 1962–1970 | WARN on `unresolved_declared_dep_count` | log of the conversion's C115 step | count | — | no | ✓ |
| 1992–2006 | Scan-wide catalogers (the Nix closure read): `run_unwalked(SCAN_WIDE_CATALOGERS, &ctx).map_err(…)?`, failures added to `cataloger_failures`, `resolve(&nix::closure::READ)`, `debug_assert!` that nothing else came back | other (cataloger dispatch) | `nix_closure`, `deselected`, `root`, `exclude_set` | `nix_closure`, `cataloger_failures` | **yes**: the `?` returns `ScanError::PackageDb(Catalog)` and ends the scan with no result. Today nothing reaches it: `ClosureCataloger::finalize` never returns `Err` (`package_db/nix/closure/mod.rs:970–982`). Registration failures are recorded in C255, not returned | ✓ |
| 2007–2046 | `Ok(ScanResult { … })`, with `cmake_find_coverage.wire()` at 2023 | other (result assembly) | locals | result | no | **new** (R1 names it only as the end of the stage) |

### The owner-edge block (step 5), in order

| | Line | Sub-step | Reads | Writes |
|---|---|---|---|---|
| 5a | 1809 | `cmake_link_attach::depended_on(&components, &relationships)`: snapshot of what is depended on before any edge here (edges from a component's own file excluded) | components, relationships | `targeted_before` |
| 5b | 1810 | `declared_attach::OwnerIndex::build(&components, &git_submodule_dirs, root, scan_mode)` | components, `git_submodule_dirs`, `root`, `scan_mode` | `index` |
| 5c | 1811–1812 | `declared_attach::attach(&components, &relationships, &index, root)`: declared-requirement edges. Root anchors computed and dropped here | components, relationships, `index`, `root` | relationships |
| 5d | 1815–1816 | `cmake_fetch_attach::attach(…)`: fetch and package-search declaration edges, de-duplicated against relationships so far | components, relationships, `index`, `root` | relationships |
| 5e | 1822–1830 | `cmake_fetch_attach::attach_compile(&components, &relationships, &cmake_compile_edges, &search_rewrites, &index, root)`: compile edges | components, relationships, `cmake_compile_edges`, `search_rewrites`, `index`, `root` | relationships |
| 5f | 1834–1840 | C246 `compile-edges` and `compile-edges-dropped` written into `cmake_build_tree_coverage`, a JSON string re-parsed and re-serialised. On a parse error (`if let Ok`) the reader's counts stay, silently. The string is `BuildTreeCoverage::wire()`'s `serde_json::json!` output (`package_db/cmake/build_tree/mod.rs:85`), so that branch is not expected to run | `compiled`, `cmake_build_tree_coverage` | `cmake_build_tree_coverage` |
| 5g | 1844–1845 | `cmake_link_attach::attach(&components, &relationships, &cmake_links, &index, root)`: link edges; keeps `linked` and `conditional` | components, relationships, `cmake_links`, `index`, `root` | relationships, `links` |
| 5h | 1848–1849 | `cmake_search_pair::attach(&relationships, &search_pairings, &index, root)`: search-pair edges; keeps `root_anchors` | relationships, `search_pairings`, `index`, `root` | relationships, `paired` |
| 5i | 1852–1853 | `cmake_search_pair::enclose_projects(&components, &relationships, &paired.root_anchors, &index, root)` | components, relationships, `paired.root_anchors`, `index`, `root` | relationships |
| 5j | 1854–1860 | `cmake_search_pair::record_scopes(&components, &search_pairings, &links.linked, &links.conditional, &targeted_before)` | components, `search_pairings`, `links`, `targeted_before` | `scopes` |
| 5k | 1861–1862 | `link_conditional.retain(|purl, _| !scopes.required.contains(purl))` | `links.conditional`, `scopes.required` | `link_conditional` |
| 5l | 1863 | `cmake_link_attach::apply_scope(&mut components, &link_conditional)` | `link_conditional` | components (Optional, C122, C235) |
| 5m | 1864 | `cmake_search_pair::apply_scope(&mut components, &scopes)` | `scopes` | components (Optional or Test, C122, C236, C62) |

**Comments that sit apart from their step**, worth carrying with the right call when code moves:
- 1775–1783 describe `apply_lifecycle_scope_to_edges` (step 6, at 1867) but sit above step 2.
- 1790–1798 describe spec 1537's declared-requirement edges (5c, at 1811) but sit above step 3.

### Which components-stage steps can fail

Steps 1 to 14 all return no `Result` and record nothing in the document when something goes wrong. Two have a branch that loses work:
- **Step 9 (`pants_go::enrich`):** a BUILD file it cannot read, or a target it cannot parse, is skipped. Only a WARN and the INFO summary's `build_files_skipped_corrupt` say so. This is a real path (any unreadable file).
- **Step 5f (inside step 5):** the C246 re-parse. Its input is always `serde_json` output, so this path is not expected to run.

Steps 13 and 14 (and 3, 4 and 5, through `OwnerIndex`) fall back on a `canonicalize` failure to a defined value. That is a designed degradation, not lost work.

Outside the 14, only the scan-wide cataloger run (1992–2006) returns a `Result`, and no built-in cataloger reaches its error today.

## 5. Corrections to research R1

1. **Step 3** (`cmake_search_pair::pair`, 1803): it also *reads* `cmake_find_coverage` (`searched`, `built_in_tree`, `declarations`), not only writes it. With no find coverage it still absorbs projects, but returns no pairings.
2. **Step 5** (owner-edge block, 1808–1865): it also reads `git_submodule_dirs`, through `OwnerIndex::build` at 1810.
3. **Step 14** (root anchors, 1975–1988): it also reads `git_submodule_dirs`, through `OwnerIndex::build` at 1976. The edge functions it re-runs compute edges that are discarded.
4. **The cross-ecosystem block (1949–1960)** is not only a log. It recomputes the summary, sorts `unresolved`, and moves the report into `cross_ecosystem_edges_report`, a result field. It finalises the conversion's work and reads nothing a pass writes.
5. **New, not a pass:** the result assembly, `Ok(ScanResult { … })` at 2007–2046.

R1's 14 line numbers are all correct. It missed no pass.

**Further notes** (not corrections):
- Steps 9 and 13 read the tree, which R1's reads column leaves implicit.
- R2's list of the owner-edge block omits 5k, the `link_conditional.retain` between `record_scopes` and the two `apply_scope` calls.
