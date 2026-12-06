# Research: the file tier and the archive descent behind the cataloger interface

Read at `890c212`. "Read" means read in the code. Phase 1 measures each point before any code is written.

## R1. The calls today

**The scan command (`scan_cmd::execute`), in order:**

1. `scan_fs::scan_path(...)` with 13 positional arguments. The binary tier runs inside it, as a cataloger (spec 1699). The archives it found are `ScanResult.archives`, taken from the internal fact `binary::ARCHIVES`.
2. A closure `rescan(dir)` is defined. It calls `scan_path` with the same arguments, except that `scan_target_name` is `None` and the exclusion set is empty. If `--file-inventory` is not `off`, the closure then builds the file tier's settings and calls `walk_file_tier(dir, ...)` over the member's raw `result.components`. It discards the counters and appends the components.
3. `archive::descend(&mut scan_result, &root_path, &budget, &rescan)`.
4. `ScanResult` is destructured. Then `mark_uncontained` (spec 1695) and `lost_reader_status` (spec 1698) run on `cataloger_failures`.
5. About 1,900 lines of passes over `components`.
6. `--file-inventory` is parsed and checked against `--file-inventory-source-shapes`; an invalid combination is an error and no document is written. If the mode is not `off` and `--exclude-path` does not name the scan root, the file tier's settings are built a second time and `walk_file_tier(&root_path, ...)` runs over the post-pass `components`. It logs one INFO line and keeps `WalkerStats` for the document (C93 to C95, C97, C168 through `ScanArtifacts.file_inventory_stats`).
7. The CI-scope and test-scope passes, then the documents. These read `cataloger_failures` again (`ScanArtifacts.cataloger_failures`).

**`walk_file_tier` returns `(Vec<FileTierEntry>, WalkerStats)` and no `Result`.**

**The settings are the same at both sites:**

- the de-duplication index is built from the components in hand, plus the binary tier's skipped test inputs as claimed paths, or is empty under `full`;
- the globs come from `build_orphan_exclusion_globs()`;
- the restriction is `Some(shapes)` only under `source-tree`;
- `skip_build_dirs` is `args.image.is_none()`.

**The differences** (FR-002 re-measures each):

| # | Difference | Read |
|---|---|---|
| D1 | Exclusion set: the scan's at the scan site, empty at the member site | Both pass `ctx`'s set. The member's set is empty, as its rescan's is |
| D2 | Root-excluded check at the scan site only | An empty set matches nothing, so the check is false for a member either way |
| D3 | `WalkerStats` kept at the scan site, discarded at the member site | The counters count the top-level walk only. Candidate defect, found and not changed (R7) |
| D4 | INFO summary line at the scan site only | Not a document; it appears once per opened archive after the change (R7) |
| D5 | Mode validation: an error at the scan site, `None` at the member site | Validation happens after the descent today, so a bad flag pair still ends with an error and no document. After the change, validation runs once, before the scan (R7) |
| D6 | De-duplication input: post-pass components (scan) against raw member components (member) | Kept exactly. This is the reason for R2 |

## R2. Where the file tier goes (FR-004)

**Decision**: the file tier is a cataloger, `file_tier::FileTierCataloger`, in a new **resolved phase**. It runs after the components it de-duplicates against exist, at the two points it runs today.

- `Cataloger` gains `fn phase(&self) -> Phase`, defaulting to `Phase::Tree`, with `Phase::Resolved` added.
- `CatalogContext` gains `resolved: &ResolvedSet`. That holds the components in hand and the paths already accounted for (the skipped test inputs). It is empty in the tree phase.
- `catalog::dispatch::run_resolved(catalogers, ctx)` runs a list of resolved-phase catalogers through `finalize_all`. It builds no walk, because every resolved-phase cataloger is `no_walk`.
- A cataloger in the wrong phase's list is rejected by `inputs::admit` as `registration-failed`, as a misordered producer is today. Mutation tests exercise both directions.

**Why not a declared input of the resolved set.** A declared input (spec 1693) is a fact one cataloger produces and a later one in the same run reads, and `admit` checks the order. The resolved set is produced by passes, not by a cataloger, and at the scan site by the scan command's own passes. Modelling it as an input would need a producer that does not exist and an order `admit` cannot check. A phase states when the cataloger runs, and the context carries what is in hand then.

