# Spec 1717 research

Base commit: `e361764e` (main after v0.21.0; its production code equals `38180b53`). Line numbers refer to `waybill-cli/src/scan_fs/mod.rs` there.

## R1. The components stage, in order

The stage starts after the conversion from entries to components ends (line 1753) and runs to the result (line 2007). Each step below edits components or relationships several catalogers produced, or derives a result from them. FR-001's inventory (task T001) will check this list line by line and classify the whole function.

| # | Line | Step | Reads | Writes |
|---|---|---|---|---|
| 1 | 1773 | `apply_go_cache_zip_filter` | components | components |
| 2 | 1788 | `nix::attach_inputs_to_projects` | components | relationships |
| 3 | 1803 | `cmake_search_pair::pair` | components, git-submodule directories | components, search pairings, search rewrites, CMake find coverage |
| 4 | 1807 | `cmake::projects::mark_vendored` | components, git-submodule directories, root | components |
| 5 | 1808–1865 | the owner-edge block (R2) | components, relationships, CMake links, compile edges, search pairings and rewrites, root, scan mode | relationships, components (scopes), build-tree coverage |
| 6 | 1867 | `apply_lifecycle_scope_to_edges` | components | relationships |
| 7 | 1869 | `deduplicate` | components | components |
| 8 | 1876 | `reconcile_design_source_tiers` | components, relationships | components, relationships |
| 9 | 1899 | `pants_go::enrich` | components, `pants_go`'s BUILD files, root, exclusions | components |
| 10 | 1921 | `canonicalize_source_files_by_purl` | components | components |
| 11 | 1925 | CPE synthesis (`synthesize_cpes` on every component) | components | components |
| 12 | 1934 | `maybe_suppress_scan_target_coord` | components, scan-target coordinate | scan-target coordinate |
| 13 | 1944 | `tag_main_modules_with_workspace_root` | components, root | components |
| 14 | 1975–1988 | root anchors (`declared_attach`, `cmake_fetch_attach`, `cmake_link_attach` and `cmake_search_pair` again, plus `workspace_root_anchors`) | components, relationships, CMake links, search pairings, root, scan mode | declared root anchors, non-runtime anchors |

**Not passes, staying where they are:**
- the cross-ecosystem report summary and the unresolved-dependency warning (lines 1949–1970), which are logs;
- the scan-wide cataloger run, the Nix closure read (1992–2006), which is a cataloger dispatch (spec 1701).

**Decision:** steps 12 and 14 also go into the list, as passes that write a result resource. Both sit between passes. Step 14 calls the same functions step 5 does, so leaving it outside would leave those functions called by name and SC-001's search could not tell them apart.

## R2. The owner-edge block stays one pass

Lines 1808–1865 run, in order:
1. a snapshot of what is depended on before any edge is added (`cmake_link_attach::depended_on`);
2. one `declared_attach::OwnerIndex`;
3. declared edges, CMake fetch edges, compile edges (which also edit the build-tree coverage), link edges, search-pair edges and project enclosure;
4. `record_scopes`, which reads the snapshot;
5. the two `apply_scope` calls.

**Decision:** one pass, `owner-edges`. The steps share the index and the snapshot, and the compile edges are de-duplicated against the edges before them, so their order is data flow inside one function. Splitting them would mean changing those modules' signatures, not moving calls.

**Alternative considered:** seven passes, with the index and the snapshot as resources. Rejected for this slice: the index borrows nothing, but the snapshot is only meaningful before the first edge, which a resource cannot state. It can be split later if a plugin needs to hook between these steps.

## R3. The two BUILD-file walks differ

- **`pants_go`'s cataloger** matches `**/BUILD` through the shared walker (`pants_go/mod.rs:204`), with its depth limit and default skip set.
- **`pants_common::discover_build_files`** (the fallback in `enrich`) walks with `max_depth: 32` and `should_skip` returning false: it skips nothing.

So a tree whose only BUILD files are under a skipped directory, or deeper than the shared limit, gets annotations today **only** through the fallback.

The function has one other caller, `pants_shell::read`, a legacy entry marked `#[allow(dead_code)]` that nothing calls (checked by search). After this spec, no code a scan reaches calls it. The fallback runs only when the cataloger's list is empty. `pants_go` always emits its fact (`with_fact(&BUILD_FILES, build_files)`, line 199), so an empty list means "ran, found none".

