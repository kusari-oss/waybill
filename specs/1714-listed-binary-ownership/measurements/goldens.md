# Committed baselines after US1 (T013)

## Failing suites against T004

`cargo nextest run --workspace --no-fail-fast` after T008–T012: 10,912 tests, 45 failed, in seven suites.

| Suite | Failed | Predicted |
|---|---:|---|
| `binary_hashes_version_files` | 16 | yes |
| `llvm_runtime_ownership` | 16 | yes |
| `rocm_versions_graph` | 8 | yes |
| `shipped_binaries_complete` | 2 | yes |
| `binary_tier_cataloger` | 1 | yes |
| `installed_record_scope` | 1 | yes (`ctl-golden`) |
| `archives` | 1 | **no** |

## The unpredicted one: `archives::scratch_is_removed`

**The failure.** A parity gap, C18 and D2: CycloneDX had 7 values, both SPDX formats 6.

**Why.** The tree holds two archives with the same `lib/libwaybill-fixture.so.1`: a complete one, with its pkg-config and CMake records, and a truncated copy, with no records. The two files share a PURL (same name and hash).
- In the complete archive, the record now contains the file. In the truncated one, nothing does.
- So the two copies differ in `parent_purl`, and `deduplicate()` keeps them apart (`parent_purl` is in its key). Before, both were top-level and the dedup after the archive merge joined them.
- SPDX emits one package per PURL and took one copy's paths and occurrences.

**Fix, in two parts:**
- `scan_cmd` runs milestone 148's `canonicalize_source_files_by_purl` after its post-merge `deduplicate()`. It had run only inside each `scan_path`, so before the archive merge. This fixed C18.
- The pass now also unions `evidence.occurrences`, by location, for PURLs with more than one component. The missing value was the symlink alias `devel.tar!/lib/libwaybill-fixture.so`, held only by the contained copy. This fixed D2.
- A single component's list is untouched, order included (unit test `s1714_occurrences_are_unioned_across_same_purl_entries`, with that control).

**The same split within one scan.** It can also happen inside one scan: a listed file and a byte-identical unlisted copy in another directory share a PURL, and only the listed one is contained. That is why the union is in the pass itself and not only after the merge.

**Only binary file PURLs (`?file-sha256=`)** (narrowed at T025):
- **Why:** the first version unioned every PURL with several components. On the ROCm SDK that gave each of `googletest`'s 445 nested copies (one per binary bundling it) all 445 locations, and the CycloneDX `components` array grew from 14.4 to 45.0 MB.
- **Bundled trees:** each SPDX package keeps one location, as before this spec. D2 still passes, because it compares the set of locations in the whole document, and each such location is its container binary's own (`sbom parity-check` on the `vendored` tree: D2 10/10/10).

**The harness had no parity check.** `tests/listed_binary_ownership.rs` never ran `sbom parity-check`, though T012 names it. Its `scan` now asserts parity on every tree; all eight pass.

## Regenerated baselines: 96 files, all explained