**Why not one point.** The two sites de-duplicate against different sets (D6): the member's raw components, and the scan's post-pass components after merging every member. Moving either changes which files the tier reports. The spec forbids reordering passes, so the resolved phase runs at both points.

**Alternatives considered**:

- The file tier inside `scan_path`'s dispatcher. Rejected: at the scan site it would see pre-pass components (D6).
- Leaving the scan site's call and moving only the member's. Rejected: two definitions again (US2).

## R3. The descent (FR-007, FR-009)

**Decision**: the descent does not become a `Cataloger`. It becomes part of the scan's one entry point, `scan_fs::scan(&ScanRequest)`. That function:

1. runs `scan_path` (the tree phase);
2. descends into the archives in `result.archives`, which come from the `binary::ARCHIVES` fact;
3. scans each member through `scan_fs::scan_member`, which is `scan_path` with the request's two member differences, followed by `run_resolved` over the member's result.

The scan command calls `scan_fs::scan` once. It no longer defines the closure or calls `archive::descend`. `archive::descend` is unchanged, except that its `Rescan` is `scan_member`.

**Why not a cataloger:**

- **It finds nothing itself.** An archive's own file component is the binary tier's, and a member's components are found by the catalogers that run in the member's scan.
- **Its output is not a cataloger's output.** It merges whole scan results under R8's per-field rules (`archive::merge`), and `merge` destructures `ScanResult` with no `..`. Carrying that in a `CatalogOutput` would make the output type hold a `ScanResult`, which is the shape #1483 removes.
- **It recurses through the interface.** Each member's scan goes through the same tree phase and resolved phase as the top-level scan. That is FR-009's requirement.

**Amendment.** The spec's FR-007 says both parts are "reached through the cataloger interface". For the descent, this plan reads that as "reached through the scan's entry point, which runs the interface, and never called by name from the scan command". The spec is amended to say so.

**`ScanRequest`** holds `scan_path`'s 13 arguments as named fields, plus the archive budget and the file-tier options. `ScanRequest::for_member()` returns a copy with `scan_target_name: None` and an empty exclusion set. Those are the two member differences, now in one named place. `scan_path`'s own signature does not change; its eight unit-test callers and `merge.rs`'s test are untouched.

**Alternative considered**: a third phase that runs between the tree and the passes and returns a merged `ScanResult`. Rejected for the second reason above.

## R4. The interface changes

| Change | For |
|---|---|
| `Phase { Tree, Resolved }`, `Cataloger::phase()` | R2 |
| `CatalogContext.resolved: &ResolvedSet`, empty outside the resolved phase | R2 |
| `CatalogContext.file_tier: &FileTierOptions` (mode with its restriction, size limit, `skip_build_dirs`), built once from flags in `scan_cmd` | the one definition (US2) |
| `dispatch::run_resolved`, `builtin::RESOLVED_CATALOGERS = [FileTierCataloger]` | R2 |
| `CatalogContext::for_resolved_phase(root, exclude_set, file_tier, resolved)` | the resolved phase's context. The tree-phase fields take their defaults; no resolved-phase cataloger reads them, and a unit test destructures the context to show that |
| Internal fact `file_tier::WALKER_STATS` (`WalkerStats`) | the counters |
| `CatalogOutput::with_components` loses its `#[allow(dead_code)]` | its first production user |

`FileTierCataloger::finalize`:

1. If the mode is `Off`, it returns an empty output.
2. If `ctx.exclude_set` names `ctx.root`, it returns an empty output and logs today's INFO line.
3. Otherwise it builds the globs, the index from `ctx.resolved` (empty under `Full`), the restriction and `WalkerConfig`, calls `walk_file_tier` unchanged and logs the summary line.
4. It returns the entries as components (`into_resolved_component`) plus the stats fact.

It declares no claims, reads no claims and covers nothing.

## R5. The callers after the change

- **Scan site.** Build `ResolvedSet { components: &components, accounted: &binary_test_inputs_skipped }`, run `run_resolved`, append the components at the same point, take `WALKER_STATS` into `file_inventory_stats`, and append the run's failures to `cataloger_failures`. The run happens before `ScanArtifacts` reads them. `lost_reader_status` moves to after this point. It is a value, not a pass, and it is returned only at the end.
- **Member site (`scan_member`).** Run `run_resolved` over the member's result, append the components, and take `WALKER_STATS` and drop it, with the reason in a comment (D3). Append the run's failures to the member result's `cataloger_failures`. `merge` already carries those up with the `<archive>!/` prefix (spec 1692).
- **`repo report`.** It calls `read_all` and runs neither part. It is unchanged, and a test pins that.

