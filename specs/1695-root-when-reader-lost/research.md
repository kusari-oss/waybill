# Research: root selection when a reader is lost

Read from `main` at `b3f0b0a0`. Items that need a run are phase 1 tasks and are marked.

## R1. Where the lost-reader records meet the ladder

`select_root` takes six arguments and is called at 11 places: `cli/scan_cmd.rs:5603`, `:7940`, `:8116`; `generate/cyclonedx/metadata.rs:866`; `generate/spdx/document.rs:500`, `annotations.rs:889`, `v3_document.rs:589`, `:1027`, `v3_annotations.rs:894`; `generate/openvex/mod.rs:169`; `generate/graph_completeness/document.rs:80`. All pass the scan's component list.

**Decision**: the decision travels on the components. One pass, `root_selector::mark_uncontained(components, failures)`, runs in the scan command after `archive::descend` (`scan_cmd.rs:4096`, where failures are final) and before the first selection (`:5603`). It writes an internal annotation on each main module that does not contain every unseen project. The ladder reads it.

**Rationale**: the ladder already takes one of its inputs this way: `waybill:is-workspace-root` is written by a pass in `scan_path` and stripped at every emission site (`is_internal_emission_key`). No signature changes at 11 call sites and about 20 unit tests, and no consumer can pass different records from another.

**Alternatives**: a seventh argument to `select_root` (the compiler would enforce it, but each of the 11 sites must then be handed the failures, and three of them do not have the artifacts struct in scope); a global set once per scan (hidden state).

## R2. The rule, as the pass computes it

Unseen projects, from spec 1692's records through spec 1693's `Loss`:

| Record | Unseen project |
|---|---|
| known gap with a file | at the file's directory (for `<archive>!/<member>`, the archive's directory) |
| known gap with no file | anywhere |
| failure, with or without a file | anywhere |
| `input-unavailable` | none |

A main module contains an unseen project when its own directory (R3) is that directory or an ancestor of it. Only a module whose own directory is the scan root contains "anywhere". A module with no derivable directory contains nothing.

The mark's value is the sorted, unique identifiers of the lost readers whose unseen project the module does not contain.

## R3. A project's own directory

`tag_main_modules_with_workspace_root` (`scan_fs/mod.rs:1891`) already derives a directory from the first of `evidence.source_file_paths` or the `waybill:source-files` annotation: a `path+file://<dir>` marker names the directory itself, anything else is located by its parent. That logic moves into one function, `own_directory(component) -> Option<String>` (relative to the scan root, `/`-separated, empty for the root), used by both.

**Cargo.** A cargo main module records its workspace's `Cargo.lock`, which members share, so the parent of that path is the workspace's directory, not the crate's. The existing flag works around this by treating every non-top-level crate as "not at the root". For this rule that would make a single Rust crate at the scan root lose its root to any stray unsupported lockfile beneath it, which User Story 2 forbids.

**Decision**: the cargo reader, which has each crate's `Cargo.toml` directory in hand (`cargo.rs:857`–`:864`), records it in an internal annotation that `own_directory` prefers. The key is added to `is_internal_emission_key`, so no document changes. The spec's FR-010 is reworded accordingly.

**Phase 1 task** (FR-001): the table of every main-module reader, what it records, and whether `own_directory` is right for it, measured by scanning one fixture per reader with the project in a subdirectory and reading the document. Readers for which it is wrong and no hint is cheap are listed, treated as "unknown", and filed.

## R4. What the ladder does with a mark

- `root_candidates` drops marked modules, so the single-project rule, the repo-root, ecosystem-priority and longest-common-prefix tiebreakers never choose one.
- The told-subject rules are untouched: operator override, explicit image, evaluated Nix package, workspace root at the scan root.
- When any module was dropped for a mark and the result is a fallback (the placeholder or the Maven coordinate), the dropped modules are listed among the projects not chosen, and `RootSelectionResult` carries `lost_catalogers`: the union of the marks.
- When an eligible module is still chosen (it contains everything lost), nothing is recorded: the choice is as sound as without the loss.

A module that the scan-root flag marks as at the root has the scan root as its own directory, contains everything, and is never marked, so the repo-root rule needs no change of its own.

## R5. The record

`waybill:root-selection-heuristic` is a JSON object, `{"confidence":0.3,"heuristic":"synthetic-placeholder"}`, written at `cyclonedx/metadata.rs`, `spdx/annotations.rs:889` and `spdx/v3_annotations.rs:894`.

**Decision**: when `lost_catalogers` is non-empty, the object gains `"lost-catalogers":["npm"]` (sorted). The heuristic's name and confidence are unchanged: the root is still the placeholder, chosen for lack of a confident subject. No new row, and no new heuristic value for consumers to learn.

**Alternatives**: a new heuristic value such as `cataloger-lost` (consumers that switch on the value would need it; the root it names is the same placeholder).

## R6. The census (FR-002, SC-003)

Every corpus scan passes `--root-name` (`corpus_harness_195/harness.rs:291`), so the goldens show the operator-override rule 28 times.

**Phase 1 task**: `measurements/census.sh` scans each git corpus target present in the local cache with no named root and no network, and prints the root's PURL and the root-selection record from the CycloneDX document. Run at the base commit and saved as `census.md`; run again on the branch in phase 5. Targets not in the cache are listed as unmeasured. Image and Nix-closure targets take told-subject rules and are listed as such, not scanned.

## R7. Baselines that change

Three kinds of tree are saved at the base commit:

1. With no lost reader: must be byte-identical afterwards.
2. With a lost reader and a root that is already right: byte-identical afterwards.
3. With a lost reader and the wrong root (the reproduction; one per inferring rule): changes in phase 3.

For kind 3 the new root and record are written into `baseline.md` as a prediction before the code that produces them runs, and the regenerated documents are compared with the prediction field by field, as spec 1692 did for the v1-lockfile tree.

## R8. Building a lost reader per inferring rule

A version 1 `package-lock.json` is the one known gap a real tree can contain, and it removes every npm project. So fixtures use non-npm projects as the survivors (Python, Go, Ruby, cargo) and a version 1 lockfile as the loss. For failures, which no built-in reader produces from a tree, the unit tests in `root_selector.rs` build components and records directly; the pilot-level test uses the synthetic cataloger.