`check_containment_diff.py` reduces each document to facts keyed by PURL and classifies every difference from its base (`git show HEAD:<file>`, the base commit's baseline).

**Controls:**
- A file against itself prints `identical`.
- A file with one component's `name` changed prints both sides as UNEXPLAINED and exits 1.

**Result:** 96 pairs, exit 0, 0 unexplained.

| Suite | Files | Differences by kind |
|---|---:|---|
| `binary_hashes_version_files` | 42 | moved 60, edge-gone 90, root-retarget 90, c225 84 |
| `llvm_runtime_ownership` | 30 | moved 56, edge-gone 72, root-retarget 60, c225 54, reason 3, completeness 6 |
| `rocm_versions_graph` | 15 | moved 39, edge-gone 51, root-retarget 42, c225 30, copy 6 (and union 2, withdrawn at T025) |
| `binary_tier_cataloger` | 3 | moved 4, edge-gone 6, root-retarget 6, c225 6 |
| `installed_record_scope/ctl-golden` | 3 | moved 4, edge-gone 6, root-retarget 3, c225 6 |
| `shipped_binaries_complete` | 3 | moved 4, edge-gone 6, root-retarget 6, c225 6 |

**What each kind means:**
- **moved** and **edge-gone** are FR-002 and FR-018 themselves.
- **root-retarget** was not predicted. When a root has no edges of its own, it attaches every graph top. Containment changes which components are tops:
  - a contained file stops being one;
  - a record reached only through spec 1705's file → record edge becomes one.
  
  So the root's edge to the file is replaced by an edge to its owner. In SPDX 2.3 this shows as an inverted `TEST_DEPENDENCY_OF` for a test-scoped owner (`test_package_versionless`). In `exported`, the root gains `core` and `core-lang` and loses nothing, because `impl` was reached through `tool`.
- **copy:** `cpe-coverage.unaddressable` grows by the number of copies under a second owner. `exported`'s `impl` has two owners, so +1 in each format. This is how spec 1536's copies are already counted, not something this spec introduces.
- **completeness** and **reason:** in `search_pairs_versionless`, the one orphan (`libwaybill-fixture-v.so.1`) is now contained in a reachable record. Its orphan reason goes, and the orphan clause leaves the completeness reason.
- **union (withdrawn at T025):** `rocm_versions_graph/nested` holds one bundled `gtest` inside two binaries (spec 1534). The first version of the union gave its single SPDX package both locations. Once the union was narrowed to binary files, this baseline returned to its base occurrences.

**Scan counts against T004:**
- `llvm_runtime_ownership` changed 10 scans. T004 said 8 for spec 1705's edge, "plus the C227 suites".
- `static_paths_therock` is the C227 one: moved only.
- `two_versionless` was missed. Nothing in it moves, but C225's key is renamed. The key is present whenever a file was attributed, including a file that is only ambiguous.
- The other five suites match T004's scan counts.

## Tests changed by design (FR-018)

Twelve tests asserted spec 1705's file → package edge. They now assert containment in all three formats, and that the edge is gone.

- **`binary_hashes_version_files`** (2): `library_depends` became `library_owners`.
- **`llvm_runtime_ownership`** (6): `every_format_contains`. `s1710_us1_a_handwritten_config_makes_a_versionless_package_its_files_depend_on` is renamed `…_that_contains_its_files`, because its old name is now false.
- **`rocm_versions_graph`** (3): a `contains` helper, which also checks that the three formats agree. The TheRock sysdeps naming edge in `s1705_us2_a_renamed_library_reaches_its_record_by_upstream_name` is unchanged: it is not spec 1705's attribution, and US4 changes it.
- **`shipped_binaries_complete`** (1): renamed `s1709_us2_a_listed_static_library_is_contained_in_its_package`.

After the update: 10,913 tests run, 10,913 passed, 60 skipped.

## US2 (T016)

- **Prediction:** no committed baseline changes from `-l`. T004's SC-006 list covers containment only, and no committed fixture's `Libs:` line names an in-tree file that a record does not already list.
- **Measured:** 10,927 tests run, 10,927 passed; no committed baseline changed.
- **Positive control:** this spec's `pc_link_names` tree. `-l` attributes three files there (C225 `file-package-containment.added` 2 → 5): `nl-3.0`'s renamed library through its link, and `cap`'s executable `.so` and its `.a`.
- **The other differences from the US1 baseline** are the attribution itself, the same as for a record matched by name (`two`):
  - each record lists the files in `waybill:source-files` and its occurrences;
  - `waybill:workspace-member` gains the files' directory.

## US3 (T020)

**The design changed at T018** (clarification; spec Q5, research R5's revision). Tree components would have shared their PURL with spec 1534's nested copies of the same tree. Measured on T001's document: `timemory` is nested in 10 other binaries. The vendoring project's record now contains the build, and the build keeps its nested tree identity.

- **This spec's `vendored` tree, against the revised prediction:**
  - all five Dyninst-shaped builds and `inner` are in `waybill-fixture-proj@1.7.0`;
  - each keeps its nested trees; the four `.C` builds gain `waybill-fixture-dyn` (FR-010a);
  - `mixed` is contained by its C227 listing;
  - the `_deps` build `z` is top-level with `unrecorded-vendoring-project`, and its nested `waybill-fixture-z` is `contained-in-orphan`.
- **The internal marker** `waybill:vendoring-project` is in none of the three documents. The reason that depends on it is in all three, so it was set and filtered.
- **No cycle** in either SPDX containment graph. The check is a test with a `should_panic` control.
- **Full suite:** 10,940 tests run, 10,940 passed, and no committed baseline changed. As T004 predicted for FR-010a, no committed fixture has `.C`, `.cp` or `.CPP` paths or a qualifying build.

## US4 (T022)

- **This spec's `sysdeps_paths` tree, as predicted:**
  - `waybill_fixture_up` has no table row and one `third-party/sysdeps/linux/` directory, and no record of that name exists. So a versionless `pkg:generic/waybill-fixture-up` (C55 `therock-sysdeps`) contains it.
  - That component is unreachable, so `unowned-binary` (the fallback), and the file is `contained-in-orphan`.
  - `waybill_fixture_two` (two directories) is unchanged.
- **FR-018 applies to spec 1705's sysdeps edge too** (T021): the upstream contains the renamed file, and no file → upstream edge remains.
- **Tests changed by design:** two `rocm_versions_graph` tests asserted that edge and now assert containment (`s1705_us2_an_unreached_renamed_library_is_named_without_a_version`, `s1705_us2_a_renamed_library_reaches_its_record_by_upstream_name`).
- **Scenario 2** (the table wins, `dw` → `libdw` though built in `elfutils/`) is a unit test.
- **Full suite:** 10,944 tests run, 10,944 passed; no committed baseline changed.

## Corpus (T024)

- **Run:** `public-corpus.yml`, run 48574007975, with `regen_goldens=true`. `scanned commit:` was `48467c8e`, the branch head at dispatch (all four stories, before T025's three fixes).
- **Prediction:** 0 changed goldens (research R7).
- **Measured:** 84 `unchanged` lines (28 targets × 3 formats), no `CHANGED` or `CREATED`. The log's 85th match is the workflow's own echoed pattern.
- **Final run:** T032 repeats this at the PR head, which carries the T025 fixes.
