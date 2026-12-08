# Research: cross-reader passes as declared hooks

Read at `4223f04e` (main after spec 1703). "Read" means read in the code. Phase 1 measures each point (FR-001 to FR-004) before any change.

## R1. The three places, and what spec 1703 changed

- **The central reader function (`read_all_with`).** The pass region is lines ~2265–2410. In order:
  1. G3 `apply_go_linked_filter`
  2. G4 `apply_go_production_set_filter`
  3. G5 `apply_go_main_module_filter`
  4. Part C `apply_go_mod_why_classification`, which sets `diagnostics.go_mod_why`
  5. Part B `apply_go_build_inclusion_unknown_markers`
  6. the `go-mod-why` summary log
  7. the "no Go binary found" hint log
  8. `dedup_installed_db_over_archive_file`
  9. `cmake::fetches::merge_into_existing`
  10. the CMake search-evidence join
  11. six CMake diagnostics fields

  Spec 1697's list counted three groups. **Part B and the two logs were not listed there** (found by this reading).
- **The scan's outer function (`scan_path_with`).** Spec 1699's 20 steps, including `pants_go::enrich` (on resolved components, after the m191 reconciler) and the m148 canonicalisation.
- **The scan command (`scan_cmd::execute`).** Spec 1701's 26 steps, with the two fixed points.
- **Spec 1703 added** the selection resolved at the top of `execute`, and `deselected` carried in `ScanRequest` and `CatalogContext`. No pass was moved or added.

## R2. Passes run over one shared state per place, not over the catalog

`CatalogOutputs::resolve` **takes** a fact. `read_all` takes each fact once into a local (`go_signals`, `go_binary_main_modules`, `cmake_fetches`, …) before the passes, and some passes and later copies read the same local; `cmake_fetches` is still read after the merge for four diagnostics fields. So a pass cannot resolve its own facts.

**Decision**: each place has one **pass state**, a struct holding:
- the values the passes read (the locals above, the scan mode, `include_dev`, the root);
- what they write (the entry list, the diagnostics).

A pass declares, as **resources** (fields of that state), what it reads and writes. `read_all` fills the state from the copies it already makes, runs the passes over it, then continues as today. The copies (spec 1697's step 5) stay.

## R3. Order: declared constraints, stable on today's order

**Decision**: each place has an ordered list of passes in today's order. Order is a **stable topological sort** of the declared constraints, with ties broken by list position:
- **every resource is present at the start**: `read_all` fills it from the catalogers before any pass runs, so a read is always satisfied by the start or by an earlier writer;
- a pass that reads a resource runs after every earlier-listed pass that writes it;
- an explicit `after: [PassId]` adds a constraint;
- a fixed point is a pseudo-pass a pass can be declared before or after.

**Registration** (`passes::admit`, beside `inputs::admit`) refuses:
- a cycle;
- an `after` or `before` that cannot hold in a stable order (it contradicts the resource order or another constraint);
- an unknown pass id in `after`.

A test asserts that the built-in lists sort to exactly their own order. The declarations are thereby checked against today's order, and no document can change.

**Why not run in list order and only validate?** FR-006 asks that order be *derived*. The stable sort derives it, and on a valid built-in list it equals list order, which is what byte-identity needs.

## R4. Failure and deselection (FR-009)

- **Can a built-in pass fail today?** Read: no. Every pass returns `()` or an outcome. `go mod why` degrades inside itself and records `diagnostics.go_mod_why`. Phase 1 checks each pass (FR-004).
- **Decision**: `run` returns `Result<(), PassError>` for future and out-of-tree passes, and a pass declares `may_fail()` (default `false`). The written resources are snapshotted **only for a pass that may fail**, so the 11 built-ins, which cannot, cost no copy of the entry list. A pass that returns an error without declaring `may_fail` is a bug, and panics in debug builds. A failure is recorded in C255 as `{"cataloger": "pass:<name>", "reason": "pass-failed"}`: a new reason, failure class, so completeness is `unknown`, and the pass's writes are restored. No built-in pass fails, so no document changes. A synthetic failing pass tests the path.
- **Pass ids are written `pass:<name>`** (U3), so one cannot equal a cataloger id in C255's `cataloger` field. A test checks every built-in pass id against every cataloger id.
- **Deselected input**: a pass reads the state's values. When a producer was deselected, its fact was never produced, so the value is the default (empty), as it is when the cataloger found nothing. The pass runs on that and adds no record. **Exception found:** `pants_go::enrich` re-walks the tree for BUILD files when the list is empty (`pants_common::discover_build_files`). So deselecting `pants_go` does not stop the enrichment. This is measured in phase 1 and fixed when it moves (slice 2). In this slice it is listed, not changed.

## R5. The fixed points (FR-007)

**Decision**: an enum `FixedPoint`:
- `BinaryJoin` (`scan_path_with`: the binary tier's joins);
- `ClosureJoin` (`scan_cmd`: after the Haskell pass);
- `ResolvedPhase` (`scan_cmd`: after scope propagation, before the CI- and test-scope passes).

They are named in the interface and in the order check from slice 1. A synthetic pass declared against each is tested. The passes around them move in slices 2 and 3.

## R5a. Dead variants and logs

- **Only what part 1 uses is defined.** `Place::Entries`, plus the three `FixedPoint`s, which the order check and its tests read. Variants for the other places are added with their passes in parts 2 and 3, so the default build has no unused variant. Clippy runs before the interface's tests are written.
- **The two Go logs fold into the pass whose outcome they report:** the `go-mod-why` summary into Part C, and the "no Go binary" hint into G3. That gives 9 passes, not 11. T003 confirms it.

## R6. The split (FR-011)

**Part 1 (this spec):**
- the interface: `Pass`, the pass state, `passes::admit`, the stable order, the failure record, `FixedPoint`;
- every pass in the central reader function (R1's 11 steps; the logs and diagnostics writes move with their pass).

**Part 2:** the scan's outer function, starting with `pants_go::enrich` (and its deselection re-walk), the reconciler and canonicalisation, and the binary tier's joins as `BinaryJoin`.

**Part 3:** the scan command's passes, around `ClosureJoin` and `ResolvedPhase`.

**Why `pants_go::enrich` is not in part 1**, although the description lists it with the first slice: it runs in the scan's outer function, over resolved components, and FR-011 splits by place.

Phase 1 confirms the split or revises it.