**Root containment (spec 1695).** `mark_uncontained` runs at the destructure, before the scan-site resolved phase. Read at plan: `select_root` is already called at `scan_cmd.rs` ~5632, also before the file tier's position, to seed the propagation of non-runtime scope. Moving `mark_uncontained` after the resolved phase would put it after a pass that has already used the root, and the spec forbids reordering passes.

**Decision**: a scan-site resolved-phase failure does not take part in root containment.

**Rationale**:
- Spec 1695 treats a failure as a loss "anywhere" because a failed reader may have missed a project anywhere.
- A resolved-phase cataloger runs after every project has been found, and produces no main module. Its loss cannot hide a project, so no inferred root could become wrong through it.
- The contract makes that premise checked rather than assumed. `run_resolved` discards a resolved-phase output that carries a main module, whole, and records it in C255 as `undeclared-fact` (as T017 implemented: whole, like an undeclared fact or claim).

A member's resolved-phase failure is merged into the member result before the destructure, so it reaches `mark_uncontained` as any member failure does (spec 1692's `<archive>!/` file).

**Alternative considered**: move `mark_uncontained` after the resolved phase. Rejected: it would move it past the propagation seeding at ~5632 and change which components are propagated.

## R6. Losses (FR-003, FR-012)

Read, to be measured and predicted in phase 1.

**Descent:**

- **No scratch directory.** Every tar is listed in C252 as `unreadable` (`level`, `let Some(scratch) = scratch else`). Spec 1683 has C252 cap `assemblies` at `incomplete`. This is recorded already, not silent; the spec's US3 scenario 1 becomes "unchanged, pinned by a test".
- **A rescan that returns `Err`, or an extraction that fails.** That archive is listed `unreadable`. This is partial (#1864), already recorded.
- **No whole-descent loss without a C252 entry was found by reading.**

**File tier:**

- `walk_file_tier` cannot return an error.
- **An unreadable scan root:** what `safe_walk` does is to be measured. Expected: zero entries, perhaps an `unreadable` count.
- **A panic:** would end the scan, as today.
- **No whole loss was found by reading.** If phase 1 finds one, it is recorded with an existing reason (`unreadable-input`) and predicted first.

## R7. Predicted changes, found and not changed

**Predicted changes:**

- **Log lines (D4).** One more INFO line, "file-tier walker complete", per opened archive when the file inventory is on. It is not a warning, so the warning baselines are unchanged.
- **An invalid flag pair (D5).** `--file-inventory-source-shapes` without `source-tree`, or an unknown mode, now fails before the scan instead of after. It fails with the same message and exit status and writes no document, as before. A scan's warnings that used to print before the error no longer do. No baseline holds this case; a test pins the message and the status.

**Found, not changed (filed separately after phase 1 confirms):**

- **D3.** The walker counters (C93 to C95, C168) leave out what the file tier skipped inside opened archives.
- **The rescan's exclusions.** A member scan gets no exclusions, so `--exclude-path` cannot reach inside an archive.

## R8. Baselines and timing

**Baselines.** Trees are written by the test, and tars are built with the `tar` crate, already a dependency. Phase 1 first searches spec 1683's and milestone 133's tests for each kind of tree.

- an unclaimed-file tree under `off`, `orphan`, `full`, `source-tree`, and `source-tree` with a restriction;
- a tar with a manifest, a binary and an unclaimed file, with and without a file inventory;
- a tar over the byte budget, a tar over the member budget, and a tar nested past the depth limit;
- `--exclude-path` naming the root;
- test-input binaries under `orphan` and `full`;
- `--image`-style (rootfs) and directory scans, by `skip_build_dirs`;
- `--no-binary-scan=all` with a tar;
- `--no-package-db` with a tar;
- no scratch directory, if `TMPDIR` can be pointed at a non-writable directory. Phase 1 measures whether it can; if it cannot, the path is tested in a unit test of `descend` with `scratch = None`.

**Timing.** `measurements/timing.sh` alternates release builds of base and branch, five runs each, on two trees:

- (a) the largest cached corpus checkout under `--file-inventory=full`;
- (b) a synthetic tree holding one tar of many members, with `orphan`.

Report minimum, median and maximum. The criterion is that the branch's median falls inside the base's minimum-to-maximum range.