**Decision:** FR-007's measurement needs a probe. `enrich` logs neither where its list came from nor how many files it found. Task T002 adds a DEBUG event at the fallback (`waybill::pants_go::enrich`: `source`, `found`, `elapsed`) and runs it, on the base commit's production code. The fallback can only find a file in a tree that contains one, so the probe set is:
- committed fixture directories, and trees tests build, that contain a file named `BUILD`;
- the 18 corpus targets cached locally, seven of which hold BUILD files. Of the other ten, nine are git targets (four Nix closures and five hpack targets), checked by listing the files named `BUILD` at the pinned commit; the OCI image target is scanned;
- the ROCm SDK.

If any run finds a BUILD file through the fallback where the cataloger found none, implementation stops and the spec is amended (FR-007).

## R4. A pass resolves its inputs by the dispatcher's rule

`finalize_all` (`catalog/dispatch.rs:186`) keeps `lost`, `degraded`, `chosen` and `chosen_degraded` sets and decides each consumer's input state from them:
- **Unavailable:** the producer is lost or chosen (deselected).
- **Recorded:** the producer is lost or degraded (`input-unavailable`), or deselected (`input-deselected`).

These sets are local to the function. Nothing reaches `scan_path_with` except the C255 list.

**Decision:**
- Factor that rule into one function in `catalog/inputs.rs`. `finalize_all` and the pass runner both call it.
- `finalize_all` returns the final per-cataloger status, as a `CatalogerStatus` map on `CatalogOutputs`. `read_all` carries it to `scan_path_with` beside `cataloger_failures`.

**Alternative considered:** deriving status from the C255 list. Rejected: it would be a second copy of the rule. A known gap with a file keeps its output (spec 1698), and that distinction lives in the dispatcher.

## R5. What C255 and the verdict do with a pass's entry (measured from the code)

- `input-deselected` maps to `Loss::InputChosen`. `apply_cataloger_failures` (`generate/graph_completeness/mod.rs:547`) uses no `InputChosen` entries, so it adds **no reason code**. It has no ecosystems, so it changes **no composition**. Only the C255 list gains the entry.
- `input-unavailable` maps to `Loss::InputUnavailable`. This adds the pass to the `cataloger-input-unavailable` reason code and sets the verdict to `unknown`. When `pants_go` is lost, its own failure has already set `unknown`, so the verdict does not move. The reason codes gain `cataloger-input-unavailable: pass:pants-go-enrich`.
- `root_loss` and `--fail-on-lost-reader` treat `InputUnavailable` as no root loss. Exit status 3 is already set by the producer's failure.

**Predicted document changes (US2):**
- **Deselected:** 13 `waybill:pants-target` annotations removed, and one C255 entry added.
- **Lost:** the same, plus that reason code.

## R6. `pants_go` cannot be lost by input today

`pants_go`'s `finalize` never returns a `CatalogError`. Spec 1694 found its two whole-reader drops (unreadable or invalid `pants.toml`) silent. So no input makes it lost, and an integration test cannot reach that case.

**Decision:** the lost case (US2 scenario 2, SC-003) is tested at the pass level, with the status supplied: a unit test builds the state with `pants_go` lost and checks both the components and the C255 entry. The silent drops stay as found, not changed here.

## R7. Order: one list, a shared resource

Every step in R1 reads or writes `Components` or `Relationships`. As spec 1704 found for the entry passes, admission keeps a list's order whenever passes share a resource, so the list is the data flow, and an anchor can move a pass only across passes it shares nothing with.

FR-004's measurement therefore documents which orders matter; it cannot discover a new freedom. Task T006 swaps each adjacent pair (13 swaps among the 14 steps) in the list and runs the full suite once per swap. A swap that changes a document must be killed by a test (SC-005).

## R8. Where the list runs, and `BinaryJoin`

The components-stage list runs after the conversion (line 1753). The interface's `FixedPoint::BinaryJoin` is mapped to `Place::Components`, but the binary tier's join is in the entries stage (line 843), part 2b's subject. No list holds `BinaryJoin` here. Admission refuses a fixed point a list does not hold, so nothing can anchor to it until part 2b places it.

## R9. Size of the work

Fourteen list entries over one new state type, one input mechanism and one rule factored out. Spec 1704 moved eight passes over its state.

The probe (R3) and the base baselines come first, then the move, then the swaps. The corpus runs once on the finished branch.
