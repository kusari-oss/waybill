# Contract: the outer function's component passes

## C1. The list

`scan_fs::component_passes::COMPONENT_PASSES` is a `&[Step<ComponentPassState>]` holding R1's 14 steps, in the base commit's order:

1. `go-cache-zip-filter`
2. `nix-flake-inputs`
3. `cmake-search-pair`
4. `cmake-mark-vendored`
5. `owner-edges`
6. `lifecycle-scope-edges`
7. `deduplicate`
8. `design-source-reconcile`
9. `pants-go-enrich`
10. `source-files-union`
11. `cpe-synthesis`
12. `scan-target-coord`
13. `workspace-root-tag`
14. `root-anchors`

Each is written `pass:<name>` in C255, as part 1's ids are. A test thread may append passes (as `entry_passes::TEST_PASSES`).

## C2. Where it runs

`scan_path_with` builds a `ComponentPassState` right after the conversion from entries to components, then calls `admit(&list())` and `run_passes`. Afterwards it moves the state's fields back into its locals:
- components and relationships;
- the scan-target coordinate and the root anchors;
- the two coverages;
- the C255 entries, appended to `cataloger_failures`.

It names no step of C1. `tests/cataloger_reachability.rs` checks this by searching the outer function for each step's entry point (the function each pass wraps). Its control is the base commit's call lines, copied into the test as a constant (as the file's existing controls are), where every entry point is found. The test reads no git history: CI's checkout is shallow.

An admission failure is a bug in a built-in list. It panics, as part 1 does (`package_db/mod.rs`, `unwrap_or_else(|e| panic!(…))`). A unit test admits `COMPONENT_PASSES`, so a refused list fails the suite before it can ship.

## C3. Inputs

`Pass::inputs()` lists the producers a pass reads; the default is none. `pants-go-enrich` declares `pants_go`.

Before each pass runs, `run_passes` resolves every declared producer with `input_state` (data-model.md) and appends the reason it returns, if any, to the failures. The pass then reads `state.pants_go_build_files: Input<Vec<PathBuf>>`:
- `Present(files)`: enrich from `files`, possibly none;
- `NotProduced` or `Unavailable`: do nothing.

The pass never walks the tree. After this spec, no code a scan reaches calls `pants_common::discover_build_files`. Its remaining callers are `pants_shell::read`, a legacy entry marked `#[allow(dead_code)]` that nothing calls, and a unit test. The reachability test asserts `pants_go`'s module no longer calls it.

## C4. Documents

Byte-identical to the base commit on every committed baseline, the format goldens and the 84 corpus goldens, except US2's trees:

| Tree and flag | Change |
|---|---|
| `pants_go`, default | none |
| `pants_go`, `--catalogers=-pants_go` | 13 `waybill:pants-target` removed; C255 gains `{"cataloger":"pass:pants-go-enrich","input":"pants_go","reason":"input-deselected"}`; no reason code changes (R5) |
| a component set with `pants_go` lost (unit test) | no `waybill:pants-target`; one `input-unavailable` entry for the pass |
| any tree where R3's probe finds BUILD files only through the fallback | none expected; if one exists, the spec is amended first (FR-007) |

## C5. Mapping document

C255's row in `docs/reference/sbom-format-mapping.md` gains one sentence: a pass reading a missing cataloger output is recorded as `pass:<name>` with that cataloger as `input`, `input-deselected` or `input-unavailable`.
